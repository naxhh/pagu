//! Memories from Immich.

use anyhow::Context;
use chrono::{DateTime, Local, Timelike};
use serde_json::Value;

use super::{Item, Level, MEDIA, News, enumerate, env, get_json, list, plural};

pub fn collect() -> News {
    let now = Local::now();
    let url = format!("{MEDIA}:2283/api/memories?for={}", now.date_naive());
    memory_news(
        &get_json(&url, Some(("x-api-key", &env("IMMICH_API_KEY")?)))?,
        now,
    )
}

/// One card a day, in the morning instead of at midnight.
fn memory_news(memories: &Value, now: DateTime<Local>) -> News {
    let memories = memories.as_array().context("no list of memories")?;
    let mut years: Vec<_> = memories
        .iter()
        .filter_map(|memory| memory["data"]["year"].as_i64())
        .collect();
    if years.is_empty() || now.hour() < 9 {
        return Ok(vec![]);
    }
    years.sort();
    years.dedup();
    let count: usize = memories
        .iter()
        .map(|memory| list(memory, "assets").len())
        .sum();
    let years: Vec<_> = years.iter().map(i64::to_string).collect();
    let words = format!(
        "On this day in {}: {} to look back at",
        enumerate(&years),
        plural(count as i64, "photo")
    );
    let id = format!("memory:{}", now.date_naive());
    Ok(vec![Item::new(
        id,
        Level::Flash,
        words,
        "https://TODO-your-photos-domain/photos",
    )])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use chrono::TimeZone;
    use serde_json::json;

    #[test]
    fn one_card_a_day_in_the_morning() {
        let memories = json!([
            {"data": {"year": 2023}, "assets": [1, 2]},
            {"data": {"year": 2014}, "assets": [3]},
        ]);
        let at = |hour| Local.with_ymd_and_hms(2026, 12, 27, hour, 0, 0).unwrap();
        assert!(memory_news(&memories, at(0)).unwrap().is_empty());
        assert!(memory_news(&json!([]), at(10)).unwrap().is_empty());
        let news = memory_news(&memories, at(10)).unwrap();
        assert_eq!(
            texts(&news),
            ["On this day in 2014 and 2023: 3 photos to look back at"]
        );
    }
}
