//! The sites behind the proxy and their certificates, as the blackbox probes in Grafana see them.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::bail;
use chrono::{DateTime, Utc};

use super::servers::{Rows, get, metric};
use super::{Item, Level, News, plural};

const PROBE: &str = "integrations/blackbox/";

pub fn collect() -> News {
    let probes = metric("min_over_time(probe_success[10m])")?;
    if probes.is_empty() {
        bail!("no site probes in the metrics")
    }
    Ok(site_news(
        &probes,
        &metric("probe_ssl_earliest_cert_expiry > 0")?,
    ))
}

/// The probes are named after the site, except for two sites that are not `name.TODO-your-domain`.
fn host(job: &str) -> String {
    match job.trim_start_matches(PROBE) {
        "main-site" => "TODO-your-domain".into(),
        "another-site" => "www.TODO-another-domain".into(),
        name => format!("{name}.TODO-your-domain"),
    }
}

/// `probes` is the lowest `probe_success` of the last 10 minutes, so a deploy or a hiccup is not
/// news. `certificates` is the expiry time of each site that has one, which tells http from https.
fn site_news(probes: &Rows, certificates: &Rows) -> Vec<Item> {
    let ends: Vec<_> = certificates
        .iter()
        .filter_map(|(labels, end)| {
            let end = DateTime::from_timestamp(*end as i64, 0)?;
            Some((host(get(labels, "job")), end))
        })
        .collect();
    let down: BTreeMap<_, _> = probes
        .iter()
        .filter(|(_, success)| *success == 0.0)
        .map(|(labels, _)| {
            let host = host(get(labels, "job"));
            let scheme = if ends.iter().any(|(secure, _)| *secure == host) {
                "https"
            } else {
                "http"
            };
            let url = format!("{scheme}://{host}/");
            (host, url)
        })
        .collect();
    let mut news = down_news(&down);
    news.extend(certificate_news(&ends));
    news
}

fn down_news(down: &BTreeMap<String, String>) -> Vec<Item> {
    if down.len() > 3 {
        let hosts: Vec<_> = down.keys().cloned().collect();
        let words = format!("{} sites are down: {}", down.len(), hosts.join(", "));
        return vec![Item::new("sites-down", Level::Alert, words, "")];
    }
    down.iter()
        .map(|(host, url)| {
            Item::new(
                format!("site-down:{host}"),
                Level::Alert,
                format!("{host} is down"),
                url.as_str(),
            )
        })
        .collect()
}

/// One item per certificate, since many sites share the wildcard one.
fn certificate_news(ends: &[(String, DateTime<Utc>)]) -> Vec<Item> {
    let mut hosts: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for (host, end) in ends {
        hosts.entry(*end).or_default().insert(host.as_str());
    }
    let mut news = vec![];
    for (end, names) in hosts {
        let days = (end - Utc::now()).num_days();
        let Some(first) = names.first().filter(|_| days < 14) else {
            continue;
        };
        let others = match names.len() - 1 {
            0 => String::new(),
            count => format!(" and {}", plural(count as i64, "other site")),
        };
        let level = if days < 5 { Level::Alert } else { Level::Ask };
        let words = format!(
            "The certificate of {first}{others} expires in {}",
            plural(days, "day")
        );
        news.push(Item::new(
            format!("certificate:{}:{first}", end.date_naive()),
            level,
            words,
            "",
        ));
    }
    news
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::servers::parse_metric;
    use crate::sources::texts;
    use chrono::TimeDelta;

    fn probes(down: &[&str]) -> Rows {
        let jobs = [
            "bazarr",
            "transmission",
            "sonarr",
            "blog",
            "main-site",
            "another-site",
        ];
        let lines: String = jobs
            .iter()
            .map(|job| {
                let up = i32::from(!down.contains(job));
                format!("{{job=integrations/blackbox/{job},host=prod,instance=prometheus.exporter.blackbox.probes}} {up}\n")
            })
            .collect();
        parse_metric(&lines)
    }

    fn certificates(end: i64) -> Rows {
        let lines: String = ["blog", "main-site", "another-site"]
            .iter()
            .map(|job| format!("{{host=prod,job=integrations/blackbox/{job},instance=prometheus.exporter.blackbox.probes}} {end}\n"))
            .collect();
        parse_metric(&lines)
    }

    const FAR: i64 = 4_000_000_000;

    #[test]
    fn a_site_down_links_to_its_url() {
        let news = site_news(
            &probes(&["transmission", "blog", "main-site"]),
            &certificates(FAR),
        );
        assert_eq!(
            texts(&news),
            [
                "TODO-your-domain is down",
                "blog.TODO-your-domain is down",
                "transmission.TODO-your-domain is down"
            ]
        );
        assert_eq!(news[1].id, "site-down:blog.TODO-your-domain");
        assert_eq!(news[1].url, "https://blog.TODO-your-domain/");
        assert_eq!(news[2].url, "http://transmission.TODO-your-domain/");
        assert!(site_news(&probes(&[]), &certificates(FAR)).is_empty());
    }

    #[test]
    fn many_sites_down_are_one_item() {
        let down = ["bazarr", "transmission", "sonarr", "blog"];
        let news = site_news(&probes(&down), &certificates(FAR));
        assert_eq!(
            texts(&news),
            [
                "4 sites are down: bazarr.TODO-your-domain, blog.TODO-your-domain, sonarr.TODO-your-domain, transmission.TODO-your-domain"
            ]
        );
        assert_eq!(news[0].id, "sites-down");
    }

    #[test]
    fn the_two_sites_with_another_name() {
        assert_eq!(host("integrations/blackbox/main-site"), "TODO-your-domain");
        assert_eq!(
            host("integrations/blackbox/another-site"),
            "www.TODO-another-domain"
        );
        assert_eq!(host("integrations/blackbox/git"), "git.TODO-your-domain");
    }

    #[test]
    fn one_item_per_certificate() {
        let end = Utc::now() + TimeDelta::hours(10 * 24 + 1);
        let mut rows = certificates(end.timestamp());
        rows.extend(certificates(FAR));
        let news = site_news(&probes(&[]), &rows);
        assert_eq!(
            texts(&news),
            ["The certificate of TODO-your-domain and 2 other sites expires in 10 days"]
        );
        assert_eq!(news[0].level, Level::Ask);
        let soon = Utc::now() + TimeDelta::hours(3 * 24 + 1);
        let news = site_news(&probes(&[]), &certificates(soon.timestamp()));
        assert_eq!(news[0].level, Level::Alert);
    }
}
