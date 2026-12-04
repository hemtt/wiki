//! The edit queue: one YAML file per page in `edits/`.

use std::path::{Path, PathBuf};

use crate::title;
use serde::{Deserialize, Serialize};

pub const QUEUE_DIR: &str = "edits";

/// A queued edit to one wiki page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edit {
    /// The page title.
    pub page: String,
    /// The edit summary shown in the page history. Say why, not just what.
    pub summary: String,
    /// Mark the edit as minor (formatting only, no change in meaning).
    #[serde(default = "yes")]
    pub minor: bool,
    /// The revision the changes were written against.
    pub base_revid: u64,
    /// Replacements, applied in order. Each `find` must occur exactly once in
    /// the page at the time it is applied.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// The page's complete new text. Only applied if the page is still at
    /// `base_revid`. Use instead of `changes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

const fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub find: String,
    pub replace: String,
}

impl Edit {
    #[must_use]
    pub fn key(&self) -> String {
        title::to_key(&self.page)
    }

    #[must_use]
    pub fn path(&self) -> PathBuf {
        path_for(&self.key())
    }

    /// Apply this edit to the page text at `revid`.
    ///
    /// # Errors
    /// If a `find` is missing or ambiguous, or `content` was written against
    /// a different revision.
    pub fn apply(&self, text: &str, revid: u64) -> Result<String, String> {
        if let Some(content) = &self.content {
            if revid != self.base_revid {
                return Err(format!(
                    "the page changed since this edit was written (base {}, live {revid}); \
                     rewrite it against the live page",
                    self.base_revid
                ));
            }
            return Ok(content.clone());
        }
        let mut text = text.to_string();
        for (i, change) in self.changes.iter().enumerate() {
            match text.matches(change.find.as_str()).count() {
                1 => text = text.replacen(&change.find, &change.replace, 1),
                0 => {
                    return Err(format!(
                        "change {} no longer matches the page:\n{}",
                        i + 1,
                        change.find
                    ));
                }
                n => {
                    return Err(format!(
                        "change {} matches {n} places in the page:\n{}",
                        i + 1,
                        change.find
                    ));
                }
            }
        }
        Ok(text)
    }

