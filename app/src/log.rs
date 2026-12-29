//! `pagu.log`, next to the settings: when pagu starts, when it closes and why.
//!
//! A killed program cannot write its last line. So pagu also keeps the time in `pagu.alive`
//! while it runs, and deletes that file when it closes. If the next start finds it, the last
//! run was cut off at about that time.

use std::{
    env, fs,
    io::Write,
    panic,
    path::PathBuf,
    sync::OnceLock,
    thread,
    time::Duration,
};

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

static FOLDER: OnceLock<PathBuf> = OnceLock::new();

pub fn start(identifier: &str) {
    let folder = PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(identifier);
    let _ = fs::create_dir_all(&folder);
    let alive = folder.join("pagu.alive");
    let _ = FOLDER.set(folder);

    if let Ok(last) = fs::read_to_string(&alive) {
        write(&format!("the last run was cut off after {last}: killed, crashed, or Windows shut down"));
    }
    write(&format!("started {} (process {})", env!("CARGO_PKG_VERSION"), std::process::id()));
    panic::set_hook(Box::new(|info| write(&format!("error: {info}"))));

    let _ = fs::write(&alive, now());
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(10));
        // Only if it's still there, so it doesn't come back while pagu closes.
        if alive.exists() {
            let _ = fs::write(&alive, now());
        }
    });
}

pub fn closed() {
    write("closed");
    if let Some(folder) = FOLDER.get() {
        let _ = fs::remove_file(folder.join("pagu.alive"));
    }
}

pub fn write(line: &str) {
    let Some(folder) = FOLDER.get() else { return };
    if let Ok(mut file) = fs::File::options().create(true).append(true).open(folder.join("pagu.log")) {
        let _ = writeln!(file, "{} {line}", now());
    }
}

fn now() -> String {
    let mut t = Default::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
