use std::{collections::BTreeMap, fmt::Write, path::PathBuf};

use arma3_wiki_api::{COMMANDS_CATEGORY, Cache, FUNCTIONS_CATEGORY, Wiki, title};
use arma3_wiki_github::report::Report;
use clap::{Parser, Subcommand};
use console::style;

mod version;

use arma3_wiki_model::EventHandler;
use arma3_wiki_parse::{
    config,
    events::{self, EventOutcome},
    mods::{self, ModOutcome},
    pipeline::{self, Outcome, Status},
};

/// Parse the Arma 3 scripting command pages of the BI wiki into `dist/commands`.
///
/// Pages are kept in a local cache (`.cache/wiki`) and only re-downloaded
/// when their revision changes. Every PAGE argument accepts a title
/// (`a == b`), a key (`a_%3D%3D_b`) or a wiki URL.
#[derive(Parser)]
#[command(name = "arma3-wiki-parse")]
struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Sync and parse every command, function and event handler page and the
    /// mods' functions, write dist/ (removing files for those that are gone) and
    /// the report: what CI runs
    Run {
        /// Use only the cache, no network
        #[arg(long)]
        offline: bool,
    },
    /// Update the cache from the wiki
    Sync {
        /// Pages to sync (default: every command and function page)
        pages: Vec<String>,
        /// Re-download even if the revision is unchanged
        #[arg(long)]
        force: bool,
    },
    /// Parse pages and write dist/commands (does not write the report)
    Parse {
        /// Pages to parse (default: every cached command page)
        pages: Vec<String>,
        #[arg(long)]
        offline: bool,
        /// Don't write dist/
        #[arg(long)]
        dry_run: bool,
        /// Apply the queued edits (edits/) to the pages first
        #[arg(long)]
        with_edits: bool,
        /// Write every result (and a status.txt of statuses and problems) to this
        /// directory instead of dist/, e.g. to diff the corpus before/after a parser change
        #[arg(long, conflicts_with = "dry_run")]
        out: Option<PathBuf>,
    },
    /// Show the parse result of pages: status, problems, and changes against dist/
    Check {
        #[arg(required = true)]
        pages: Vec<String>,
        #[arg(long)]
        offline: bool,
        /// Print the full YAML instead of a diff against dist/
        #[arg(long)]
        yaml: bool,
        /// Print the page's wikitext
        #[arg(long)]
        source: bool,
        /// Apply the queued edits (edits/) to the pages first
        #[arg(long)]
        with_edits: bool,
    },
    /// Summarize every failing (and optionally partial) page, grouped by problem
    Failures {
        #[arg(long)]
        offline: bool,
        /// Include partial pages (unknown types, parameters missing from the syntax line)
        #[arg(long)]
        partial: bool,
        /// Instead, list pages that pass but have vague types (an array of
        /// anything), most first: candidates for more precise types on the wiki
        #[arg(long, conflicts_with_all = ["partial", "filter", "verbose"])]
        loose: bool,
        /// Only problems containing this text
        #[arg(long)]
        filter: Option<String>,
        /// Print one page key per line (for scripts)
        #[arg(long, conflicts_with = "verbose")]
        names: bool,
        /// Print every page with all of its problems
        #[arg(long)]
        verbose: bool,
        /// Apply the queued edits (edits/) to the pages first
        #[arg(long)]
        with_edits: bool,
    },
    /// Parse the event handler pages: summary and failures, or the given handlers
    Events {
        /// Handlers to show (`id` or `namespace/id`), as YAML
        ids: Vec<String>,
        #[arg(long)]
        offline: bool,
        /// Don't write dist/events
        #[arg(long)]
        dry_run: bool,
        /// List handlers with vague types: arguments with no documented type
        /// (named only by the example) or an array of anything
        #[arg(long)]
        untyped: bool,
        /// Apply the queued edits (edits/) to the pages first
        #[arg(long)]
        with_edits: bool,
    },
    /// Parse the functions of mods (ACE3, CBA, ACRE2, ZEN) from their source
    Mods {
        /// Mods to parse (`ace`, `cba`, `acre`, `zen`; default: all)
        #[arg(long = "mod")]
        packages: Vec<String>,
        /// Functions to show, as YAML (any case)
        names: Vec<String>,
        /// Use the checkouts in .cache/mods without updating them
        #[arg(long)]
        offline: bool,
        /// Don't write dist/functions
        #[arg(long)]
        dry_run: bool,
        /// List header types that are not understood, most used first
        #[arg(long)]
        unknown: bool,
        /// List the function files that were skipped, and why
        #[arg(long)]
        skipped: bool,
    },
    /// Parse the config reference pages (`CfgVehicles`, `CfgWeapons`, ...): summary,
    /// or the given properties
    Config {
        /// Properties to show (`name` or `CfgVehicles/name`), as YAML
        names: Vec<String>,
        #[arg(long)]
        offline: bool,
        /// Don't write dist/config
        #[arg(long)]
        dry_run: bool,
        /// List the properties with no documented type
        #[arg(long)]
        untyped: bool,
    },
    /// Save pages as regression fixtures: bin-parse/tests/fixtures/<key>.{wiki,yml}
    Fixture {
        #[arg(required = true)]
        pages: Vec<String>,
        #[arg(long)]
        offline: bool,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let result = match cli.command.unwrap_or(Cmd::Run { offline: false }) {
        Cmd::Run { offline } => run(offline).await,
        Cmd::Sync { pages, force } => sync(&pages, force).await.map(|_| ()),
        Cmd::Parse {
            pages,
            offline,
            dry_run,
            with_edits,
            out,
        } => parse(&pages, offline, dry_run, with_edits, out).await,
        Cmd::Check {
            pages,
            offline,
            yaml,
            source,
            with_edits,
        } => check(&pages, offline, yaml, source, with_edits).await,
        Cmd::Failures {
            offline,
            loose: true,
            names,
            with_edits,
            ..
        } => loose(offline, names, with_edits).await,
        Cmd::Failures {
            offline,
            partial,
            loose: false,
            filter,
            names,
            verbose,
            with_edits,
        } => {
            failures(
                offline,
                partial,
                filter.as_deref(),
                names,
                verbose,
                with_edits,
            )
            .await
        }
        Cmd::Events {
            ids,
            offline,
            dry_run,
            untyped,
            with_edits,
        } => {
            events(
                &ids,
                offline,
                dry_run || !ids.is_empty() || with_edits,
                untyped,
                with_edits,
            )
            .await
        }
        Cmd::Config {
            names,
            offline,
            dry_run,
            untyped,
        } => config_references(&names, offline, dry_run || !names.is_empty(), untyped).await,
        Cmd::Mods {
            packages,
            names,
            offline,
            dry_run,
            unknown,
            skipped,
        } => mod_functions(
            &packages,
            &names,
            offline,
            dry_run || !names.is_empty(),
            unknown,
            skipped,
        ),
        Cmd::Fixture { pages, offline } => fixture(&pages, offline).await,
    };
    if let Err(e) = result {
        eprintln!("{} {e}", style("error:").red().bold());
        std::process::exit(1);
    }
}

