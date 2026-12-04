use std::path::PathBuf;

use arma3_wiki_api::{COMMANDS_CATEGORY, Cache, CommunityDetails, EditOutcome, Page, Wiki, title};
use arma3_wiki_parse::{diff::print_diff, events, pipeline};
use clap::{Parser, Subcommand};
use console::style;

use arma3_wiki_api::queue::{self, Edit};

/// Queue, review and submit edits to wiki pages.
///
/// Edits live in `edits/<page>.yml` so they can be written (by hand, by
/// `replace`, or by an agent), committed and reviewed before anything is sent
/// to the wiki. Only `apply` writes to the wiki, and it asks for every page.
///
/// Typical flow:
///   arma3-wiki-edit edit setDir           # writes a working copy, prints its path
///   ...change the working copy...
///   arma3-wiki-edit save setDir -s "why"  # turns the working copy into a queued edit
///   arma3-wiki-edit check                 # diff + parse result of every queued edit
///   arma3-wiki-edit apply                 # review and submit, page by page
#[derive(Parser)]
#[command(name = "arma3-wiki-edit")]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Write a working copy of a page (live text plus any queued changes) and print its path
    Edit {
        page: String,
        #[arg(long)]
        offline: bool,
    },
    /// Queue the difference between the page and its working copy (or --from FILE)
    Save {
        page: String,
        /// Edit summary (required for a new edit)
        #[arg(short, long)]
        summary: Option<String>,
        /// Read the new text from this file instead of the working copy
        #[arg(long)]
        from: Option<PathBuf>,
        /// Not a minor edit (the change alters meaning, not just formatting)
        #[arg(long)]
        major: bool,
        #[arg(long)]
        offline: bool,
    },
    /// Queue a search and replace across command pages
    Replace {
        search: String,
        replace: String,
        #[arg(short, long)]
        summary: String,
        /// Treat SEARCH as a regex; REPLACE may use $1, ${name}
        #[arg(long)]
        regex: bool,
        /// Only these pages (default: every command page)
        #[arg(long, num_args = 1..)]
        pages: Vec<String>,
        #[arg(long)]
        offline: bool,
    },
    /// List queued edits
    List,
    /// Show each queued edit's diff and how it changes the parse result
    Check {
        /// Pages to check (default: all queued)
        pages: Vec<String>,
        #[arg(long)]
        offline: bool,
        /// Only print the parse status of each page
        #[arg(short, long)]
        quiet: bool,
    },
    /// Review queued edits against the live pages and submit them one by one
    Apply {
        /// Pages to apply (default: all queued)
        pages: Vec<String>,
        /// Show what would be submitted, without logging in or submitting
        #[arg(long)]
        dry_run: bool,
    },
    /// Remove a queued edit
    Drop { page: String },
    /// Check that the session in .`community_details.yaml` is logged in
    Whoami,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let result = match cli.command {
        Cmd::Edit { page, offline } => edit(&page, offline).await,
        Cmd::Save {
            page,
            summary,
            from,
            major,
            offline,
        } => save(&page, summary, from, major, offline).await,
        Cmd::Replace {
            search,
            replace,
            summary,
            regex,
            pages,
            offline,
        } => bulk_replace(&search, &replace, &summary, regex, &pages, offline).await,
        Cmd::List => list(),
        Cmd::Check {
            pages,
            offline,
            quiet,
        } => check(&pages, offline, quiet).await,
        Cmd::Apply { pages, dry_run } => apply(&pages, dry_run).await,
        Cmd::Drop { page } => queue::remove(&title::normalize(&page)),
        Cmd::Whoami => whoami().await,
    };
    if let Err(e) = result {
        eprintln!("{} {e}", style("error:").red().bold());
        std::process::exit(1);
    }
}

async fn whoami() -> Result<(), String> {
    let wiki = Wiki::authenticated(&CommunityDetails::load()?)?;
    match wiki.user_name().await? {
        Some(user) => println!("logged in as {user}"),
        None => return Err("the session in .community_details.yaml is not logged in".to_string()),
    }
    Ok(())
}

fn working_copy(key: &str) -> PathBuf {
    PathBuf::from(".cache/edits").join(format!("{}.wiki", key.replace('/', "%2F")))
}

