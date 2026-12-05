use std::process::Command;

use octocrab::Octocrab;

mod issues;

pub use issues::Issues;

pub struct GitHub(Octocrab);

macro_rules! command {
    ($args:expr) => {
        Command::new("git")
            .current_dir("dist/")
            .args($args)
            .spawn()
            .unwrap()
            .wait()
            .unwrap();
    };
}

impl GitHub {
    pub fn new() -> Option<Self> {
        let Ok(token) = std::env::var("GITHUB_TOKEN") else {
            println!("No GITHUB_TOKEN, executing dry-run");
            return None;
        };
        if std::env::var("CI").is_ok() {
            println!("CI, Setting git user");
            command!([
                "config",
                "user.email",
                "41898282+github-actions[bot]@users.noreply.github.com"
            ]);
            command!(["config", "user.name", "github-actions[bot]"]);
        }
        Some(Self(
            if let Ok(octo) = Octocrab::builder().personal_token(token).build() {
                octo
            } else {
                return None;
            },
        ))
    }

    /// Commit and push every change under `dir` of `dist/` (files written and
    /// deleted by arma3-wiki-parse) as one commit.
    pub fn commit_dir(dir: &str, message: &str) {
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for {dir}: {message}");
            return;
        }
        command!(["checkout", "dist"]);
        command!(["add", "-A", "--", dir]);
        command!(["commit", "--quiet", "-m", message]);
        command!(["push", "--quiet", "origin", "dist"]);
    }

    /// Whether `dir` of `dist/` has changes to commit (files the report does
    /// not track, such as `config/`).
    pub fn has_changes(dir: &str) -> bool {
        Command::new("git")
            .current_dir("dist/")
            .args(["status", "--porcelain", "--", dir])
            .output()
            .is_ok_and(|out| !out.stdout.is_empty())
    }

    pub fn version_commit() {
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for version");
            return;
        }
        command!(["checkout", "dist"]);
        command!(["add", "version.txt"]);
        command!(["commit", "-m", "Update version"]);
        command!(["push", "origin", "dist"]);
    }

    pub fn report_commit() {
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for report");
            return;
        }
        command!(["checkout", "dist"]);
        command!(["add", "report.json"]);
        command!(["commit", "-m", "Update report"]);
        command!(["push", "origin", "dist"]);
    }
}

impl AsRef<Octocrab> for GitHub {
    fn as_ref(&self) -> &Octocrab {
        &self.0
    }
}

impl AsMut<Octocrab> for GitHub {
    fn as_mut(&mut self) -> &mut Octocrab {
        &mut self.0
    }
}