/// The keys of every command and function page.
async fn command_keys(cache: &Cache, wiki: Option<&Wiki>) -> Result<Vec<String>, String> {
    let broken: Vec<&str> = include_str!("broken.txt").lines().map(str::trim).collect();
    let mut titles = cache.category(wiki, COMMANDS_CATEGORY, false).await?;
    titles.extend(cache.category(wiki, FUNCTIONS_CATEGORY, false).await?);
    Ok(titles
        .iter()
        .map(|t| title::to_key(t))
        .filter(|k| !broken.contains(&k.as_str()))
        .collect())
}

/// Resolve PAGE arguments to keys (all command pages if empty), syncing them
/// unless offline.
async fn prepare(pages: &[String], offline: bool) -> Result<(Cache, Vec<String>), String> {
    let mut cache = Cache::open()?;
    let wiki = if offline { None } else { Some(Wiki::new()?) };
    let keys = if pages.is_empty() {
        command_keys(&cache, wiki.as_ref()).await?
    } else {
        pages.iter().map(|p| title::normalize(p)).collect()
    };
    if let Some(wiki) = &wiki {
        let titles: Vec<String> = keys.iter().map(|k| title::to_title(k)).collect();
        let stats = cache.sync(wiki, &titles, false).await?;
        report_sync(&stats);
    }
    Ok((cache, keys))
}

