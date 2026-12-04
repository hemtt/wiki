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
            Ok(Some(_)) => {
                println!("Closed issue for {command}");
            }
            _ => (),
        }
        if let Err(e) = github.command_commit(command) {
            println!("Failed to create PR for {command}: {e}");
            failed = true;
        }
    }

    let removed: Vec<String> = report
        .removed_commands()
        .iter()
        .map(|key| format!("commands/{}.yml", key.replace('/', "%2F")))
        .collect();
    if let Err(e) = github.removal_commit(
        &removed,
        &format!("Remove commands no longer on the wiki: {}", report.removed_commands().join(", ")),
    ) {
        println!("Failed to remove commands: {e}");
        failed = true;
    }

    // for (command, reasons) in report.failed_commands() {
    //     match issues
    //         .failed_command_create(&github, command, reasons)
    //         .await
    //     {
    //         Err(e) => {
    //             println!("Failed to create issue for {command}: {e}");
    //             failed = true;
    //         }
    //         Ok(Some(_)) => {
    //             println!("Created / Updated issue for {command}");
    //         }
    //         _ => (),
    //     }
    // }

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
                Ok(Some(_)) => {
                    println!("Closed issue for {ns}::{handler}");
                }
                _ => (),
            }
            if let Err(e) = github.event_handler_commit(&ns, handler) {
                println!("Failed to create PR for {ns}::{handler}: {e}");
                failed = true;
            }
        }
    }

    // for (ns, handlers) in report.failed_event_handlers() {
    //     let ns = ns.to_string();
    //     for handler in handlers {
    //         let handler = handler.id();
    //         match issues
    //             .failed_event_handler_create(&github, &ns, handler, "Unknown Error")
    //             .await
    //         {
    //             Err(e) => {
    //                 println!("Failed to create issue for {ns}::{handler}: {e}");
    //                 failed = true;
    //             }
    //             Ok(Some(_)) => {
    //                 println!("Created / Updated issue for {ns}::{handler}");
    //             }
    //             _ => (),
    //         }
    //     }
    // }

    let removed: Vec<String> = report
        .removed_event_handlers()
        .iter()
        .map(|path_id| format!("events/{path_id}.yml"))
        .collect();
    if let Err(e) = github.removal_commit(
        &removed,
        &format!(
            "Remove event handlers no longer on the wiki: {}",
            report.removed_event_handlers().join(", ")
        ),
    ) {
        println!("Failed to remove event handlers: {e}");
        failed = true;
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
