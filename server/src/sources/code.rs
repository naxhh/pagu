//! Forgejo and GitHub.

use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use chrono::{Local, TimeDelta};
use regex::Regex;
use serde_json::Value;

use super::{INFRA, Item, Level, News, parse_time, regex, run, run_json, text};

const FORGEJO: &str = "https://TODO-your-forgejo-domain";

fn fj(command: &[&str]) -> Result<String> {
    // It works out the host from the current repo, and this does not run inside one.
    run(&[&["fj"], command, &["-H", "TODO-your-forgejo-domain"]].concat())
}

fn short(repo: &str) -> &str {
    repo.trim_start_matches("TODO-your-user/")
}

struct Task<'a> {
    number: &'a str,
    state: &'a str,
    job: &'a str,
    event: &'a str,
    title: &'a str,
}

/// Newest first, like `fj` lists them.
fn parse_tasks(listing: &str) -> Vec<Task<'_>> {
    regex(r"(?m)^#(\d+) \(\w+\) (\w+) (.+?) \S+ \((\w+)\): (.*)$")
        .captures_iter(listing)
        .map(|found| {
            let (_, [number, state, job, event, title]) = found.extract();
            Task {
                number,
                state,
                job,
                event,
                title,
            }
        })
        .collect()
}

/// Repo, run number and job.
type Job = (String, String, String);

#[derive(Default)]
pub struct Ci {
    running: BTreeMap<Job, Instant>,
    /// The newest run of each repo, and when that last changed.
    newest: BTreeMap<String, String>,
    changed_at: Option<Instant>,
}

impl Ci {
    pub fn collect(&mut self) -> News {
        let mut news = vec![];
        let mut listings = vec![];
        for found in regex(r"(?m)^- (\S+/\S+)$").captures_iter(&fj(&["user", "repos"])?) {
            let repo = found[1].to_string();
            let tasks = fj(&["actions", "tasks", "-r", &repo])?;
            news.extend(ci_news(&repo, &tasks));
            news.extend(pull_news(
                &repo,
                &fj(&["pr", "search", "-r", &repo, "--state", "open"])?,
            ));
            listings.push((repo, tasks));
        }
        news.extend(self.stuck_news(&listings, Instant::now()));
        Ok(news)
    }

    /// Forgejo does not list a job until a runner takes it, so a stuck queue only shows as silence.
    ///
    /// deploy-action has a job every hour, so two hours without a new one anywhere is too long.
    fn stuck_news(&mut self, listings: &[(String, String)], now: Instant) -> Vec<Item> {
        let mut running = BTreeMap::new();
        let mut newest = BTreeMap::new();
        for (repo, listing) in listings {
            let tasks = parse_tasks(listing);
            if let Some(task) = tasks.first() {
                newest.insert(repo.clone(), task.number.to_string());
            }
            for task in tasks
                .iter()
                .filter(|task| ["running", "waiting", "blocked"].contains(&task.state))
            {
                let job = (repo.clone(), task.number.to_string(), task.job.to_string());
                let started = self.running.get(&job).copied().unwrap_or(now);
                running.insert(job, started);
            }
        }
        self.running = running;
        if self.newest != newest {
            self.newest = newest;
            self.changed_at = Some(now);
        }

        let mut news = vec![];
        for ((repo, number, job), started) in &self.running {
            if now - *started > Duration::from_secs(30 * 60) {
                let words = format!(
                    "“{job}” on {} has been running for over 30 minutes",
                    short(repo)
                );
                news.push(Item::new(
                    format!("stuck:{repo}:{number}:{job}"),
                    Level::Alert,
                    words,
                    run_url(repo, number),
                ));
            }
        }
        let quiet = self
            .changed_at
            .is_some_and(|at| now - at > Duration::from_secs(135 * 60));
        if self.running.is_empty() && quiet {
            let words = "No CI job has started for over two hours, so the queue may be stuck";
            // With the last run in it, so the next time it happens is news again.
            let last = self
                .newest
                .get("TODO-your-user/deploy-action")
                .map_or("", String::as_str);
            news.push(Item::new(
                format!("queue-stuck:{last}"),
                Level::Alert,
                words,
                format!("{FORGEJO}/TODO-your-user/deploy-action/actions"),
            ));
        }
        news
    }
}

