# pagu app

The desktop crab. It reads its news from the [server](../server) and hides in its shell when it cannot reach it.
The Debug menu shows each behaviour with made-up news.

    cargo run --release

- `src/main.rs`: window, tray, dragging, click-through, fullscreen.
- `src/update.rs`: updates from the releases on Forgejo, through `fj`.
- `src/log.rs`: writes `%APPDATA%\TODO.your-domain.pagu\pagu.log`, which says when pagu started and closed, and why.
- `ui/`: the page. Each file in `ui/styles/` is one style; to remove one, delete it and its line in `ui/index.html`.
- Each bubble has icons to open the news, to open it in T3 Code, and to snooze it for a day, a week or a month.
- The six lights of the rack are green. Each T3 thread or PR waiting turns one yellow: hover to read it,
  click to open it, right-click to dismiss it. All turn red when something is broken. Right-clicking a bubble dismisses any other news.
- `ui/acts.js`: what an idle crab does by itself. The Debug menu can play each one.

## Start with Windows

The installed copy is `%LOCALAPPDATA%\pagu\pagu.exe`. Once per PC, in PowerShell:

    Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Run pagu "`"$env:LOCALAPPDATA\pagu\pagu.exe`""

Only one pagu runs at a time, so close it before `cargo run`.

## Releases

pagu looks for a new release when it starts and every hour. A new minor or patch version installs by itself.
A new major version arrives as news, and installs when you click it. It needs `fj` signed in to your Forgejo.

To release: set the version in `Cargo.toml`, merge it to main, and run `./release.sh` from Git Bash on a Windows PC.