fn report_sync(stats: &arma3_wiki_api::SyncStats) {
    if stats.downloaded.is_empty() {
        eprintln!("{} pages checked, all cached", stats.checked);
    } else {
        eprintln!(
            "{} pages checked, {} downloaded",
            stats.checked,
            stats.downloaded.len()
        );
    }
    for missing in &stats.missing {
        eprintln!(
            "{} page does not exist: {missing}",
            style("warning:").yellow()
        );
    }
}

async fn sync(pages: &[String], force: bool) -> Result<Vec<String>, String> {
    let mut cache = Cache::open()?;
    let wiki = Wiki::new()?;
    let titles: Vec<String> = if pages.is_empty() {
        let mut titles = cache.category(Some(&wiki), COMMANDS_CATEGORY, true).await?;
        titles.extend(
            cache
                .category(Some(&wiki), FUNCTIONS_CATEGORY, true)
                .await?,
        );
        titles.extend(events::titles());
        titles.extend(config::titles());
        titles
    } else {
        pages
            .iter()
            .map(|p| title::to_title(&title::normalize(p)))
            .collect()
    };
    let stats = cache.sync(&wiki, &titles, force).await?;
    report_sync(&stats);
    for key in &stats.downloaded {
        println!("{key}");
    }
    Ok(stats.downloaded)
}

fn summarize(outcomes: &BTreeMap<String, Outcome>) {
    for (label, functions) in [("commands", false), ("functions", true)] {
        let count = |s| {
            outcomes
                .values()
                .filter(|o| pipeline::is_function(&o.key) == functions && o.status() == s)
                .count()
        };
        if count(Status::Passed) + count(Status::Partial) + count(Status::Failed) == 0 {
            continue;
        }
        eprintln!(
            "{label}: {} {}  {} {}  {} {}",
            style("passed").green(),
            count(Status::Passed),
            style("partial").yellow(),
            count(Status::Partial),
            style("failed").red(),
            count(Status::Failed),
        );
    }
}

