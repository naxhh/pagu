# pagu server

Collects news from the homelab and serves it as JSON. It only reads. Written in Rust: one thread per source keeps the latest news in memory.

    GET http://TODO-your-pagu-server-ip:8770/news

```json
{
  "news": [{"id": "…", "level": "ask", "text": "…", "url": "…", "draft": null, "source": "ci", "since": "…", "card": null}],
  "sources": {"ci": {"ok": true, "checked_at": "…"}}
}
```

A `draft` is a `t3code://new` link with a prompt about that news, for the app's T3 Code icon.

News comes most important first. An `id` stays the same while the news does, so the app can remember what you have seen.

| level | meaning | the crab |
|---|---|---|
| `alert` | something is broken | looks worried |
| `ask` | something waits for you | brings it in its claw |
| `flash` | something nice just happened | shows it once and never again |
| `info` | worth knowing | tells you when you hover |

| source | what it reports | read with |
|---|---|---|
| agents | T3 threads with a question, finished or failed | `t3 thread list` |
| limits | Claude limits over 80% | `t3 usage limits` |
| birds | a `flash` the first time each species is heard in the day, kept for 15 minutes, or all day if it was never heard before. A summary of the week on Sunday evening | BirdNET-Go API |
| ci | jobs whose latest run failed, stuck jobs, upgrades to review on infra (with a T3 Code draft asking for the changelog), other open PRs | `fj` |
| github | replies, mentions and review requests of the last 3 days | `gh` |
| backups | backups with no success for 26 hours (media restic, Proxmox copy to the storage box), half-done restic backups, machines with no backup job | `ops metrics`, `ops logs` |
| servers | machines that went down or restarted, full disks, disks full within 30 days, out of memory | `ops metrics` |
| disks | disks that are failing or cannot read some parts, ZFS pools with errors or not online, disk data that stopped arriving, and an `info` for machines that need a reboot or have updates to install (the updates with a T3 Code draft) | `ops metrics` |
| drift | stacks that are not what `main` of infra says, seen twice in a row | `git fetch`, `ops stacks diff` |
| work | uncommitted changes and unpushed commits under `~/code` and their worktrees, untouched for 1 to 30 days, with a T3 Code draft to go through them | `git` |
| stacks | stopped stacks, and serious trouble in the logs of every stack | `ops stacks list`, `ops logs` |
| containers | any container that keeps restarting, stopped with an error, is unhealthy, just crashed, or keeps logging the same error | `ops stacks list`, `ops metrics`, `ops logs` |
| media | episodes and films out today, a `flash` when they are ready to watch, requests in Seerr, downloads waiting for a manual import, new and failed downloads, broken indexers, Sonarr/Radarr/Prowlarr not answering | Sonarr, Radarr and Seerr API, `ops logs`, `/ping` |
| sites | sites that did not answer for 10 minutes, certificates about to expire | `ops metrics` |
| home | the "Atención" list (a battery at 10% or less waits for you), heat pump, cat feeder, Zigbee, printer, updates, backup, shopping list | Home Assistant API |
| photos | a `flash` each morning with the memories of the day | Immich API |
| football | a `flash` when LaLiga starts and stops blocking IPs on Masmovil | hayahora.futbol |
| weather | a `flash` before it rains and on evenings with frost at night, each once a day at most | Home Assistant API |
| books | the Telegram bridge without a session or without connection | `ops logs` |

If a source cannot be read for 15 minutes, that is news too.

Log lines can contain API keys. Before one is passed on, `logs::explain` hides anything that looks like a secret. News from
logs links to those lines in Grafana.
There is no login: anyone on the LAN can read the news.

## Add news

Return `Item`s from a module in `src/sources/`, and list new modules in `all()`. For a flash card use `Level::Flash` and give
the item an `id` that never repeats. A `Card` tells the app what it is about, so it can act it out, like
`{"kind": "bird", "name": "Faisán Vulgar", "new": true}`; without one it only shows the text. It has to stay in
the news for a few minutes at least, so the app gets it.

## Run

It runs on your server as a systemd user service. `run.sh` loads the credentials for `ops` and Home Assistant from their
usual files, and `SONARR_API_KEY`, `RADARR_API_KEY`, `SEERR_API_KEY` and `IMMICH_API_KEY` from `~/.config/pagu/env`.

To install it, or to update it after a merge, from this folder on your server:

    cargo test && cargo build --release
    install -D -t ~/.local/share/pagu-server target/release/pagu-server run.sh
    install -D -m 644 -t ~/.config/systemd/user pagu-server.service
    systemctl --user daemon-reload
    systemctl --user enable pagu-server
    systemctl --user restart pagu-server

Its errors are in `journalctl --user -u pagu-server`. To try a change next to the real one: `PAGU_PORT=8771 ./run.sh`,
with the binary next to `run.sh`.
