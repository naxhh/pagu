//! Films and series.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use chrono::{DateTime, Local, TimeDelta};
use serde_json::Value;

use super::{
    Item, Level, MEDIA, News, PORTAINER, answers, enumerate, env, get_json, list, logs, parse_time,
    plural, regex, run, text,
};

/// Releases seen in the logs in the last day: `ops logs` returns 200 lines, which is a few hours.
#[derive(Default)]
pub struct Media {
    started: bool,
    grabbed: HashMap<String, Instant>,
    failed: HashMap<String, Instant>,
}

impl Media {
    pub fn collect(&mut self) -> News {
        let since = if self.started { "1h" } else { "24h" };
        for app in ["sonarr", "radarr"] {
            self.read_log(&read_logs(app, since)?);
        }
        self.started = true;
        let mut news = download_news(self.grabbed.keys());
        news.extend(failed_news(self.failed.keys()));
        news.extend(indexer_news(&read_logs("prowlarr", "1h")?));
        for (app, port) in [("Sonarr", 8989), ("Radarr", 7878), ("Prowlarr", 9696)] {
            if !answers(&format!("{MEDIA}:{port}/ping")) {
                news.push(Item::new(
                    format!("arr-down:{app}"),
                    Level::Alert,
                    format!("{app} does not answer"),
                    PORTAINER,
                ));
            } else if let Ok(key) = std::env::var(format!("{}_API_KEY", app.to_uppercase())) {
                let get = |path: &str| {
                    get_json(
                        &format!("{MEDIA}:{port}/api/v3/{path}"),
                        Some(("X-Api-Key", &key)),
                    )
                };
                let about = "includeSeries=true&includeEpisode=true&includeMovie=true";
                news.extend(import_news(
                    app,
                    &get(&format!("queue?pageSize=1000&{about}"))?,
                ));
                let now = Local::now();
                let day = |days: i64| (now + TimeDelta::days(days)).date_naive();
                let history = get(&format!("history/since?date={}&{about}", day(-2)))?;
                news.extend(ready_news(app, &history, now)?);
                let calendar = get(&format!(
                    "calendar?start={}&end={}&includeSeries=true",
                    day(-1),
                    day(2)
                ))?;
                news.extend(today_news(app, &calendar, now)?);
            }
        }
        let key = env("SEERR_API_KEY")?;
        let requests = format!("{MEDIA}:5055/api/v1/request?take=20&filter=pending");
        news.extend(request_news(&get_json(
            &requests,
            Some(("X-Api-Key", &key)),
        )?));
        Ok(news)
    }

    fn read_log(&mut self, log: &str) {
        let grabbed = regex(r"(?m)Report sent to \w+\. Indexer .*?\. (\S+)\s*$");
        let failed = regex(r"Couldn't add release '(.+?)' from Indexer");
        for (pattern, seen) in [(grabbed, &mut self.grabbed), (failed, &mut self.failed)] {
            seen.retain(|_, at| at.elapsed() < Duration::from_secs(86400));
            for found in pattern.captures_iter(log) {
                seen.entry(found[1].to_string())
                    .or_insert_with(Instant::now);
            }
        }
    }
}

fn read_logs(container: &str, since: &str) -> Result<String> {
    run(&[
        "ops",
        "logs",
        "arr",
        "--since",
        since,
        "--filter",
        &format!("container={container}"),
    ])
}