async fn run(offline: bool) -> Result<(), String> {
    let with_edits = false;
    let version = if offline {
        None
    } else {
        version::version(&Wiki::new()?).await?
    };
    let (cache, keys) = prepare(&[], offline).await?;
    let outcomes = pipeline::parse_all(&cache, &keys, with_edits)?;
    let mut report = Report::new(version);
    for (key, outcome) in &outcomes {
        if pipeline::is_function(key) {
            let id = format!("{}/{key}", pipeline::ARMA3_PACKAGE);
            match outcome.status() {
                Status::Passed => report.add_passed_function(id.clone()),
                Status::Partial => report.add_partial_function(id.clone()),
                Status::Failed => {
                    for error in &outcome.errors {
                        report.add_failed_function(id.clone(), error.clone());
                    }
                }
            }
            if outcome.status() != Status::Failed && pipeline::write_dist(outcome)? {
                report.add_outdated_function(id);
            }
            continue;
        }
        match outcome.status() {
            Status::Passed => report.add_passed_command(key.clone()),
            Status::Partial => {
                report.add_partial_command(key.clone());
                for unknown in &outcome.unknowns {
                    report.add_unknown_type_command(key.clone(), unknown.clone());
                }
            }
            Status::Failed => {
                for error in &outcome.errors {
                    report.add_failed_command(key.clone(), error.clone());
                }
            }
        }
        if outcome.status() != Status::Failed && pipeline::write_dist(outcome)? {
            eprintln!("updated {}", pipeline::dist_path(key).display());
            report.add_outdated_command(key.clone());
        }
    }
    summarize(&outcomes);
    eprintln!("outdated {}", report.outdated_commands().len());
    let function_keys: Vec<String> = keys
        .iter()
        .filter(|k| pipeline::is_function(k))
        .cloned()
        .collect();
    for name in remove_stale_functions(pipeline::ARMA3_PACKAGE, &function_keys)? {
        eprintln!(
            "removed {}",
            mods::dist_path(pipeline::ARMA3_PACKAGE, &name).display()
        );
        report.add_removed_function(format!("{}/{name}", pipeline::ARMA3_PACKAGE));
    }
    for key in remove_stale_commands(&keys)? {
        eprintln!("removed {}", pipeline::dist_path(&key).display());
        report.add_removed_command(key);
    }

    let event_outcomes = parse_events(offline, with_edits).await?;
    for outcome in &event_outcomes {
        match &outcome.handler {
            EventHandler::Parsed(handler) => {
                report.add_passed_event_handler(outcome.namespace, handler.clone());
                if events::write_dist(outcome)? {
                    eprintln!(
                        "updated {}",
                        events::dist_path(outcome.namespace, outcome.id()).display()
                    );
                    report.add_outdated_event_handler(outcome.namespace, handler.clone());
                }
            }
            EventHandler::Failed(..) => {
                eprintln!(
                    "failed {}: {}",
                    outcome.path_id(),
                    outcome.error().unwrap_or_default()
                );
                report.add_failed_event_handler(outcome.namespace, outcome.handler.clone());
            }
        }
    }
    for path_id in remove_stale_events(&event_outcomes)? {
        eprintln!("removed events/{path_id}.yml");
        report.add_removed_event_handler(path_id);
    }
    summarize_events(&event_outcomes);

    for reference in parse_config(offline).await? {
        if config::write_dist(&reference)? {
            eprintln!("updated {}", config::dist_path(&reference.name).display());
        }
        summarize_config(&reference);
    }

    let mod_outcomes = mods::parse_all(&[], offline)?;
    for m in &mod_outcomes {
        report.set_mod_commit(m.package.clone(), m.commit.clone());
        for f in &m.functions {
            match f.status() {
                Status::Partial => report.add_partial_function(f.path_id()),
                _ => report.add_passed_function(f.path_id()),
            }
            if mods::write_dist(f)? {
                report.add_outdated_function(f.path_id());
            }
        }
        let names: Vec<String> = m.functions.iter().map(|f| f.name().to_string()).collect();
        for name in remove_stale_functions(&m.package, &names)? {
            eprintln!("removed {}", mods::dist_path(&m.package, &name).display());
            report.add_removed_function(format!("{}/{name}", m.package));
        }
    }
    summarize_mods(&mod_outcomes);
    eprintln!("outdated functions {}", report.outdated_functions().len());

    report.sort();
    let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    // bin-github reads the report from here
    let tmp = std::env::temp_dir().join("arma3-wiki-fetch");
    fs_err::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    for path in [tmp.join("report.json"), PathBuf::from("dist/report.json")] {
        fs_err::write(&path, &json).map_err(|e| e.to_string())?;
        eprintln!("report written to {}", path.display());
    }
    Ok(())
}

/// Refuse to delete more than this share of dist's files in one run: a
/// larger number means the page list is incomplete, not that commands went away.
const MAX_REMOVED_SHARE: usize = 20;

fn check_removal_count(removed: usize, existing: usize, what: &str) -> Result<(), String> {
    if removed > 0 && removed * MAX_REMOVED_SHARE > existing {
        return Err(format!(
            "refusing to remove {removed} of {existing} {what} from dist/ (more than 1/{MAX_REMOVED_SHARE}); \
             is the page list incomplete?"
        ));
    }
    Ok(())
}

