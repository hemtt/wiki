use std::{collections::HashMap, str::FromStr};
#[cfg(feature = "remote")]
use std::{fs::File, io::Write, path::PathBuf, time::SystemTime};

#[cfg(feature = "remote")]
use arma3_wiki_model::BRANCH;
use arma3_wiki_model::{Command, EventHandlerNamespace, Function, ParsedEventHandler, Version};
use commands::Commands;
use config::ConfigReferences;
use functions::Functions;
#[cfg(feature = "remote")]
use git2::Repository;

pub use arma3_wiki_model as model;

pub mod commands;
pub mod config;
pub mod functions;
// fs-err is only a dependency of the `remote` feature
#[allow(clippy::disallowed_methods)]
pub mod stringtables;

#[allow(clippy::disallowed_methods)]
mod assets {
    use rust_embed::RustEmbed;
    #[derive(RustEmbed)]
    #[folder = "$OUT_DIR/arma3-wiki"]
    // the stringtables are tens of megabytes: read from the checkout only
    #[exclude = "stringtables/*"]
    #[exclude = ".git/*"]
    pub struct Asset;
}

pub struct Wiki {
    version: Version,
    // commands: HashMap<String, Command>,
    commands: Commands,
    event_handlers: HashMap<EventHandlerNamespace, Vec<ParsedEventHandler>>,
    functions: Functions,
    config: ConfigReferences,
    /// `stringtables/` of the checkout, read on first use
    stringtables_dir: Option<std::path::PathBuf>,
    stringtables: std::sync::OnceLock<stringtables::Stringtables>,
    custom: Vec<String>,
    /// Whether the wiki was just updated.
    updated: bool,
}

impl Wiki {
    #[must_use]
    pub const fn version(&self) -> &Version {
        &self.version
    }

    #[must_use]
    pub const fn commands(&self) -> &Commands {
        &self.commands
    }

    #[must_use]
    pub const fn event_handlers(&self) -> &HashMap<EventHandlerNamespace, Vec<ParsedEventHandler>> {
        &self.event_handlers
    }

    /// Script functions: the base game's (package `arma3`) and the mods'.
    #[must_use]
    pub const fn functions(&self) -> &Functions {
        &self.functions
    }

    /// The config references: the properties of the classes in `CfgVehicles`,
    /// `CfgWeapons`, `CfgAmmo` and `CfgMagazines`, with their types.
    #[must_use]
    pub const fn config(&self) -> &ConfigReferences {
        &self.config
    }

    /// The game's localized strings (`STR_...`). Read from the checkout of the
    /// dist branch the first time they are used; empty when the wiki was
    /// loaded from the embedded copy, which does not include them.
    pub fn stringtables(&self) -> &stringtables::Stringtables {
        self.stringtables.get_or_init(|| {
            self.stringtables_dir
                .as_deref()
                .map_or_default(stringtables::Stringtables::load)
        })
    }

    /// Add a function, e.g. one of the project being linted.
    pub fn add_custom_function(&mut self, package: &str, function: Function) {
        self.functions.insert(package, function);
    }

    #[must_use]
    pub const fn updated(&self) -> bool {
        self.updated
    }

    #[must_use]
    /// Loads the latest wiki from the remote repository (with the `remote`
    /// feature), falling back to the copy embedded at build time.
    pub fn load(force_pull: bool) -> Self {
        #[cfg(feature = "remote")]
        if let Ok(a3wiki) = Self::load_git(force_pull) {
            return a3wiki;
        }
        let _ = force_pull;
        Self::load_dist()
    }

    pub fn add_custom_command(&mut self, command: Command) {
        let name = command.name().to_lowercase();
        self.custom.push(name.clone());
        self.commands.raw_mut().insert(name, command);
    }

    /// Adds a custom command to the wiki.
    ///
    /// # Errors
    /// Returns an error if the command could not be parsed.
    pub fn add_custom_command_parse(&mut self, command: &str) -> Result<Command, String> {
        let command: Command = serde_yaml::from_str(command).map_err(|e| format!("{e}"))?;
        self.add_custom_command(command.clone());
        Ok(command)
    }