/// What was imported in the last day, one card for each batch of a series.
fn ready_news(app: &str, history: &Value, now: DateTime<Local>) -> News {
    struct Batch<'a> {
        id: &'a Value,
        title: &'a str,
        season: &'a Value,
        episodes: BTreeSet<i64>,
        first: DateTime<Local>,
        last: DateTime<Local>,
    }
    let which = |event: &Value| (event["episodeId"].clone(), event["movieId"].clone());
    let mut events = vec![];
    for event in history.as_array().context("no history")? {
        events.push((parse_time(text(event, "date"))?, event));
    }
    events.sort_by_key(|(when, _)| *when);

    let mut batches: Vec<Batch> = vec![];
    for (when, event) in events
        .iter()
        .filter(|(_, event)| event["eventType"] == "downloadFolderImported")
    {
        // A better copy of something that was already there is not news.
        let replaced = events.iter().any(|(deleted, other)| {
            text(other, "eventType").ends_with("FileDeleted")
                && which(other) == which(event)
                && (*when - *deleted).abs() < TimeDelta::minutes(10)
        });
        if replaced {
            continue;
        }
        let episode = &event["episode"];
        let title = text(
            if episode.is_object() {
                &event["series"]
            } else {
                &event["movie"]
            },
            "title",
        );
        let season = &episode["seasonNumber"];
        let same = |batch: &&mut Batch| {
            batch.title == title
                && batch.season == season
                && *when - batch.last < TimeDelta::hours(1)
        };
        let batch = match batches.iter_mut().find(same) {
            Some(batch) => batch,
            None => {
                batches.push(Batch {
                    id: &event["id"],
                    title,
                    season,
                    episodes: BTreeSet::new(),
                    first: *when,
                    last: *when,
                });
                batches.last_mut().expect("just added")
            }
        };
        batch.last = *when;
        batch.episodes.extend(episode["episodeNumber"].as_i64());
    }
    let recent = batches
        .into_iter()
        .filter(|batch| now - batch.first < TimeDelta::days(1));
    Ok(recent
        .map(|batch| {
            let episodes = match (batch.episodes.first(), batch.episodes.last()) {
                (Some(first), Some(last)) if first == last => {
                    format!(" {}x{first:02}", batch.season)
                }
                (Some(first), Some(last)) => format!(" {}x{first:02}–{last:02}", batch.season),
                _ => String::new(),
            };
            // The first one names the batch, so it is still the same card if more arrive.
            let id = format!("ready:{app}:{}", batch.id);
            Item::new(
                id,
                Level::Flash,
                format!("{}{episodes} is ready to watch", batch.title),
                "https://TODO-your-plex-domain/",
            )
        })
        .collect())
}

/// What comes out today and is not here yet.
fn today_news(app: &str, calendar: &Value, now: DateTime<Local>) -> News {
    let mut out = vec![];
    for entry in calendar.as_array().context("no calendar")? {
        let when = [text(entry, "airDateUtc"), text(entry, "digitalRelease")]
            .into_iter()
            .find(|when| !when.is_empty());
        let Some(when) = when.map(parse_time).transpose()? else {
            continue;
        };
        if when.date_naive() != now.date_naive()
            || entry["hasFile"] == true
            || entry["monitored"] == false
        {
            continue;
        }
        out.push(if entry["series"].is_object() {
            let number = entry["episodeNumber"].as_i64().unwrap_or_default();
            let name = format!(
                "{} {}x{number:02}",
                text(&entry["series"], "title"),
                entry["seasonNumber"]
            );
            format!("{name} at {}", when.format("%H:%M"))
        } else {
            text(entry, "title").to_string()
        });
    }
    if out.is_empty() {
        return Ok(vec![]);
    }
    let id = format!("today:{app}:{}", now.date_naive());
    Ok(vec![Item::new(
        id,
        Level::Info,
        format!("Out today: {}", enumerate(&out)),
        format!("http://{}.TODO-your-domain/calendar", app.to_lowercase()),
    )])
}

/// Films and series that somebody asked for in Seerr.
fn request_news(requests: &Value) -> Vec<Item> {
    let item = |request: &Value| {
        let what = if request["type"] == "movie" {
            "film"
        } else {
            "series"
        };
        let who = text(&request["requestedBy"], "displayName");
        let words = format!("{who} asked for a {what} and waits for your yes");
        Item::new(
            format!("request:{}", request["id"]),
            Level::Ask,
            words,
            "https://TODO-your-overseerr-domain/requests",
        )
    };
    list(requests, "results").iter().map(item).collect()
}

/// Downloads that finished but that Sonarr or Radarr will not import without you.
fn import_news(app: &str, queue: &Value) -> Vec<Item> {
    let mut names = BTreeSet::new();
    for record in list(queue, "records") {
        // A healthy download is also "importPending" for a moment, but without the warning.
        let waiting = ["importPending", "importBlocked", "importFailed"]
            .contains(&text(record, "trackedDownloadState"));
        if !waiting || record["trackedDownloadStatus"] == "ok" {
            continue;
        }
        let (series, episode, film) = (&record["series"], &record["episode"], &record["movie"]);
        names.insert(if series.is_object() && episode.is_object() {
            let number = episode["episodeNumber"].as_i64().unwrap_or_default();
            format!(
                "{} {}x{number:02}",
                text(series, "title"),
                episode["seasonNumber"]
            )
        } else {
            let named = [film, series, record]
                .into_iter()
                .find(|named| named.is_object());
            text(named.unwrap_or(record), "title").to_string()
        });
    }
    // The proxy has no certificate for these two.
    let url = format!(
        "http://{}.TODO-your-domain/activity/queue",
        app.to_lowercase()
    );
    if let (count @ 6.., Some(first)) = (names.len(), names.first()) {
        let words = format!("{count} downloads wait for a manual import in {app}, like {first}");
        return vec![Item::new(
            format!("import:{app}:{count}"),
            Level::Ask,
            words,
            url,
        )];
    }
    let item = |name: String| {
        Item::new(
            format!("import:{app}:{name}"),
            Level::Ask,
            format!("{name} waits for a manual import in {app}"),
            url.clone(),
        )
    };
    names.into_iter().map(item).collect()
}

