//! Shared access to the BI community wiki.
//!
//! - [`Wiki`]: an HTTP client that sends the WAF bypass header and talks to the
//!   `MediaWiki` API in batches (50 pages per request).
//! - [`Cache`]: a persistent on-disk copy of page wikitext, keyed by page and
//!   invalidated by revision id, so repeated runs only download changed pages.
//! - [`title`]: conversions between page titles, URL keys and command names.

mod auth;
mod cache;
mod client;
pub mod queue;
pub mod title;

pub use auth::CommunityDetails;
pub use cache::{Cache, CachedPage, SyncStats};
pub use client::{EditOutcome, Page, Wiki};

/// The category that lists every scripting command page.
pub const COMMANDS_CATEGORY: &str = "Category:Scripting_Commands";
/// The base game functions (`BIS_fnc_*`).
pub const FUNCTIONS_CATEGORY: &str = "Category:Arma_3:_Functions";

pub type Result<T> = std::result::Result<T, String>;

/// Read the WAF bypass token.
///
/// Uses the `BI_WAF_SKIP` environment variable, falling back to a
/// `BI_WAF_SKIP=...` line in `waf_skip.md` in the current directory.
///
/// # Errors
/// If neither source provides a token.
pub fn waf_token() -> Result<String> {
    if let Ok(token) = std::env::var("BI_WAF_SKIP")
        && !token.trim().is_empty()
    {
        return Ok(token.trim().to_string());
    }
    if let Ok(content) = fs_err::read_to_string("waf_skip.md") {
        for line in content.lines() {
            if let Some(token) = line.trim().strip_prefix("BI_WAF_SKIP=") {
                let token = token.trim();
                if !token.is_empty() {
                    return Ok(token.to_string());
                }
            }
        }
    }
    Err("BI_WAF_SKIP is not set (and no BI_WAF_SKIP= line was found in waf_skip.md)".to_string())
}
