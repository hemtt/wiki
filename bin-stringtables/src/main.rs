//! Reads the `stringtable.xml` of every PBO of an Arma 3 install into
//! `dist/stringtables/<pbo>.yml`.
//!
//! Needs the game files, so it is not part of CI: run it after a game update
//! (in a checkout of the dist branch, or with `--out`) and commit the result.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use arma3_wiki_model::{Stringtable, StringtableKey};
use clap::Parser;

mod pbo;
mod xml;

/// Read the stringtables of an Arma 3 install into dist/stringtables.
#[derive(Parser)]
#[command(name = "arma3-wiki-stringtables")]
struct Cli {
    /// The Arma 3 folder (with `arma3_x64.exe`)
    arma3: PathBuf,
    /// Where to write the YAML files (replacing what is there)
    #[arg(long, default_value = "dist/stringtables")]
    out: PathBuf,
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(&cli) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(cli: &Cli) -> Result<(), String> {
    if !cli.arma3.join("Addons").is_dir() {
        return Err(format!(
            "{} is not an Arma 3 folder (no Addons/)",
            cli.arma3.display()
        ));
    }
    let mut pbos = Vec::new();
    find_pbos(&cli.arma3, &mut pbos);
    pbos.sort();
    eprintln!("{} PBOs", pbos.len());

    fs_err::create_dir_all(&cli.out).map_err(|e| e.to_string())?;
    let mut written = BTreeSet::new();
    let mut total = 0;
    for path in &pbos {
        let relative = path.strip_prefix(&cli.arma3).unwrap_or(path);
        let pbo = relative.to_string_lossy().replace('\\', "/");
        let (prefix, keys) = match read_pbo(path) {
            Ok(read) => read,
            Err(e) => {
                eprintln!("warning: {pbo}: {e}");
                continue;
            }
        };
        if keys.is_empty() {
            continue;
        }
        let table = Stringtable {
            dlc: dlc(relative),
            source: prefix.unwrap_or_else(|| pbo.clone()),
            keys,
        };
        total += table.keys.len();
        let file = file_name(&pbo);
        let yaml = serde_yaml::to_string(&table).map_err(|e| e.to_string())?;
        fs_err::write(cli.out.join(&file), yaml).map_err(|e| e.to_string())?;
        eprintln!("{pbo}: {} keys", table.keys.len());
        written.insert(file);
    }
    // a PBO that no longer has a stringtable
    for entry in fs_err::read_dir(&cli.out)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_yaml = Path::new(&name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("yml"));
        if is_yaml && !written.contains(&name) {
            fs_err::remove_file(entry.path()).map_err(|e| e.to_string())?;
            eprintln!("removed {name}");
        }
    }
    eprintln!(
        "{total} keys in {} files, written to {}",
        written.len(),
        cli.out.display()
    );
    Ok(())
}

/// Every `.pbo` of the install, without mods (`!Workshop`, `@mod` folders).
fn find_pbos(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs_err::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !name.starts_with('!') && !name.starts_with('@') {
                find_pbos(&path, out);
            }
        } else if name.to_ascii_lowercase().ends_with(".pbo") {
            out.push(path);
        }
    }
}

/// The prefix of a PBO, and the keys of every `stringtable.xml` in it.
fn read_pbo(path: &Path) -> Result<(Option<String>, Vec<StringtableKey>), String> {
    let file = std::io::BufReader::new(fs_err::File::open(path).map_err(|e| e.to_string())?);
    let mut pbo = pbo::Pbo::read(file).map_err(|e| format!("bad header: {e}"))?;
    let tables: Vec<pbo::Entry> = pbo
        .entries
        .iter()
        .filter(|e| e.name.to_ascii_lowercase().ends_with("stringtable.xml"))
        .cloned()
        .collect();
    let mut keys = Vec::new();
    for entry in tables {
        let bytes = pbo.file(&entry).map_err(|e| e.to_string())?;
        let content = String::from_utf8_lossy(&bytes);
        keys.extend(xml::parse(&content).map_err(|e| format!("{}: {e}", entry.name))?);
    }
    Ok((pbo.prefix, keys))
}

/// The folder of a PBO outside the base game's `Addons/` and `Dta/`:
/// `Expansion` (Apex), `Enoch` (Contact's terrain), `Contact`, a creator DLC...
fn dlc(relative: &Path) -> Option<String> {
    let first = relative
        .components()
        .next()?
        .as_os_str()
        .to_string_lossy()
        .to_string();
    (!matches!(first.to_ascii_lowercase().as_str(), "addons" | "dta")).then_some(first)
}

/// `Enoch/Addons/language_enoch.pbo` -> `enoch.addons.language_enoch.yml`
fn file_name(pbo: &str) -> String {
    let stem = pbo.strip_suffix(".pbo").unwrap_or(pbo);
    format!("{}.yml", stem.to_ascii_lowercase().replace('/', "."))
}
