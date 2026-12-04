use std::{collections::BTreeMap, path::PathBuf};

use arma3_wiki_api::{COMMANDS_CATEGORY, Cache, Wiki, title};
use arma3_wiki_github::report::Report;
use clap::{Parser, Subcommand};
use console::style;

#[allow(dead_code)]
mod event_handlers;
mod version;

use arma3_wiki_parse::pipeline::{self, Outcome, Status};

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
    /// Sync every command page, parse them all, write dist/ and the report (what CI runs)
    Run {
        /// Use only the cache, no network
        #[arg(long)]
        offline: bool,
    },
    /// Update the cache from the wiki
    Sync {
        /// Pages to sync (default: every command page)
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
        /// Include partial pages (unknown types)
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
        } => failures(offline, partial, filter.as_deref(), names, verbose, with_edits).await,
        Cmd::Fixture { pages, offline } => fixture(&pages, offline).await,
    };
    if let Err(e) = result {
        eprintln!("{} {e}", style("error:").red().bold());
        std::process::exit(1);
    }
}

/// The keys of every command page.
async fn command_keys(cache: &Cache, wiki: Option<&Wiki>) -> Result<Vec<String>, String> {
    let broken: Vec<&str> = include_str!("broken.txt").lines().map(str::trim).collect();
    Ok(cache
        .category(wiki, COMMANDS_CATEGORY, false)
        .await?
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
        eprintln!("{} page does not exist: {missing}", style("warning:").yellow());
    }
}

async fn sync(pages: &[String], force: bool) -> Result<Vec<String>, String> {
    let mut cache = Cache::open()?;
    let wiki = Wiki::new()?;
    let titles: Vec<String> = if pages.is_empty() {
        cache.category(Some(&wiki), COMMANDS_CATEGORY, true).await?
    } else {
        pages.iter().map(|p| title::to_title(&title::normalize(p))).collect()
    };
    let stats = cache.sync(&wiki, &titles, force).await?;
    report_sync(&stats);
    for key in &stats.downloaded {
        println!("{key}");
    }
    Ok(stats.downloaded)
}

fn summarize(outcomes: &BTreeMap<String, Outcome>) {
    let count = |s| outcomes.values().filter(|o| o.status() == s).count();
    eprintln!(
        "{} {}  {} {}  {} {}",
        style("passed").green(),
        count(Status::Passed),
        style("partial").yellow(),
        count(Status::Partial),
        style("failed").red(),
        count(Status::Failed),
    );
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
            status.push_str(&format!("{file}: {}\n", outcome.status()));
            for problem in outcome.problems() {
                status.push_str(&format!("    {problem}\n"));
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
    fs_err::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for key in keys {
        let page = cache.get(&key).ok_or_else(|| format!("{key} is not cached"))?;
        let outcome = pipeline::parse(&page.key, &page.content);
        let file = arma3_wiki_api::title::to_key(&page.title).replace('/', "%2F");
        fs_err::write(dir.join(format!("{file}.wiki")), &page.content).map_err(|e| e.to_string())?;
        if let Some(yaml) = outcome.yaml() {
            fs_err::write(dir.join(format!("{file}.yml")), yaml).map_err(|e| e.to_string())?;
        }
        println!("{} ({})", dir.join(&file).display(), outcome.status());
    }
    Ok(())
}
