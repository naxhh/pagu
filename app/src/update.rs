//! Keeps pagu up to date with its releases on Forgejo, through the `fj` that is already
//! signed in on this PC. Minor releases install by themselves; major ones ask first.

use std::{
    env, fs,
    os::windows::process::CommandExt,
    process::Command,
    thread,
    time::Duration,
};

use semver::Version;
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::log;

const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
const RELEASE: [&str; 5] = ["-H", "TODO-your-forgejo-domain", "release", "-r", "TODO-your-user/pagu"];

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn watch_releases(app: AppHandle) {
    if cfg!(debug_assertions) {
        return;
    }
    thread::spawn(move || {
        // Give the previous version time to close, so its file can be deleted.
        thread::sleep(Duration::from_secs(10));
        loop {
            if let Err(error) = check(&app) {
                eprintln!("could not check for updates: {error}");
            }
            thread::sleep(CHECK_EVERY);
        }
    });
}

fn check(app: &AppHandle) -> Result<()> {
    let _ = fs::remove_file(env::current_exe()?.with_extension("old.exe"));
    let current = &app.package_info().version;
    match newest(&run(Command::new("fj").args(RELEASE).arg("list"))?) {
        Some(latest) if latest.major > current.major => app.emit("update", latest.to_string())?,
        Some(latest) if latest > *current => install(app, &latest)?,
        _ => {}
    }
    Ok(())
}

/// The user accepted a major release.
#[tauri::command(async)]
pub fn install_update(app: AppHandle, version: String) -> std::result::Result<(), String> {
    let version = Version::parse(&version).map_err(|error| error.to_string())?;
    install(&app, &version).map_err(|error| error.to_string())
}

/// Replaces this program with the released one and starts it.
fn install(app: &AppHandle, version: &Version) -> Result<()> {
    let exe = env::current_exe()?;
    let (new, old) = (exe.with_extension("new.exe"), exe.with_extension("old.exe"));
    let _ = fs::remove_file(&new);
    let tag = format!("v{version}");
    run(Command::new("fj").args(RELEASE).args(["asset", "download", &tag, "pagu.exe", "-o"]).arg(&new))?;

    // A broken download, or a release built from the wrong version, stops here.
    let found = run(Command::new(&new).arg("--version"))?;
    if found.trim() != version.to_string() {
        return Err(format!("{tag} says it is version {}", found.trim()).into());
    }

    // Windows lets a running program be renamed, but not overwritten.
    fs::rename(&exe, &old)?;
    if let Err(error) = fs::rename(&new, &exe).and_then(|_| Command::new(&exe).spawn()) {
        fs::rename(&old, &exe)?;
        return Err(error.into());
    }
    log::write(&format!("updating to {version}"));
    app.exit(0);
    Ok(())
}

fn run(command: &mut Command) -> Result<String> {
    let output = command.creation_flags(CREATE_NO_WINDOW).output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

/// `releases` has one tag per line, such as "v1.2.3".
fn newest(releases: &str) -> Option<Version> {
    releases
        .lines()
        .filter_map(|line| Version::parse(line.trim().strip_prefix('v')?).ok())
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_compares_numbers_and_skips_other_tags() {
        assert_eq!(newest("nightly \nv0.9.0 \nv0.10.1 \nv0.2.0 \n"), Some(Version::new(0, 10, 1)));
        assert_eq!(newest(""), None);
    }
}
