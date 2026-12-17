//! Turns `dist/` (commands, event handlers, functions, report) into the JSON
//! the website loads from `dist-website/assets/data/`:
//!
//! - `index.json`: every command, function and event handler, with a short
//!   summary, for search and the lists; plus counts, packages and namespaces
//! - `c/<slug>.json`, `f/<package>/<slug>.json`, `e/<namespace>/<slug>.json`:
//!   one entry each, with links to related entries
//! - `config/index.json`, `config/<root>.json`: the config references
//! - `status.json`: the last parse report, summarized

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use arma3_wiki_api::title;
use arma3_wiki_github::report::Report;
use arma3_wiki_model::{
    Command, ConfigReference, EventHandlerNamespace, Function, ParsedEventHandler, Stringtable,
};
use serde::Serialize;
use serde_json::{Value, json};

mod refs;
mod text;

const DIST: &str = "dist";
const OUT: &str = "dist-website/assets/data";

/// One line of the search index. Short keys: the index holds ~10k entries.
#[derive(Serialize)]
struct Entry {
    /// kind: `c` command, `f` function, `e` event handler
    k: &'static str,
    /// name
    n: String,
    /// id in the route: command key, function name, handler id
    i: String,
    /// data file, under `assets/data/`
    f: String,
    /// package (functions) or namespace (event handlers)
    #[serde(skip_serializing_if = "Option::is_none")]
    p: Option<String>,
    /// groups (commands, wiki functions) or component (mod functions)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    g: Vec<String>,
    /// plain-text summary
    s: String,
    /// earliest game and version, e.g. `arma3 2.18`
    #[serde(skip_serializing_if = "Option::is_none")]
    v: Option<String>,
    /// flags: `i` internal (mod function), `s` scheduled
    #[serde(skip_serializing_if = "String::is_empty")]
    x: String,
}

