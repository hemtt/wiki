//! Functions of mods with a public API, read from the documentation headers
//! of their source files, written to `dist/functions/<package>/<name>.yml`.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

use arma3_wiki_api::title;
use arma3_wiki_model::{Function, parser::function_header};

use crate::pipeline::{DIST_FUNCTIONS, Status};

/// A mod whose functions are published.
pub struct Mod {
    /// `dist/functions/<package>`
    pub package: &'static str,
    /// GitHub `owner/name`
    pub repo: &'static str,
    /// The `PREFIX` of its `script_mod.hpp`: functions are `<prefix>_<component>_fnc_<name>`.
    pub prefix: &'static str,
}

pub const MODS: &[Mod] = &[
    Mod {
        package: "ace",
        repo: "acemod/ace3",
        prefix: "ace",
    },
    Mod {
        package: "cba",
        repo: "CBATeam/CBA_A3",
        prefix: "cba",
    },
    Mod {
        package: "acre",
        repo: "idi-systems/acre2",
        prefix: "acre",
    },
    Mod {
        package: "tfar",
        repo: "michail-nikolaev/task-force-arma-3-radio",
        prefix: "tfar",
    },
    Mod {
        package: "zen",
        repo: "zen-mod/ZEN",
        prefix: "zen",
    },
];

#[must_use]
pub fn by_package(package: &str) -> Option<&'static Mod> {
    MODS.iter()
        .find(|m| m.package.eq_ignore_ascii_case(package))
}

/// One function of a mod.
#[derive(Debug, Clone)]
pub struct FunctionOutcome {
    pub package: String,
    /// Path in the mod's repository.
    pub path: String,
    pub function: Function,
    pub unknown_types: Vec<String>,
}

impl FunctionOutcome {
    #[must_use]
    pub fn name(&self) -> &str {
        self.function.name()
    }

    #[must_use]
    pub fn path_id(&self) -> String {
        format!("{}/{}", self.package, self.name())
    }

    #[must_use]
    pub const fn status(&self) -> Status {
        if self.unknown_types.is_empty() {
            Status::Passed
        } else {
            Status::Partial
        }
    }

    /// # Panics
    /// Never: functions always serialize.
    #[must_use]
    pub fn yaml(&self) -> String {
        serde_yaml::to_string(&self.function).expect("functions always serialize")
    }
}

/// The functions of one mod, and the files that could not be read.
#[derive(Debug, Default)]
pub struct ModOutcome {
    pub package: String,
    pub commit: String,
    pub functions: Vec<FunctionOutcome>,
    /// `path: reason` for function files that were skipped.
    pub skipped: Vec<String>,
}

fn cache_dir() -> PathBuf {
    std::env::var("ARMA3_WIKI_MODS").map_or_else(|_| PathBuf::from(".cache/mods"), PathBuf::from)
}

fn git(args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .output()
        .map_err(|e| format!("can't run git: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// A shallow checkout of the mod's default branch in `.cache/mods/<package>`
/// (`ARMA3_WIKI_MODS` to override), updated unless `offline`. Returns the
/// directory and the commit.
///
/// # Errors
/// If git fails, or `offline` and the mod was never fetched.
pub fn fetch(m: &Mod, offline: bool) -> Result<(PathBuf, String), String> {
    let dir = cache_dir().join(m.package);
    let dir_str = dir.to_string_lossy().to_string();
    if dir.join(".git").exists() {
        if !offline {
            git(&[
                "-C", &dir_str, "fetch", "--quiet", "--depth", "1", "origin", "HEAD",
            ])?;
            git(&["-C", &dir_str, "reset", "--quiet", "--hard", "FETCH_HEAD"])?;
        }
    } else if offline {
        return Err(format!(
            "{} is not fetched; run without --offline first",
            m.repo
        ));
    } else {
        fs_err::create_dir_all(cache_dir()).map_err(|e| e.to_string())?;
        git(&[
            "clone",
            "--quiet",
            "--depth",
            "1",
            &format!("https://github.com/{}", m.repo),
            &dir_str,
        ])?;
    }
    let commit = git(&["-C", &dir_str, "rev-parse", "HEAD"])?;
    Ok((dir, commit))
}

/// Every `addons/<component>/**/fnc_<name>.sqf` of a checkout.
fn function_files(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs_err::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                n.starts_with("fnc_")
                    && Path::new(n)
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("sqf"))
                    && !n.to_ascii_lowercase().ends_with(".inc.sqf")
            }) {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(&root.join("addons"), &mut out);
    out.sort();
    out
}

/// `<prefix>_<component>_fnc_<name>` for `addons/<component>/.../fnc_<name>.sqf`.
fn function_name(m: &Mod, relative: &Path) -> Option<String> {
    let mut parts = relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string());
    let (addons, component) = (parts.next()?, parts.next()?);
    if addons != "addons" {
        return None;
    }
    let file = relative.file_stem()?.to_string_lossy();
    let name = file.strip_prefix("fnc_")?;
    Some(format!("{}_{component}_fnc_{name}", m.prefix))
}