    pub fn remove_command(&mut self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.commands.raw_mut().remove(&name);
        if self.custom.contains(&name) {
            self.custom.retain(|c| c != &name);
            true
        } else {
            false
        }
    }

    #[must_use]
    pub fn is_custom_command(&self, name: &str) -> bool {
        self.custom.contains(&name.to_lowercase())
    }

    #[must_use]
    pub fn event_handler(&self, id: &str) -> Vec<(EventHandlerNamespace, &ParsedEventHandler)> {
        let mut handlers = Vec::new();
        for (ns, hs) in &self.event_handlers {
            if let Some(handler) = hs.iter().find(|h| h.id() == id) {
                handlers.push((*ns, handler));
            }
        }
        handlers
    }

    #[cfg(feature = "remote")]
    /// Loads the wiki from the remote repository.
    ///
    /// # Errors
    /// Returns an error if the repository could not be cloned or fetched.
    ///
    /// # Panics
    /// Panics if the structure of the repository is invalid, attempts to delete it and fresh clone it before panicking.
    pub fn load_git(force_pull: bool) -> Result<Self, String> {
        std::panic::catch_unwind(|| Self::attempt_load_git(force_pull)).unwrap_or_else(|_| {
            let appdata = get_appdata();
            fs_err::remove_dir_all(&appdata).unwrap_or_default();
            Self::attempt_load_git(force_pull)
        })
    }