fn main() -> Result<(), String> {
    // overrides for local development: `WEBSITE_DIST=... WEBSITE_OUT=website/src/assets/data`
    let dist = std::env::var("WEBSITE_DIST").map_or_else(|_| PathBuf::from(DIST), PathBuf::from);
    let out = std::env::var("WEBSITE_OUT").map_or_else(|_| PathBuf::from(OUT), PathBuf::from);
    let (dist, out) = (dist.as_path(), out.as_path());
    let _ = fs_err::remove_dir_all(out);
    fs_err::create_dir_all(out).map_err(|e| e.to_string())?;

    let report: Option<Report> = fs_err::read_to_string(dist.join("report.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());
    let game_version =
        fs_err::read_to_string(dist.join("version.txt")).map_or_default(|v| v.trim().to_string());

    let commands = load_commands(dist)?;
    let events = load_events(dist)?;
    let functions = load_functions(dist)?;
    println!(
        "loaded {} commands, {} event handlers, {} functions",
        commands.len(),
        events.len(),
        functions.len()
    );

    // what links to what: see-also links, reversed
    let mut referenced_by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (_, c) in &commands {
        for target in c.see_also() {
            referenced_by
                .entry(target.to_lowercase())
                .or_default()
                .insert(c.name().to_string());
        }
    }
    for (_, f) in &functions {
        for target in f.see_also() {
            referenced_by
                .entry(target.to_lowercase())
                .or_default()
                .insert(f.name().to_string());
        }
    }
    let related = |name: &str| -> Value {
        let names: Vec<&String> = referenced_by
            .get(&name.to_lowercase())
            .map_or_default(|s| s.iter().collect());
        json!(names)
    };

    let mut entries = Vec::new();
    let mut refs = refs::Refs::default();

    for (key, command) in &commands {
        let file = format!("c/{}.json", slug(key));
        let namespaces: Vec<String> = EventHandlerNamespace::by_command(command.name())
            .iter()
            .map(ToString::to_string)
            .collect();
        let mut detail = serde_json::to_value(command).map_err(|e| e.to_string())?;
        detail["key"] = json!(key);
        detail["event_namespaces"] = json!(namespaces);
        detail["referenced_by"] = related(command.name());
        write(out, &file, &detail)?;
        refs.add_callable(entries.len(), &detail);
        entries.push(Entry {
            k: "c",
            n: command.name().to_string(),
            i: key.clone(),
            f: file,
            p: None,
            g: command.groups().to_vec(),
            s: text::summary(command.description()),
            v: text::earliest(&serde_json::to_value(command.since()).unwrap_or_default()),
            x: String::new(),
        });
    }

    for (package, function) in &functions {
        let file = format!("f/{package}/{}.json", slug(function.name()));
        let mut detail = serde_json::to_value(function).map_err(|e| e.to_string())?;
        detail["package"] = json!(package);
        detail["referenced_by"] = related(function.name());
        write(out, &file, &detail)?;
        refs.add_callable(entries.len(), &detail);
        let groups = if function.groups().is_empty() {
            component(function.name()).into_iter().collect()
        } else {
            function.groups().to_vec()
        };
        let mut flags = String::new();
        if !function.public() {
            flags.push('i');
        }
        if function.scheduled() {
            flags.push('s');
        }
        entries.push(Entry {
            k: "f",
            n: function.name().to_string(),
            i: function.name().to_string(),
            f: file,
            p: Some(package.clone()),
            g: groups,
            s: text::summary(function.description()),
            v: function
                .since()
                .and_then(|s| text::earliest(&serde_json::to_value(s).unwrap_or_default())),
            x: flags,
        });
    }

    for (namespace, handler) in &events {
        let file = format!("e/{namespace}/{}.json", slug(handler.id()));
        let mut detail = serde_json::to_value(handler).map_err(|e| e.to_string())?;
        detail["namespace"] = json!(namespace.to_string());
        detail["commands"] = json!(namespace.commands());
        write(out, &file, &detail)?;
        refs.add_event(entries.len(), &detail);
        entries.push(Entry {
            k: "e",
            n: handler.id().to_string(),
            i: handler.id().to_string(),
            f: file,
            p: Some(namespace.to_string()),
            g: Vec::new(),
            s: text::summary(handler.description()),
            v: handler
                .since()
                .and_then(|s| text::earliest(&serde_json::to_value(s).unwrap_or_default())),
            x: String::new(),
        });
    }

    // packages: the base game first, then the mods
    let mod_commits: BTreeMap<String, String> = report
        .as_ref()
        .map_or_default(|r| r.mod_commits().clone().into_iter().collect());
    let mut packages = vec![json!({
        "id": "arma3",
        "name": "Arma 3",
        "url": "https://community.bistudio.com/wiki/Category:Arma_3:_Functions",
        "count": functions.iter().filter(|(p, _)| p == "arma3").count(),
    })];
    for m in arma3_wiki_parse::mods::MODS {
        packages.push(json!({
            "id": m.package,
            "name": mod_name(m.package),
            "url": format!("https://github.com/{}", m.repo),
            "commit": mod_commits.get(m.package),
            "count": functions.iter().filter(|(p, _)| p == m.package).count(),
            "public": functions.iter().filter(|(p, f)| p == m.package && f.public()).count(),
        }));
    }
    let namespaces: Vec<Value> = EventHandlerNamespace::iter()
        .map(|ns| {
            json!({
                "id": ns.to_string(),
                "name": namespace_name(*ns),
                "commands": ns.commands(),
                "count": events.iter().filter(|(n, _)| n == ns).count(),
            })
        })
        .collect();
    let generated = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or_default(|d| d.as_secs());
    let strings = write_strings(dist, out)?;
    let config = write_config(dist, out)?;
    let index = json!({
        "generated": generated,
        "game_version": game_version,
        "counts": {
            "commands": commands.len(),
            "functions": functions.len(),
            "events": events.len(),
            "strings": strings,
            "config": config,
        },
        "packages": packages,
        "namespaces": namespaces,
        "entries": entries,
    });
    write(out, "index.json", &index)?;
    if let Some(report) = &report {
        write(out, "status.json", &status(report))?;
    }
    write_versions(out, &refs)?;
    write_types(out, &refs)?;
    println!("wrote {} entries to {}", entries.len(), out.display());
    Ok(())
}

/// `versions.json`: games and their versions with counts; `v/<game>/<version>.json`:
/// what each introduced.
fn write_versions(out: &Path, refs: &refs::Refs) -> Result<(), String> {
    let mut games: BTreeMap<&str, Vec<(&str, usize)>> = BTreeMap::new();
    for ((game, version), items) in &refs.versions {
        games.entry(game).or_default().push((version, items.len()));
        write(
            out,
            &format!("v/{game}/{}.json", slug(version)),
            &json!(items),
        )?;
    }
    let order = [
        "ofp", "ofpe", "arma1", "arma2", "arma2oa", "tkoh", "arma3", "argo",
    ];
    let mut list: Vec<Value> = games
        .into_iter()
        .map(|(game, mut versions)| {
            versions.sort_by_key(|v| std::cmp::Reverse(version_key(v.0)));
            json!({
                "id": game,
                "versions": versions
                    .iter()
                    .map(|(v, n)| json!({ "v": v, "n": n, "f": format!("v/{game}/{}.json", slug(v)) }))
                    .collect::<Vec<_>>(),
            })
        })
        .collect();
    list.sort_by_key(|g| order.iter().position(|o| g["id"] == *o).unwrap_or(99));
    write(out, "versions.json", &json!(list))
}

/// `1.08` -> (1, 8), for sorting
fn version_key(version: &str) -> (u32, u32) {
    let (major, minor) = version.split_once('.').unwrap_or((version, "0"));
    (major.parse().unwrap_or(0), minor.parse().unwrap_or(0))
}

/// `types.json`: counts per type; `t/<type>.json`: the entries that take or return it.
fn write_types(out: &Path, refs: &refs::Refs) -> Result<(), String> {
    let ids: BTreeSet<&String> = refs.accepts.keys().chain(refs.returns.keys()).collect();
    let mut counts = serde_json::Map::new();
    for id in ids {
        let accepts: Vec<&usize> = refs.accepts.get(id).map_or_default(|s| s.iter().collect());
        let returns: Vec<&usize> = refs.returns.get(id).map_or_default(|s| s.iter().collect());
        counts.insert(
            id.clone(),
            json!({ "accepts": accepts.len(), "returns": returns.len(), "f": format!("t/{}.json", slug(id)) }),
        );
        write(
            out,
            &format!("t/{}.json", slug(id)),
            &json!({ "accepts": accepts, "returns": returns }),
        )?;
    }
    write(out, "types.json", &Value::Object(counts))
}

/// `config/index.json`: the references with their property counts;
/// `config/<root>.json`: one reference. Returns how many properties there are.
fn write_config(dist: &Path, out: &Path) -> Result<usize, String> {
    let mut references: Vec<ConfigReference> = yaml_files(&dist.join("config"))
        .iter()
        .map(|path| read(path))
        .collect::<Result<_, _>>()?;
    if references.is_empty() {
        return Ok(0);
    }
    // the order of the pages, not the alphabet: CfgVehicles first
    let order = |name: &str| {
        arma3_wiki_model::parser::config::PAGES
            .iter()
            .position(|p| p.root == name)
            .unwrap_or(usize::MAX)
    };
    references.sort_by_key(|r| order(&r.name));
    let index: Vec<Value> = references
        .iter()
        .map(|r| json!({ "name": r.name, "page": r.page, "count": r.properties.len() }))
        .collect();
    write(out, "config/index.json", &Value::Array(index))?;
    for reference in &references {
        write(
            out,
            &format!("config/{}.json", reference.name),
            &serde_json::to_value(reference).map_err(|e| e.to_string())?,
        )?;
    }
    Ok(references.iter().map(|r| r.properties.len()).sum())
}

const STRING_BUCKETS: u32 = 256;

/// `strings/index.json`: every key with the start of its English text, its
/// source and its bucket;
/// `strings/search.json`: per language, the full text of every key in the
/// order of the index's keys, to search them all at once. A language is kept
/// apart from the others because alike text compresses better together, and a
/// text the same as the English one is left blank, as `Original` mostly is;
/// `strings/b/<bucket>.json`: the keys of a bucket with every language.
/// Returns how many keys there are.
fn write_strings(dist: &Path, out: &Path) -> Result<usize, String> {
    let mut tables: Vec<Stringtable> = yaml_files(&dist.join("stringtables"))
        .iter()
        .map(|path| read(path))
        .collect::<Result<_, _>>()?;
    tables.sort_by(|a, b| a.source.cmp(&b.source));
    let mut buckets: BTreeMap<u32, serde_json::Map<String, Value>> = BTreeMap::new();
    let mut keys = Vec::new();
    let languages: BTreeSet<&String> = tables
        .iter()
        .flat_map(|t| t.keys.iter().flat_map(|k| k.text.keys()))
        .collect();
    let mut search: BTreeMap<&String, Vec<&str>> =
        languages.iter().map(|l| (*l, Vec::new())).collect();
    for (source_index, table) in tables.iter().enumerate() {
        for key in &table.keys {
            let bucket = fnv1a(&key.id.to_lowercase()) % STRING_BUCKETS;
            let english = preview(key.english().unwrap_or_default());
            keys.push(json!([key.id, english, source_index, bucket]));
            let english = key.text.get("English").map(String::as_str);
            for (language, texts) in &mut search {
                let text = key.text.get(*language).map(String::as_str);
                let same = language.as_str() != "English" && text == english;
                texts.push(if same { "" } else { text.unwrap_or_default() });
            }
            buckets.entry(bucket).or_default().insert(
                key.id.to_lowercase(),
                json!({
                    "id": key.id,
                    "package": key.package,
                    "container": key.container,
                    "text": key.text,
                    "source": table.source,
                    "dlc": table.dlc,
                }),
            );
        }
    }
    if keys.is_empty() {
        return Ok(0);
    }
    let sources: Vec<Value> = tables
        .iter()
        .map(|t| json!({ "source": t.source, "dlc": t.dlc, "count": t.keys.len() }))
        .collect();
    let count = keys.len();
    write(
        out,
        "strings/index.json",
        &json!({ "sources": sources, "keys": keys }),
    )?;
    write(out, "strings/search.json", &json!(search))?;
    for (bucket, map) in buckets {
        write(
            out,
            &format!("strings/b/{bucket}.json"),
            &Value::Object(map),
        )?;
    }
    Ok(count)
}

/// The start of a text, enough to search by and to show in a list.
fn preview(text: &str) -> String {
    text.chars().take(140).collect()
}

/// FNV-1a: a stable bucket for a key id.
fn fnv1a(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

/// A file name for any name: `[A-Za-z0-9_-]` kept, every other byte `~XX`.
fn slug(name: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "~{byte:02X}");
        }
    }
    out
}