    /// # Errors
    /// If the file can't be written.
    pub fn save(&self) -> Result<PathBuf, String> {
        fs_err::create_dir_all(QUEUE_DIR).map_err(|e| e.to_string())?;
        let path = self.path();
        let yaml = serde_yaml::to_string(self).map_err(|e| e.to_string())?;
        fs_err::write(&path, yaml).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

#[must_use]
pub fn path_for(key: &str) -> PathBuf {
    Path::new(QUEUE_DIR).join(format!("{}.yml", key.replace('/', "%2F")))
}

/// Load the queued edit for a page, if any.
///
/// # Errors
/// If the file exists but is invalid.
pub fn load(key: &str) -> Result<Option<Edit>, String> {
    let path = path_for(key);
    if !path.exists() {
        return Ok(None);
    }
    let content = fs_err::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_yaml::from_str(&content)
        .map(Some)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Every queued edit, sorted by page.
///
/// # Errors
/// If a file is invalid.
pub fn all() -> Result<Vec<Edit>, String> {
    let Ok(dir) = fs_err::read_dir(QUEUE_DIR) else {
        return Ok(Vec::new());
    };
    let mut edits = Vec::new();
    for entry in dir {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "yml") {
            let content = fs_err::read_to_string(&path).map_err(|e| e.to_string())?;
            edits.push(
                serde_yaml::from_str::<Edit>(&content)
                    .map_err(|e| format!("{}: {e}", path.display()))?,
            );
        }
    }
    edits.sort_by_key(|e| e.page.to_lowercase());
    Ok(edits)
}

/// Remove a queued edit.
///
/// # Errors
/// If the file can't be removed.
pub fn remove(key: &str) -> Result<(), String> {
    let path = path_for(key);
    if path.exists() {
        fs_err::remove_file(path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Express `new` as replacements on `base`: one change per changed region,
/// each with enough surrounding lines that its `find` is unique in `base`.
#[must_use]
pub fn changes_between(base: &str, new: &str) -> Vec<Change> {
    let base_lines: Vec<&str> = base.split_inclusive('\n').collect();
    let new_lines: Vec<&str> = new.split_inclusive('\n').collect();
    let diff = similar::TextDiff::from_slices(&base_lines, &new_lines);
    // (old_start, old_end, new_start, new_end) of each changed region. Lines
    // between regions are equal, so context can grow on both sides in step.
    let mut regions: Vec<(usize, usize, usize, usize)> = diff
        .grouped_ops(0)
        .iter()
        .filter_map(|group| {
            let (first, last) = (group.first()?, group.last()?);
            Some((
                first.old_range().start,
                last.old_range().end,
                first.new_range().start,
                last.new_range().end,
            ))
        })
        .collect();
    let unique = |r: &(usize, usize, usize, usize)| {
        let find: String = base_lines[r.0..r.1].concat();
        !find.trim().is_empty() && base.matches(find.as_str()).count() == 1
    };
    loop {
        // Merge regions that overlap or touch.
        let mut merged: Vec<(usize, usize, usize, usize)> = Vec::new();
        for r in regions {
            if let Some(last) = merged.last_mut()
                && r.0 <= last.1
            {
                *last = (
                    last.0.min(r.0),
                    last.1.max(r.1),
                    last.2.min(r.2),
                    last.3.max(r.3),
                );
            } else {
                merged.push(r);
            }
        }
        regions = merged;
        let mut grew = false;
        for r in &mut regions {
            if unique(r) {
                continue;
            }
            if r.0 > 0 && r.2 > 0 {
                r.0 -= 1;
                r.2 -= 1;
                grew = true;
            }
            if r.1 < base_lines.len() && r.3 < new_lines.len() {
                r.1 += 1;
                r.3 += 1;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let changes: Vec<Change> = regions
        .iter()
        .map(|r| Change {
            find: base_lines[r.0..r.1].concat(),
            replace: new_lines[r.2..r.3].concat(),
        })
        .collect();
    // Applying in sequence can still go wrong if an earlier replacement
    // creates another copy of a later find; fall back to one whole-page change.
    let check = Edit {
        page: String::new(),
        summary: String::new(),
        minor: true,
        base_revid: 0,
        changes,
        content: None,
    };
    if check.apply(base, 0).as_deref() == Ok(new) {
        check.changes
    } else if base == new {
        Vec::new()
    } else {
        vec![Change {
            find: base.to_string(),
            replace: new.to_string(),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(base: &str, new: &str) {
        let changes = changes_between(base, new);
        let edit = Edit {
            page: "x".into(),
            summary: String::new(),
            minor: true,
            base_revid: 1,
            changes,
            content: None,
        };
        assert_eq!(edit.apply(base, 1).expect("applies"), new);
    }

    #[test]
    fn simple() {
        roundtrip("a\nb\nc\n", "a\nB\nc\n");
        roundtrip("a\nb\nc\n", "a\nc\n");
        roundtrip("a\nb\nc\n", "a\nb\nx\nc\n");
        roundtrip("a\nb\nc", "a\nb\nc\nd");
        roundtrip("a\nb\nc\n", "z\na\nb\nc\n");
    }

    #[test]
    fn repeated_lines_get_context() {
        let base = "|p1= x\n\n|p2= y\n\n|p3= z\n\n";
        let new = "|p1= x\n\n|p2= Y\n\n|p3= z\n\n";
        roundtrip(base, new);
        let base = "x\n}}\ny\n}}\nz\n}}\n";
        let new = "x\n}}\ny\n}}\nz\n}}\nw\n";
        roundtrip(base, new);
    }

    #[test]
    fn several_regions() {
        let base = "1\n2\n3\n4\n5\n6\n7\n8\n";
        roundtrip(base, "1\nX\n3\n4\n5\n6\nY\n8\n");
        roundtrip(base, "1\nX\nY\n4\n5\n6\n7\n8\n");
        let base = "a\n\na\n\na\n";
        roundtrip(base, "a\n\nb\n\na\n");
        roundtrip(base, "b\n\na\n\nb\n");
    }
}
