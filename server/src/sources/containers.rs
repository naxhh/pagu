//! Containers that keep failing: they restart, or their log shows a crash or the same error all the time.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use anyhow::{Context, Result};
use regex::Regex;
use serde_json::Value;

use super::servers::{Rows, get, metric};
use super::{Item, Level, News, list, logs, regex, run, run_json, text};

/// How far back to look, in minutes. Each one includes the ones before.
const QUARTER_HOUR: usize = 0;
const HALF_HOUR: usize = 1;
const HOUR: usize = 2;
const TWO_HOURS: usize = 3;
const SIX_HOURS: usize = 7;
const WINDOWS: [u32; 8] = [15, 30, 60, 120, 180, 240, 300, 360];

/// `ops logs` gives only this many lines, the newest ones.
const MOST_LINES: usize = 200;

pub fn collect() -> News {
    let stacks = run_json(&["ops", "--json", "stacks", "list", "--mounts"])?;
    let mut news = vec![];
    // The same container can run on two hosts, and `ops logs` mixes their logs.
    let mut hosts: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for stack in stacks.as_array().context("no list of stacks")? {
        let endpoint = text(stack, "endpoint");
        for container in list(stack, "containers") {
            let name = text(container, "name");
            hosts
                .entry((text(stack, "stack"), name))
                .or_default()
                .push(endpoint);
            if let Some(trouble) = state_trouble(container) {
                news.push(trouble_item(text(stack, "stack"), name, endpoint, trouble));
            }
        }
    }
    // cAdvisor does not see containers that stopped, so the ones above cannot come from here.
    let restarts = metric(
        r#"max by (host, name, container_label_com_docker_compose_project) (changes(container_start_time_seconds{name!=""}[1h])) > 3"#,
    )?;
    for item in restart_news(&restarts) {
        if !news.iter().any(|known| known.id == item.id) {
            news.push(item);
        }
    }
    for ((stack, container), endpoints) in hosts {
        let filter = format!("container={container}");
        let read = |minutes: u32| {
            run(&[
                "ops",
                "logs",
                stack,
                "--since",
                &format!("{minutes}m"),
                "--filter",
                &filter,
            ])
        };
        let windows = WINDOWS.map(read).into_iter().collect::<Result<Vec<_>>>()?;
        if let Some(trouble) = log_trouble(&windows) {
            let words = format!(
                "{} on {} {trouble}",
                short(stack, container),
                endpoints.join(" and ")
            );
            let url = logs::link(
                &[("compose_project", stack), ("container", container)],
                logs::ERRORS,
                6,
            );
            news.push(Item::new(
                format!("failing:{stack}:{container}"),
                Level::Alert,
                words,
                url,
            ));
        }
    }
    Ok(news)
}

/// Compose names containers `stack-service-1`.
fn short<'a>(stack: &'a str, container: &'a str) -> &'a str {
    let name = container
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .trim_end_matches('-');
    let service = name
        .strip_prefix(stack)
        .map_or(name, |rest| rest.trim_start_matches('-'));
    if service.is_empty() { stack } else { service }
}

/// The item for a container that is in trouble, from either the stack list or the metrics.
fn trouble_item(stack: &str, name: &str, endpoint: &str, trouble: &str) -> Item {
    let words = format!("{} on {endpoint} {trouble}", short(stack, name));
    let labels = [("compose_project", stack), ("container", name)];
    // Everything it said, because the reason for a restart can be any line.
    let url = logs::link(&labels, "", 6);
    Item::new(
        format!("container:{endpoint}:{name}"),
        Level::Alert,
        words,
        url,
    )
}

/// Containers that started more than 3 times in the last hour. A container with no compose
/// project is its own stack.
fn restart_news(restarts: &Rows) -> Vec<Item> {
    restarts
        .iter()
        .map(|(labels, _)| {
            let name = get(labels, "name");
            let stack = labels
                .get("container_label_com_docker_compose_project")
                .map_or(name, String::as_str);
            trouble_item(stack, name, get(labels, "host"), "keeps restarting")
        })
        .collect()
}

/// An older `ops` does not say the state, and then there is no trouble to see.
fn state_trouble(container: &Value) -> Option<&'static str> {
    let status = text(container, "status");
    match text(container, "state") {
        "restarting" => Some("keeps restarting"),
        // 137 and 143 are what a normal stop leaves.
        "exited" | "dead" if !regex(r"\((0|137|143)\)").is_match(status) => {
            Some("stopped with an error")
        }
        _ if status.contains("(unhealthy)") => Some("is unhealthy"),
        _ => None,
    }
}

