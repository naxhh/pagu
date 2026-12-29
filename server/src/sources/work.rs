//! Work left half done on this machine: changes nobody committed and commits nobody pushed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local, TimeDelta};

use super::agents::repos;
use super::{Item, Level, News, code_dir, plural, run, t3_draft};

/// Younger than a day, someone may still be on it. Older than a month, it was left on purpose.
const UNTOUCHED: (TimeDelta, TimeDelta) = (TimeDelta::days(1), TimeDelta::days(30));

#[derive(Debug, PartialEq)]
struct Left {
    changes: usize,
    commits: BTreeSet<String>,
    touched: DateTime<Local>,
}

pub fn collect() -> News {
    // Every worktree of every repo, with the folder of the repo it belongs to.
    let mut worktrees = BTreeMap::new();
    for repo in repos(&code_dir()?) {
        let listing = git(&repo, &["worktree", "list", "--porcelain"])?;
        let mut paths = listing
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "))
            .map(PathBuf::from);
        let Some(main) = paths.next() else { continue };
        for path in paths.chain([main.clone()]) {
            worktrees.insert(path, main.clone());
        }
    }

    let now = Local::now();
    let mut found: BTreeMap<PathBuf, Left> = BTreeMap::new();
    for (path, repo) in worktrees {
        // A worktree can be gone or broken, and that must not hide the others.
        let Ok(Some(left)) = left_in(&path) else {
            continue;
        };
        let age = now - left.touched;
        if age < UNTOUCHED.0 || age > UNTOUCHED.1 {
            continue;
        }
        match found.get_mut(&repo) {
            Some(all) => {
                all.changes += left.changes;
                all.commits.extend(left.commits);
                all.touched = all.touched.max(left.touched);
            }
            None => {
                found.insert(repo, left);
            }
        }
    }
    Ok(item(&found, now).into_iter().collect())
}

fn git(path: &Path, arguments: &[&str]) -> anyhow::Result<String> {
    let path = path.to_string_lossy();
    // Without the optional locks, `status` would rewrite the index.
    let start = ["git", "--no-optional-locks", "-C", &path];
    run(&[&start[..], arguments].concat())
}

fn left_in(path: &Path) -> anyhow::Result<Option<Left>> {
    let status = git(path, &["status", "--porcelain", "-z"])?;
    let changed = changed_files(&status);
    let mut times: Vec<DateTime<Local>> = changed
        .iter()
        // A deleted file has no time of its own, but the folder it was in does.
        .filter_map(|file| {
            path.join(file)
                .ancestors()
                .find_map(|at| fs::symlink_metadata(at).ok())
        })
        .filter_map(|found| found.modified().ok())
        .map(DateTime::from)
        .collect();

    let mut commits = BTreeSet::new();
    // With nowhere to push to, or with the branch already merged and deleted, nothing is missing.
    let branch = git(path, &["rev-parse", "--symbolic-full-name", "HEAD"])?;
    let track = git(
        path,
        &["for-each-ref", "--format=%(upstream:track)", branch.trim()],
    )?;
    if !git(path, &["remote"])?.is_empty() && track.trim() != "[gone]" {
        let log = git(
            path,
            &["log", "--format=%H %cI", "HEAD", "--not", "--remotes"],
        )?;
        for (hash, when) in log.lines().filter_map(|line| line.split_once(' ')) {
            commits.insert(hash.to_string());
            times.push(super::parse_time(when)?);
        }
    }

    Ok(times.into_iter().max().map(|touched| Left {
        changes: changed.len(),
        commits,
        touched,
    }))
}

/// The paths in `git status --porcelain -z`. A rename is followed by the old name.
fn changed_files(status: &str) -> Vec<&str> {
    let mut entries = status.split('\0').filter(|entry| !entry.is_empty());
    let mut files = vec![];
    while let Some(entry) = entries.next() {
        let Some((code, file)) = entry.split_at_checked(3) else {
            continue;
        };
        if code.contains(['R', 'C']) {
            entries.next();
        }
        files.push(file);
    }
    files
}

/// One piece of news for all of it, which opens a T3 Code draft to go through it.
fn item(found: &BTreeMap<PathBuf, Left>, now: DateTime<Local>) -> Option<Item> {
    if found.is_empty() {
        return None;
    }
    let names: Vec<_> = found
        .keys()
        .map(|repo| repo.file_name().unwrap_or_default().to_string_lossy())
        .collect();
    let shown = names[..names.len().min(3)].join(", ");
    let more = match names.len().saturating_sub(3) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    let words = format!(
        "Unfinished work in {}: {shown}{more}",
        plural(names.len() as i64, "repo")
    );
    // The same news until the list of repos changes, so a snooze holds.
    let id = format!("work:{}", names.join(","));
    Some(Item::new(
        id,
        Level::Info,
        words,
        t3_draft(&prompt(found, now)),
    ))
}

fn prompt(found: &BTreeMap<PathBuf, Left>, now: DateTime<Local>) -> String {
    let repos: Vec<_> = found
        .iter()
        .map(|(repo, left)| {
            let what = [
                (left.changes, "uncommitted change"),
                (left.commits.len(), "unpushed commit"),
            ]
            .iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, word)| plural(*count as i64, word))
            .collect::<Vec<_>>()
            .join(" and ");
            let days = plural((now - left.touched).num_days(), "day");
            format!("- {}: {what}, untouched for {days}", repo.display())
        })
        .collect();
    format!(
        "There is unfinished work on TODO-your-server:\n\n{}\n\nReport one line for each saying what the changes of each repo are, looking in its worktrees too. Number them and propose whether to merge or discard each. Do not merge or discard anything until I answer.",
        repos.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_is_one_change() {
        let status = " M a.rs\0R  new.rs\0old.rs\0?? notes/\0";
        assert_eq!(changed_files(status), ["a.rs", "new.rs", "notes/"]);
    }

    #[test]
    fn one_piece_of_news_with_a_prompt() {
        let now = Local::now();
        let left = |changes, commits: &[&str]| Left {
            changes,
            commits: commits.iter().map(ToString::to_string).collect(),
            touched: now - TimeDelta::days(3),
        };
        let mut found = BTreeMap::new();
        assert!(item(&found, now).is_none());
        for name in ["a", "b", "c", "d"] {
            found.insert(PathBuf::from(format!("/code/{name}")), left(2, &["x"]));
        }
        let news = item(&found, now).unwrap();
        assert_eq!(news.text, "Unfinished work in 4 repos: a, b, c and 1 more");
        assert_eq!(news.id, "work:a,b,c,d");
        assert!(news.url.starts_with("t3code://new?prompt=There%20is%20"));
        assert!(prompt(&found, now).contains(
            "- /code/a: 2 uncommitted changes and 1 unpushed commit, untouched for 3 days\n"
        ));
    }
}
