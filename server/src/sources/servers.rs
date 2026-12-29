//! Proxmox, its machines and their disks.

use std::collections::{HashMap, HashSet};

use anyhow::Result;
use chrono::{Local, TimeDelta};

use super::{GRAFANA, Item, Level, News, PROXMOX, clock, logs, plural, regex, run};

pub type Labels = HashMap<String, String>;
pub type Rows = Vec<(Labels, f64)>;

/// The labels and value of each result of a PromQL query.
pub fn metric(query: &str) -> Result<Rows> {
    Ok(parse_metric(&run(&["ops", "metrics", query])?))
}

pub fn parse_metric(output: &str) -> Rows {
    let line = regex(r"(?m)^\{(.*)\} (\S+)$");
    // A value can contain commas, so a label ends where the next `,name=` starts.
    let label = regex(r"(?:^|,)(\w+)=");
    let mut rows = vec![];
    for found in line.captures_iter(output) {
        let (_, [labels, value]) = found.extract();
        let Ok(value) = value.parse() else { continue };
        let starts: Vec<_> = label.captures_iter(labels).collect();
        let ends = starts
            .iter()
            .skip(1)
            .map(|next| next.get_match().start())
            .chain([labels.len()]);
        let named = starts.iter().zip(ends);
        let named = named.map(|(start, end)| {
            (
                start[1].to_string(),
                labels[start.get_match().end()..end].to_string(),
            )
        });
        rows.push((named.collect(), value));
    }
    rows
}

pub fn get<'a>(labels: &'a Labels, name: &str) -> &'a str {
    labels.get(name).map_or("unknown", String::as_str)
}

fn last_part(id: &str) -> &str {
    id.rsplit('/').next().unwrap_or(id)
}

struct Machines {
    names: HashMap<String, String>,
    /// The ones that were on lately. One that has been off for days is off on purpose.
    expected: HashSet<String>,
    up: Rows,
    uptime: Rows,
    disk: Rows,
    days_left: Rows,
}

pub fn collect() -> News {
    let id = |labels: &Labels| get(labels, "id").to_string();
    let mut news = server_news(&Machines {
        names: metric("pve_guest_info")?
            .iter()
            .map(|(labels, _)| (id(labels), get(labels, "name").to_string()))
            .collect(),
        expected: metric("max_over_time(pve_up[2d])")?
            .iter()
            .filter(|(_, up)| *up == 1.0)
            .map(|(labels, _)| id(labels))
            .collect(),
        up: metric("pve_up")?,
        uptime: metric("pve_uptime_seconds")?,
        disk: metric("pve_disk_usage_bytes / pve_disk_size_bytes")?,
        days_left: metric(
            r#"(pve_disk_size_bytes{id=~"storage/.*"} - pve_disk_usage_bytes) / (deriv(pve_disk_usage_bytes{id=~"storage/.*"}[7d]) > 0) / 86400"#,
        )?,
    });
    for (labels, _) in metric("increase(container_oom_events_total[1h]) > 0")? {
        let host = get(&labels, "host");
        news.push(Item::new(
            format!("oom:{host}"),
            Level::Alert,
            format!("Something on {host} ran out of memory"),
            logs::link(
                &[("host", host)],
                "(?i)out of memory|oom|cannot allocate memory",
                2,
            ),
        ));
    }
    for (labels, _) in metric("up == 0")? {
        let job = get(&labels, "job");
        news.push(Item::new(
            format!("scrape:{job}"),
            Level::Alert,
            format!("No metrics from {job}, so I may miss things"),
            GRAFANA,
        ));
    }
    // This machine is a VM, and Proxmox cannot see how full its disk is.
    news.extend(full_disk(
        "TODO-your-server",
        disk_used(&run(&["df", "--output=used,size", "/"])?)?,
    ));
    Ok(news)
}

fn disk_used(df: &str) -> Result<f64> {
    let numbers: Vec<f64> = df
        .split_whitespace()
        .filter_map(|word| word.parse().ok())
        .collect();
    let [used, size] = numbers[..] else {
        anyhow::bail!("unexpected output from df")
    };
    Ok(used / size)
}

fn server_news(machines: &Machines) -> Vec<Item> {
    let mut news = vec![];
    let name = |id: &str| machines.names.get(id).cloned();
    for (labels, up) in &machines.up {
        let id = get(labels, "id");
        if *up == 0.0 && machines.expected.contains(id) {
            let name = name(id).unwrap_or(last_part(id).into());
            news.push(Item::new(
                format!("down:{id}"),
                Level::Alert,
                format!("{name} is down"),
                PROXMOX,
            ));
        }
    }
    for (labels, seconds) in &machines.uptime {
        let id = get(labels, "id");
        if *seconds > 0.0 && *seconds < 86400.0 {
            let started = Local::now() - TimeDelta::seconds(*seconds as i64);
            let words = format!(
                "{} restarted {}",
                name(id).unwrap_or("Proxmox".into()),
                clock(started)
            );
            news.push(Item::new(
                format!("restart:{id}:{}", started.to_utc().date_naive()),
                Level::Info,
                words,
                PROXMOX,
            ));
        }
    }
    for (labels, used) in &machines.disk {
        let id = get(labels, "id");
        news.extend(full_disk(&name(id).unwrap_or(last_part(id).into()), *used));
    }
    for (labels, days) in &machines.days_left {
        if *days < 30.0 {
            let name = last_part(get(labels, "id"));
            let words = format!(
                "At this pace {name} will be full in {}",
                plural(*days as i64, "day")
            );
            news.push(Item::new(
                format!("filling:{name}"),
                Level::Ask,
                words,
                PROXMOX,
            ));
        }
    }
    news
}

fn full_disk(name: &str, used: f64) -> Option<Item> {
    let (level, kind) = match used {
        0.95.. => (Level::Alert, "alert"),
        0.85.. => (Level::Ask, "ask"),
        _ => return None,
    };
    Some(Item::new(
        format!("disk:{name}:{kind}"),
        level,
        format!("The disk of {name} is {:.0}% full", used * 100.0),
        PROXMOX,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;

    fn row(id: &str, value: f64) -> (Labels, f64) {
        (HashMap::from([("id".into(), id.into())]), value)
    }

    #[test]
    fn metric_labels_can_contain_commas() {
        let rows = parse_metric("{content=images,rootdir,id=storage/pve/x} 1\n(no data)\n");
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (get(&rows[0].0, "content"), get(&rows[0].0, "id"), rows[0].1),
            ("images,rootdir", "storage/pve/x", 1.0)
        );
    }

    #[test]
    fn ignores_machines_that_were_already_off() {
        let news = server_news(&Machines {
            names: HashMap::from([
                ("lxc/1".into(), "web".into()),
                ("lxc/2".into(), "old".into()),
            ]),
            expected: HashSet::from(["lxc/1".into()]),
            up: vec![row("lxc/1", 0.0), row("lxc/2", 0.0)],
            uptime: vec![row("lxc/2", 0.0)],
            disk: vec![row("storage/pve/pool", 0.91), row("lxc/1", 0.5)],
            days_left: vec![row("storage/pve/pool", 12.4)],
        });
        assert_eq!(
            texts(&news),
            [
                "web is down",
                "The disk of pool is 91% full",
                "At this pace pool will be full in 12 days"
            ]
        );
    }

    #[test]
    fn reads_df() {
        assert_eq!(disk_used("     Used 1K-blocks\n 50 200\n").unwrap(), 0.25);
        assert_eq!(full_disk("x", 0.97).unwrap().level, Level::Alert);
    }
}
