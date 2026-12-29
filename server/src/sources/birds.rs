//! Birds that BirdNET-Go hears at home.

use anyhow::Context;
use chrono::{DateTime, Datelike, Days, Local, NaiveTime, TimeDelta, Timelike, Weekday};
use serde_json::Value;

use super::{Card, Item, Level, MEDIA, News, get_json, text};

/// Most species wake up around the same time, and a PC that starts later should not get them all.
const FRESH: TimeDelta = TimeDelta::minutes(15);

pub fn collect() -> News {
    let now = Local::now();
    let api = format!("{MEDIA}:8080/api/v2/analytics/species");
    let today = get_json(&format!("{api}/daily?date={}", now.date_naive()), None)?;
    let ever = get_json(&format!("{api}/summary"), None)?;
    let mut news = bird_news(&today, &ever, now)?;
    if now.weekday() == Weekday::Sun && now.hour() >= 18 {
        let week = |days| {
            let end = now.date_naive() - Days::new(days);
            get_json(
                &format!(
                    "{api}/summary?start_date={}&end_date={end}",
                    end - Days::new(6)
                ),
                None,
            )
        };
        news.extend(week_news(&week(0)?, &week(7)?, now));
    }
    Ok(news)
}

/// The first time each species is heard today. One never heard before stays all day.
fn bird_news(today: &Value, ever: &Value, now: DateTime<Local>) -> News {
    // The daily list has an `is_new_species`, but it stays true for days.
    let date = now.date_naive().to_string();
    let ever = ever.as_array().context("no list of all species")?;
    let new_today: Vec<_> = ever
        .iter()
        .filter(|bird| text(bird, "first_heard").starts_with(&date))
        .map(|bird| text(bird, "scientific_name"))
        .collect();
    let mut news = vec![];
    for bird in today.as_array().context("no list of species")? {
        let heard: NaiveTime = text(bird, "first_heard").parse()?;
        let new = new_today.contains(&text(bird, "scientific_name"));
        if !new && now.time() - heard > FRESH {
            continue;
        }
        let name = text(bird, "common_name");
        let words = if new {
            format!("A new bird around! First time I hear this one: {name}")
        } else {
            format!("First one today: {name}")
        };
        let id = format!(
            "bird:{}:{}",
            now.date_naive(),
            text(bird, "scientific_name")
        );
        let card = Card::Bird {
            name: name.into(),
            new,
        };
        news.push(Item {
            card: Some(card),
            ..Item::new(id, Level::Flash, words, "https://TODO-your-birds-domain/")
        });
    }
    Ok(news)
}

/// Sunday evening: how many species, and which one was heard the most.
fn week_news(this_week: &Value, last_week: &Value, now: DateTime<Local>) -> Option<Item> {
    fn winner(week: &Value) -> Option<&Value> {
        week.as_array()?
            .iter()
            .max_by_key(|bird| bird["count"].as_i64())
    }
    let species = this_week.as_array()?.len();
    let winner_now = winner(this_week)?;
    let name = text(winner_now, "common_name");
    let again = winner(last_week).is_some_and(|bird| text(bird, "common_name") == name);
    let words = format!(
        "{species} bird species this week. {name} won{}, heard {} times",
        if again { " again" } else { "" },
        winner_now["count"],
    );
    Some(Item::new(
        format!("bird-week:{}", now.date_naive()),
        Level::Flash,
        words,
        "https://TODO-your-birds-domain/",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;
    use chrono::TimeZone;
    use serde_json::json;

    #[test]
    fn only_the_first_of_the_day_while_it_is_fresh() {
        let now = Local.with_ymd_and_hms(2026, 12, 27, 8, 30, 0).unwrap();
        let bird = |name: &str, heard: &str| json!({"common_name": name, "scientific_name": name, "first_heard": heard, "is_new_species": true});
        let today = json!([
            bird("Petirrojo", "07:34:59"),
            bird("Jilguero", "08:20:18"),
            bird("Faisán", "00:26:15"),
        ]);
        let ever = json!([
            bird("Petirrojo", "2026-11-04T14:43:12+01:00"),
            bird("Jilguero", "2026-12-23T12:26:15+01:00"),
            bird("Faisán", "2026-12-27T00:26:15+01:00"),
        ]);
        let news = bird_news(&today, &ever, now).unwrap();
        assert_eq!(
            texts(&news),
            [
                "First one today: Jilguero",
                "A new bird around! First time I hear this one: Faisán"
            ]
        );
        assert_eq!(news[0].id, "bird:2026-12-27:Jilguero");
        assert_eq!(
            json!(news[1].card),
            json!({"kind": "bird", "name": "Faisán", "new": true})
        );
        assert!(bird_news(&json!({"error": "x"}), &ever, now).is_err());
    }

    #[test]
    fn the_week_and_its_winner() {
        let bird = |name: &str, count| json!({"common_name": name, "count": count});
        let this_week = json!([bird("Urraca", 219), bird("Petirrojo", 526)]);
        let news = week_news(&this_week, &json!([bird("Petirrojo", 9)]), Local::now()).unwrap();
        assert_eq!(
            news.text,
            "2 bird species this week. Petirrojo won again, heard 526 times"
        );
        let news = week_news(&this_week, &json!([]), Local::now()).unwrap();
        assert_eq!(
            news.text,
            "2 bird species this week. Petirrojo won, heard 526 times"
        );
        assert!(week_news(&json!([]), &json!([]), Local::now()).is_none());
    }
}