fn download_news<'a>(releases: impl Iterator<Item = &'a String>) -> Vec<Item> {
    let episode = regex(r"^(.+?)[. ]S(\d+)E(\d+)");
    let film = regex(r"^(.+?)[. ]\(?((?:19|20)\d\d)\)?[. ]");
    let mut episodes: BTreeMap<_, BTreeSet<u32>> = BTreeMap::new();
    let mut films = BTreeSet::new();
    for release in releases {
        if let Some(found) = episode.captures(release) {
            let (Ok(season), Ok(number)) = (found[2].parse::<u32>(), found[3].parse()) else {
                continue;
            };
            episodes
                .entry((found[1].replace('.', " "), season))
                .or_default()
                .insert(number);
        } else if let Some(found) = film.captures(release) {
            films.insert((found[1].replace('.', " "), found[2].to_string()));
        }
    }
    let mut news = vec![];
    for (title, year) in films {
        news.push(Item::new(
            format!("film:{title}:{year}"),
            Level::Info,
            format!("Downloading {title} ({year})"),
            "",
        ));
    }
    for ((show, season), numbers) in episodes {
        let (Some(first), Some(last)) = (numbers.first(), numbers.last()) else {
            continue;
        };
        let range = if first == last {
            String::new()
        } else {
            format!("–{last:02}")
        };
        let which = format!("S{season:02}E{first:02}{range}");
        news.push(Item::new(
            format!("episode:{show}:{which}"),
            Level::Info,
            format!("Downloading {show} {which}"),
            "",
        ));
    }
    news
}

fn failed_news<'a>(releases: impl Iterator<Item = &'a String>) -> Option<Item> {
    let releases: BTreeSet<_> = releases.collect();
    let example: String = releases.first()?.chars().take(60).collect();
    let words = format!(
        "{} could not be downloaded, like {example}",
        plural(releases.len() as i64, "release")
    );
    let url = logs::link(&[("compose_project", "arr")], "Couldn't add release", 48);
    Some(Item::new("grab-failed", Level::Alert, words, url))
}

