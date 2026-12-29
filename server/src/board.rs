//! The latest news of every source.

use std::collections::HashMap;

use chrono::{DateTime, Local, SecondsFormat, TimeDelta, Utc};
use serde_json::{Map, Value, json};

use crate::sources::{Item, Level};

/// How long a source can fail before saying so.
const BLIND_AFTER: TimeDelta = TimeDelta::minutes(15);

struct State {
    name: &'static str,
    news: Vec<Item>,
    ok: Option<bool>,
    checked_at: Option<DateTime<Utc>>,
    last_ok: DateTime<Utc>,
}

pub struct Board {
    sources: Vec<State>,
    first_seen: HashMap<String, DateTime<Utc>>,
}

impl Board {
    pub fn new(names: impl Iterator<Item = &'static str>) -> Self {
        let sources = names
            .map(|name| State {
                name,
                news: vec![],
                ok: None,
                checked_at: None,
                last_ok: Utc::now(),
            })
            .collect();
        Self {
            sources,
            first_seen: HashMap::new(),
        }
    }

    /// `news` is None when the source could not be read. Its old news stays.
    pub fn update(&mut self, name: &str, news: Option<Vec<Item>>) {
        let Some(source) = self.sources.iter_mut().find(|source| source.name == name) else {
            return;
        };
        let now = Utc::now();
        source.ok = Some(news.is_some());
        source.checked_at = Some(now);
        let Some(news) = news else { return };
        source.last_ok = now;
        for old in &source.news {
            if !news.iter().any(|new| new.id == old.id) {
                self.first_seen.remove(&old.id);
            }
        }
        for new in &news {
            self.first_seen.entry(new.id.clone()).or_insert(now);
        }
        source.news = news;
    }

    pub fn read(&self) -> Value {
        let mut news = vec![];
        let mut states = Map::new();
        for source in &self.sources {
            for item in &source.news {
                news.push((item.clone(), source.name, self.first_seen[&item.id]));
            }
            if source.ok == Some(false) && Utc::now() - source.last_ok > BLIND_AFTER {
                let since = source.last_ok.with_timezone(&Local).format("%H:%M");
                let text = format!("I can't check {} since {since}", source.name);
                news.push((
                    Item::new(format!("blind:{}", source.name), Level::Info, text, ""),
                    source.name,
                    source.last_ok,
                ));
            }
            states.insert(
                source.name.into(),
                json!({"ok": source.ok, "checked_at": source.checked_at.map(stamp)}),
            );
        }
        news.sort_by_key(|(item, _, since)| (item.level, std::cmp::Reverse(*since)));
        let news: Vec<_> = news
            .into_iter()
            .map(|(item, source, since)| {
                json!({
                    "id": item.id, "level": item.level, "text": item.text, "url": item.url,
                    "draft": item.draft,
                    "source": source, "since": stamp(since), "card": item.card,
                })
            })
            .collect();
        json!({"news": news, "sources": states})
    }
}

fn stamp(when: DateTime<Utc>) -> String {
    when.to_rfc3339_opts(SecondsFormat::Secs, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, level: Level) -> Item {
        Item::new(id, level, id, "")
    }

    #[test]
    fn broken_first_and_since_is_kept() {
        let mut board = Board::new(["a"].into_iter());
        let levels = [
            ("i", Level::Info),
            ("b", Level::Flash),
            ("q", Level::Ask),
            ("x", Level::Alert),
        ];
        board.update(
            "a",
            Some(levels.map(|(id, level)| item(id, level)).to_vec()),
        );
        let long_ago = Utc::now() - TimeDelta::hours(1);
        board.first_seen.insert("x".into(), long_ago);
        let news = board.read()["news"].clone();
        let order: Vec<_> = news
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["level"].as_str().unwrap())
            .collect();
        assert_eq!(order, ["alert", "ask", "flash", "info"]);

        board.update("a", Some(vec![item("x", Level::Alert)]));
        let news = board.read()["news"].clone();
        assert_eq!(news.as_array().unwrap().len(), 1);
        assert_eq!(news[0]["since"], stamp(long_ago));
    }

    #[test]
    fn a_failure_keeps_the_news_and_is_told_later() {
        let mut board = Board::new(["a"].into_iter());
        assert_eq!(board.read()["sources"]["a"]["ok"], Value::Null);
        board.update("a", Some(vec![item("x", Level::Ask)]));
        board.update("a", None);
        assert_eq!(board.read()["news"].as_array().unwrap().len(), 1);
        board.sources[0].last_ok = Utc::now() - TimeDelta::minutes(20);
        assert_eq!(board.read()["news"][1]["id"], "blind:a");
    }
}
