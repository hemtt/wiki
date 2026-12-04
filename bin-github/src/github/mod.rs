use std::process::Command;

use octocrab::{Octocrab, models::pulls::PullRequest};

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

    pub fn command_commit(&self, command: &str) -> Result<Option<PullRequest>, String> {
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for {command}");
            return Ok(None);
        }
        command!(["checkout", "dist"]);
        command!([
            "add",
            // `command` is the page key, already URL-encoded: use it as the
            // file name the way arma3-wiki-parse does (only `/` is escaped)
            format!("commands/{}.yml", command.replace('/', "%2F")).as_str()
        ]);
        command!([
            "commit",
            "-m",
            format!("Update Command `{command}`").as_str()
        ]);
        command!(["push", "origin", "dist"]);
        Ok(None)
    }

    pub fn event_handler_commit(
        &self,
        ns: &str,
        handler: &str,
    ) -> Result<Option<PullRequest>, String> {
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for {ns}::{handler}");
            return Ok(None);
        }
        command!(["checkout", "dist"]);
        command!(["add", format!("events/{ns}/{handler}.yml").as_str()]);
        command!([
            "commit",
            "-m",
            format!("Update Event `{ns}::{handler}`").as_str()
        ]);
        command!(["push", "origin", "dist"]);
        Ok(None)
    }

    /// Commit and push the deletion of dist files (already removed from the
    /// working tree by arma3-wiki-parse), e.g. `commands/echo.yml`.
    pub fn removal_commit(&self, paths: &[String], message: &str) -> Result<(), String> {
        if paths.is_empty() {
            return Ok(());
        }
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for {message}");
            return Ok(());
        }
        command!(["checkout", "dist"]);
        for path in paths {
            command!(["rm", "-q", "--cached", "--ignore-unmatch", path.as_str()]);
        }
        command!(["commit", "-m", message]);
        command!(["push", "origin", "dist"]);
        Ok(())
    }

    pub fn version_commit(&self) {
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for version");
            return;
        }
        command!(["checkout", "dist"]);
        command!(["add", "version.txt"]);
        command!(["commit", "-m", "Update version"]);
        command!(["push", "origin", "dist"]);
    }

    pub fn report_commit(&self) -> Result<(), String> {
        if std::env::var("CI").is_err() {
            println!("Local, Skipping commit for report");
            return Ok(());
        }
        command!(["checkout", "dist"]);
        command!(["add", "report.json"]);
        command!(["commit", "-m", "Update report"]);
        command!(["push", "origin", "dist"]);
        Ok(())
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
