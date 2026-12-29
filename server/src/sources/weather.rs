//! Rain that is about to start, and frost at night, from the forecast in Home Assistant.

use std::collections::HashMap;

use anyhow::Result;
use chrono::{DateTime, Days, Local, NaiveDate, TimeDelta, Timelike};
use serde_json::{Value, json};

use super::home::{SERVER, authorization};
use super::{Item, Level, News, http, list, parse_time, read_json, text};

// TODO: this entity id is made up. Put your own.
const ENTITY: &str = "weather.home_forecast";
/// Long enough for the app to get it, short enough to still be useful.
const SHOWN_FOR: TimeDelta = TimeDelta::minutes(30);

/// The last card of each kind. The forecast changes all the time, so without this it would repeat itself.
#[derive(Default)]
pub struct Weather {
    told: HashMap<&'static str, (DateTime<Local>, Item)>,
}

impl Weather {
    pub fn collect(&mut self) -> News {
        let now = Local::now();
        let token = authorization()?;
        let mut current = http()
            .get(format!("{SERVER}/api/states/{ENTITY}"))
            .header("Authorization", &token)
            .call()?;
        let current = read_json(&mut current)?;
        // This one is a POST, but it only answers with the forecast.
        let mut forecast = http()
            .post(format!(
                "{SERVER}/api/services/weather/get_forecasts?return_response"
            ))
            .header("Authorization", &token)
            .header("Content-Type", "application/json")
            .send(json!({"entity_id": ENTITY, "type": "hourly"}).to_string())?;
        let forecast = read_json(&mut forecast)?;
        let hours = parse_hours(list(&forecast["service_response"][ENTITY], "forecast"))?;
        anyhow::ensure!(!hours.is_empty(), "no forecast");
        Ok(self.update(text(&current, "state"), &hours, now))
    }

    fn update(&mut self, current: &str, hours: &[Hour], now: DateTime<Local>) -> Vec<Item> {
        let today = now.date_naive();
        for (kind, words) in [
            ("rain", rain(current, hours, now)),
            ("frost", frost(hours, now)),
        ] {
            let told_today = self
                .told
                .get(kind)
                .is_some_and(|(at, _)| at.date_naive() == today);
            if let Some(words) = words.filter(|_| !told_today) {
                self.told.insert(
                    kind,
                    (
                        now,
                        Item::new(format!("{kind}:{today}"), Level::Flash, words, ""),
                    ),
                );
            }
        }
        self.told
            .values()
            .filter(|(at, _)| now - *at < SHOWN_FOR)
            .map(|(_, item)| item.clone())
            .collect()
    }
}

struct Hour {
    start: DateTime<Local>,
    condition: String,
    rain: f64,
    temperature: f64,
}

fn parse_hours(forecast: &[Value]) -> Result<Vec<Hour>> {
    let hour = |hour: &Value| {
        Ok(Hour {
            start: parse_time(text(hour, "datetime"))?,
            condition: text(hour, "condition").into(),
            rain: hour["precipitation"].as_f64().unwrap_or_default(),
            temperature: hour["temperature"].as_f64().unwrap_or(f64::INFINITY),
        })
    };
    forecast.iter().map(hour).collect()
}

fn rain(current: &str, hours: &[Hour], now: DateTime<Local>) -> Option<String> {
    let wet = [
        "rainy",
        "pouring",
        "lightning-rainy",
        "snowy",
        "snowy-rainy",
        "hail",
    ];
    if wet.contains(&current) {
        return None;
    }
    let soon = |hour: &&Hour| hour.start > now && hour.start - now <= TimeDelta::minutes(90);
    let hour = hours.iter().filter(soon).find(|hour| hour.rain >= 0.2)?;
    let at = hour.start.format("%H:%M");
    Some(match hour.condition.as_str() {
        "snowy" => format!("Snow! It should start around {at}"),
        _ => format!("Rain is coming around {at}. Anything drying outside?"),
    })
}

fn frost(hours: &[Hour], now: DateTime<Local>) -> Option<String> {
    if now.hour() < 18 {
        return None;
    }
    let tomorrow: NaiveDate = now.date_naive() + Days::new(1);
    let tonight = hours.iter().filter(|hour| {
        hour.start.date_naive() < tomorrow
            || hour.start.date_naive() == tomorrow && hour.start.hour() < 10
    });
    let coldest = tonight.min_by(|a, b| a.temperature.total_cmp(&b.temperature))?;
    let degrees = coldest.temperature;
    (degrees <= 0.0).then(|| {
        format!(
            "Frost tonight: {degrees:.0}° around {}",
            coldest.start.format("%H:%M")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 12, day, hour, minute, 0)
            .unwrap()
    }

    fn hour(start: DateTime<Local>, rain: f64, temperature: f64) -> Hour {
        Hour {
            start,
            condition: "rainy".into(),
            rain,
            temperature,
        }
    }

    #[test]
    fn rain_once_a_day_and_only_before_it_starts() {
        let hours = [hour(at(27, 16, 0), 0.0, 9.0), hour(at(27, 17, 0), 0.8, 9.0)];
        let mut weather = Weather::default();
        assert!(weather.update("cloudy", &hours, at(27, 15, 0)).is_empty());
        assert!(weather.update("rainy", &hours, at(27, 16, 5)).is_empty());
        let news = weather.update("cloudy", &hours, at(27, 16, 10));
        assert_eq!(
            texts(&news),
            ["Rain is coming around 17:00. Anything drying outside?"]
        );
        // It stays for a while even if the forecast changes its mind, and does not come back.
        assert_eq!(weather.update("cloudy", &[], at(27, 16, 20)).len(), 1);
        assert!(weather.update("cloudy", &hours, at(27, 16, 50)).is_empty());
    }

    #[test]
    fn frost_in_the_evening() {
        let hours = [
            hour(at(27, 23, 0), 0.0, 3.0),
            hour(at(28, 6, 0), 0.0, -2.0),
            hour(at(28, 23, 0), 0.0, -8.0),
        ];
        assert_eq!(frost(&hours, at(27, 12, 0)), None);
        assert_eq!(
            frost(&hours, at(27, 19, 0)).unwrap(),
            "Frost tonight: -2° around 06:00"
        );
        assert_eq!(frost(&hours[..1], at(27, 19, 0)), None);
    }
}
