use std::sync::atomic::AtomicUsize;

use octocrab::{
    models::{IssueState, issues::Issue},
    params::State,
};

use super::GitHub;
use crate::{REPO_NAME, REPO_ORG};

const RATE_SLEEP: u64 = 120;

pub struct Issues {
    pub issues: Vec<Issue>,
    pub rate: AtomicUsize,
}

impl Issues {
    pub async fn new(gh: &GitHub) -> Self {
        Self {
            issues: {
                let mut issues = Vec::new();
                let mut page: u32 = 1;
                loop {
                    let fetched = gh
                        .as_ref()
                        .issues(REPO_ORG, REPO_NAME)
                        .list()
                        .state(State::Open)
                        .per_page(100)
                        .page(page)
                        .send()
                        .await
                        .expect("Failed to fetch issues")
                        .take_items();
                    let count = fetched.len();
                    issues.extend(fetched);
                    if count == 100 {
                        page += 1;
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    } else {
                        break;
                    }
                }
                issues
            },
            rate: AtomicUsize::new(0),
        }
    }

    pub async fn failed_command_close(
        &self,
        gh: &GitHub,
        command: &str,
    ) -> Result<Option<Issue>, String> {
        let title = format!("Parse Failed: {command}");
        if let Some(issue) = self.issues.iter().find(|i| i.title == title) {
            let rate = self.rate.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if rate != 0 && rate.is_multiple_of(20) {
                tokio::time::sleep(std::time::Duration::from_secs(RATE_SLEEP)).await;
            }
            gh.as_ref()
                .issues(REPO_ORG, REPO_NAME)
                .update(issue.number)
                .state(IssueState::Closed)
                .send()
                .await
                .map(Some)
                .map_err(|e| e.to_string())
        } else {
            Ok(None)
        }
    }

    pub async fn failed_event_handler_close(
        &self,
        gh: &GitHub,
        ns: &str,
        handler: &str,
    ) -> Result<Option<Issue>, String> {
        let title = format!("Parse Failed: {ns}::{handler}");
        if let Some(issue) = self.issues.iter().find(|i| i.title == title) {
            let rate = self.rate.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if rate != 0 && rate.is_multiple_of(20) {
                tokio::time::sleep(std::time::Duration::from_secs(RATE_SLEEP)).await;
            }
            gh.as_ref()
                .issues(REPO_ORG, REPO_NAME)
                .update(issue.number)
                .state(IssueState::Closed)
                .send()
                .await
                .map(Some)
                .map_err(|e| e.to_string())
        } else {
            Ok(None)
        }
    }
}