/// Parse every function of a checkout.
#[must_use]
pub fn parse(m: &Mod, root: &Path, commit: &str) -> ModOutcome {
    let mut outcome = ModOutcome {
        package: m.package.to_string(),
        commit: commit.to_string(),
        ..ModOutcome::default()
    };
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for path in function_files(root) {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let relative_str = relative.to_string_lossy().replace('\\', "/");
        let Ok(source) = fs_err::read_to_string(&path) else {
            outcome
                .skipped
                .push(format!("{relative_str}: not readable"));
            continue;
        };
        let function = match parse_file(m, &relative_str, &source, commit) {
            Ok(Some(function)) => function,
            Ok(None) => continue,
            Err(e) => {
                outcome.skipped.push(format!("{relative_str}: {e}"));
                continue;
            }
        };
        let mut function = function;
        // a header copied into another file: use the name its path gives
        if seen.contains_key(&function.name().to_lowercase())
            && let Some(derived) = function_name(m, Path::new(&relative_str))
            && !seen.contains_key(&derived.to_lowercase())
        {
            function.function.set_name(derived);
        }
        let key = function.name().to_lowercase();
        if let Some(first) = seen.get(&key) {
            outcome.skipped.push(format!(
                "{relative_str}: {} is also documented in {first}",
                function.name()
            ));
            continue;
        }
        seen.insert(key, relative_str);
        outcome.functions.push(function);
    }
    outcome
}

/// Parse one function file, at `relative` (`addons/<component>/.../fnc_x.sqf`)
/// in the mod's repository. `None` if the path is not a function file.
///
/// # Errors
/// If the file has no documentation header.
pub fn parse_file(
    m: &Mod,
    relative: &str,
    source: &str,
    commit: &str,
) -> Result<Option<FunctionOutcome>, String> {
    let Some(name) = function_name(m, Path::new(relative)) else {
        return Ok(None);
    };
    let (mut function, header) = function_header::parse(&name, source)?;
    // a header copied from another file names the wrong function
    let stem = name.rsplit("_fnc_").next().unwrap_or(&name);
    if !function
        .name()
        .rsplit("_fnc_")
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case(stem))
    {
        function.set_name(name.clone());
    }
    function.set_source(Some(format!(
        "https://github.com/{}/blob/{commit}/{relative}",
        m.repo
    )));
    Ok(Some(FunctionOutcome {
        package: m.package.to_string(),
        path: relative.to_string(),
        function,
        unknown_types: header.unknown_types,
    }))
}

/// Fetch (unless `offline`) and parse the given mods (all if empty).
///
/// # Errors
/// If a mod can't be fetched.
pub fn parse_all(packages: &[String], offline: bool) -> Result<Vec<ModOutcome>, String> {
    let mut outcomes = Vec::new();
    for m in MODS {
        if !packages.is_empty() && !packages.iter().any(|p| p.eq_ignore_ascii_case(m.package)) {
            continue;
        }
        let (dir, commit) = fetch(m, offline)?;
        outcomes.push(parse(m, &dir, &commit));
    }
    Ok(outcomes)
}

#[must_use]
pub fn dist_path(package: &str, name: &str) -> PathBuf {
    Path::new(DIST_FUNCTIONS)
        .join(package)
        .join(format!("{}.yml", title::to_file_stem(name)))
}

/// Write a function to `dist/functions`. Returns whether the file changed.
///
/// # Errors
/// If the file can't be written.
///
/// # Panics
/// Never: the path always has a parent directory.
pub fn write_dist(outcome: &FunctionOutcome) -> Result<bool, String> {
    let yaml = outcome.yaml();
    let path = dist_path(&outcome.package, outcome.name());
    if fs_err::read_to_string(&path).is_ok_and(|old| old == yaml) {
        return Ok(false);
    }
    fs_err::create_dir_all(path.parent().expect("has a parent")).map_err(|e| e.to_string())?;
    fs_err::write(&path, yaml).map_err(|e| e.to_string())?;
    Ok(true)
}

/// The names that have a file in `dist/functions/<package>`.
#[must_use]
pub fn dist_names(package: &str) -> Vec<String> {
    let Ok(entries) = fs_err::read_dir(Path::new(DIST_FUNCTIONS).join(package)) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.strip_suffix(".yml").map(title::from_file_stem)
        })
        .collect();
    names.sort();
    names
}