/// Delete `dist/commands` files for commands that are no longer parsed: not
/// in the scripting commands category any more, or listed in broken.txt.
fn remove_stale_commands(keys: &[String]) -> Result<Vec<String>, String> {
    let dir = PathBuf::from("dist/commands");
    let Ok(entries) = fs_err::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let keys: std::collections::BTreeSet<&str> = keys.iter().map(String::as_str).collect();
    let mut existing = 0;
    let mut stale = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(key) = name.strip_suffix(".yml").map(|k| k.replace("%2F", "/")) else {
            continue;
        };
        existing += 1;
        if !keys.contains(key.as_str()) {
            stale.push(key);
        }
    }
    check_removal_count(stale.len(), existing, "commands")?;
    for key in &stale {
        fs_err::remove_file(pipeline::dist_path(key)).map_err(|e| e.to_string())?;
    }
    stale.sort();
    Ok(stale)
}

/// Delete `dist/functions/<package>` files for functions no longer parsed.
fn remove_stale_functions(package: &str, names: &[String]) -> Result<Vec<String>, String> {
    let current: std::collections::BTreeSet<&str> = names.iter().map(String::as_str).collect();
    let existing = mods::dist_names(package);
    let stale: Vec<String> = existing
        .iter()
        .filter(|n| !current.contains(n.as_str()))
        .cloned()
        .collect();
    check_removal_count(stale.len(), existing.len(), &format!("{package} functions"))?;
    for name in &stale {
        fs_err::remove_file(mods::dist_path(package, name)).map_err(|e| e.to_string())?;
    }
    Ok(stale)
}

/// Delete `dist/events` files for handlers no longer documented (a handler
/// that fails to parse keeps its last good file).
fn remove_stale_events(outcomes: &[EventOutcome]) -> Result<Vec<String>, String> {
    let documented: std::collections::BTreeSet<String> =
        outcomes.iter().map(EventOutcome::path_id).collect();
    let existing = events::dist_ids();
    let stale: Vec<_> = existing
        .iter()
        .filter(|(ns, id)| !documented.contains(&format!("{ns}/{id}")))
        .collect();
    check_removal_count(stale.len(), existing.len(), "event handlers")?;
    let mut removed = Vec::new();
    for (ns, id) in stale {
        fs_err::remove_file(events::dist_path(*ns, id)).map_err(|e| e.to_string())?;
        removed.push(format!("{ns}/{id}"));
    }
    Ok(removed)
}

async fn parse(
    pages: &[String],
    offline: bool,
    dry_run: bool,
    with_edits: bool,
    out: Option<PathBuf>,
) -> Result<(), String> {
    let (cache, keys) = prepare(pages, offline).await?;
    let outcomes = pipeline::parse_all(&cache, &keys, with_edits)?;
    if let Some(out) = out {
        fs_err::create_dir_all(&out).map_err(|e| e.to_string())?;
        let mut status = String::new();
        for outcome in outcomes.values() {
            let file = outcome.key.replace('/', "%2F");
            let _ = writeln!(status, "{file}: {}", outcome.status());
            for problem in outcome.problems() {
                let _ = writeln!(status, "    {problem}");
            }
            if let Some(yaml) = outcome.yaml() {
                fs_err::write(out.join(format!("{file}.yml")), yaml).map_err(|e| e.to_string())?;
            }
        }
        fs_err::write(out.join("status.txt"), status).map_err(|e| e.to_string())?;
        summarize(&outcomes);
        return Ok(());
    }
    for outcome in outcomes.values() {
        if outcome.status() != Status::Passed && !pages.is_empty() {
            print_outcome(outcome);
        }
        if !dry_run && outcome.status() != Status::Failed && pipeline::write_dist(outcome)? {
            println!("updated {}", pipeline::dist_path(&outcome.key).display());
        }
    }
    summarize(&outcomes);
    Ok(())
}

fn print_outcome(outcome: &Outcome) {
    let status = match outcome.status() {
        Status::Passed => style("passed").green(),
        Status::Partial => style("partial").yellow(),
        Status::Failed => style("failed").red(),
    };
    println!("{} {status}", style(&outcome.key).bold());
    for problem in outcome.problems() {
        println!("  {problem}");
    }
}

