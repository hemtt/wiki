use std::{
    collections::HashMap,
    num::NonZero,
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use arma3_wiki_model::{Stringtable, StringtableKey};
use serde::Deserialize;

/// What every key starts with in the files, as `bin-stringtables` writes them.
const KEY_START: &str = "- id: ";

/// The game's localized strings (`STR_...` keys), from `stringtables/*.yml`.
///
/// Loading only finds the ids: the translations of a key are parsed the first
/// time it is used, as there are tens of megabytes of them.
#[derive(Debug, Default)]
pub struct Stringtables {
    entries: Vec<Entry>,
    /// lowercase id -> index in `entries`
    ids: HashMap<String, usize>,
}

#[derive(Debug)]
struct Entry {
    id: String,
    /// The PBO it is in
    source: Arc<str>,
    /// Where it is in its file, unless it was inserted
    raw: Option<(Arc<String>, Range<usize>)>,
    /// `None` inside if it can't be parsed
    key: OnceLock<Option<StringtableKey>>,
}

impl Entry {
    fn key(&self) -> Option<&StringtableKey> {
        self.key
            .get_or_init(|| {
                let (text, range) = self.raw.as_ref()?;
                serde_yaml::from_str::<Vec<StringtableKey>>(&text[range.clone()])
                    .ok()?
                    .pop()
            })
            .as_ref()
    }
}

impl Stringtables {
    /// Read every `*.yml` of a directory; files that can't be read are skipped.
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        let mut tables = Self::default();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return tables;
        };
        let mut paths: Vec<_> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("yml"))
            })
            .collect();
        // a key can be in more than one file: always use the same one
        paths.sort();
        for entries in read_all(&paths) {
            tables.ids.reserve(entries.len());
            for entry in entries {
                tables.insert_entry(entry);
            }
        }
        tables
    }

    pub fn insert(&mut self, table: Stringtable) {
        for entry in parsed(table) {
            self.insert_entry(entry);
        }
    }

    fn insert_entry(&mut self, entry: Entry) {
        match self.ids.entry(entry.id.to_lowercase()) {
            std::collections::hash_map::Entry::Occupied(index) => {
                self.entries[*index.get()] = entry;
            }
            std::collections::hash_map::Entry::Vacant(index) => {
                index.insert(self.entries.len());
                self.entries.push(entry);
            }
        }
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.ids
            .get(&id.trim_start_matches('$').to_lowercase())
            .map(|index| &self.entries[*index])
    }

    /// A key by id, in any case, with or without a leading `$` (config style).
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&StringtableKey> {
        self.entry(id)?.key()
    }

    /// If there is a key with this id, written as for [`Self::get`]. Doesn't
    /// parse its translations.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.entry(id).is_some()
    }

    /// The PBO a key is in, by its prefix: `a3/language_f`.
    #[must_use]
    pub fn source(&self, id: &str) -> Option<&str> {
        self.entry(id).map(|entry| entry.source.as_ref())
    }

    /// The id of every key, without parsing their translations.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.id.as_str())
    }

    /// Every key with its translations. This parses all of them, which takes
    /// a second or more: use [`Self::ids`] and [`Self::get`] to find some.
    pub fn iter(&self) -> impl Iterator<Item = &StringtableKey> {
        self.entries.iter().filter_map(Entry::key)
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The keys of each file, in order. Most of the time goes to reading them, so
/// a few are read at once.
fn read_all(paths: &[PathBuf]) -> Vec<Vec<Entry>> {
    let threads = std::thread::available_parallelism()
        .map_or(1, NonZero::get)
        .min(8);
    let next = AtomicUsize::new(0);
    let mut files: Vec<(usize, Vec<Entry>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut files = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(path) = paths.get(i) else {
                            return files;
                        };
                        files.push((i, read(path).unwrap_or_default()));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("reading doesn't panic"))
            .collect()
    });
    files.sort_by_key(|(i, _)| *i);
    files.into_iter().map(|(_, entries)| entries).collect()
}

fn read(path: &Path) -> Option<Vec<Entry>> {
    let text = Arc::new(std::fs::read_to_string(path).ok()?);
    index(&text).or_else(|| Some(parsed(serde_yaml::from_str(&text).ok()?)))
}

fn parsed(table: Stringtable) -> Vec<Entry> {
    let source: Arc<str> = table.source.into();
    table
        .keys
        .into_iter()
        .map(|key| Entry {
            id: key.id.clone(),
            source: source.clone(),
            raw: None,
            key: OnceLock::from(Some(key)),
        })
        .collect()
}

