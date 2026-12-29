//! Home Assistant.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use chrono::{Local, TimeDelta};
use serde_json::Value;

use super::{Item, Level, News, clock, env, get_json, list, parse_time, plural, regex, text};

pub const SERVER: &str = "http://TODO-your-home-assistant-ip:8123";
const PAGE: &str = "https://TODO-your-home-assistant-domain/TODO-your-dashboard";

pub fn authorization() -> Result<String> {
    Ok(format!("Bearer {}", env("HA_TOKEN")?))
}

pub fn collect() -> News {
    let states = get_json(
        &format!("{SERVER}/api/states"),
        Some(("Authorization", &authorization()?)),
    )?;
    let states = states.as_array().context("no list of states")?;
    home_news(
        &states
            .iter()
            .map(|state| (text(state, "entity_id"), state))
            .collect(),
    )
}

// TODO: the entity ids in here are made up. Put your own.
fn home_news(states: &BTreeMap<&str, &Value>) -> News {
    let state = |entity: &str| {
        states
            .get(entity)
            .map_or("unavailable", |state| text(state, "state"))
    };
    let number = |entity: &str| state(entity).parse::<f64>().ok();
    let mut news = vec![];

    // The list behind the "Atención" view, so checks added there show up here too.
    if let Some(pending) = states.get("sensor.pending_actions") {
        for action in list(&pending["attributes"], "acciones")
            .iter()
            .filter_map(Value::as_str)
        {
            let id = format!("home:{}", regex("[0-9]+").replace_all(action, ""));
            // A battery about to run out is something to do now.
            let flat = regex(r"^🔋.*?(\d+) ?%")
                .captures(action)
                .is_some_and(|found| found[1].parse().is_ok_and(|left: u32| left <= 10));
            let level = if flat { Level::Ask } else { Level::Info };
            news.push(Item::new(id, level, action, PAGE));
        }
    }

    let is = |entity, wanted: &[&str]| wanted.contains(&state(entity));
    let checks = [
        (
            is("climate.heat_pump", &["off", "unavailable"]),
            "heat-pump",
            Level::Alert,
            "The heat pump is off",
        ),
        (
            is("sensor.cat_feeder_status", &["unavailable"]),
            "cat-feeder",
            Level::Alert,
            "The cat feeder is offline",
        ),
        (
            !is("binary_sensor.zigbee_bridge_connection", &["on"]),
            "zigbee",
            Level::Alert,
            "Zigbee is down, so lights and sensors will not answer",
        ),
        (
            is("binary_sensor.dehumidifier_tank_full", &["on"]),
            "dehumidifier",
            Level::Ask,
            "The dehumidifier tank is full",
        ),
        (
            is("binary_sensor.printer_paper_jam", &["on"]),
            "paper-jam",
            Level::Ask,
            "The printer has a paper jam",
        ),
    ];
    news.extend(
        checks
            .into_iter()
            .filter(|check| check.0)
            .map(|(_, id, level, words)| Item::new(id, level, words, PAGE)),
    );

    if let Some(toner) = number("sensor.printer_black_toner_left").filter(|toner| *toner <= 10.0) {
        news.push(Item::new(
            "toner",
            Level::Info,
            format!("The printer has {toner:.0}% toner left"),
            PAGE,
        ));
    }

    let last_backup = state("sensor.last_successful_backup");
    if !["unavailable", "unknown"].contains(&last_backup) {
        let when = parse_time(last_backup)?;
        if Local::now() - when > TimeDelta::hours(30) {
            let id = format!("home-backup:{}", when.to_utc().date_naive());
            news.push(Item::new(
                id,
                Level::Alert,
                format!(
                    "Home Assistant has not been backed up since {}",
                    clock(when)
                ),
                PAGE,
            ));
        }
    }

    let updates: Vec<_> = states
        .iter()
        .filter(|(entity, state)| entity.starts_with("update.") && state["state"] == "on")
        .map(|(_, state)| {
            let about = &state["attributes"];
            let name = about["title"]
                .as_str()
                .filter(|title| !title.is_empty())
                .unwrap_or(text(about, "friendly_name"));
            format!("{name} {}", text(about, "latest_version"))
        })
        .collect();
    if !updates.is_empty() {
        let words = format!("Updates for Home Assistant: {}", updates.join(", "));
        news.push(Item::new(
            format!("home-updates:{}", updates.join(",")),
            Level::Info,
            words,
            PAGE,
        ));
    }

    if let Some(count) = number("todo.shopping_list").filter(|count| *count > 0.0) {
        news.push(Item::new(
            "shopping",
            Level::Info,
            format!("{} on the shopping list", plural(count as i64, "thing")),
            PAGE,
        ));
    }
    Ok(news)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use serde_json::json;

    #[test]
    fn reads_the_pending_list_and_the_checks() {
        let states = json!({
            "sensor.pending_actions": {"state": "2", "attributes": {"acciones": ["🔋 Pilas al 10 %", "🔋 Pilas al 40 %"]}},
            "climate.heat_pump": {"state": "off"},
            "sensor.cat_feeder_status": {"state": "standby"},
            "binary_sensor.zigbee_bridge_connection": {"state": "on"},
            "update.card": {"state": "on", "attributes": {"title": null, "friendly_name": "Card", "latest_version": "v2"}},
        });
        let states = states
            .as_object()
            .unwrap()
            .iter()
            .map(|(entity, state)| (entity.as_str(), state))
            .collect();
        let news = home_news(&states).unwrap();
        assert_eq!(
            texts(&news),
            [
                "🔋 Pilas al 10 %",
                "🔋 Pilas al 40 %",
                "The heat pump is off",
                "Updates for Home Assistant: Card v2"
            ]
        );
        assert_eq!(news[0].id, "home:🔋 Pilas al  %");
        assert_eq!((news[0].level, news[1].level), (Level::Ask, Level::Info));
    }
}