#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the command-line flags, passed through"
)]
async fn check(
    pages: &[String],
    offline: bool,
    yaml: bool,
    source: bool,
    with_edits: bool,
) -> Result<(), String> {
    let (cache, keys) = prepare(pages, offline).await?;
    let outcomes = pipeline::parse_all(&cache, &keys, with_edits)?;
    for outcome in outcomes.values() {
        if source && let Some(page) = cache.get(&outcome.key) {
            println!("{}", page.content);
        }
        print_outcome(outcome);
        let Some(new) = outcome.yaml() else { continue };
        if yaml {
            println!("{new}");
            continue;
        }
        let old = fs_err::read_to_string(pipeline::dist_path(&outcome.key)).unwrap_or_default();
        if old == new {
            println!("  {}", style("dist/ is up to date").dim());
        } else {
            arma3_wiki_parse::diff::print_diff(&old, &new);
        }
    }
    Ok(())
}

/// Collapse the specifics of a problem so similar problems group together.
fn signature(problem: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    for ch in problem.chars() {
        match quote {
            Some(q) if ch == q => {
                out.push('…');
                out.push(ch);
                quote = None;
            }
            Some(_) => {}
            None if matches!(ch, '\'' | '`' | '"') => {
                out.push(ch);
                quote = Some(ch);
            }
            None => out.push(ch),
        }
    }
    if quote.is_some() {
        out.push('…');
    }
    out.chars().take(140).collect()
}

