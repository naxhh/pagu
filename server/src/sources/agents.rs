//! T3 threads on this machine, and how much of the plan they have used.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use chrono::{Local, TimeDelta};
use serde_json::Value;

use super::{Item, Level, News, code_dir, env, list, parse_time, run_json, text};

/// T3 cannot list its projects, but any folder inside one answers with that project's threads.
///
/// Every call starts Node, so all the repos are asked only every 10 minutes. In between, only
/// the ones with an open thread are.
#[derive(Default)]
pub struct Agents {
    known: BTreeMap<PathBuf, Vec<Value>>,
    scanned_at: Option<Instant>,
}

impl Agents {
    pub fn collect(&mut self) -> News {
        let full = self
            .scanned_at
            .is_none_or(|at| at.elapsed() > Duration::from_secs(600));
        let paths = if full {
            let code = code_dir()?;
            let mut paths = vec![
                code.clone(),
                PathBuf::from(env("HOME")?).join(".t3/scratch"),
            ];
            paths.extend(repos(&code));
            paths
        } else {
            let open = self
                .known
                .iter()
                .filter(|(_, threads)| threads.iter().any(is_open));
            open.map(|(path, _)| path.clone()).collect()
        };

        let mut found = BTreeMap::new();
        let mut shown = HashSet::new();
        for path in paths {
            let mut threads = threads_in(&path)?;
            // Repos without a project of their own repeat the threads of `~/code`.
            threads.retain(|thread| shown.insert(text(thread, "threadId").to_string()));
            found.insert(path, threads);
        }
        if full {
            self.known = found;
            self.scanned_at = Some(Instant::now());
        } else {
            self.known.extend(found);
        }
        agent_news(self.known.values().flatten())
    }
}

/// Git repos one or two folders deep.
pub fn repos(code: &Path) -> Vec<PathBuf> {
    let folders = |path: &Path| -> Vec<PathBuf> {
        fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect()
    };
    let first = folders(code);
    let second: Vec<_> = first.iter().flat_map(|path| folders(path)).collect();
    let mut repos: Vec<_> = first
        .into_iter()
        .chain(second)
        .filter(|path| path.join(".git").exists())
        .collect();
    repos.sort();
    repos
}

fn threads_in(path: &Path) -> Result<Vec<Value>> {
    let threads = run_json(&[
        "t3",
        "thread",
        "list",
        "--project",
        &path.to_string_lossy(),
        "--json",
    ])?;
    threads
        .as_array()
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("no list of threads"))
}

fn is_open(thread: &Value) -> bool {
    thread["settled"] != true
        && thread["snoozed"] != true
        && thread["relationshipToParent"] != "subagent"
}

fn agent_news<'a>(threads: impl Iterator<Item = &'a Value>) -> News {
    let mut news = vec![];
    for thread in threads.filter(|thread| is_open(thread)) {
        let title = text(thread, "title");
        let recent = Local::now() - parse_time(text(thread, "updatedAt"))? < TimeDelta::days(1);
        let (kind, words) = match text(thread, "status") {
            _ if thread["waitingForInput"] == true => {
                ("asks", format!("An agent has a question in “{title}”"))
            }
            "failed" if recent => (
                "failed",
                format!("An agent stopped with an error in “{title}”"),
            ),
            "completed" if recent => ("done", format!("An agent finished “{title}”")),
            _ => continue,
        };
        // A new run of the same thread is new news.
        let id = format!(
            "agent-{kind}:{}:{}",
            text(thread, "threadId"),
            text(thread, "latestRunId")
        );
        news.push(Item::new(id, Level::Ask, words, text(thread, "link")));
    }
    Ok(news)
}

pub fn limits() -> News {
    limit_news(&run_json(&["t3", "usage", "limits"])?)
}

fn limit_news(usage: &Value) -> News {
    let mut news = vec![];
    for account in list(usage, "accounts") {
        for window in list(&account["limits"], "windows") {
            let used = window["usedPercent"].as_f64().unwrap_or_default();
            if used < 80.0 {
                continue;
            }
            let resets_at = text(window, "resetsAt");
            let words = format!(
                "{} {} limit is {used:.0}% used, resets {}",
                text(account, "displayName"),
                text(window, "label").to_lowercase(),
                parse_time(resets_at)?.format("%a %H:%M"),
            );
            let id = format!(
                "limit:{}:{}:{resets_at}",
                text(account, "driver"),
                text(window, "id")
            );
            news.push(Item::new(id, Level::Info, words, ""));
        }
    }
    Ok(news)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use serde_json::json;

    fn thread(changes: Value) -> Value {
        let mut thread = json!({
            "threadId": "t1", "latestRunId": "r1", "title": "Fix it", "link": "https://app.t3.codes/t1",
            "relationshipToParent": null, "settled": false, "snoozed": false, "waitingForInput": false,
            "status": "completed", "updatedAt": Local::now().to_rfc3339(),
        });
        thread
            .as_object_mut()
            .unwrap()
            .extend(changes.as_object().unwrap().clone());
        thread
    }

    #[test]
    fn a_question_comes_before_finished() {
        let news = agent_news([thread(json!({"waitingForInput": true}))].iter()).unwrap();
        assert_eq!(texts(&news), ["An agent has a question in “Fix it”"]);
    }

    #[test]
    fn ignores_what_the_user_put_away() {
        let old = (Local::now() - TimeDelta::days(3)).to_rfc3339();
        let hidden = [
            json!({"settled": true}),
            json!({"snoozed": true}),
            json!({"relationshipToParent": "subagent"}),
            json!({"updatedAt": old}),
        ]
        .map(thread);
        assert!(agent_news(hidden.iter()).unwrap().is_empty());
    }

    #[test]
    fn a_new_run_is_new_news() {
        let news =
            agent_news([thread(json!({})), thread(json!({"latestRunId": "r2"}))].iter()).unwrap();
        assert_ne!(news[0].id, news[1].id);
    }

    #[test]
    fn only_limits_that_are_almost_used() {
        let window = |used| json!({"id": "w", "label": "Weekly", "usedPercent": used, "resetsAt": "2026-12-27T10:00:00Z"});
        let usage = json!({"accounts": [
            {"displayName": "Claude", "driver": "c", "limits": {"windows": [window(91), window(20)]}},
            {"displayName": "Other", "limits": null},
        ]});
        let news = limit_news(&usage).unwrap();
        assert_eq!(news.len(), 1);
        assert!(
            news[0]
                .text
                .starts_with("Claude weekly limit is 91% used, resets ")
        );
    }
}
