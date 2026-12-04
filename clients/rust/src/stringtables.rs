use std::{collections::HashMap, path::Path};

use arma3_wiki_model::{Stringtable, StringtableKey};

/// The game's localized strings (`STR_...` keys), from `stringtables/*.yml`.
#[derive(Debug, Default)]
pub struct Stringtables {
    /// lowercase id -> key
    keys: HashMap<String, StringtableKey>,
    /// lowercase id -> the PBO it is in
    sources: HashMap<String, String>,
}

impl Stringtables {
    /// Read every `*.yml` of a directory; files that can't be read are skipped.
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        let mut tables = Self::default();
        let Ok(entries) = std::fs::read_dir(dir) else {
            return tables;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("yml"))
            {
                continue;
            }
            let Ok(file) = std::fs::File::open(&path) else {
                continue;
            };
            if let Ok(table) =
                serde_yaml::from_reader::<_, Stringtable>(std::io::BufReader::new(file))
            {
                tables.insert(table);
            }
        }
        tables
    }

    pub fn insert(&mut self, table: Stringtable) {
        for key in table.keys {
            let id = key.id.to_lowercase();
            self.sources.insert(id.clone(), table.source.clone());
            self.keys.insert(id, key);
        }
    }

    /// A key by id, in any case, with or without a leading `$` (config style).
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&StringtableKey> {
        self.keys.get(&id.trim_start_matches('$').to_lowercase())
    }

    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// The PBO a key is in: `Addons/language_f.pbo`.
    #[must_use]
    pub fn source(&self, id: &str) -> Option<&str> {
        self.sources
            .get(&id.trim_start_matches('$').to_lowercase())
            .map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = &StringtableKey> {
        self.keys.values()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Stringtables;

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
}
