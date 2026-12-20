use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{Page, Result, Wiki, title};

/// A persistent copy of wiki pages.
///
/// Layout (default root `.cache/wiki`, override with `ARMA3_WIKI_CACHE`):
/// - `index.json`: key -> title, revision id, timestamp
/// - `pages/<file>.wiki`: the wikitext of that revision
/// - `categories/<category>.json`: the titles in a category
pub struct Cache {
    dir: PathBuf,
    index: BTreeMap<String, Meta>,
    /// Title -> latest revision id, as seen in the categories listed from the
    /// wiki by this process. `sync` doesn't have to check these again.
    latest: HashMap<String, u64>,
    dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Meta {
    title: String,
    revid: u64,
    timestamp: String,
}

#[derive(Debug, Clone)]
pub struct CachedPage {
    pub key: String,
    pub title: String,
    pub revid: u64,
    pub timestamp: String,
    pub content: String,
}

#[derive(Debug, Default)]
pub struct SyncStats {
    pub checked: usize,
    pub downloaded: Vec<String>,
    pub missing: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct CategoryListing {
    titles: Vec<String>,
}

/// File name for a key: keys can contain `/`, which can't appear in a file name.
#[must_use]
pub fn file_name(key: &str) -> String {
    key.replace('/', "%2F")
}

impl Cache {
    /// Open the cache, creating it if needed.
    ///
    /// # Errors
    /// If the directory can't be created or the index is corrupt.
    pub fn open() -> Result<Self> {
        let dir = std::env::var("ARMA3_WIKI_CACHE")
            .map_or_else(|_| PathBuf::from(".cache/wiki"), PathBuf::from);
        Self::open_at(dir)
    }

    /// # Errors
    /// If the directory can't be created or the index is corrupt.
    pub fn open_at(dir: PathBuf) -> Result<Self> {
        fs_err::create_dir_all(dir.join("pages")).map_err(|e| e.to_string())?;
        fs_err::create_dir_all(dir.join("categories")).map_err(|e| e.to_string())?;
        let index_path = dir.join("index.json");
        let index = if index_path.exists() {
            let content = fs_err::read_to_string(&index_path).map_err(|e| e.to_string())?;
            serde_json::from_str(&content).map_err(|e| format!("corrupt cache index: {e}"))?
        } else {
            BTreeMap::new()
        };
        Ok(Self {
            dir,
            index,
            latest: HashMap::new(),
            dirty: false,
        })
    }

    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn page_path(&self, key: &str) -> PathBuf {
        self.dir
            .join("pages")
            .join(format!("{}.wiki", file_name(key)))
    }

    /// Every cached key.
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.index.keys()
    }

    /// A cached page, by key or title.
    #[must_use]
    pub fn get(&self, key_or_title: &str) -> Option<CachedPage> {
        let key = title::normalize(key_or_title);
        let meta = self.index.get(&key)?;
        let content = fs_err::read_to_string(self.page_path(&key)).ok()?;
        Some(CachedPage {
            key,
            title: meta.title.clone(),
            revid: meta.revid,
            timestamp: meta.timestamp.clone(),
            content,
        })
    }

    /// Store a page.
    ///
    /// # Errors
    /// If the page can't be written.
    pub fn put(&mut self, page: &Page) -> Result<String> {
        let key = title::to_key(&page.title);
        fs_err::write(self.page_path(&key), &page.content).map_err(|e| e.to_string())?;
        self.index.insert(
            key.clone(),
            Meta {
                title: page.title.clone(),
                revid: page.revid,
                timestamp: page.timestamp.clone(),
            },
        );
        self.dirty = true;
        Ok(key)
    }

    /// Write the index if it changed.
    ///
    /// # Errors
    /// If the index can't be written.
    pub fn save(&mut self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let json = serde_json::to_string_pretty(&self.index).map_err(|e| e.to_string())?;
        fs_err::write(self.dir.join("index.json"), json).map_err(|e| e.to_string())?;
        self.dirty = false;
        Ok(())
    }

    /// The titles in a category, from the wiki, or from the cache if `wiki` is
    /// `None`.
    ///
    /// Listing from the wiki also records the latest revision of every page, so
    /// a following [`Self::sync`] of them only makes requests for the changed ones.
    ///
    /// # Errors
    /// On network errors, or if offline and nothing is cached.
    pub async fn category(&mut self, wiki: Option<&Wiki>, category: &str) -> Result<Vec<String>> {
        let path = self
            .dir
            .join("categories")
            .join(format!("{}.json", file_name(&title::to_key(category))));
        let Some(wiki) = wiki else {
            return fs_err::read_to_string(&path)
                .ok()
                .and_then(|content| serde_json::from_str::<CategoryListing>(&content).ok())
                .map(|listing| listing.titles)
                .ok_or_else(|| format!("{category} is not cached; run without --offline first"));
        };
        let members = wiki.category_members(category).await?;
        let mut titles: Vec<String> = members.keys().cloned().collect();
        titles.sort();
        self.latest.extend(members);
        let listing = CategoryListing { titles };
        fs_err::write(
            &path,
            serde_json::to_string_pretty(&listing).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok(listing.titles)
    }

    /// Bring the given pages up to date: one revision check per 50 pages
    /// (none for those just listed by [`Self::category`]), then download only those whose revision changed (or every page if `force`).
    ///
    /// # Errors
    /// On network errors.
    pub async fn sync(&mut self, wiki: &Wiki, titles: &[String], force: bool) -> Result<SyncStats> {
        let titles: Vec<String> = titles.iter().map(|t| title::to_title(t)).collect();
        let mut stats = SyncStats {
            checked: titles.len(),
            ..SyncStats::default()
        };
        let stale: Vec<String> = if force {
            titles.clone()
        } else {
            let unknown: Vec<String> = titles
                .iter()
                .filter(|t| !self.latest.contains_key(*t))
                .cloned()
                .collect();
            let mut latest = wiki.latest_revids(&unknown).await?;
            latest.extend(self.latest.iter().map(|(t, rev)| (t.clone(), *rev)));
            titles
                .iter()
                .filter(|t| {
                    let Some(rev) = latest.get(*t) else {
                        stats.missing.push((*t).clone());
                        return false;
                    };
                    let key = title::to_key(t);
                    self.index.get(&key).is_none_or(|m| m.revid != *rev)
                        || !self.page_path(&key).exists()
                })
                .cloned()
                .collect()
        };
        if !stale.is_empty() {
            let pages = wiki.pages(&stale).await?;
            for t in &stale {
                if let Some(page) = pages.get(t) {
                    stats.downloaded.push(self.put(page)?);
                } else if force {
                    stats.missing.push(t.clone());
                }
            }
        }
        self.save()?;
        Ok(stats)
    }
}

impl Drop for Cache {
    fn drop(&mut self) {
        let _ = self.save();
    }
}