    #[cfg(feature = "remote")]
    /// Loads the wiki from the remote repository.
    ///
    /// # Errors
    /// Returns an error if the repository could not be cloned or fetched.
    ///
    /// # Panics
    /// Panics if the structure of the repository is invalid.
    fn attempt_load_git(force_pull: bool) -> Result<Self, String> {
        use std::path::Path;
        fn validate_repo_structure(appdata: &Path) -> bool {
            let mut validated = appdata.join("commands").is_dir()
                && appdata.join("functions").is_dir()
                && appdata.join("version.txt").exists()
                && appdata.join("version.txt").is_file();
            for ns in EventHandlerNamespace::iter() {
                let ns_path = appdata.join("events").join(ns.to_string());
                if !ns_path.exists() || !ns_path.is_dir() {
                    validated = false;
                    break;
                }
            }
            validated
        }
        let appdata = get_appdata();
        let validated = validate_repo_structure(&appdata);
        let updated = if validated && !force_pull && Self::recently_updated(&appdata) {
            false
        } else {
            let repo = if let Ok(repo) = Repository::open(&appdata) {
                repo
            } else {
                use arma3_wiki_model::BRANCH;

                git2::build::RepoBuilder::new()
                    .branch(BRANCH)
                    .clone("https://github.com/hemtt/wiki", &appdata)
                    .map_err(|e| format!("Failed to clone repository: {e}"))?
            };
            Self::update_git(&repo).is_ok()
        };
        let validated = validate_repo_structure(&appdata);
        if !validated {
            return Err(format!("Invalid repository structure [Updated: {updated}]"));
        }
        let commands = parse_files(&files_in(&appdata.join("commands")))
            .into_iter()
            .map(|command: Command| (command.name().to_lowercase(), command))
            .collect();
        let mut event_handlers = HashMap::new();
        for ns in EventHandlerNamespace::iter() {
            let files = files_in(&appdata.join("events").join(ns.to_string()));
            event_handlers.insert(*ns, parse_files(&files));
        }
        let mut functions = Functions::default();
        if let Ok(packages) = fs_err::read_dir(appdata.join("functions")) {
            for package in packages.flatten() {
                if !package.path().is_dir() {
                    continue;
                }
                let mut files = files_in(&package.path());
                files.retain(|path| {
                    path.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("yml"))
                });
                let package = package.file_name().to_string_lossy().to_string();
                for function in parse_files(&files) {
                    functions.insert(&package, function);
                }
            }
        }
        // older checkouts have no config references
        let mut config = ConfigReferences::default();
        if let Ok(entries) = fs_err::read_dir(appdata.join("config")) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("yml"))
                    && let Ok(file) = fs_err::File::open(&path)
                    && let Ok(reference) = serde_yaml::from_reader(file)
                {
                    config.insert(reference);
                }
            }
        }
        Ok(Self {
            version: Version::parse(
                fs_err::read_to_string(appdata.join("version.txt"))
                    .expect("Failed to read version file")
                    .trim(),
            )
            .map_err(|e| format!("Failed to parse version: {e}"))?,
            commands: Commands::new(commands),
            event_handlers,
            functions,
            config,
            stringtables_dir: Some(appdata.join("stringtables")),
            stringtables: std::sync::OnceLock::new(),
            updated,
            custom: Vec::new(),
        })
    }

    #[must_use]
    /// Loads the wiki from the embedded assets.
    ///
    /// # Panics
    /// Panics if the assets are not found.
    pub fn load_dist() -> Self {
        let mut commands = HashMap::new();
        let mut event_handlers = HashMap::new();
        let mut functions = Functions::default();
        let mut config = ConfigReferences::default();
        for entry in assets::Asset::iter() {
            let path = entry.as_ref();
            if path.starts_with("commands/")
                && std::path::Path::new(path)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("yml"))
            {
                let command: Command = serde_yaml::from_str(
                    std::str::from_utf8(
                        assets::Asset::get(path)
                            .expect("Failed to get command asset")
                            .data
                            .as_ref(),
                    )
                    .expect("Failed to read command asset"),
                )
                .expect("Failed to parse command");
                commands.insert(command.name().to_lowercase(), command);
            } else if path.starts_with("functions/") {
                let parts: Vec<&str> = path.split('/').collect();
                if parts.len() == 3
                    && std::path::Path::new(parts[2])
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("yml"))
                {
                    let function: Function = serde_yaml::from_str(
                        std::str::from_utf8(
                            assets::Asset::get(path)
                                .expect("Failed to get function asset")
                                .data
                                .as_ref(),
                        )
                        .expect("Failed to read function asset"),
                    )
                    .expect("Failed to parse function");
                    functions.insert(parts[1], function);
                }
            } else if path.starts_with("config/") {
                if let Some(reference) = assets::Asset::get(path)
                    .and_then(|a| serde_yaml::from_slice(a.data.as_ref()).ok())
                {
                    config.insert(reference);
                }
            } else if path.starts_with("events/") {
                let parts: Vec<&str> = path.split('/').collect();
                if parts.len() == 3 {
                    let ns = EventHandlerNamespace::from_str(parts[1])
                        .expect("Failed to parse event handler namespace");
                    let handler: ParsedEventHandler = serde_yaml::from_str(
                        std::str::from_utf8(
                            assets::Asset::get(path)
                                .expect("Failed to get event handler asset")
                                .data
                                .as_ref(),
                        )
                        .expect("Failed to read event handler asset"),
                    )
                    .expect("Failed to parse event handler");
                    event_handlers
                        .entry(ns)
                        .or_insert_with(Vec::new)
                        .push(handler);
                }
            }
        }
        Self {
            version: Version::parse(
                std::str::from_utf8(
                    assets::Asset::get("version.txt")
                        .expect("Failed to get version asset")
                        .data
                        .as_ref(),
                )
                .expect("Failed to read version asset")
                .trim(),
            )
            .expect("Failed to parse version"),
            commands: Commands::new(commands),
            event_handlers,
            functions,
            config,
            stringtables_dir: None,
            stringtables: std::sync::OnceLock::new(),
            updated: false,
            custom: Vec::new(),
        }
    }

    #[cfg(feature = "remote")]
    fn update_git(repo: &Repository) -> Result<(), String> {
        repo.find_remote("origin")
            .and_then(|mut r| r.fetch(&[BRANCH], None, None))
            .map_err(|e| format!("Failed to fetch remote: {e}"))?;
        let fetch_head = repo
            .find_reference("FETCH_HEAD")
            .map_err(|e| format!("Failed to find FETCH_HEAD: {e}"))?;
        let commit = repo
            .reference_to_annotated_commit(&fetch_head)
            .map_err(|e| format!("Failed to find FETCH_HEAD: {e}"))?;
        let analysis = repo
            .merge_analysis(&[&commit])
            .map_err(|e| format!("Failed to analyze merge: {e}"))?;
        if !analysis.0.is_up_to_date() && analysis.0.is_fast_forward() {
            let mut reference = repo
                .find_reference(format!("refs/heads/{BRANCH}").as_str())
                .map_err(|e| format!("Failed to find reference: {e}"))?;
            reference
                .set_target(commit.id(), "Fast-Forward")
                .map_err(|e| format!("Failed to set reference: {e}"))?;
            repo.set_head(format!("refs/heads/{BRANCH}").as_str())
                .map_err(|e| format!("Failed to set HEAD: {e}"))?;
            repo.checkout_head(Some(git2::build::CheckoutBuilder::default().force()))
                .map_err(|e| format!("Failed to checkout HEAD: {e}"))?;
        }
        let Ok(mut file) = File::create(get_appdata().join("last-update.timestamp")) else {
            return Ok(());
        };
        let _ = file.write_all(
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("Failed to get system time")
                .as_secs()
                .to_string()
                .as_bytes(),
        );
        Ok(())
    }

    #[cfg(feature = "remote")]
    fn recently_updated(path: &std::path::Path) -> bool {
        if let Ok(timestamp) = fs_err::read_to_string(path.join("last-update.timestamp"))
            && let Ok(timestamp) = timestamp.parse::<u64>()
            && let Ok(elapsed) = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|t| t.as_secs())
        {
            // Update every 6 hours
            return elapsed - timestamp < 60 * 60 * 6;
        }
        false
    }
}