/// `ace_medical_treatment_fnc_x` -> `medical_treatment`
fn component(name: &str) -> Option<String> {
    let (before, _) = name.split_once("_fnc_")?;
    let (_, component) = before.split_once('_')?;
    Some(component.to_string())
}

fn mod_name(package: &str) -> &'static str {
    match package {
        "ace" => "ACE3",
        "cba" => "CBA",
        "acre" => "ACRE2",
        "zen" => "ZEN",
        "tfar" => "TFAR",
        _ => "Mod",
    }
}

const fn namespace_name(ns: EventHandlerNamespace) -> &'static str {
    match ns {
        EventHandlerNamespace::Standard => "Object",
        EventHandlerNamespace::Multiplayer => "Multiplayer",
        EventHandlerNamespace::Mission => "Mission",
        EventHandlerNamespace::UserAction => "User Action",
        EventHandlerNamespace::Projectile => "Projectile",
        EventHandlerNamespace::Group => "Group",
        EventHandlerNamespace::UserInterface => "UI",
        EventHandlerNamespace::Music => "Music",
        EventHandlerNamespace::Eden => "Eden Editor",
    }
}

fn status(report: &Report) -> Value {
    json!({
        "commands": {
            "passed": report.passed_commands().len(),
            "partial": report.partial_commands(),
            "failed": report.failed_commands(),
        },
        "functions": {
            "passed": report.passed_functions().len(),
            "partial": report.partial_functions(),
            "failed": report.failed_functions(),
        },
        "events": {
            "passed": report.passed_event_handlers().values().map(Vec::len).sum::<usize>(),
            "failed": report
                .failed_event_handlers()
                .iter()
                .flat_map(|(ns, hs)| hs.iter().map(move |h| format!("{ns}/{}", h.id())))
                .collect::<Vec<_>>(),
        },
        "mod_commits": report.mod_commits(),
        "updated_version": report.updated_version(),
    })
}