/// `logs` has one log for each of the `WINDOWS`.
fn log_trouble(logs: &[String]) -> Option<String> {
    let crash = regex(
        r"(?m)panicked at|(?i:segmentation fault)|core dumped|(?i:uncaught ?exception|unhandled ?(?:promise ?rejection|exception|rejection))|^panic: |^fatal error: ",
    );
    if let Some(reason) = last_line(&logs[HALF_HOUR], |line| crash.is_match(line)) {
        return Some(format!("just crashed: {reason}"));
    }
    let errors: Vec<_> = logs.iter().map(|log| repeated_errors(log)).collect();
    let count = |window: usize, error: &String| errors[window].get(error).copied().unwrap_or(0);

    let lines = logs[HOUR]
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    // A restart, of it or of something it needs, can log one error a hundred times in seconds. It
    // keeps failing if it still does and already did half an hour ago, which a full log cannot say.
    let is_full = logs[HALF_HOUR].lines().count() >= MOST_LINES;
    let nothing_else = |error: &String| {
        let times = count(HOUR, error);
        let lasts = count(QUARTER_HOUR, error) > 0 && (is_full || times > count(HALF_HOUR, error));
        times >= 5 && times * 2 >= lines && lasts
    };
    let every_hour = |error: &String| {
        let hours = (HOUR..WINDOWS.len()).filter(|&hour| {
            let before = if hour == HOUR {
                0
            } else {
                count(hour - 1, error)
            };
            count(hour, error) > before
        });
        // An error that came every 10 minutes or more, and not in the last half hour, is fixed.
        let is_fixed = count(SIX_HOURS, error) >= 36 && count(HALF_HOUR, error) == 0;
        hours.count() >= 4 && count(TWO_HOURS, error) > 0 && !is_fixed
    };
    let failing = errors.last()?.keys().chain(errors[HOUR].keys());
    let failing = failing.filter(|error| nothing_else(error) || every_hour(error));
    let error =
        failing.max_by_key(|error| (count(HOUR, error), count(SIX_HOURS, error), *error))?;
    let reason = last_line(&logs[SIX_HOURS], |line| {
        error_in(line).as_ref() == Some(error)
    })?;
    Some(format!("keeps failing: {reason}"))
}

/// What the last line like this says.
fn last_line(log: &str, is_it: impl Fn(&str) -> bool) -> Option<String> {
    let lines: Vec<_> = log.lines().collect();
    let last = lines.iter().rposition(|line| is_it(line))?;
    Some(logs::explain(lines[last], &lines[last + 1..]))
}

fn repeated_errors(log: &str) -> HashMap<String, usize> {
    let mut errors = HashMap::new();
    for error in log.lines().filter_map(error_in) {
        *errors.entry(error).or_insert(0) += 1;
    }
    errors
}