/// The cached page for `key`, synced first unless offline.
async fn base_page(cache: &mut Cache, key: &str, offline: bool) -> Result<Page, String> {
    if !offline {
        let wiki = Wiki::new()?;
        cache.sync(&wiki, &[title::to_title(key)], false).await?;
    }
    let page = cache
        .get(key)
        .ok_or_else(|| format!("{key} is not cached (or does not exist)"))?;
    Ok(Page {
        title: page.title,
        revid: page.revid,
        timestamp: page.timestamp,
        content: page.content,
    })
}

async fn edit(page: &str, offline: bool) -> Result<(), String> {
    let key = title::normalize(page);
    let mut cache = Cache::open()?;
    let base = base_page(&mut cache, &key, offline).await?;
    let text = match queue::load(&key)? {
        Some(queued) => queued.apply(&base.content, base.revid)?,
        None => base.content,
    };
    let path = working_copy(&key);
    fs_err::create_dir_all(path.parent().expect("has parent")).map_err(|e| e.to_string())?;
    fs_err::write(&path, text).map_err(|e| e.to_string())?;
    println!("{}", path.display());
    Ok(())
}

async fn save(
    page: &str,
    summary: Option<String>,
    from: Option<PathBuf>,
    major: bool,
    offline: bool,
) -> Result<(), String> {
    let key = title::normalize(page);
    let mut cache = Cache::open()?;
    let base = base_page(&mut cache, &key, offline).await?;
    let path = from.unwrap_or_else(|| working_copy(&key));
    let new = fs_err::read_to_string(&path).map_err(|e| e.to_string())?;
    let existing = queue::load(&key)?;
    let summary = summary
        .or_else(|| existing.as_ref().map(|e| e.summary.clone()))
        .ok_or("a new edit needs a --summary")?;
    let changes = queue::changes_between(&base.content, &new);
    if changes.is_empty() {
        queue::remove(&key)?;
        println!("no changes: nothing queued for {}", base.title);
        return Ok(());
    }
    let edit = Edit {
        page: base.title.clone(),
        summary,
        minor: !major,
        base_revid: base.revid,
        changes,
        content: None,
    };
    let saved = edit.save()?;
    println!("{} ({} changes)", saved.display(), edit.changes.len());
    report_parse(&cache, &key, &base.content, &new, true);
    Ok(())
}

