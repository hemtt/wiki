//! Turning cached wikitext into `dist/commands/*.yml`.

use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

use arma3_wiki_api::{Cache, queue, title};
use arma3_wiki_model::{Command, parser::command::CommandParser};

pub const DIST_COMMANDS: &str = "dist/commands";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Passed,
    Partial,
    Failed,
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Passed => write!(f, "passed"),
            Self::Partial => write!(f, "partial"),
            Self::Failed => write!(f, "failed"),
        }
    }
}

/// The result of parsing one page.
pub struct Outcome {
    pub key: String,
    /// `None` when parsing failed outright.
    pub command: Option<Command>,
    /// Hard failures: the page could not be parsed, or parsed with errors.
    pub errors: Vec<String>,
    /// Types the parser could not understand (the page is "partial").
    pub unknowns: Vec<String>,
}

impl Outcome {
    #[must_use]
    pub const fn status(&self) -> Status {
        if !self.errors.is_empty() || self.command.is_none() {
            Status::Failed
        } else if self.unknowns.is_empty() {
            Status::Passed
        } else {
            Status::Partial
        }
    }

    /// Every problem, errors first, each prefixed with its kind.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        self.errors
            .iter()
            .map(|e| format!("error: {e}"))
            .chain(self.unknowns.iter().map(|u| format!("unknown type: {u}")))
            .collect()
    }

    /// How many types are an array of anything: parsed, but vague. Usually
    /// a bare `[[Array]]` whose contents are only described in prose; a
    /// candidate for a more precise type on the wiki.
    #[must_use]
    pub fn loose_types(&self) -> usize {
        fn count(value: &serde_json::Value) -> usize {
            match value {
                serde_json::Value::Object(map) => {
                    let here = usize::from(
                        map.get("ArrayUnsized")
                            .and_then(|a| a.get("value"))
                            .is_some_and(|v| v == "Anything"),
                    );
                    here + map.values().map(count).sum::<usize>()
                }
                serde_json::Value::Array(items) => items.iter().map(count).sum(),
                _ => 0,
            }
        }
        self.command
            .as_ref()
            .and_then(|c| serde_json::to_value(c.syntax()).ok())
            .map_or(0, |v| count(&v))
    }

    #[must_use]
    pub fn yaml(&self) -> Option<String> {
        self.command
            .as_ref()
            .map(|c| serde_yaml::to_string(c).expect("commands always serialize"))
    }
}

/// Parse one page's wikitext. Never panics: parser panics become errors.
#[must_use]
pub fn parse(key: &str, content: &str) -> Outcome {
    let name = title::command_name(key);
    let result = quietly(|| catch_unwind(AssertUnwindSafe(|| Command::parse(&name, content))));
    let (command, errors) = match result {
        Ok(Ok((command, errors))) => (Some(command), errors.iter().map(ToString::to_string).collect()),
        Ok(Err(e)) => (None, vec![e]),
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(ToString::to_string))
                .unwrap_or_else(|| "unknown panic".to_string());
            (None, vec![format!("parser panicked: {message}")])
        }
    };
    let unknowns = command.as_ref().map(Command::unknown_types).unwrap_or_default();
    Outcome {
        key: key.to_string(),
        command,
        errors,
        unknowns,
    }
}

/// Run `f` with the panic hook silenced, so caught parser panics don't spam stderr.
fn quietly<T>(f: impl FnOnce() -> T) -> T {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let result = f();
    std::panic::set_hook(previous);
    result
}

/// Parse one page's text, resolving references to other pages (see
/// [`fix_see_other`]) from the cache.
#[must_use]
pub fn parse_with_cache(cache: &Cache, key: &str, content: &str) -> Outcome {
    let mut outcomes = BTreeMap::new();
    let outcome = parse(key, content);
    let targets: Vec<String> = outcome
        .errors
        .iter()
        .filter_map(|e| e.split_once("Invalid call: see [[")?.1.strip_suffix("]]").map(title::to_key))
        .collect();
    outcomes.insert(key.to_string(), outcome);
    for target in targets {
        if let Some(page) = cache.get(&target) {
            outcomes.insert(page.key.clone(), parse(&page.key, &page.content));
        }
    }
    fix_see_other(&mut outcomes);
    outcomes.remove(key).expect("inserted above")
}

/// Parse every given key from the cache, applying cross-page fix-ups.
///
/// # Errors
/// If a key is not cached.
///
/// With `with_edits`, queued edits (`edits/`) are applied to each page first,
/// to see the result of applying them to the wiki.
pub fn parse_all(
    cache: &Cache,
    keys: &[String],
    with_edits: bool,
) -> Result<BTreeMap<String, Outcome>, String> {
    let mut outcomes = BTreeMap::new();
    for key in keys {
        let page = cache
            .get(key)
            .ok_or_else(|| format!("{key} is not in the cache; sync it first"))?;
        let content = match with_edits.then(|| queue::load(&page.key)).transpose()?.flatten() {
            Some(edit) => edit
                .apply(&page.content, page.revid)
                .map_err(|e| format!("queued edit for {key} does not apply: {e}"))?,
            None => page.content,
        };
        outcomes.insert(page.key.clone(), parse(&page.key, &content));
    }
    fix_see_other(&mut outcomes);
    Ok(outcomes)
}

/// Pages like `remoteExecCall` say "see [[remoteExec]]" instead of
/// documenting their syntax: copy it from that page.
fn fix_see_other(outcomes: &mut BTreeMap<String, Outcome>) {
    let references: Vec<(String, String, String)> = outcomes
        .values()
        .flat_map(|o| {
            o.errors.iter().filter_map(|e| {
                let target = e.split_once("Invalid call: see [[")?.1.strip_suffix("]]")?;
                Some((o.key.clone(), title::to_key(target), e.clone()))
            })
        })
        .collect();
    for (key, target, error) in references {
        let syntax = outcomes
            .get(&target)
            .and_then(|o| o.command.as_ref())
            .map(|c| c.syntax().to_vec())
            .or_else(|| {
                fs_err::read_to_string(dist_path(&target))
                    .ok()
                    .and_then(|s| serde_yaml::from_str::<Command>(&s).ok())
                    .map(|c| c.syntax().to_vec())
            });
        if let (Some(outcome), Some(syntax)) = (outcomes.get_mut(&key), syntax)
            && let Some(command) = outcome.command.as_mut()
        {
            let mut all = command.syntax().to_vec();
            all.extend(syntax);
            command.set_syntax(all);
            outcome.errors.retain(|e| e != &error);
            outcome.unknowns = command.unknown_types();
        }
    }
}

#[must_use]
pub fn dist_path(key: &str) -> PathBuf {
    // `key` is already URL-encoded: don't encode it again.
    Path::new(DIST_COMMANDS).join(format!("{}.yml", key.replace('/', "%2F")))
}

/// Write a parsed command to `dist/commands`. Returns whether the file changed.
///
/// # Errors
/// If the file can't be written.
pub fn write_dist(outcome: &Outcome) -> Result<bool, String> {
    let Some(yaml) = outcome.yaml() else {
        return Ok(false);
    };
    let path = dist_path(&outcome.key);
    if fs_err::read_to_string(&path).is_ok_and(|old| old == yaml) {
        return Ok(false);
    }
    fs_err::create_dir_all(DIST_COMMANDS).map_err(|e| e.to_string())?;
    fs_err::write(&path, yaml).map_err(|e| e.to_string())?;
    Ok(true)
}
