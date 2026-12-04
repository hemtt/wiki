//! Snapshot tests: every `tests/fixtures/<page>.wiki` must parse without
//! problems, and its output must match `tests/fixtures/<page>.yml`.
//!
//! Add a fixture with `arma3-wiki-parse fixture <page>`.
//! After an intended parser change, refresh the snapshots with
//! `UPDATE_SNAPSHOTS=1 cargo test -p arma3-wiki-parse` and review the diff.

use std::path::Path;

use arma3_wiki_parse::pipeline::{self, Status};

#[test]
fn fixtures() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let update = std::env::var("UPDATE_SNAPSHOTS").is_ok();
    let mut failures = Vec::new();
    let mut count = 0;
    for entry in fs_err::read_dir(&dir).expect("fixtures directory exists") {
        let path = entry.expect("readable entry").path();
        if path.extension().is_none_or(|e| e != "wiki") {
            continue;
        }
        count += 1;
        let key = path
            .file_stem()
            .expect("has a name")
            .to_string_lossy()
            .replace("%2F", "/");
        let source = fs_err::read_to_string(&path).expect("readable fixture");
        let outcome = pipeline::parse(&key, &source);
        if outcome.status() != Status::Passed {
            failures.push(format!("{key}: {}\n  {}", outcome.status(), outcome.problems().join("\n  ")));
            continue;
        }
        let yaml = outcome.yaml().expect("passed outcomes have output");
        let snapshot = path.with_extension("yml");
        if update {
            fs_err::write(&snapshot, &yaml).expect("writable snapshot");
            continue;
        }
        match fs_err::read_to_string(&snapshot) {
            Ok(expected) if expected == yaml => {}
            Ok(expected) => failures.push(format!(
                "{key}: output differs from {}\n{}",
                snapshot.display(),
                similar::TextDiff::from_lines(&expected, &yaml)
                    .unified_diff()
                    .context_radius(2)
            )),
            Err(_) => failures.push(format!("{key}: missing snapshot {}", snapshot.display())),
        }
    }
    assert!(count > 0, "no fixtures found in {}", dir.display());
    assert!(
        failures.is_empty(),
        "{} of {count} fixtures failed (UPDATE_SNAPSHOTS=1 to accept output changes):\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