async fn bulk_replace(
    search: &str,
    replace: &str,
    summary: &str,
    is_regex: bool,
    pages: &[String],
    offline: bool,
) -> Result<(), String> {
    let re = if is_regex {
        Some(regex::Regex::new(search).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let mut cache = Cache::open()?;
    let wiki = if offline { None } else { Some(Wiki::new()?) };
    let titles: Vec<String> = if pages.is_empty() {
        cache
            .category(wiki.as_ref(), COMMANDS_CATEGORY, false)
            .await?
    } else {
        pages
            .iter()
            .map(|p| title::to_title(&title::normalize(p)))
            .collect()
    };
    if let Some(wiki) = &wiki {
        cache.sync(wiki, &titles, false).await?;
    }
    let mut queued = 0;
    for t in &titles {
        let key = title::to_key(t);
        let Some(page) = cache.get(&key) else {
            continue;
        };
        let existing = queue::load(&key)?;
        let current = match &existing {
            Some(e) => match e.apply(&page.content, page.revid) {
                Ok(text) => text,
                Err(err) => {
                    eprintln!(
                        "{} {t}: queued edit no longer applies: {err}",
                        style("skip").yellow()
                    );
                    continue;
                }
            },
            None => page.content.clone(),
        };
        let new = re.as_ref().map_or_else(
            || current.replace(search, replace),
            |re| re.replace_all(&current, replace).into_owned(),
        );
        if new == current {
            continue;
        }
        let summary = match &existing {
            Some(e) if !e.summary.contains(summary) => format!("{}; {summary}", e.summary),
            Some(e) => e.summary.clone(),
            None => summary.to_string(),
        };
        let edit = Edit {
            page: page.title.clone(),
            summary,
            minor: existing.as_ref().is_none_or(|e| e.minor),
            base_revid: page.revid,
            changes: queue::changes_between(&page.content, &new),
            content: None,
        };
        edit.save()?;
        println!("{}", page.title);
        queued += 1;
    }
    eprintln!("queued edits for {queued} pages");
    Ok(())
}

fn list() -> Result<(), String> {
    let edits = queue::all()?;
    for edit in &edits {
        let size = if edit.content.is_some() {
            "full page".to_string()
        } else {
            format!("{} changes", edit.changes.len())
        };
        println!(
            "{}  {}  {}",
            style(&edit.page).bold(),
            style(size).dim(),
            edit.summary
        );
    }
    eprintln!("{} queued", edits.len());
    Ok(())
}

fn selected(pages: &[String]) -> Result<Vec<Edit>, String> {
    let all = queue::all()?;
    if pages.is_empty() {
        return Ok(all);
    }
    let keys: Vec<String> = pages.iter().map(|p| title::normalize(p)).collect();
    for key in &keys {
        if !all.iter().any(|e| &e.key() == key) {
            return Err(format!("nothing queued for {}", title::to_title(key)));
        }
    }
    Ok(all
        .into_iter()
        .filter(|e| keys.contains(&e.key()))
        .collect())
}

/// Print how an edit changes the parse result; returns the status after.
fn report_parse(
    cache: &Cache,
    key: &str,
    before: &str,
    after: &str,
    quiet: bool,
) -> pipeline::Status {
    if events::is_event_page(key) {
        return report_events(key, before, after, quiet);
    }
    let old = pipeline::parse_with_cache(cache, key, before);
    let new = pipeline::parse_with_cache(cache, key, after);
    let paint = |s: pipeline::Status| match s {
        pipeline::Status::Passed => style(s.to_string()).green(),
        pipeline::Status::Partial => style(s.to_string()).yellow(),
        pipeline::Status::Failed => style(s.to_string()).red(),
    };
    println!(
        "  parse: {} -> {}",
        paint(old.status()),
        paint(new.status())
    );
    for problem in new.problems() {
        println!("    {problem}");
    }
    if !quiet
        && let (Some(a), Some(b)) = (old.yaml(), new.yaml())
        && a != b
    {
        println!("  {}", style("parsed output changes:").bold());
        print_diff(&a, &b);
    }
    new.status()
}

/// [`report_parse`] for an event handler page: the handlers whose result
/// changes, and the page's status (failed if any handler fails).
fn report_events(key: &str, before: &str, after: &str, quiet: bool) -> pipeline::Status {
    let old = events::parse_page(key, before);
    let new = events::parse_page(key, after);
    let failed = |outcomes: &[events::EventOutcome]| {
        outcomes
            .iter()
            .filter(|o| o.status() == pipeline::Status::Failed)
            .count()
    };
    let (old_failed, new_failed) = (failed(&old), failed(&new));
    println!(
        "  parse: {} handlers, {} -> {} failed",
        new.len(),
        style(old_failed).red(),
        if new_failed == 0 {
            style(new_failed).green()
        } else {
            style(new_failed).red()
        }
    );
    let find = |outcomes: &[events::EventOutcome], id: &str| {
        outcomes.iter().find(|o| o.path_id() == id).cloned()
    };
    let mut ids: Vec<String> = old
        .iter()
        .chain(&new)
        .map(events::EventOutcome::path_id)
        .collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let (a, b) = (find(&old, &id), find(&new, &id));
        match (&a, &b) {
            (_, None) => println!("  {} {id}", style("removed").yellow()),
            (_, Some(b)) if b.error().is_some() => {
                println!(
                    "  {} {id}: {}",
                    style("failed").red(),
                    b.error().unwrap_or_default()
                );
            }
            (Some(a), Some(b)) if a.error().is_some() => {
                println!("  {} {id}", style("fixed").green());
                if !quiet && let Some(yaml) = b.yaml() {
                    print_diff("", &yaml);
                }
            }
            (None, Some(b)) => {
                println!("  {} {id}", style("added").green());
                if !quiet && let Some(yaml) = b.yaml() {
                    print_diff("", &yaml);
                }
            }
            (Some(a), Some(b)) => {
                if let (Some(x), Some(y)) = (a.yaml(), b.yaml())
                    && x != y
                {
                    println!("  {} {id}", style("changed").bold());
                    if !quiet {
                        print_diff(&x, &y);
                    }
                }
            }
        }
    }
    if new_failed == 0 {
        pipeline::Status::Passed
    } else {
        pipeline::Status::Failed
    }
}

async fn check(pages: &[String], offline: bool, quiet: bool) -> Result<(), String> {
    let edits = selected(pages)?;
    let mut cache = Cache::open()?;
    if !offline && !edits.is_empty() {
        let wiki = Wiki::new()?;
        let titles: Vec<String> = edits.iter().map(|e| e.page.clone()).collect();
        cache.sync(&wiki, &titles, false).await?;
    }
    let mut failed = 0;
    for edit in &edits {
        println!("{} - {}", style(&edit.page).bold(), edit.summary);
        let Some(page) = cache.get(&edit.key()) else {
            println!("  {} page is not cached", style("error:").red());
            failed += 1;
            continue;
        };
        if page.revid != edit.base_revid {
            println!(
                "  {} the page changed since this edit was written ({} -> {})",
                style("note:").yellow(),
                edit.base_revid,
                page.revid
            );
        }
        let new = match edit.apply(&page.content, page.revid) {
            Ok(new) => new,
            Err(e) => {
                println!("  {} {e}", style("does not apply:").red());
                failed += 1;
                continue;
            }
        };
        if !quiet {
            print_diff(&page.content, &new);
        }
        report_parse(&cache, &edit.key(), &page.content, &new, quiet);
    }
    eprintln!("{} queued, {failed} do not apply", edits.len());
    Ok(())
}

async fn apply(pages: &[String], dry_run: bool) -> Result<(), String> {
    let edits = selected(pages)?;
    if edits.is_empty() {
        println!("nothing queued");
        return Ok(());
    }
    let wiki = if dry_run {
        Wiki::new()?
    } else {
        let details = CommunityDetails::load()?;
        let wiki = Wiki::authenticated(&details)?;
        let user = wiki.user_name().await?.ok_or(
            "the wiki does not recognise the session in .community_details.yaml; refresh it",
        )?;
        println!("editing as {}", style(user).bold());
        wiki
    };
    let mut cache = Cache::open()?;
    let theme = dialoguer::theme::ColorfulTheme::default();
    for (i, edit) in edits.iter().enumerate() {
        println!(
            "\n[{}/{}] {} - {}{}",
            i + 1,
            edits.len(),
            style(&edit.page).bold(),
            edit.summary,
            if edit.minor { " (minor)" } else { "" }
        );
        let live = wiki.page(&edit.page).await?;
        cache.put(&live)?;
        let new = match edit.apply(&live.content, live.revid) {
            Ok(new) => new,
            Err(e) => {
                println!("  {} {e}", style("does not apply:").red());
                continue;
            }
        };
        if new == live.content {
            println!("  already applied on the wiki; removing from the queue");
            if !dry_run {
                queue::remove(&edit.key())?;
            }
            continue;
        }
        print_diff(&live.content, &new);
        report_parse(&cache, &edit.key(), &live.content, &new, false);
        if dry_run {
            continue;
        }
        let choice = dialoguer::Select::with_theme(&theme)
            .with_prompt("Submit this edit?")
            .items(["submit", "skip", "drop from queue", "quit"])
            .default(0)
            .interact()
            .map_err(|e| e.to_string())?;
        match choice {
            0 => match wiki
                .edit(&edit.page, &new, &edit.summary, live.revid, edit.minor)
                .await
            {
                Ok(EditOutcome::Saved { new_revid }) => {
                    println!("  {} revision {new_revid}", style("saved").green());
                    cache.put(&Page {
                        revid: new_revid,
                        content: new,
                        ..live
                    })?;
                    queue::remove(&edit.key())?;
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
                Ok(EditOutcome::NoChange) => {
                    println!("  the wiki reported no change; removing from the queue");
                    queue::remove(&edit.key())?;
                }
                Err(e) => println!("  {} {e}", style("failed:").red()),
            },
            1 => println!("  skipped"),
            2 => {
                queue::remove(&edit.key())?;
                println!("  dropped");
            }
            _ => break,
        }
    }
    cache.save()
}