fn run_url(repo: &str, number: &str) -> String {
    format!("{FORGEJO}/{repo}/actions/runs/{number}")
}

/// Only the latest result of each job counts: a failure that was fixed later is old news.
fn ci_news(repo: &str, listing: &str) -> Vec<Item> {
    let mut news = vec![];
    let mut seen = HashSet::new();
    for Task {
        number,
        state,
        job,
        event,
        title,
    } in parse_tasks(listing)
    {
        if ["skipped", "cancelled"].contains(&state) || !seen.insert(job) || state != "failure" {
            continue;
        }
        let words = match event {
            "schedule" => format!("The scheduled run failed on {}, at “{job}”", short(repo)),
            _ => format!("CI failed on {}, at “{job}”: {title}", short(repo)),
        };
        news.push(Item::new(
            format!("ci:{repo}:{number}:{job}"),
            Level::Ask,
            words,
            run_url(repo, number),
        ));
    }
    news
}

fn pull_news(repo: &str, listing: &str) -> Vec<Item> {
    let upgrade: Regex = regex(r"(?i)\bdeps\b|\b(upgrade|update|bump)\b");
    let mut news = vec![];
    for found in regex(r"(?m)^#(\d+): (.*) \(by \S+\)$").captures_iter(listing) {
        let (_, [number, title]) = found.extract();
        if repo == "TODO-your-user/infra" && upgrade.is_match(title) {
            let title = title.trim_start_matches("chore(deps): ");
            let url = format!("{INFRA}/pulls/{number}");
            let prompt = format!(
                "An upgrade PR on infra waits for my review: {title}\n{url}\n\nGive me its changelog: what changes between the two versions, breaking changes and anything I have to do. Say whether it is safe to merge. Do not merge until I answer.\n\nStart from the infra repo on TODO-your-server ({INFRA})."
            );
            let words = format!("An upgrade waits for your review: {title}");
            news.push(
                Item::new(format!("upgrade:{number}"), Level::Ask, words, url).with_draft(&prompt),
            );
        } else {
            news.push(Item::new(
                format!("pull:{repo}:{number}"),
                Level::Info,
                format!("A PR is open on {}: {title}", short(repo)),
                format!("{FORGEJO}/{repo}/pulls/{number}"),
            ));
        }
    }
    news
}

pub fn github() -> News {
    github_news(&run_json(&[
        "gh",
        "api",
        "--method",
        "GET",
        "notifications?per_page=30",
    ])?)
}

fn github_news(notifications: &Value) -> News {
    let mut news = vec![];
    for entry in notifications
        .as_array()
        .context("no list of notifications")?
    {
        let (level, reason) = match text(entry, "reason") {
            "review_requested" => (Level::Ask, "wants your review"),
            "mention" => (Level::Info, "mentions you"),
            "comment" => (Level::Info, "has a new reply"),
            "author" => (Level::Info, "has news on something you opened"),
            "assign" => (Level::Info, "was assigned to you"),
            "ci_activity" => (Level::Info, "has CI news"),
            _ => continue,
        };
        let updated_at = text(entry, "updated_at");
        if Local::now() - parse_time(updated_at)? > TimeDelta::days(3) {
            continue;
        }
        let words = format!(
            "{} {reason}: {}",
            text(&entry["repository"], "name"),
            text(&entry["subject"], "title")
        );
        let kind = match text(&entry["subject"], "type") {
            "PullRequest" => "github-pr",
            _ => "github",
        };
        news.push(Item::new(
            format!("{kind}:{}:{updated_at}", text(entry, "id")),
            level,
            words,
            github_url(entry),
        ));
    }
    Ok(news)
}

