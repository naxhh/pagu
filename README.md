# pagu

> **Note:** this is a one-off export to share the code with some interested people. It is not a maintained project.

<img src="docs/pagu.png" width="560" alt="pagu in its three art styles: flat, pixel art and notebook doodle" />

pagu is a hermit crab, named after [*Pagurus*](https://en.wikipedia.org/wiki/Pagurus), a genus of hermit crabs.
The real ones live in empty sea snail shells. This one lives on your Windows desktop, with a server rack for a shell,
and brings you news from the homelab.

- [`app/`](app): the Windows desktop app.
- [`server/`](server): the service that feeds it.

## Before you run your fork

pagu is written for one homelab, and the private values were taken out of this copy. It builds as it is, but it
does not work until you fill in your own ids and domains:

- **Domains:** search for `TODO` in `app/` and `server/`. Every site, the Forgejo host and the app identifier
  in `app/tauri.conf.json` are placeholders.
- **Addresses:** `TODO-your-...-ip` in `server/src/sources/mod.rs` and `server/src/sources/home.rs`.
  `TODO-your-pagu-server-ip` in `app/ui/main.js` and `app/tauri.conf.json` is the machine that runs `server/`.
- **Names:** `TODO-your-user` is your Forgejo user and `TODO-your-server` the machine with your repos. The code also
  expects repos called `infra` and `deploy-action`.
- **Sites with another name:** `host` in `server/src/sources/sites.rs` maps your blackbox probes to their domains.
- **Home Assistant:** the entity ids in `server/src/sources/home.rs` and `server/src/sources/weather.rs` are made up.
  Put yours, or remove the checks you don't need. `sensor.pending_actions` is a template sensor with a list of
  texts in its `acciones` attribute.

API keys never go in the repo. The server reads them from env files, see [`server/README.md`](server/README.md).
