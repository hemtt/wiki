//! Event handlers: parsed from the pages in
//! [`arma3_wiki_model::parser::event_handler::PAGES`], written to
//! `dist/events/<namespace>/<id>.yml`.

use std::{
    collections::BTreeMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
};

use arma3_wiki_api::{Cache, queue, title};
use arma3_wiki_model::{
    EventHandler, EventHandlerNamespace, Value,
    parser::event_handler::{self, PAGES},
};

use crate::pipeline::{Status, quietly};

#[derive(Debug, Clone)]
pub struct EventOutcome {
    /// Key of the page the handler is documented on.
    pub page: String,
    pub namespace: EventHandlerNamespace,
    pub handler: EventHandler,
}

impl EventOutcome {
    #[must_use]
    pub fn id(&self) -> &str {
        self.handler.id()
    }

    #[must_use]
    pub const fn status(&self) -> Status {
        match self.handler {
            EventHandler::Parsed(_) => Status::Passed,
            EventHandler::Failed(..) => Status::Failed,
        }
    }

    #[must_use]
    pub fn error(&self) -> Option<&str> {
        match &self.handler {
            EventHandler::Failed(_, e) => Some(e),
            EventHandler::Parsed(_) => None,
        }
    }

    /// Arguments with no documented type (named only by the example).
    #[must_use]
    pub fn untyped(&self) -> usize {
        match &self.handler {
            EventHandler::Parsed(h) => h
                .params()
                .iter()
                .filter(|p| p.typ == Value::Anything)
                .count(),
            EventHandler::Failed(..) => 0,
        }
    }

    /// Types that are an array of anything (see [`crate::pipeline::Outcome::loose_types`]).
    #[must_use]
    pub fn loose_types(&self) -> usize {
        match &self.handler {
            EventHandler::Parsed(h) => {
                serde_json::to_value(h.params()).map_or(0, |v| crate::pipeline::count_loose(&v))
            }
            EventHandler::Failed(..) => 0,
        }
    }

    #[must_use]
    pub fn yaml(&self) -> Option<String> {
        match &self.handler {
            EventHandler::Parsed(h) => serde_yaml::to_string(h).ok(),
            EventHandler::Failed(..) => None,
        }
    }

    /// `namespace/id`, as used in `dist/events`.
    #[must_use]
    pub fn path_id(&self) -> String {
        format!("{}/{}", self.namespace, self.id())
    }
}

/// Titles of the event handler pages.
#[must_use]
pub fn titles() -> Vec<String> {
    PAGES.iter().map(|p| p.title.to_string()).collect()
}

/// Whether a page key is an event handler page.
#[must_use]
pub fn is_event_page(key: &str) -> bool {
    event_handler::page(&title::to_title(key)).is_some()
}

/// Parse one event handler page's text. Never panics.
#[must_use]
pub fn parse_page(key: &str, content: &str) -> Vec<EventOutcome> {
    let Some(page) = event_handler::page(&title::to_title(key)) else {
        return Vec::new();
    };
    page.entries(content)
        .into_iter()
        .map(|entry| {
            let handler = quietly(|| catch_unwind(AssertUnwindSafe(|| entry.parse())))
                .unwrap_or_else(|panic| {
                    let message = panic
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| panic.downcast_ref::<&str>().map(ToString::to_string))
                        .unwrap_or_else(|| "unknown panic".to_string());
                    EventHandler::Failed(entry.id(), format!("parser panicked: {message}"))
                });
            EventOutcome {
                page: key.to_string(),
                namespace: entry.namespace,
                handler,
            }
        })
        .collect()
}

/// Parse every event handler page from the cache (with queued edits applied
/// if `with_edits`). Two handlers with the same id in one namespace both fail.
///
/// # Errors
/// If a page is not cached, or a queued edit doesn't apply.
pub fn parse_all(cache: &Cache, with_edits: bool) -> Result<Vec<EventOutcome>, String> {
    let mut outcomes = Vec::new();
    for page_title in titles() {
        let page = cache
            .get(&page_title)
            .ok_or_else(|| format!("{page_title} is not in the cache; sync it first"))?;
        let content = match with_edits
            .then(|| queue::load(&page.key))
            .transpose()?
            .flatten()
        {
            Some(edit) => edit
                .apply(&page.content, page.revid)
                .map_err(|e| format!("queued edit for {} does not apply: {e}", page.key))?,
            None => page.content,
        };
        outcomes.extend(parse_page(&page.key, &content));
    }
    mark_duplicates(&mut outcomes);
    Ok(outcomes)
}

fn mark_duplicates(outcomes: &mut [EventOutcome]) {
    let mut seen: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, outcome) in outcomes.iter().enumerate() {
        seen.entry(outcome.path_id().to_lowercase())
            .or_default()
            .push(i);
    }
    for indexes in seen.values().filter(|v| v.len() > 1) {
        let pages: Vec<String> = indexes.iter().map(|&i| outcomes[i].page.clone()).collect();
        for &i in indexes {
            let id = outcomes[i].id().to_string();
            outcomes[i].handler = EventHandler::Failed(
                id,
                format!(
                    "documented {} times in this namespace (on {})",
                    indexes.len(),
                    pages.join(", ")
                ),
            );
        }
    }
}

/// Every handler's result on a page as one text, for snapshot tests: a YAML
/// document per handler, failures as comments.
#[must_use]
pub fn snapshot(outcomes: &[EventOutcome]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for outcome in outcomes {
        let _ = match (outcome.error(), outcome.yaml()) {
            (Some(error), _) => writeln!(out, "# failed {}: {error}", outcome.path_id()),
            (None, Some(yaml)) => write!(out, "--- # {}\n{yaml}", outcome.path_id()),
            _ => Ok(()),
        };
    }
    out
}

#[must_use]
pub fn dist_dir() -> PathBuf {
    PathBuf::from("dist/events")
}

#[must_use]
pub fn dist_path(namespace: EventHandlerNamespace, id: &str) -> PathBuf {
    dist_dir()
        .join(namespace.to_string())
        .join(format!("{}.yml", title::to_file_stem(id)))
}

/// Write a parsed handler to `dist/events`. Returns whether the file changed.
///
/// # Errors
/// If the file can't be written.
///
/// # Panics
/// Never: the path always has a parent directory.
pub fn write_dist(outcome: &EventOutcome) -> Result<bool, String> {
    let Some(yaml) = outcome.yaml() else {
        return Ok(false);
    };
    let path = dist_path(outcome.namespace, outcome.id());
    if fs_err::read_to_string(&path).is_ok_and(|old| old == yaml) {
        return Ok(false);
    }
    fs_err::create_dir_all(path.parent().expect("has a parent")).map_err(|e| e.to_string())?;
    fs_err::write(&path, yaml).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Every `namespace/id` that has a file in `dist/events`.
#[must_use]
pub fn dist_ids() -> Vec<(EventHandlerNamespace, String)> {
    let mut ids = Vec::new();
    for ns in EventHandlerNamespace::iter() {
        let Ok(dir) = fs_err::read_dir(dist_dir().join(ns.to_string())) else {
            continue;
        };
        for entry in dir.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if let Some(id) = name.strip_suffix(".yml") {
                ids.push((*ns, title::from_file_stem(id)));
            }
        }
    }
    ids
}