fn github_url(entry: &Value) -> String {
    let path = text(&entry["subject"], "url")
        .trim_start_matches("https://api.github.com/repos/")
        .replace("/pulls/", "/pull/");
    if !path.is_empty()
        && path.starts_with(text(&entry["repository"], "full_name"))
        && !path.contains("/commits/")
    {
        return format!("https://github.com/{path}");
    }
    "https://github.com/notifications".into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use serde_json::json;

    #[test]
    fn only_the_latest_result_of_a_job_counts() {
        let tasks = "4 tasks\n\
            #33 (9d5efec371) success test 29s (push): Fix\n\
            #28 (f92b9b681c) skipped deploy 0s (push): Broken\n\
            #28 (f92b9b681c) failure test 55s (push): Broken\n\
            #27 (f92b9b681c) failure deploy 1m3s (push): Also broken\n";
        let news = ci_news("TODO-your-user/blog", tasks);
        assert_eq!(
            texts(&news),
            ["CI failed on blog, at “deploy”: Also broken"]
        );
        assert_eq!(
            news[0].url,
            "https://TODO-your-forgejo-domain/TODO-your-user/blog/actions/runs/27"
        );
    }

    #[test]
    fn a_job_is_stuck_after_half_an_hour() {
        let listings = [(
            "TODO-your-user/ops".to_string(),
            "#4 (9d5efec371) running test 0s (push): Fix\n".to_string(),
        )];
        let mut ci = Ci::default();
        let start = Instant::now();
        assert!(ci.stuck_news(&listings, start).is_empty());
        let news = ci.stuck_news(&listings, start + Duration::from_secs(2000));
        assert_eq!(
            texts(&news),
            ["“test” on ops has been running for over 30 minutes"]
        );
    }

    #[test]
    fn silence_means_a_stuck_queue() {
        let listing = |number| {
            [(
                "TODO-your-user/ops".to_string(),
                format!("#{number} (9d5efec371) success test 9s (push): Fix\n"),
            )]
        };
        let mut ci = Ci::default();
        let start = Instant::now();
        let hours = |hours: u64| start + Duration::from_secs(hours * 3600);
        assert!(ci.stuck_news(&listing(1), start).is_empty());
        assert!(ci.stuck_news(&listing(1), hours(2)).is_empty());
        assert_eq!(ci.stuck_news(&listing(1), hours(3))[0].level, Level::Alert);
        assert!(ci.stuck_news(&listing(2), hours(4)).is_empty());
    }

    #[test]
    fn infra_upgrades_wait_for_you() {
        let listing = "#45: chore(deps): update docker images (review) (by TODO-your-user)\n#61: proxy: expose ants publicly (by TODO-your-user)\n";
        assert_eq!(
            texts(&pull_news("TODO-your-user/infra", listing)),
            [
                "An upgrade waits for your review: update docker images (review)",
                "A PR is open on infra: proxy: expose ants publicly"
            ]
        );
        assert_eq!(
            pull_news("TODO-your-user/ops", listing)[1].id,
            "pull:TODO-your-user/ops:61"
        );
    }

    #[test]
    fn github_links_open_the_page_and_old_news_is_left_out() {
        let entry = |days| {
            json!({
                "id": "1", "reason": "review_requested", "updated_at": (Local::now() - TimeDelta::days(days)).to_rfc3339(),
                "repository": {"name": "t3code", "full_name": "pingdotgg/t3code"},
                "subject": {"title": "Fix", "url": "https://api.github.com/repos/pingdotgg/t3code/pulls/7"},
            })
        };
        let news = github_news(&json!([entry(0), entry(5)])).unwrap();
        assert_eq!(texts(&news), ["t3code wants your review: Fix"]);
        assert_eq!(news[0].url, "https://github.com/pingdotgg/t3code/pull/7");
    }
}
