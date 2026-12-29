//! Docker stacks: serious trouble in their logs, and whether they still match git.

use std::collections::HashSet;

use anyhow::Context;
use serde_json::Value;

use super::{Item, Level, News, PORTAINER, code_dir, logs, regex, run, run_json, text};

/// Compares with `main` on Forgejo, not with whatever is checked out, in a copy that is thrown
/// away. `ops` fails when something differs, and still lists it.
const DIFF: &str = r#"set -e
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
git -C "$1" fetch --quiet origin main
git -C "$1" archive origin/main stacks | tar -x -C "$dir"
cd "$dir"
ops --json stacks diff || true"#;

const TROUBLE: [(&str, &str); 5] = [
    (
        "ran out of disk space",
        r"(?i)no space left on device|disk quota exceeded",
    ),
    (
        "ran out of memory",
        r"(?i)\bout of memory\b|oom-?kill|heap out of memory|cannot allocate memory",
    ),
    (
        "has a damaged database",
        r"(?i)database disk image is malformed|database corruption",
    ),
    ("has an expired certificate", r"(?i)certificate has expired"),
    (
        "has a full connection pool",
        r"(?i)too many connections|remaining connection slots",
    ),
];

pub fn collect() -> News {
    let mut news = vec![];
    let stacks = run_json(&["ops", "--json", "stacks", "list"])?;
    for stack in stacks.as_array().context("no list of stacks")? {
        let (name, endpoint, status) = (
            text(stack, "stack"),
            text(stack, "endpoint"),
            text(stack, "status"),
        );
        if status != "active" {
            let words = format!("The {name} stack is {status} on {endpoint}");
            news.push(Item::new(
                format!("stack:{endpoint}:{name}"),
                Level::Ask,
                words,
                PORTAINER,
            ));
        }
        news.extend(log_news(
            name,
            &run(&["ops", "logs", name, "--since", "30m"])?,
        ));
    }
    Ok(news)
}

/// What differed the last time. A merge takes a while to be deployed, so once is not news.
#[derive(Default)]
pub struct Drift {
    seen: HashSet<String>,
}

impl Drift {
    pub fn collect(&mut self) -> News {
        let infra = code_dir()?.join("TODO-your-user/infra");
        let rows = run_json(&["sh", "-c", DIFF, "sh", &infra.to_string_lossy()])?;
        self.update(&rows)
    }

    fn update(&mut self, rows: &Value) -> News {
        let mut seen = HashSet::new();
        let mut news = vec![];
        for row in rows.as_array().context("no list of differences")? {
            let (stack, endpoint, status) = (
                text(row, "stack"),
                text(row, "endpoint"),
                text(row, "status"),
            );
            let words = match status {
                "ok" => continue,
                "drift" => format!("The {stack} stack on {endpoint} is not what git says"),
                "missing" => format!("The {stack} stack is in git but not on {endpoint}"),
                "orphan" => format!("The {stack} stack is on {endpoint} but no longer in git"),
                _ => format!("ops cannot compare {stack} on {endpoint} with git: {status}"),
            };
            let id = format!("drift:{endpoint}/{stack}:{status}");
            if self.seen.contains(&id) {
                news.push(Item::new(id.clone(), Level::Alert, words, PORTAINER));
            }
            seen.insert(id);
        }
        self.seen = seen;
        Ok(news)
    }
}

fn log_news(stack: &str, log: &str) -> Vec<Item> {
    let found = TROUBLE
        .iter()
        .filter(|(_, pattern)| regex(pattern).is_match(log));
    found
        .map(|(trouble, pattern)| {
            Item::new(
                format!("log:{stack}:{trouble}"),
                Level::Alert,
                format!("{stack} {trouble}, says its log"),
                logs::link(&[("compose_project", stack)], pattern, 1),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use serde_json::json;

    #[test]
    fn a_difference_is_news_the_second_time() {
        let rows = json!([
            {"endpoint": "media", "stack": "arr", "status": "drift"},
            {"endpoint": "media", "stack": "birds", "status": "ok"},
        ]);
        let mut drift = Drift::default();
        assert!(drift.update(&rows).unwrap().is_empty());
        let news = drift.update(&rows).unwrap();
        assert_eq!(
            texts(&news),
            ["The arr stack on media is not what git says"]
        );
        assert_eq!(news[0].level, Level::Alert);
    }

    #[test]
    fn never_repeats_the_log_line() {
        let news = log_news(
            "books",
            "GET /x?apikey=hunter2 failed: no space left on device",
        );
        assert_eq!(news.len(), 1);
        assert_eq!(news[0].text, "books ran out of disk space, says its log");
        assert!(!format!("{news:?}").contains("hunter2"));
    }
}