fn write(out: &Path, file: &str, value: &Value) -> Result<(), String> {
    let path = out.join(file);
    if let Some(parent) = path.parent() {
        fs_err::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs_err::write(
        &path,
        serde_json::to_string(value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

fn yaml_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs_err::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("yml")))
        .collect();
    files.sort();
    files
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let content = fs_err::read_to_string(path).map_err(|e| e.to_string())?;
    serde_yaml::from_str(&content).map_err(|e| format!("{}: {e}", path.display()))
}

/// `(key, command)`: the key is the file name, as in the wiki URL.
fn load_commands(dist: &Path) -> Result<Vec<(String, Command)>, String> {
    yaml_files(&dist.join("commands"))
        .iter()
        .map(|path| {
            let key = path
                .file_stem()
                .map_or_default(|s| title::from_file_stem(&s.to_string_lossy()));
            Ok((key, read(path)?))
        })
        .collect()
}

fn load_events(dist: &Path) -> Result<Vec<(EventHandlerNamespace, ParsedEventHandler)>, String> {
    let mut out = Vec::new();
    for ns in EventHandlerNamespace::iter() {
        for path in yaml_files(&dist.join("events").join(ns.to_string())) {
            out.push((*ns, read(&path)?));
        }
    }
    Ok(out)
}

/// `(package, function)`
fn load_functions(dist: &Path) -> Result<Vec<(String, Function)>, String> {
    let Ok(packages) = fs_err::read_dir(dist.join("functions")) else {
        return Ok(Vec::new());
    };
    let mut packages: Vec<PathBuf> = packages
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    packages.sort();
    let mut out = Vec::new();
    for dir in packages {
        let package = dir
            .file_name()
            .map_or_default(|n| n.to_string_lossy().to_string());
        for path in yaml_files(&dir) {
            out.push((package.clone(), read(&path)?));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn slugs() {
        assert_eq!(super::slug("setDir"), "setDir");
        assert_eq!(super::slug("a_%3D%3D_b"), "a_~253D~253D_b");
        assert_eq!(
            super::component("ace_medical_treatment_fnc_x").as_deref(),
            Some("medical_treatment")
        );
        assert_eq!(super::component("CBA_fnc_x"), None);
    }
}