/// How many files are parsed at once. Opening files on more threads than this
/// is slower on macOS.
#[cfg(feature = "remote")]
const THREADS: usize = 4;

/// The files directly in a folder.
#[cfg(feature = "remote")]
fn files_in(folder: &std::path::Path) -> Vec<PathBuf> {
    fs_err::read_dir(folder)
        .expect("Failed to read directory")
        .map(|entry| entry.expect("Failed to read directory entry").path())
        .filter(|path| path.is_file())
        .collect()
}

/// Parse files on a few threads, in the order they are given.
///
/// These are not from a thread pool: the caller can be waited on by the only
/// thread of a pool it shares.
///
/// # Panics
/// Panics if a file could not be read or parsed.
#[cfg(feature = "remote")]
#[allow(clippy::needless_collect)] // every thread has to start before the first is joined
fn parse_files<T: serde::de::DeserializeOwned + Send>(files: &[PathBuf]) -> Vec<T> {
    let parse = |path: &PathBuf| {
        let content = fs_err::read_to_string(path).expect("Failed to read file");
        serde_yaml::from_str(&content)
            .unwrap_or_else(|e| panic!("Failed to parse {}: {e}", path.display()))
    };
    std::thread::scope(|scope| {
        let threads: Vec<_> = files
            .chunks(files.len().div_ceil(THREADS).max(1))
            .map(|files| scope.spawn(move || files.iter().map(parse).collect::<Vec<T>>()))
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

#[cfg(feature = "remote")]
fn get_appdata() -> PathBuf {
    let dirs = directories::ProjectDirs::from("org", "hemtt", "wiki")
        .expect("Failed to find appdata directory");
    let appdata = dirs.data_local_dir();
    fs_err::create_dir_all(appdata).expect("Failed to create appdata directory");
    appdata.to_path_buf()
}

#[cfg(all(test, feature = "remote"))]
mod tests {
    use super::{files_in, parse_files};

    #[test]
    fn parses_every_file_in_order() {
        let folder = std::env::temp_dir().join(format!("arma3_wiki_{}", std::process::id()));
        fs_err::create_dir_all(folder.join("folder")).expect("create");
        for count in 0..10 {
            let mut files = files_in(&folder);
            files.sort();
            let numbers: Vec<usize> = parse_files(&files);
            assert_eq!(numbers, (0..count).collect::<Vec<_>>());
            fs_err::write(folder.join(format!("{count}.yml")), count.to_string()).expect("write");
        }
        fs_err::write(folder.join("5.yml"), "not a number").expect("write");
        let files = files_in(&folder);
        assert!(
            std::panic::catch_unwind(|| parse_files::<usize>(&files)).is_err(),
            "a broken file is not ignored, the checkout is replaced then"
        );
        fs_err::remove_dir_all(&folder).expect("remove");
    }
}
