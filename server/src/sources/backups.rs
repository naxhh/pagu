use std::collections::BTreeSet;

use anyhow::bail;
use chrono::{Local, TimeDelta};

use super::servers::{Rows, get, metric};
use super::{Item, Level, News, PORTAINER, PROXMOX, plural, regex, run};

/// Each backup, in the words the news uses. Both run once a night, so a day and two hours late
/// is a missed one.
const BACKUPS: [(&str, &str); 2] = [
    ("media-restic", "media backup"),
    ("pbs-storagebox", "Proxmox backup copy"),
];
const LATE_HOURS: i64 = 26;

pub fn collect() -> News {
    let mut news = backup_news(&metric("time() - backup_last_success_timestamp_seconds")?)?;
    news.extend(restic_warnings(&run(&[
        "ops", "logs", "backup", "--since", "26h",
    ])?));
    let unprotected: f64 = metric("pve_not_backed_up_total")?
        .iter()
        .map(|(_, value)| value)
        .sum();
    if unprotected > 0.0 {
        let count = unprotected as i64;
        let words = format!("{} on Proxmox with no backup job", plural(count, "machine"));
        news.push(Item::new(
            format!("unprotected:{count}"),
            Level::Ask,
            words,
            PROXMOX,
        ));
    }
    Ok(news)
}

/// `ages` is the seconds since the last success of each backup. One that has none is unknown, and
/// that is an error, never silence.
fn backup_news(ages: &Rows) -> News {
    let mut news = vec![];
    for (backup, name) in BACKUPS {
        let age = ages
            .iter()
            .filter(|(labels, _)| get(labels, "backup") == backup)
            .map(|(_, seconds)| *seconds)
            .reduce(f64::min);
        let Some(age) = age else {
            bail!("no metric of the last {name}")
        };
        let hours = TimeDelta::seconds(age as i64).num_hours();
        if hours >= LATE_HOURS {
            let when = Local::now() - TimeDelta::seconds(age as i64);
            news.push(Item::new(
                format!("backup-missed:{backup}:{}", when.to_utc().date_naive()),
                Level::Alert,
                format!(
                    "The {name} did not run. The last one was {} ago",
                    plural(hours, "hour")
                ),
                PORTAINER,
            ));
        }
    }
    Ok(news)
}

fn restic_warnings(log: &str) -> Vec<Item> {
    let warning = regex(r"WARN: (backup|forget/prune|check) exited (\d+)");
    let steps: BTreeSet<_> = warning
        .captures_iter(log)
        .map(|found| found.extract().1)
        // 3 means some files changed while being read, which is normal for live databases.
        .filter(|found| *found != ["backup", "3"])
        .map(|[step, _]| step)
        .collect();
    let today = Local::now().date_naive();
    steps
        .into_iter()
        .map(|step| {
            let what = match step {
                "backup" => "copy the files",
                "check" => "verify the copies",
                _ => "clean up old copies",
            };
            Item::new(
                format!("backup-warning:{today}:{step}"),
                Level::Alert,
                format!("The media backup could not {what}"),
                PORTAINER,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::texts;

    fn ages(media: f64, pbs: f64) -> Rows {
        crate::sources::servers::parse_metric(&format!(
            "{{backup=media-restic,instance=3957c6aa1f92,job=integrations/unix,host=media}} {media}\n{{job=disks,instance=192.0.2.2:9100,host=pbs,backup=pbs-storagebox}} {pbs}\n"
        ))
    }

    #[test]
    fn fresh_and_missed() {
        assert!(backup_news(&ages(74249.0, 69692.0)).unwrap().is_empty());
        let news = backup_news(&ages(74249.0, 40.0 * 3600.0)).unwrap();
        assert_eq!(
            texts(&news),
            ["The Proxmox backup copy did not run. The last one was 40 hours ago"]
        );
        assert_eq!(news[0].level, Level::Alert);
        assert!(news[0].id.starts_with("backup-missed:pbs-storagebox:"));
    }

    #[test]
    fn a_backup_with_no_metric_is_an_error_not_silence() {
        let only_media = ages(100.0, 100.0)
            .into_iter()
            .filter(|(labels, _)| get(labels, "backup") == "media-restic")
            .collect();
        assert!(backup_news(&only_media).is_err());
        assert!(backup_news(&vec![]).is_err());
    }

    #[test]
    fn changed_files_are_not_a_warning() {
        assert!(restic_warnings("WARN: backup exited 3").is_empty());
        assert_eq!(
            texts(&restic_warnings("WARN: check exited 1")),
            ["The media backup could not verify the copies"]
        );
    }
}
