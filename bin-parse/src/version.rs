use std::path::PathBuf;

use arma3_wiki_api::Wiki;
use arma3_wiki_model::Version;
use regex::Regex;

/// The current Arma 3 version from `Template:GVI`, if it changed since the
/// last run (recorded in `dist/version.txt`).
pub async fn version(wiki: &Wiki) -> Result<Option<Version>, String> {
    let regex = Regex::new(r"(?m)(\d\.\d\d)\|").expect("valid regex");
    let text = wiki.page("Template:GVI").await?.content;
    let mut versions = regex
        .captures_iter(&text)
        .map(|cap| cap[1].to_string())
        .collect::<Vec<_>>();
    if versions.len() != 1 {
        return Err(format!(
            "expected 1 version in Template:GVI, got {versions:?}"
        ));
    }
    let version_string = versions.pop().expect("checked length");
    let version = Version::parse(&version_string)?;
    let path = PathBuf::from("dist/version.txt");
    if fs_err::read_to_string(&path).is_ok_and(|old| old == version_string) {
        eprintln!("version unchanged: {version}");
        return Ok(None);
    }
    fs_err::create_dir_all("dist").map_err(|e| e.to_string())?;
    fs_err::write(path, &version_string).map_err(|e| e.to_string())?;
    eprintln!("new version: {version}");
    Ok(Some(version))
}
