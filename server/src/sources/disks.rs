//! The disks and pending updates of the machines that run node_exporter: Proxmox, its backup server and the NAS.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use super::servers::{Rows, get, metric};
use super::{GRAFANA, INFRA, Item, Level, News, plural};

const DAY: f64 = 86400.0;

struct Health {
    failing: Rows,
    unreadable_sectors: Rows,
    pool_errors: Rows,
    pool_trouble: Rows,
    /// Seconds since each of the files with the disk data was written.
    data_age: Rows,
    reboot: Rows,
    upgrades: Rows,
}

pub fn collect() -> News {
    Ok(health_news(&Health {
        failing: metric("smartmon_device_smart_healthy == 0")?,
        unreadable_sectors: [
            "smartmon_current_pending_sector_raw_value > 0",
            "smartmon_offline_uncorrectable_raw_value > 0",
        ]
        .map(metric)
        .into_iter()
        .collect::<Result<Vec<_>>>()?
        .concat(),
        pool_errors: metric("zpool_vdev_errors > 0")?,
        pool_trouble: metric(r#"node_zfs_zpool_state{state!="online"} == 1"#)?,
        data_age: metric(
            r#"time() - node_textfile_mtime_seconds{file=~".*(smartmon|zpool-errors).prom"}"#,
        )?,
        reboot: metric("node_reboot_required == 1")?,
        upgrades: metric("sum by (host) (apt_upgrades_pending) > 0")?,
    }))
}

fn health_news(health: &Health) -> Vec<Item> {
    let mut news = vec![];
    let mut failing = BTreeSet::new();
    for (labels, _) in &health.failing {
        let (host, disk) = (get(labels, "host"), get(labels, "disk"));
        failing.insert((host, disk));
        news.push(Item::new(
            format!("disk-failing:{host}:{disk}"),
            Level::Alert,
            format!("The disk {disk} on {host} is failing"),
            GRAFANA,
        ));
    }
    let unreadable: BTreeSet<_> = health
        .unreadable_sectors
        .iter()
        .map(|(labels, _)| (get(labels, "host"), get(labels, "disk")))
        .filter(|disk| !failing.contains(disk))
        .collect();
    for (host, disk) in unreadable {
        news.push(Item::new(
            format!("disk-sectors:{host}:{disk}"),
            Level::Ask,
            format!("The disk {disk} on {host} has parts it cannot read. Plan to replace it"),
            GRAFANA,
        ));
    }
    let pools = |rows: &Rows| -> BTreeSet<(String, String)> {
        rows.iter()
            .map(|(labels, _)| (get(labels, "host").into(), get(labels, "zpool").into()))
            .collect()
    };
    for (host, pool) in pools(&health.pool_errors) {
        news.push(Item::new(
            format!("pool-errors:{host}:{pool}"),
            Level::Alert,
            format!("The disks of the pool {pool} on {host} have errors"),
            GRAFANA,
        ));
    }
    for (labels, _) in &health.pool_trouble {
        let (host, pool) = (get(labels, "host"), get(labels, "zpool"));
        news.push(Item::new(
            format!("pool-state:{host}:{pool}"),
            Level::Alert,
            format!("The pool {pool} on {host} is {}", get(labels, "state")),
            GRAFANA,
        ));
    }
    let mut oldest: BTreeMap<&str, f64> = BTreeMap::new();
    for (labels, seconds) in health.data_age.iter().filter(|(_, age)| *age > DAY) {
        let age = oldest.entry(get(labels, "host")).or_default();
        *age = age.max(*seconds);
    }
    for (host, seconds) in oldest {
        news.push(Item::new(
            format!("disk-data-old:{host}"),
            Level::Ask,
            format!(
                "{host} has not reported its disk health for {}",
                plural((seconds / DAY) as i64, "day")
            ),
            GRAFANA,
        ));
    }
    for (labels, _) in &health.reboot {
        let host = get(labels, "host");
        news.push(Item::new(
            format!("reboot:{host}"),
            Level::Info,
            format!("{host} needs a reboot"),
            GRAFANA,
        ));
    }
    for (labels, count) in &health.upgrades {
        let host = get(labels, "host");
        let words = format!("{host} has {} to install", plural(*count as i64, "update"));
        let prompt = format!(
            "{words}.\n\nList them with a short changelog: what changes, anything that could break and whether a reboot is needed. Then propose how to install them. Do not install anything until I answer.\n\nStart from the infra repo on TODO-your-server ({INFRA})."
        );
        news.push(
            Item::new(format!("upgrades:{host}"), Level::Info, words, GRAFANA).with_draft(&prompt),
        );
    }
    news
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::servers::parse_metric;
    use crate::sources::texts;

    fn rows(text: &str) -> Rows {
        parse_metric(text)
    }

    fn healthy() -> Health {
        Health {
            failing: rows(""),
            unreadable_sectors: rows(""),
            pool_errors: rows(""),
            pool_trouble: rows(""),
            data_age: rows(
                "{file=/var/lib/prometheus/node-exporter/smartmon.prom,host=pve,job=disks,instance=192.0.2.1:9100} 422.8\n{instance=192.0.2.2:9100,job=disks,host=pbs,file=/var/lib/prometheus/node-exporter/zpool-errors.prom} 82.8\n",
            ),
            reboot: rows(""),
            upgrades: rows(""),
        }
    }

    #[test]
    fn nothing_wrong() {
        assert!(health_news(&healthy()).is_empty());
    }

    #[test]
    fn a_failing_disk_and_unreadable_sectors() {
        let news = health_news(&Health {
            failing: rows(
                "{disk=/dev/sdb,host=pve,instance=192.0.2.1:9100,job=disks,type=sat} 0\n",
            ),
            unreadable_sectors: rows(
                "{host=pve,job=disks,smart_id=197,disk=/dev/sdb,type=sat} 8\n{host=pve,job=disks,smart_id=198,disk=/dev/sdb,type=sat} 8\n{host=qnap,job=disks,smart_id=197,disk=/dev/sda,type=sat} 2\n",
            ),
            ..healthy()
        });
        assert_eq!(
            texts(&news),
            [
                "The disk /dev/sdb on pve is failing",
                "The disk /dev/sda on qnap has parts it cannot read. Plan to replace it"
            ]
        );
        assert_eq!(news[0].level, Level::Alert);
        assert_eq!(news[0].id, "disk-failing:pve:/dev/sdb");
        assert_eq!(news[1].level, Level::Ask);
    }

    #[test]
    fn pool_errors_and_state() {
        let news = health_news(&Health {
            pool_errors: rows(
                "{host=pve,vdev=sda,zpool=mediapool,type=cksum,job=disks} 3\n{host=pve,vdev=mediapool,zpool=mediapool,type=read,job=disks} 3\n",
            ),
            pool_trouble: rows("{state=degraded,zpool=mediapool,host=pve,job=disks} 1\n"),
            ..healthy()
        });
        assert_eq!(
            texts(&news),
            [
                "The disks of the pool mediapool on pve have errors",
                "The pool mediapool on pve is degraded"
            ]
        );
        assert!(news.iter().all(|item| item.level == Level::Alert));
    }

    #[test]
    fn old_data_is_not_health() {
        let news = health_news(&Health {
            data_age: rows(
                "{file=/var/lib/prometheus/node-exporter/smartmon.prom,host=qnap,job=disks} 300000\n{file=/var/lib/prometheus/node-exporter/zpool-errors.prom,host=qnap,job=disks} 200000\n{file=/var/lib/prometheus/node-exporter/smartmon.prom,host=pve,job=disks} 80000\n",
            ),
            ..healthy()
        });
        assert_eq!(
            texts(&news),
            ["qnap has not reported its disk health for 3 days"]
        );
        assert_eq!(news[0].level, Level::Ask);
        assert_eq!(news[0].id, "disk-data-old:qnap");
    }

    #[test]
    fn reboots_and_updates_are_only_info() {
        let news = health_news(&Health {
            reboot: rows("{host=pbs,instance=192.0.2.2:9100,job=disks} 1\n"),
            upgrades: rows("{host=pbs} 194\n{host=qnap} 1\n"),
            ..healthy()
        });
        assert_eq!(
            texts(&news),
            [
                "pbs needs a reboot",
                "pbs has 194 updates to install",
                "qnap has 1 update to install"
            ]
        );
        assert!(news.iter().all(|item| item.level == Level::Info));
        assert_eq!(news[1].id, "upgrades:pbs");
        assert!(news[0].draft.is_none());
        let draft = news[2].draft.as_deref().unwrap();
        assert!(draft.starts_with("t3code://new?prompt=qnap%20has%201%20update"));
    }
}
