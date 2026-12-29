//! Where the news comes from. Each module reads some places and returns a list of items.
//!
//! Everything here only reads: `ops`, `fj`, `t3` and `gh` are run with listing commands, and the
//! rest gets plain GETs. Log lines can contain API keys, so what is passed on from them is either
//! names picked out by a pattern, or a line that went through `logs::explain`.

mod agents;
mod backups;
mod birds;
mod books;
mod code;
mod containers;
mod disks;
mod football;
mod home;
mod logs;
mod media;
mod photos;
mod servers;
mod sites;
mod stacks;
mod weather;
mod work;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Local};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;

const GRAFANA: &str = "https://TODO-your-grafana-domain";
const PROXMOX: &str = "https://TODO-your-proxmox-ip:8006";
const PORTAINER: &str = "https://TODO-your-portainer-ip:9443";
const MEDIA: &str = "http://TODO-your-media-server-ip";
const INFRA: &str = "https://TODO-your-forgejo-domain/TODO-your-user/infra";

/// How much the crab should bother you with an item. Most important first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Something is broken.
    Alert,
    /// Something waits for you.
    Ask,
    /// Something nice just happened: shown once and never again.
    Flash,
    /// Worth knowing, never interrupts.
    Info,
}

/// What a flash card is about, so the app can act it out instead of only showing the text.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Card {
    /// `new` if this species had never been heard before.
    Bird { name: String, new: bool },
}

#[derive(Clone, Debug)]
pub struct Item {
    /// Stays the same while the news does.
    pub id: String,
    pub level: Level,
    pub text: String,
    pub url: String,
    /// A T3 Code draft about this news, next to `url`.
    pub draft: Option<String>,
    pub card: Option<Card>,
}

impl Item {
    pub fn new(
        id: impl Into<String>,
        level: Level,
        text: impl Into<String>,
        url: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            level,
            text: text.into(),
            url: url.into(),
            draft: None,
            card: None,
        }
    }

    pub fn with_draft(mut self, prompt: &str) -> Self {
        self.draft = Some(t3_draft(prompt));
        self
    }
}

/// A link that opens T3 Code with the prompt written but not sent.
fn t3_draft(prompt: &str) -> String {
    let encoded: String = prompt
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            _ => format!("%{byte:02X}"),
        })
        .collect();
    format!("t3code://new?prompt={encoded}")
}

type Response = ureq::http::Response<ureq::Body>;
type News = Result<Vec<Item>>;

pub struct Source {
    pub name: &'static str,
    /// How long to rest between checks.
    pub seconds: u64,
    pub collect: Box<dyn FnMut() -> News + Send>,
}

pub fn all() -> Vec<Source> {
    fn source(
        name: &'static str,
        seconds: u64,
        collect: impl FnMut() -> News + Send + 'static,
    ) -> Source {
        Source {
            name,
            seconds,
            collect: Box::new(collect),
        }
    }
    let mut agents = agents::Agents::default();
    let mut ci = code::Ci::default();
    let mut drift = stacks::Drift::default();
    let mut media = media::Media::default();
    let mut weather = weather::Weather::default();
    vec![
        source("agents", 60, move || agents.collect()),
        source("home", 60, home::collect),
        source("servers", 120, servers::collect),
        source("disks", 300, disks::collect),
        source("birds", 300, birds::collect),
        source("ci", 300, move || ci.collect()),
        source("sites", 300, sites::collect),
        source("github", 300, code::github),
        source("limits", 600, agents::limits),
        source("media", 600, move || media.collect()),
        source("football", 600, football::collect),
        source("weather", 600, move || weather.collect()),
        source("stacks", 900, stacks::collect),
        source("drift", 900, move || drift.collect()),
        source("containers", 900, containers::collect),
        source("books", 1800, books::collect),
        source("photos", 1800, photos::collect),
        source("backups", 1800, backups::collect),
        source("work", 3600, work::collect),
    ]
}

// --- Reading ------------------------------------------------------------------------------

fn run(command: &[&str]) -> Result<String> {
    let name = command[..command.len().min(3)].join(" ");
    let output = Command::new("timeout")
        .arg("120")
        .args(command)
        .stdin(Stdio::null())
        .output()
        .with_context(|| name.clone())?;
    if !output.status.success() {
        bail!("{name}: {}", output.status);
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run_json(command: &[&str]) -> Result<Value> {
    Ok(serde_json::from_str(&run(command)?)?)
}

fn http() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("pagu")
        .http_status_as_error(false)
        .max_redirects_will_error(false)
        .build()
        .new_agent()
}

/// GETs a page, with one header for the key if it needs one.
fn get_text(url: &str, header: Option<(&str, &str)>) -> Result<String> {
    let mut request = http().get(url);
    if let Some((name, value)) = header {
        request = request.header(name, value);
    }
    read_text(&mut request.call()?)
}

fn get_json(url: &str, header: Option<(&str, &str)>) -> Result<Value> {
    Ok(serde_json::from_str(&get_text(url, header)?)?)
}

fn read_text(response: &mut Response) -> Result<String> {
    if !response.status().is_success() {
        bail!("HTTP {}", response.status());
    }
    Ok(response
        .body_mut()
        .with_config()
        .limit(50_000_000)
        .read_to_string()?)
}

fn read_json(response: &mut Response) -> Result<Value> {
    Ok(serde_json::from_str(&read_text(response)?)?)
}

/// True unless the site is unreachable or its proxy says so. A login page or a 404 is an answer.
fn answers(url: &str) -> bool {
    http()
        .get(url)
        .call()
        .is_ok_and(|response| response.status().as_u16() < 500)
}

fn env(name: &str) -> Result<String> {
    std::env::var(name).with_context(|| name.to_string())
}

fn code_dir() -> Result<PathBuf> {
    Ok(PathBuf::from(env("HOME")?).join("code"))
}

// --- Small helpers ------------------------------------------------------------------------

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

/// The list at this key, or nothing.
fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn parse_time(when: &str) -> Result<DateTime<Local>> {
    let when = DateTime::parse_from_rfc3339(when).with_context(|| format!("time “{when}”"))?;
    Ok(when.with_timezone(&Local))
}

fn clock(when: DateTime<Local>) -> String {
    match (Local::now().date_naive() - when.date_naive()).num_days() {
        0 => when.format("today at %H:%M"),
        1 => when.format("yesterday at %H:%M"),
        _ => when.format("on %-d %b at %H:%M"),
    }
    .to_string()
}

fn plural(count: i64, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// “a”, “a and b” or “a, b and c”.
fn enumerate(words: &[String]) -> String {
    match words {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => words.concat(),
    }
}

#[cfg(test)]
fn texts(news: &[Item]) -> Vec<&str> {
    news.iter().map(|item| item.text.as_str()).collect()
}
