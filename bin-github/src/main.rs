use arma3_wiki_github::report::Report;
use github::Issues;

use crate::github::GitHub;

pub const REPO_ORG: &str = "hemtt";
pub const REPO_NAME: &str = "wiki";

mod github;

#[tokio::main]
async fn main() {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    let tmp = std::env::temp_dir().join("arma3-wiki-fetch");
    let report_path = tmp.join("report.json");
    let github = GitHub::new().expect("Failed to create GitHub client");
    let issues = Issues::new(&github).await;

    let report: Report = fs_err::read_to_string(report_path)
        .map(|s| serde_json::from_str(&s).expect("Failed to parse report"))
        .expect("Failed to read report");
    let mut failed = false;

    if report.updated_version().is_some() {
        github.version_commit();
    }

    for command in report.outdated_commands() {
        match issues.failed_command_close(&github, command).await {
            Err(e) => {
                println!("Failed to close issue for {command}: {e}");
                failed = true;
            }
            Ok(Some(_)) => println!("Closed issue for {command}"),
            _ => (),
        }
    }
    for (ns, handlers) in report.outdated_event_handlers() {
        let ns = ns.to_string();
        for handler in handlers {
            let handler = handler.id();
            match issues
                .failed_event_handler_close(&github, &ns, handler)
                .await
            {
                Err(e) => {
                    println!("Failed to close issue for {ns}::{handler}: {e}");
                    failed = true;
                }
                Ok(Some(_)) => println!("Closed issue for {ns}::{handler}"),
                _ => (),
            }
        }
    }

    // One commit per kind, for everything arma3-wiki-parse wrote or deleted.
    let handlers: Vec<String> = report
        .outdated_event_handlers()
        .iter()
        .flat_map(|(ns, hs)| hs.iter().map(move |h| format!("{ns}/{}", h.id())))
        .collect();
    let commits = [
        (
            "commands",
            report.outdated_commands(),
            report.removed_commands(),
        ),
        (
            "events",
            handlers.as_slice(),
            report.removed_event_handlers(),
        ),
        (
            "functions",
            report.outdated_functions(),
            report.removed_functions(),
        ),
    ];
    for (dir, updated, removed) in commits {
        if updated.is_empty() && removed.is_empty() {
            continue;
        }
        if let Err(e) = github.commit_dir(dir, &commit_message(dir, updated, removed)) {
            println!("Failed to commit {dir}: {e}");
            failed = true;
        }
    }

    // Commit report.json with updated version and outdated commands
    if let Err(e) = github.report_commit() {
        println!("Failed to commit report: {e}");
        failed = true;
    }

    if failed {
        std::process::exit(1);
    }
}

/// `commands: update 3, remove 1` with the names in the body.
fn commit_message(kind: &str, updated: &[String], removed: &[String]) -> String {
    use std::fmt::Write;
    const LISTED: usize = 100;
    let mut title = Vec::new();
    if !updated.is_empty() {
        title.push(format!("update {}", updated.len()));
    }
    if !removed.is_empty() {
        title.push(format!("remove {}", removed.len()));
    }
    let mut message = format!("{kind}: {}\n", title.join(", "));
    for (label, names) in [("Updated", updated), ("Removed", removed)] {
        if names.is_empty() {
            continue;
        }
        let _ = write!(message, "\n{label}:\n");
        for name in names.iter().take(LISTED) {
            let _ = writeln!(message, "- {name}");
        }
        if names.len() > LISTED {
            let _ = writeln!(message, "- ... and {} more", names.len() - LISTED);
        }
    }
    message
}