/// Find the keys of a file without parsing it. `None` if it isn't laid out
/// as `bin-stringtables` does: `source` and `keys`, then only keys. What is in
/// a key is always indented, so a line that isn't starts the next one.
fn index(text: &Arc<String>) -> Option<Vec<Entry>> {
    #[derive(Deserialize)]
    struct Head {
        source: String,
    }

    let mut source: Option<Arc<str>> = None;
    let mut entries: Vec<Entry> = Vec::new();
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        if let Some(id) = line.strip_prefix(KEY_START) {
            let source = if let Some(source) = &source {
                Arc::clone(source)
            } else {
                let head: Head = serde_yaml::from_str(&text[..start]).ok()?;
                source.insert(head.source.into()).clone()
            };
            entries.push(Entry {
                id: scalar(id.trim())?,
                source,
                raw: Some((text.clone(), start..offset)),
                key: OnceLock::new(),
            });
        } else if let Some(Entry {
            raw: Some((_, range)),
            ..
        }) = entries.last_mut()
        {
            if !line.starts_with([' ', '\r', '\n']) {
                return None;
            }
            range.end = offset;
        }
    }
    (!entries.is_empty()).then_some(entries)
}

/// A YAML string, which is rarely anything but a plain one.
fn scalar(text: &str) -> Option<String> {
    if text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        return Some(text.to_string());
    }
    serde_yaml::from_str(text).ok()
}

#[cfg(test)]
mod tests {
    use arma3_wiki_model::{Stringtable, StringtableKey};

    use std::sync::Arc;

    use super::{Stringtables, index};

    #[test]
    fn loads_and_finds_keys() {
        let dir =
            std::env::temp_dir().join(format!("arma3-wiki-stringtables-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        std::fs::write(
            dir.join("addons.language_f.yml"),
            "source: Addons/language_f.pbo\nkeys:\n- id: STR_A3_Radio_B\n  text:\n    English: Bravo\n    German: Bravo\n",
        )
        .expect("write");
        std::fs::write(dir.join("broken.yml"), "not: [a stringtable").expect("write");
        let tables = Stringtables::load(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(tables.len(), 1);
        let key = tables
            .get("$str_a3_radio_b")
            .expect("any case, config style");
        assert_eq!(key.english(), Some("Bravo"));
        assert_eq!(
            tables.source("STR_A3_RADIO_B"),
            Some("Addons/language_f.pbo")
        );
        assert!(!tables.contains("STR_missing"));
    }

    /// The text of keys as it is when the whole file is parsed.
    #[test]
    fn index_matches_the_parser() {
        let text = [
            "Plain",
            "two\nlines",
            "ends with lines\n\n",
            "\n- id: STR_not_a_key\n",
            "  indented\n\n- id: no",
            "quote \" ' # : - é ブ",
            "a long text that goes on and on, long enough that a writer could want to fold it over more than one line",
            "",
        ];
        let table = Stringtable {
            source: "Addons/a: b.pbo".to_string(),
            dlc: Some("Enoch".to_string()),
            keys: text
                .iter()
                .enumerate()
                .map(|(i, text)| StringtableKey {
                    id: format!("STR_{i}{}", if i % 2 == 0 { "" } else { " # : odd'" }),
                    package: Some("P".to_string()),
                    container: None,
                    text: [
                        ("English".to_string(), (*text).to_string()),
                        ("German".to_string(), (*text).to_string()),
                    ]
                    .into(),
                })
                .collect(),
        };
        let yaml = serde_yaml::to_string(&table).expect("yaml");
        for yaml in [yaml.clone(), yaml.replace('\n', "\r\n")] {
            let entries = index(&Arc::new(yaml)).expect("the layout it is written in");
            assert_eq!(entries.len(), table.keys.len());
            for (entry, key) in entries.iter().zip(&table.keys) {
                assert_eq!(entry.id, key.id);
                assert_eq!(&*entry.source, table.source);
                assert_eq!(entry.key(), Some(key));
            }
        }
    }

    #[test]
    fn other_layouts_are_not_indexed() {
        for yaml in [
            "keys:\n  - id: STR_a\n    text: {}\nsource: a.pbo\n",
            "keys:\n- id: STR_a\n  text: {}\nsource: a.pbo\n",
            "source: a.pbo\nkeys:\n- text: {}\n  id: STR_a\n",
            "source: a.pbo\nkeys: []\n",
        ] {
            assert!(index(&Arc::new(yaml.to_string())).is_none(), "{yaml}");
            assert!(serde_yaml::from_str::<Stringtable>(yaml).is_ok(), "{yaml}");
        }
    }

    #[test]
    fn a_later_key_replaces_an_earlier_one() {
        let table = |source: &str, id: &str| Stringtable {
            source: source.to_string(),
            dlc: None,
            keys: vec![StringtableKey {
                id: id.to_string(),
                ..Default::default()
            }],
        };
        let mut tables = Stringtables::default();
        tables.insert(table("a.pbo", "STR_a"));
        tables.insert(table("a.pbo", "STR_b"));
        tables.insert(table("b.pbo", "str_A"));
        assert_eq!(tables.ids().collect::<Vec<_>>(), ["str_A", "STR_b"]);
        assert_eq!(tables.source("$STR_A"), Some("b.pbo"));
    }
}