#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the command-line flags, passed through"
)]
async fn failures(
    offline: bool,
    partial: bool,
    filter: Option<&str>,
    names: bool,
    verbose: bool,
    with_edits: bool,
) -> Result<(), String> {
    let (cache, keys) = prepare(&[], offline).await?;
    let outcomes = pipeline::parse_all(&cache, &keys, with_edits)?;
    let wanted = |o: &&Outcome| match o.status() {
        Status::Failed => true,
        Status::Partial => partial,
        Status::Passed => false,
    };
    let matches = |p: &String| filter.is_none_or(|f| p.contains(f));
    let selected: Vec<&Outcome> = outcomes
        .values()
        .filter(wanted)
        .filter(|o| o.problems().iter().any(matches))
        .collect();

    if names {
        for o in &selected {
            println!("{}", o.key);
        }
    } else if verbose {
        for o in &selected {
            print_outcome(o);
        }
    } else {
        let mut groups: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for o in &selected {
            let mut seen = Vec::new();
            for problem in o.problems().iter().filter(|p| matches(p)) {
                let sig = signature(problem);
                if !seen.contains(&sig) {
                    groups.entry(sig.clone()).or_default().push(&o.key);
                    seen.push(sig);
                }
            }
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        for (sig, pages) in groups {
            let shown: Vec<&str> = pages.iter().take(6).copied().collect();
            let more = if pages.len() > 6 {
                format!(" +{}", pages.len() - 6)
            } else {
                String::new()
            };
            println!(
                "{:>4}  {sig}\n      {}{more}",
                style(pages.len()).bold(),
                style(shown.join(", ")).dim()
            );
        }
    }
    summarize(&outcomes);
    eprintln!("{} pages selected", selected.len());
    Ok(())
}

async fn loose(offline: bool, names: bool, with_edits: bool) -> Result<(), String> {
    let (cache, keys) = prepare(&[], offline).await?;
    let outcomes = pipeline::parse_all(&cache, &keys, with_edits)?;
    let mut loose: Vec<(usize, &str)> = outcomes
        .values()
        .filter(|o| o.status() == Status::Passed)
        .map(|o| (o.loose_types(), o.key.as_str()))
        .filter(|(n, _)| *n > 0)
        .collect();
    loose.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
    for (n, key) in &loose {
        if names {
            println!("{key}");
        } else {
            println!("{n:>3}  {key}");
        }
    }
    eprintln!(
        "{} pages have {} vague types (array of anything)",
        loose.len(),
        loose.iter().map(|(n, _)| n).sum::<usize>()
    );
    Ok(())
}

async fn fixture(pages: &[String], offline: bool) -> Result<(), String> {
    let (cache, keys) = prepare(pages, offline).await?;
    let dir = PathBuf::from("bin-parse/tests/fixtures");
    fs_err::create_dir_all(dir.join("events")).map_err(|e| e.to_string())?;
    for key in keys {
        let page = cache
            .get(&key)
            .ok_or_else(|| format!("{key} is not cached"))?;
        if events::is_event_page(&page.key) {
            let outcomes = events::parse_page(&page.key, &page.content);
            // no `:` in file names, for Windows checkouts
            let path = dir.join("events").join(page.key.replace(':', "%3A"));
            fs_err::write(path.with_extension("wiki"), &page.content).map_err(|e| e.to_string())?;
            fs_err::write(path.with_extension("yml"), events::snapshot(&outcomes))
                .map_err(|e| e.to_string())?;
            println!("{} ({} handlers)", path.display(), outcomes.len());
            continue;
        }
        let outcome = pipeline::parse(&page.key, &page.content);
        let file = arma3_wiki_api::title::to_key(&page.title).replace('/', "%2F");
        fs_err::write(dir.join(format!("{file}.wiki")), &page.content)
            .map_err(|e| e.to_string())?;
        if let Some(yaml) = outcome.yaml() {
            fs_err::write(dir.join(format!("{file}.yml")), yaml).map_err(|e| e.to_string())?;
        }
        println!("{} ({})", dir.join(&file).display(), outcome.status());
    }
    Ok(())
}

/// Sync (unless offline) and parse the config reference pages.
async fn parse_config(offline: bool) -> Result<Vec<arma3_wiki_model::ConfigReference>, String> {
    let mut cache = Cache::open()?;
    if !offline {
        let stats = cache.sync(&Wiki::new()?, &config::titles(), false).await?;
        report_sync(&stats);
    }
    config::parse_all(&cache)
}

fn summarize_config(reference: &arma3_wiki_model::ConfigReference) {
    let (total, documented, inferred, unknown) = config::stats(reference);
    eprintln!(
        "{:<14} {total:>4} properties: {} typed, {} from the example, {} untyped",
        reference.name,
        style(documented).green(),
        style(inferred).yellow(),
        style(unknown).red()
    );
}

async fn config_references(
    names: &[String],
    offline: bool,
    dry_run: bool,
    untyped: bool,
) -> Result<(), String> {
    let references = parse_config(offline).await?;
    for name in names {
        let (root, property) = name
            .split_once('/')
            .map_or((None, name.as_str()), |(r, p)| (Some(r), p));
        let mut found = false;
        for reference in references
            .iter()
            .filter(|r| root.is_none_or(|root| r.name.eq_ignore_ascii_case(root)))
        {
            for p in reference.lookup(property) {
                found = true;
                println!(
                    "{} ({})",
                    style(format!("{}/{}", reference.name, p.name)).bold(),
                    reference.page
                );
                print!("{}", serde_yaml::to_string(p).map_err(|e| e.to_string())?);
            }
        }
        if !found {
            println!("{} no property `{name}`", style("warning:").yellow());
        }
    }
    for reference in &references {
        if untyped {
            for p in reference
                .properties
                .iter()
                .filter(|p| p.typ == arma3_wiki_model::ConfigType::Unknown)
            {
                println!("{}/{}", reference.name, p.name);
            }
        }
        if !dry_run && config::write_dist(reference)? {
            eprintln!("updated {}", config::dist_path(&reference.name).display());
        }
        summarize_config(reference);
    }
    Ok(())
}

/// Sync (unless offline) and parse the event handler pages.
async fn parse_events(offline: bool, with_edits: bool) -> Result<Vec<EventOutcome>, String> {
    let mut cache = Cache::open()?;
    if !offline {
        let stats = cache.sync(&Wiki::new()?, &events::titles(), false).await?;
        report_sync(&stats);
    }
    events::parse_all(&cache, with_edits)
}

#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the command-line flags, passed through"
)]
async fn events(
    ids: &[String],
    offline: bool,
    dry_run: bool,
    untyped: bool,
    with_edits: bool,
) -> Result<(), String> {
    let outcomes = parse_events(offline, with_edits).await?;
    if !ids.is_empty() {
        for id in ids {
            let matches: Vec<&EventOutcome> = outcomes
                .iter()
                .filter(|o| o.path_id().eq_ignore_ascii_case(id) || o.id().eq_ignore_ascii_case(id))
                .collect();
            if matches.is_empty() {
                println!("{} no handler `{id}`", style("warning:").yellow());
            }
            for outcome in matches {
                println!("{} ({})", style(outcome.path_id()).bold(), outcome.page);
                match (outcome.error(), outcome.yaml()) {
                    (Some(error), _) => println!("  {} {error}", style("failed:").red()),
                    (None, Some(yaml)) => println!("{yaml}"),
                    _ => {}
                }
            }
        }
        return Ok(());
    }
    if untyped {
        for outcome in outcomes
            .iter()
            .filter(|o| o.untyped() + o.loose_types() > 0)
        {
            println!(
                "{}  untyped {}  loose {}",
                outcome.path_id(),
                outcome.untyped(),
                outcome.loose_types()
            );
        }
        return Ok(());
    }
    for outcome in &outcomes {
        if let Some(error) = outcome.error() {
            println!("{} {}: {error}", style("failed").red(), outcome.path_id());
        }
        if !dry_run && events::write_dist(outcome)? {
            println!(
                "updated {}",
                events::dist_path(outcome.namespace, outcome.id()).display()
            );
        }
    }
    summarize_events(&outcomes);
    Ok(())
}