fn indexer_news(log: &str) -> Vec<Item> {
    let mut failures = BTreeMap::new();
    for found in regex(r"Unable to connect to (.+?) at \[").captures_iter(log) {
        *failures.entry(found[1].to_string()).or_insert(0) += 1;
    }
    failures
        .into_iter()
        .filter(|(_, count)| *count >= 3)
        .map(|(name, _)| {
            let lines = format!("Unable to connect to {}", ::regex::escape(&name));
            Item::new(
                format!("indexer:{name}"),
                Level::Alert,
                format!("The indexer {name} has been failing for the last hour"),
                logs::link(&[("container", "prowlarr")], &lines, 1),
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
    fn groups_episodes_across_checks() {
        let line = |name| {
            format!(
                "[Info] DownloadService: Report sent to transmission. Indexer LinuxTracker (API) (Prowlarr). {name} \n"
            )
        };
        let mut media = Media::default();
        media.read_log(&line("Some.Show.S01E51.A.1080p"));
        media.read_log(&(line("Some.Show.S01E54.B.1080p") + &line("Some.Film.2025.1080p")));
        assert_eq!(
            texts(&download_news(media.grabbed.keys())),
            [
                "Downloading Some Film (2025)",
                "Downloading Some Show S01E51–54"
            ]
        );
    }

    #[test]
    fn failed_downloads_are_one_item() {
        let mut media = Media::default();
        media.read_log("Couldn't add release 'B' from Indexer x\nCouldn't add release 'A' from Indexer x\nCouldn't add release 'A' from Indexer y\n");
        assert_eq!(
            failed_news(media.failed.keys()).unwrap().text,
            "2 releases could not be downloaded, like A"
        );
    }

    #[test]
    fn only_indexers_that_keep_failing() {
        let log = "Unable to connect to InternetArchive at [x]\n".repeat(3)
            + "Unable to connect to Other at [x]\n";
        assert_eq!(
            texts(&indexer_news(&log)),
            ["The indexer InternetArchive has been failing for the last hour"]
        );
    }

    #[test]
    fn only_imports_that_need_the_user() {
        let record = |state: &str, status: &str, number: u32| {
            json!({
                "trackedDownloadState": state, "trackedDownloadStatus": status, "title": "x",
                "series": {"title": "DAN DA DAN"}, "episode": {"seasonNumber": 1, "episodeNumber": number},
            })
        };
        let queue = json!({"records": [
            record("importBlocked", "warning", 2), record("importPending", "ok", 3), record("downloading", "warning", 4),
        ]});
        assert_eq!(
            texts(&import_news("Sonarr", &queue)),
            ["DAN DA DAN 1x02 waits for a manual import in Sonarr"]
        );
        assert_eq!(
            import_news("Sonarr", &queue)[0].url,
            "http://sonarr.TODO-your-domain/activity/queue"
        );
        let many: Vec<_> = (1..=6)
            .map(|number| record("importBlocked", "warning", number))
            .collect();
        let news = import_news("Sonarr", &json!({"records": many}));
        assert_eq!(
            texts(&news),
            ["6 downloads wait for a manual import in Sonarr, like DAN DA DAN 1x01"]
        );
    }

    #[test]
    fn films_and_unknown_downloads() {
        let queue = json!({"records": [
            {"trackedDownloadState": "importPending", "trackedDownloadStatus": "warning", "title": "some.release"},
            {"trackedDownloadState": "importPending", "trackedDownloadStatus": "warning", "title": "x", "movie": {"title": "Dune"}},
        ]});
        let news = import_news("Radarr", &queue);
        assert_eq!(
            texts(&news),
            [
                "Dune waits for a manual import in Radarr",
                "some.release waits for a manual import in Radarr"
            ]
        );
    }

    #[test]
    fn one_card_for_each_batch_of_new_episodes() {
        let now = Local::now();
        let event = |id: i64, kind: &str, episode: i64, minutes: i64| {
            json!({
                "id": id, "eventType": kind, "episodeId": episode, "date": (now - TimeDelta::minutes(minutes)).to_rfc3339(),
                "series": {"title": "Blue Box"}, "episode": {"seasonNumber": 2, "episodeNumber": episode},
            })
        };
        let imported = "downloadFolderImported";
        let mut history = vec![
            event(1, imported, 9, 2000),
            event(2, imported, 10, 300),
            event(3, imported, 11, 290),
            event(4, "episodeFileDeleted", 5, 60),
            event(5, imported, 5, 60),
        ];
        let news = ready_news("Sonarr", &json!(history), now).unwrap();
        assert_eq!(texts(&news), ["Blue Box 2x10–11 is ready to watch"]);
        // A late one of the same batch does not make a new card, but one from another moment does.
        history.push(event(6, imported, 12, 280));
        assert_eq!(
            ready_news("Sonarr", &json!(history), now).unwrap()[0].id,
            news[0].id
        );
        history.push(event(7, imported, 13, 5));
        assert_eq!(
            texts(&ready_news("Sonarr", &json!(history), now).unwrap())[1],
            "Blue Box 2x13 is ready to watch"
        );
        let film = json!([{"id": 9, "eventType": imported, "movieId": 1, "date": now.to_rfc3339(), "movie": {"title": "Hope"}}]);
        assert_eq!(
            texts(&ready_news("Radarr", &film, now).unwrap()),
            ["Hope is ready to watch"]
        );
    }

    #[test]
    fn what_comes_out_today() {
        let now = Local::now();
        let noon = now
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .unwrap();
        let episode = |days, has_file| {
            json!({
                "series": {"title": "Blue Box"}, "seasonNumber": 2, "episodeNumber": 7, "hasFile": has_file,
                "monitored": true, "airDateUtc": (noon + TimeDelta::days(days)).to_rfc3339(),
            })
        };
        let calendar = json!([episode(0, false), episode(0, true), episode(1, false)]);
        assert_eq!(
            texts(&today_news("Sonarr", &calendar, now).unwrap()),
            ["Out today: Blue Box 2x07 at 12:00"]
        );
        let film = json!([{"title": "Hope", "hasFile": false, "digitalRelease": noon.to_rfc3339()}, {"title": "In cinemas"}]);
        assert_eq!(
            texts(&today_news("Radarr", &film, now).unwrap()),
            ["Out today: Hope"]
        );
    }

    #[test]
    fn requests_wait_for_you() {
        let requests =
            json!({"results": [{"id": 7, "type": "movie", "requestedBy": {"displayName": "Eve"}}]});
        assert_eq!(
            texts(&request_news(&requests)),
            ["Eve asked for a film and waits for your yes"]
        );
    }
}
