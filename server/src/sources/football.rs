//! The IPs that LaLiga gets blocked on Masmovil during matches.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, NaiveDateTime, TimeDelta, Utc};
use serde_json::Value;

use super::{Item, Level, News, get_json, list, plural, text};

const PAGE: &str = "https://hayahora.futbol/";
const ISP: &str = "Masmovil";
const FRESH: TimeDelta = TimeDelta::hours(1);

pub fn collect() -> News {
    block_news(
        &get_json(&format!("{PAGE}estado/data.json"), None)?,
        Utc::now(),
    )
}

fn parse_stamp(when: &str) -> Result<DateTime<Utc>> {
    Ok(NaiveDateTime::parse_from_str(when, "%Y-%m-%d %H:%M:%SZ")?.and_utc())
}

/// A card when the first IP is blocked and another when the last one is back.
fn block_news(data: &Value, now: DateTime<Utc>) -> News {
    if now - parse_stamp(text(data, "lastUpdate")).context("lastUpdate")? > TimeDelta::hours(3) {
        bail!("the list of blocked IPs is old");
    }
    let mut changes = vec![];
    for record in list(data, "data")
        .iter()
        .filter(|record| text(record, "isp") == ISP)
    {
        for change in list(record, "stateChanges") {
            changes.push((
                parse_stamp(text(change, "timestamp"))?,
                text(record, "ip"),
                change["state"] == true,
            ));
        }
    }
    if changes.is_empty() {
        bail!("no IPs for {ISP}");
    }
    changes.sort();
    let mut blocked = BTreeSet::new();
    let mut last = None;
    for (when, ip, is_blocked) in changes {
        let before = blocked.is_empty();
        if is_blocked {
            blocked.insert(ip);
        } else {
            blocked.remove(ip);
        }
        if before != blocked.is_empty() {
            last = Some(when);
        }
    }
    let Some(when) = last.filter(|when| now - *when < FRESH) else {
        return Ok(vec![]);
    };
    let words = if blocked.is_empty() {
        "Football is over. LaLiga gave the internet back".into()
    } else {
        format!(
            "LaLiga is breaking the internet again: {} blocked",
            plural(blocked.len() as i64, "IP")
        )
    };
    Ok(vec![Item::new(
        format!("football:{}", when.timestamp()),
        Level::Flash,
        words,
        PAGE,
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use serde_json::json;

    #[test]
    fn a_card_at_the_start_and_at_the_end() {
        let change = |time: &str, state| json!({"timestamp": format!("2026-12-20 {time}:00Z"), "state": state});
        let data = |changes: [&[Value]; 2]| {
            json!({"lastUpdate": "2026-12-20 22:20:00Z", "data": [
                {"ip": "1.1.1.1", "isp": "Masmovil", "stateChanges": changes[0]},
                {"ip": "2.2.2.2", "isp": "Masmovil", "stateChanges": changes[1]},
                {"ip": "3.3.3.3", "isp": "DIGI", "stateChanges": [change("22:19", true)]},
            ]})
        };
        let at = |time: &str| parse_stamp(&format!("2026-12-20 {time}:00Z")).unwrap();
        let start = data([&[change("15:10", true)], &[change("15:15", true)]]);
        let end = data([
            &[change("15:10", true), change("22:10", false)],
            &[change("15:15", true), change("22:17", false)],
        ]);

        let first = block_news(&start, at("15:20")).unwrap();
        assert_eq!(
            texts(&first),
            ["LaLiga is breaking the internet again: 2 IPs blocked"]
        );
        assert!(block_news(&start, at("17:00")).unwrap().is_empty());
        let last = block_news(&end, at("22:20")).unwrap();
        assert_eq!(
            texts(&last),
            ["Football is over. LaLiga gave the internet back"]
        );
        assert_ne!(first[0].id, last[0].id);
        assert!(block_news(&end, at("15:20") + TimeDelta::days(1)).is_err());
    }
}
