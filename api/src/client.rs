use std::{collections::HashMap, sync::Arc, time::Duration};

use reqwest::{Client, RequestBuilder, StatusCode, header::RETRY_AFTER};
use serde_json::Value as Json;
use tokio::sync::Semaphore;

use crate::{CommunityDetails, Result, title};

const API: &str = "https://community.bistudio.com/wikidata/api.php";
const BOT_AGENT: &str = "HEMTT Wiki Bot (+https://github.com/hemtt/wiki)";
// Authenticated requests carry browser session cookies; keep the browser agent
// they were issued to.
const BROWSER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0";
/// The API accepts at most 50 titles per query for normal accounts.
const BATCH: usize = 50;
const MAX_CONCURRENT: usize = 4;
/// Cloudflare challenges some requests even with a valid WAF token, more so after
/// many requests. They pass again after a while, so this has to outlast a few.
const RETRIES: u32 = 6;
const MAX_BACKOFF: Duration = Duration::from_secs(60);

/// The latest revision of a page.
#[derive(Debug, Clone)]
pub struct Page {
    pub title: String,
    pub revid: u64,
    pub timestamp: String,
    pub content: String,
}

#[derive(Debug)]
pub enum EditOutcome {
    Saved { new_revid: u64 },
    NoChange,
}

/// Client for community.bistudio.com.
#[derive(Clone)]
pub struct Wiki {
    client: Client,
    waf: String,
    agent: &'static str,
    authenticated: bool,
    limit: Arc<Semaphore>,
}

