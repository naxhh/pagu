//! Links to the logs in Grafana, and log lines made safe to show.

use regex::Regex;
use serde_json::json;

use super::{GRAFANA, regex};

/// Lines with trouble, for the logs of a container.
pub const ERRORS: &str = "(?i)error|fail|fatal|panic|exception|critical";

/// The page of Grafana with the logs of these labels, only the lines that match the pattern.
pub fn link(labels: &[(&str, &str)], pattern: &str, hours: u32) -> String {
    let labels: Vec<_> = labels
        .iter()
        .map(|(name, value)| format!("{name}={}", json!(value)))
        .collect();
    let source = json!({"type": "loki", "uid": "loki"});
    let query = format!("{{{}}} |~ {}", labels.join(", "), json!(pattern));
    let panes = json!({"logs": {
        "datasource": "loki",
        "queries": [{"refId": "A", "datasource": source, "expr": query}],
        "range": {"from": format!("now-{hours}h"), "to": "now"},
    }});
    format!(
        "{GRAFANA}/explore?schemaVersion=1&orgId=1&panes={}",
        encode(&panes.to_string())
    )
}

fn encode(text: &str) -> String {
    let safe = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte);
    let encoded = text.bytes().map(|byte| {
        if safe(byte) {
            char::from(byte).to_string()
        } else {
            format!("%{byte:02X}")
        }
    });
    encoded.collect()
}

/// What a log line says, short and without its time, its level or anything that looks like a secret.
pub fn explain(line: &str, next_lines: &[&str]) -> String {
    let line = regex(r"\x1b\[[0-9;]*m").replace_all(line, "");
    // Objects are written over several lines, with the reason in one of them.
    let field = regex(r#"^\s*"?(?:reason|error|message|msg)"?: ['"](.+?)['"],?$"#);
    let inside = || {
        next_lines
            .iter()
            .take(10)
            .find_map(|line| Some(field.captures(line)?[1].to_string()))
    };
    let named = regex(r#"\b(?:msg|message)"?[=:]\s*"((?:[^"\\]|\\.)+)""#);
    let words = if let Some(reason) = line.trim_end().ends_with('{').then(inside).flatten() {
        reason
    } else if let Some(found) = named.captures(&line) {
        found[1].replace("\\\"", "\"")
    } else {
        let start = regex(
            r"(?i)^(?:\d[\dTZ\-/:.,+]*(?:\s|$)|\[[^\]]*\]|(?:error|err|fatal|critical)\b:?|\s+)+",
        );
        start.replace(&line, "").into_owned()
    };
    shorten(&hide_secrets(&words))
}

fn hide_secrets(words: &str) -> String {
    let rules: [(Regex, &str); 5] = [
        (regex(r"//[^/@\s]+@"), "//"),
        (regex(r#"\?[^\s"')]+"#), ""),
        // Before the next one, which only hides one word.
        (regex(r"(?i)\b(bearer|basic)\s+\S+"), "…"),
        (
            regex(
                r#"(?i)\b([\w-]*(?:key|token|passw(?:or)?d|secret|authorization|cookie|session))["']?\s*[=:]\s*\S+"#,
            ),
            "$1 …",
        ),
        // Keys and ids. Words are never this long.
        (regex(r"[A-Za-z0-9_+=-]{20,}"), "…"),
    ];
    rules
        .iter()
        .fold(words.to_string(), |words, (pattern, instead)| {
            pattern.replace_all(&words, *instead).into_owned()
        })
}

fn shorten(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= 110 {
        return words;
    }
    let start: String = words.chars().take(110).collect();
    format!(
        "{}…",
        start
            .rsplit_once(' ')
            .map_or(start.as_str(), |(start, _)| start)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_reason() {
        let block = [
            "  queue: 'maintenance',",
            "  attempt: 3,",
            "  reason: 'qBittorrent rejected the username or password',",
        ];
        assert_eq!(
            explain("[error] [jobs] Job failed {", &block),
            "qBittorrent rejected the username or password"
        );
        assert_eq!(explain("[error] [jobs] Job failed {", &[]), "Job failed {");
        assert_eq!(
            explain(
                "2026-12-27T10:42:17Z error: no route with _id = \"6ade6d31765f62669a82feb5\"",
                &[]
            ),
            "no route with _id = \"…\""
        );
        let alloy = r#"ts=2026-12-27T10:42:17.1Z level=error msg="Failed for container \"0123456789abcdef0123\"" component=x"#;
        assert_eq!(explain(alloy, &[]), "Failed for container \"…\"");
        assert!(explain(&"word ".repeat(80), &[]).ends_with("word…"));
    }

    #[test]
    fn hides_secrets() {
        for line in [
            "error: GET http://x/api?t=search&apikey=hunter2",
            "error: apikey=hunter2 is wrong",
            "error: {\"password\": \"hunter2\"}",
            "error: X-Api-Key: hunter2",
            "error: DB_PASSWORD=hunter2",
            "error: Authorization: Bearer hunter2",
            "error: authorization=\"Basic hunter2\"",
            "error: cookie: session=hunter2",
            "error: postgres://user:hunter2@db/x",
            "error: login with hunter2hunter2hunter2",
        ] {
            assert!(
                !explain(line, &[]).contains("hunter2"),
                "{line} -> {}",
                explain(line, &[])
            );
        }
    }

    #[test]
    fn links_to_the_lines() {
        let url = link(&[("container", "aurral")], "(?i)error", 6);
        assert!(url.starts_with(
            "https://TODO-your-grafana-domain/explore?schemaVersion=1&orgId=1&panes=%7B%22logs%22"
        ));
        assert!(
            url.contains(
                "%7Bcontainer%3D%5C%22aurral%5C%22%7D%20%7C~%20%5C%22%28%3Fi%29error%5C%22"
            )
        );
        assert!(url.contains("now-6h"));
        assert!(!url.contains([' ', '"', '{']));
    }
}
