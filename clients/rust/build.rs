use std::path::Path;

use arma3_wiki_model::BRANCH;
use git2::{Repository, ResetType, build::CheckoutBuilder};
use rand::{Rng, distr::Alphanumeric, rng};

const URL: &str = "https://github.com/hemtt/wiki";

pub fn main() {
    let mut tmp = std::env::temp_dir().join("arma3-wiki");
    if std::env::var("CI").is_ok() {
        if !tmp.exists() {
            fs_err::create_dir_all(&tmp).expect("Failed to create temp dir");
        }
        let random: String = rng()
            .sample_iter(&Alphanumeric)
            .take(10)
            .map(char::from)
            .collect();
        tmp.push(random);
    }
    let repo = open(&tmp).unwrap_or_else(|| clone(&tmp));
    update(&repo)
        .map_err(|e| format!("Failed to update repository: {e}"))
        .expect("Failed to update repository");
    let dst = {
        let target_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
        Path::new(&target_dir).join("arma3-wiki")
    };
    let _ = fs_err::remove_dir_all(&dst);
    fs_extra::dir::copy(
        &tmp,
        dst,
        &fs_extra::dir::CopyOptions::new().content_only(true),
    )
    .expect("Failed to copy directory");
    if std::env::var("CI").is_ok() {
        // we sometimes don't have permission? so don't unwrap
        let _ = fs_err::remove_dir_all(tmp);
    }
}

/// The clone of an earlier build, unless it is of another repository: older
/// versions of this crate cloned `acemod/arma3-wiki` to the same place, and its
/// data can't be read by this version.
fn open(path: &Path) -> Option<Repository> {
    let repo = Repository::open(path).ok()?;
    let is_ours = repo
        .find_remote("origin")
        .is_ok_and(|remote| remote.url().is_ok_and(|url| url == URL));
    is_ours.then_some(repo)
}

fn clone(path: &Path) -> Repository {
    if path.exists() {
        fs_err::remove_dir_all(path).expect("Failed to remove the old clone");
    }
    git2::build::RepoBuilder::new()
        .branch(BRANCH)
        .clone(URL, path)
        .map_err(|e| format!("Failed to clone repository: {e}"))
        .expect("Failed to clone repository")
}

/// Match the remote, also when its history was rewritten
fn update(repo: &Repository) -> Result<(), git2::Error> {
    repo.find_remote("origin")?.fetch(&[BRANCH], None, None)?;
    let commit = repo.find_reference("FETCH_HEAD")?.peel_to_commit()?;
    if repo.head().and_then(|head| head.peel_to_commit())?.id() != commit.id() {
        repo.reset(
            commit.as_object(),
            ResetType::Hard,
            Some(CheckoutBuilder::default().force()),
        )?;
    }
    Ok(())
}