fn summarize_events(outcomes: &[EventOutcome]) {
    let failed = outcomes
        .iter()
        .filter(|o| o.status() == Status::Failed)
        .count();
    let untyped = outcomes.iter().filter(|o| o.untyped() > 0).count();
    println!(
        "event handlers: {} {}  {} {}  ({untyped} with untyped arguments)",
        style("passed").green(),
        outcomes.len() - failed,
        style("failed").red(),
        failed,
    );
}

#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the command-line flags, passed through"
)]
fn mod_functions(
    packages: &[String],
    names: &[String],
    offline: bool,
    dry_run: bool,
    unknown: bool,
    skipped: bool,
) -> Result<(), String> {
    let outcomes = mods::parse_all(packages, offline)?;
    if !names.is_empty() {
        for name in names {
            let found: Vec<_> = outcomes
                .iter()
                .flat_map(|m| &m.functions)
                .filter(|f| f.name().eq_ignore_ascii_case(name))
                .collect();
            if found.is_empty() {
                println!("{} no function `{name}`", style("warning:").yellow());
            }
            for f in found {
                println!("{} ({})\n{}", style(f.path_id()).bold(), f.path, f.yaml());
            }
        }
        return Ok(());
    }
    if unknown {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for f in outcomes.iter().flat_map(|m| &m.functions) {
            for t in &f.unknown_types {
                *counts.entry(t).or_default() += 1;
            }
        }
        let mut counts: Vec<_> = counts.into_iter().collect();
        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
        for (t, n) in counts {
            println!("{n:>5}  {t}");
        }
        return Ok(());
    }
    if skipped {
        for m in &outcomes {
            for s in &m.skipped {
                println!("{}/{s}", m.package);
            }
        }
        return Ok(());
    }
    for m in &outcomes {
        if !dry_run {
            for f in &m.functions {
                mods::write_dist(f)?;
            }
        }
    }
    summarize_mods(&outcomes);
    Ok(())
}

fn summarize_mods(outcomes: &[ModOutcome]) {
    for m in outcomes {
        let public = m.functions.iter().filter(|f| f.function.public()).count();
        let partial = m
            .functions
            .iter()
            .filter(|f| f.status() == Status::Partial)
            .count();
        eprintln!(
            "{}: {} functions ({public} public)  {} {partial}  skipped {}  @ {}",
            m.package,
            m.functions.len(),
            style("partial").yellow(),
            m.skipped.len(),
            &m.commit[..m.commit.len().min(8)],
        );
    }
}