/// The error in a line, without the numbers and ids that change every time.
fn error_in(line: &str) -> Option<String> {
    static PATTERNS: LazyLock<[Regex; 4]> = LazyLock::new(|| {
        [
            regex(r"\x1b\[[0-9;]*m"),
            regex(
                r#"(?i:level=(?:error|fatal|critical))|(?i:"level":\s*"?(?:error|fatal|50|60)\b)|(?i:\[(?:error|err|fatal|ftl|crit|critical)\])|\b(?:ERROR|FATAL|CRITICAL|ERR|FTL)\b|^(?:\S+ )?(?i:error):"#,
            ),
            regex(
                r"level=(?:info|warn|debug)|\b(?:INFO|WARN|WARNING|DEBUG|WRN|INF)\b|(?i:\[(?:info|warn|warning|debug)\])",
            ),
            regex(r"\b[0-9a-f]{8,}\b|\d+"),
        ]
    });
    let [colour, error, harmless, changing] = &*PATTERNS;
    let line = colour.replace_all(line, "");
    (error.is_match(&line) && !harmless.is_match(&line))
        .then(|| changing.replace_all(&line, "#").into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::servers::parse_metric;
    use crate::sources::texts;
    use serde_json::json;

    /// The logs of each window, for lines with how many minutes ago they were written.
    fn logs(lines: &[(u32, &str)]) -> Vec<String> {
        let window = |minutes: u32| {
            lines
                .iter()
                .filter(|(ago, _)| *ago < minutes)
                .map(|(_, line)| format!("{line}\n"))
                .collect()
        };
        WINDOWS.map(window).to_vec()
    }

    #[test]
    fn the_same_error_and_nothing_else() {
        let error = "2026-12-27T10:42:17Z error: no route with _id = \"6ade6d31765f62669a82feb5\"";
        let failing: Vec<_> = (0..12).map(|run| (run * 5, error)).collect();
        assert_eq!(
            log_trouble(&logs(&failing)).as_deref(),
            Some("keeps failing: no route with _id = \"…\"")
        );
        // Fixed half an hour ago, after failing all day.
        let fixed: Vec<_> = (0..72)
            .map(|run| (run * 5, if run < 6 { "unchanged" } else { error }))
            .collect();
        assert_eq!(log_trouble(&logs(&fixed)), None);
        let still: Vec<_> = (0..72).map(|run| (run * 5, error)).collect();
        assert!(log_trouble(&logs(&still)).is_some());
        let busy: Vec<_> = (0..200)
            .map(|run| (run / 4, if run % 20 == 0 { error } else { "GET /" }))
            .collect();
        assert_eq!(log_trouble(&logs(&busy)), None);
    }

    #[test]
    fn a_burst_is_not_failing() {
        // What Bazarr logs while Sonarr restarts.
        let error = "ERROR (utils:122) - BAZARR Error trying to get episodes from Sonarr.";
        for ago in [0, 12, 25, 45] {
            let burst = [(ago, error); 100];
            assert_eq!(log_trouble(&logs(&burst)), None, "{ago} minutes ago");
        }
        // So many lines that the older ones are not read.
        assert!(log_trouble(&logs(&[(0, error); MOST_LINES])).is_some());
    }

    #[test]
    fn a_job_that_fails_every_hour() {
        let line = |hour: u32| {
            [
                (hour * 60 + 40, "[error] [jobs] Job failed {"),
                (hour * 60 + 39, "  reason: 'qBittorrent is closed'"),
            ]
        };
        let failing: Vec<_> = (0..6).flat_map(line).collect();
        assert_eq!(
            log_trouble(&logs(&failing)).as_deref(),
            Some("keeps failing: qBittorrent is closed")
        );
        assert_eq!(log_trouble(&logs(&failing[..6])), None);
        let warnings: Vec<_> = (0..6)
            .map(|hour| (hour * 60 + 5, "INFO api: error 403 Forbidden"))
            .collect();
        assert_eq!(log_trouble(&logs(&warnings)), None);
    }

    #[test]
    fn a_crash_is_told_once_it_happens() {
        assert_eq!(
            log_trouble(&logs(&[(5, "thread 'main' panicked at src/main.rs:3:5:")])).as_deref(),
            Some("just crashed: thread 'main' panicked at src/main.rs:3:5:")
        );
        assert_eq!(
            log_trouble(&logs(&[(50, "thread 'main' panicked at src/main.rs:3:5:")])),
            None
        );
        assert_eq!(log_trouble(&logs(&[])), None);
    }

    #[test]
    fn the_state_of_the_container() {
        let trouble =
            |state: &str, status: &str| state_trouble(&json!({"state": state, "status": status}));
        assert_eq!(
            trouble("restarting", "Restarting (1) 5 seconds ago"),
            Some("keeps restarting")
        );
        assert_eq!(
            trouble("exited", "Exited (1) 2 hours ago"),
            Some("stopped with an error")
        );
        assert_eq!(trouble("exited", "Exited (143) 2 hours ago"), None);
        assert_eq!(
            trouble("running", "Up 2 hours (unhealthy)"),
            Some("is unhealthy")
        );
        assert_eq!(trouble("running", "Up 20 seconds"), None);
        assert_eq!(state_trouble(&json!({"name": "x"})), None);
    }

    #[test]
    fn a_container_that_keeps_starting() {
        let rows = parse_metric(
            "{container_label_com_docker_compose_service=hoarder-web,container_label_com_docker_compose_project=hoarder,host=media,name=hoarder-web-1} 5\n{name=portainer,host=media} 4\n",
        );
        let news = restart_news(&rows);
        assert_eq!(
            texts(&news),
            [
                "web on media keeps restarting",
                "portainer on media keeps restarting"
            ]
        );
        assert_eq!(news[0].id, "container:media:hoarder-web-1");
        assert_eq!(news[0].level, Level::Alert);
        assert!(news[0].url.contains("compose_project"));
    }

    #[test]
    fn short_names() {
        assert_eq!(short("blog", "blog-blog-1"), "blog");
        assert_eq!(short("hoarder", "hoarder-meilisearch-1"), "meilisearch");
        assert_eq!(short("music", "aurral"), "aurral");
        assert_eq!(short("lima", "lima"), "lima");
    }
}
