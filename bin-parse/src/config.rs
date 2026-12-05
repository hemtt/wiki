//! Config references: parsed from the pages in
//! [`arma3_wiki_model::parser::config::PAGES`], written to
//! `dist/config/<root>.yml` (e.g. `dist/config/CfgVehicles.yml`).

use std::path::PathBuf;

use arma3_wiki_api::Cache;
use arma3_wiki_model::{
    ConfigReference, ConfigType,
    parser::config::{self, PAGES},
};

/// Titles of the config reference pages.
#[must_use]
pub fn titles() -> Vec<String> {
    PAGES.iter().map(|p| p.title.to_string()).collect()
}

/// Parse every config reference page from the cache.
///
/// # Errors
/// If a page is not cached.
pub fn parse_all(cache: &Cache) -> Result<Vec<ConfigReference>, String> {
    PAGES
        .iter()
        .map(|page| {
            let cached = cache
                .get(page.title)
                .ok_or_else(|| format!("{} is not in the cache; sync it first", page.title))?;
            Ok(config::parse(page, &cached.content))
        })
        .collect()
}

#[must_use]
pub fn dist_path(root: &str) -> PathBuf {
    PathBuf::from("dist/config").join(format!("{root}.yml"))
}

/// Write a reference to `dist/config`. Returns whether the file changed.
///
/// # Errors
/// If it can't be serialized or written.
pub fn write_dist(reference: &ConfigReference) -> Result<bool, String> {
    let yaml = serde_yaml::to_string(reference).map_err(|e| e.to_string())?;
    let path = dist_path(&reference.name);
    if fs_err::read_to_string(&path).is_ok_and(|old| old == yaml) {
        return Ok(false);
    }
    fs_err::create_dir_all("dist/config").map_err(|e| e.to_string())?;
    fs_err::write(&path, yaml).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Counts for the summary: properties, how many have a documented type, an
/// inferred one, or none.
#[must_use]
pub fn stats(reference: &ConfigReference) -> (usize, usize, usize, usize) {
    let total = reference.properties.len();
    let unknown = reference
        .properties
        .iter()
        .filter(|p| p.typ == ConfigType::Unknown)
        .count();
    let inferred = reference.properties.iter().filter(|p| p.inferred).count();
    (total, total - unknown - inferred, inferred, unknown)
}