impl Wiki {
    /// An anonymous client (read only).
    ///
    /// # Errors
    /// If the WAF token is unavailable or the HTTP client cannot be built.
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            waf: crate::waf_token()?,
            agent: BOT_AGENT,
            authenticated: false,
            limit: Arc::new(Semaphore::new(MAX_CONCURRENT)),
        })
    }

    /// A client that sends the account's session cookies, needed to edit.
    ///
    /// # Errors
    /// If the WAF token is unavailable or the HTTP client cannot be built.
    pub fn authenticated(details: &CommunityDetails) -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(60))
            .cookie_provider(Arc::new(details.to_cookies()))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            waf: crate::waf_token()?,
            agent: BROWSER_AGENT,
            authenticated: true,
            limit: Arc::new(Semaphore::new(MAX_CONCURRENT)),
        })
    }

    fn get(&self, url: &str) -> RequestBuilder {
        self.client
            .get(url)
            .header("User-Agent", self.agent)
            .header("bi-waf-skip", &self.waf)
    }

    fn post(&self, url: &str) -> RequestBuilder {
        self.client
            .post(url)
            .header("User-Agent", self.agent)
            .header("bi-waf-skip", &self.waf)
    }

    /// Send a request, retrying transient failures, and return the body.
    async fn send(&self, build: impl Fn() -> RequestBuilder) -> Result<String> {
        let _permit = self.limit.acquire().await.map_err(|e| e.to_string())?;
        let mut last_error = String::new();
        let mut retry_after = None;
        for attempt in 0..=RETRIES {
            if attempt > 0 {
                let backoff = Duration::from_secs(2u64.pow(attempt));
                let wait = retry_after.take().unwrap_or(backoff).min(MAX_BACKOFF);
                tokio::time::sleep(wait).await;
            }
            match build().send().await {
                Ok(res) => {
                    let status = res.status();
                    retry_after = res
                        .headers()
                        .get(RETRY_AFTER)
                        .and_then(|v| v.to_str().ok()?.parse().ok())
                        .map(Duration::from_secs);
                    let body = res.text().await.map_err(|e| e.to_string())?;
                    // Served with a 403, 429 or 503 status, or even a 200
                    if body.contains("<title>Just a moment...</title>") {
                        last_error = format!(
                            "blocked by a Cloudflare challenge (HTTP {status}): is BI_WAF_SKIP correct?"
                        );
                        continue;
                    }
                    if status.is_success() {
                        return Ok(body);
                    }
                    last_error = format!("HTTP {status}");
                    if !(status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS) {
                        return Err(last_error);
                    }
                }
                Err(e) => last_error = e.to_string(),
            }
        }
        Err(format!(
            "request failed after {RETRIES} retries: {last_error}"
        ))
    }

    async fn api_get(&self, params: &[(&str, &str)]) -> Result<Json> {
        let mut query = vec![("format", "json"), ("formatversion", "2")];
        query.extend_from_slice(params);
        let body = self.send(|| self.get(API).query(&query)).await?;
        let json: Json = serde_json::from_str(&body).map_err(|e| format!("bad API JSON: {e}"))?;
        if let Some(err) = json.get("error") {
            return Err(format!("API error: {err}"));
        }
        Ok(json)
    }

    /// Every page (namespace 0) in a category, with its latest revision id.
    ///
    /// This lists 500 pages per request, where [`Self::latest_revids`] can only
    /// check 50.
    ///
    /// # Errors
    /// On network or API errors.
    pub async fn category_members(&self, category: &str) -> Result<HashMap<String, u64>> {
        let mut members = HashMap::new();
        let mut cont: Option<String> = None;
        loop {
            let mut params = vec![
                ("action", "query"),
                ("generator", "categorymembers"),
                ("gcmtitle", category),
                ("gcmnamespace", "0"),
                ("gcmlimit", "500"),
                ("prop", "info"),
            ];
            if let Some(c) = cont.as_deref() {
                params.push(("gcmcontinue", c));
            }
            let json = self.api_get(&params).await?;
            for page in json["query"]["pages"]
                .as_array()
                .ok_or("missing category pages")?
            {
                if let (Some(t), Some(rev)) = (page["title"].as_str(), page["lastrevid"].as_u64()) {
                    members.insert(t.to_string(), rev);
                }
            }
            match json["continue"]["gcmcontinue"].as_str() {
                Some(c) => cont = Some(c.to_string()),
                None => break,
            }
        }
        Ok(members)
    }

    /// The latest revision id of each page, keyed by the title as given.
    /// Missing pages are absent from the result.
    ///
    /// # Errors
    /// On network or API errors.
    pub async fn latest_revids(&self, titles: &[String]) -> Result<HashMap<String, u64>> {
        let mut handles = Vec::new();
        for chunk in titles.chunks(BATCH) {
            let this = self.clone();
            let chunk = chunk.to_vec();
            handles.push(tokio::spawn(async move {
                let joined = chunk.join("|");
                let json = this
                    .api_get(&[("action", "query"), ("prop", "info"), ("titles", &joined)])
                    .await?;
                let aliases = aliases(&json);
                let mut out = HashMap::new();
                for page in json["query"]["pages"].as_array().into_iter().flatten() {
                    if let (Some(t), Some(rev)) =
                        (page["title"].as_str(), page["lastrevid"].as_u64())
                    {
                        out.insert(requested(&aliases, t), rev);
                    }
                }
                Ok::<_, String>(out)
            }));
        }
        let mut out = HashMap::new();
        for handle in handles {
            out.extend(handle.await.map_err(|e| e.to_string())??);
        }
        Ok(out)
    }

    /// Fetch the latest revision of each page, keyed by the title as given.
    /// Missing pages are absent from the result.
    ///
    /// # Errors
    /// On network or API errors.
    pub async fn pages(&self, titles: &[String]) -> Result<HashMap<String, Page>> {
        let mut handles = Vec::new();
        for chunk in titles.chunks(BATCH) {
            let this = self.clone();
            let chunk = chunk.to_vec();
            handles.push(tokio::spawn(async move {
                let joined = chunk.join("|");
                let json = this
                    .api_get(&[
                        ("action", "query"),
                        ("prop", "revisions"),
                        ("rvprop", "ids|timestamp|content"),
                        ("rvslots", "main"),
                        ("titles", &joined),
                    ])
                    .await?;
                let aliases = aliases(&json);
                let mut out = HashMap::new();
                for page in json["query"]["pages"].as_array().into_iter().flatten() {
                    let Some(t) = page["title"].as_str() else {
                        continue;
                    };
                    let Some(rev) = page["revisions"].get(0) else {
                        continue;
                    };
                    out.insert(
                        requested(&aliases, t),
                        Page {
                            title: t.to_string(),
                            revid: rev["revid"].as_u64().unwrap_or_default(),
                            timestamp: rev["timestamp"].as_str().unwrap_or_default().to_string(),
                            content: rev["slots"]["main"]["content"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string(),
                        },
                    );
                }
                Ok::<_, String>(out)
            }));
        }
        let mut out = HashMap::new();
        for handle in handles {
            out.extend(handle.await.map_err(|e| e.to_string())??);
        }
        Ok(out)
    }

    /// Fetch one page.
    ///
    /// # Errors
    /// On network or API errors, or if the page does not exist.
    pub async fn page(&self, page_title: &str) -> Result<Page> {
        let page_title = title::to_title(page_title);
        self.pages(std::slice::from_ref(&page_title))
            .await?
            .remove(&page_title)
            .ok_or_else(|| format!("page not found: {page_title}"))
    }

    /// The name of the logged in user, or `None` when anonymous.
    ///
    /// # Errors
    /// On network or API errors.
    pub async fn user_name(&self) -> Result<Option<String>> {
        let json = self
            .api_get(&[("action", "query"), ("meta", "userinfo")])
            .await?;
        let info = &json["query"]["userinfo"];
        if info["anon"].as_bool().unwrap_or(false) || info["id"].as_u64() == Some(0) {
            return Ok(None);
        }
        Ok(info["name"].as_str().map(ToString::to_string))
    }

    async fn csrf_token(&self, page_title: &str) -> Result<String> {
        let json = self
            .api_get(&[("action", "query"), ("meta", "tokens"), ("type", "csrf")])
            .await?;
        if let Some(token) = json["query"]["tokens"]["csrftoken"].as_str()
            && token != "+\\"
        {
            return Ok(token.to_string());
        }
        // Fall back to the token embedded in the edit form.
        let url = format!(
            "https://community.bistudio.com/wiki/{}?action=edit",
            title::to_key(page_title)
        );
        let body = self.send(|| self.get(&url)).await?;
        let (before, _) = body
            .split_once(r#"" name="wpEditToken"/>"#)
            .ok_or("could not find an edit token: are the session cookies valid?")?;
        let (_, token) = before
            .rsplit_once(r#"value=""#)
            .ok_or("could not find an edit token")?;
        if token == "+\\" {
            return Err("the wiki treats this session as anonymous".to_string());
        }
        Ok(token.to_string())
    }

    /// Replace a page's text.
    ///
    /// The edit is rejected by the wiki if the page changed after `base_revid`
    /// in a way that conflicts, and (with `assert=user`) if the session is not
    /// logged in.
    ///
    /// # Errors
    /// If the client is anonymous, or the wiki refuses the edit.
    pub async fn edit(
        &self,
        page_title: &str,
        text: &str,
        summary: &str,
        base_revid: u64,
        minor: bool,
    ) -> Result<EditOutcome> {
        if !self.authenticated {
            return Err("editing needs an authenticated client".to_string());
        }
        let page_title = title::to_title(page_title);
        let token = self.csrf_token(&page_title).await?;
        let base = base_revid.to_string();
        let mut form = vec![
            ("action", "edit"),
            ("format", "json"),
            ("formatversion", "2"),
            ("title", page_title.as_str()),
            ("text", text),
            ("summary", summary),
            ("baserevid", base.as_str()),
            ("nocreate", "1"),
            ("assert", "user"),
            ("contentmodel", "wikitext"),
            ("token", token.as_str()),
        ];
        if minor {
            form.push(("minor", "1"));
        }
        let body = self.send(|| self.post(API).form(&form)).await?;
        let json: Json = serde_json::from_str(&body).map_err(|e| format!("bad API JSON: {e}"))?;
        if let Some(err) = json.get("error") {
            return Err(format!(
                "edit refused: {} ({})",
                err["info"].as_str().unwrap_or_default(),
                err["code"].as_str().unwrap_or_default()
            ));
        }
        let edit = &json["edit"];
        if edit["result"].as_str() != Some("Success") {
            return Err(format!("edit failed: {edit}"));
        }
        if edit["nochange"].as_bool().unwrap_or(false) {
            return Ok(EditOutcome::NoChange);
        }
        Ok(EditOutcome::Saved {
            new_revid: edit["newrevid"].as_u64().unwrap_or_default(),
        })
    }
}

/// Map of returned title -> requested title, from `normalized` and `redirects`.
fn aliases(json: &Json) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for entry in json["query"]["normalized"].as_array().into_iter().flatten() {
        if let (Some(from), Some(to)) = (entry["from"].as_str(), entry["to"].as_str()) {
            map.insert(to.to_string(), from.to_string());
        }
    }
    map
}

fn requested(aliases: &HashMap<String, String>, returned: &str) -> String {
    aliases
        .get(returned)
        .cloned()
        .unwrap_or_else(|| returned.to_string())
}
