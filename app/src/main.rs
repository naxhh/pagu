#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod log;
mod update;

use std::{
    fs,
    path::PathBuf,
    ptr,
    sync::{
        atomic::{AtomicU32, Ordering},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, RunEvent, State, WebviewWindow, WindowEvent, Wry,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT, WAIT_TIMEOUT},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    System::Threading::{CreateMutexW, WaitForSingleObject},
    UI::{
        Shell::ShellExecuteW,
        WindowsAndMessaging::{
            GetAncestor, GetClassNameW, GetCursorPos, GetWindowRect, WindowFromPoint, GA_ROOT, SW_SHOWNORMAL,
        },
    },
};

/// Empty space (CSS px) on each side of the crab. It may hang off the screen edge.
const SIDE_MARGIN: f64 = 90.0;

/// How often the crab changes style when "Change every hour" is on.
const ROTATE_EVERY: Duration = Duration::from_secs(60 * 60);

/// How fast the crab crosses the screen, in CSS px per second.
const WALK_SPEED: f64 = 260.0;

/// Goes up when a walk starts or the user picks the crab up, which ends the walk before it.
static WALK: AtomicU32 = AtomicU32::new(0);

/// Made-up news to try each behaviour, in the Debug menu.
const BEHAVIOURS: [(&str, &str); 5] = [
    ("idle", "Idle"),
    ("news", "Bring news"),
    ("worried", "Worried"),
    ("bird", "Spot a bird"),
    ("hiding", "Hide in shell (offline)"),
];

/// What an idle crab does by itself, in the Debug menu.
const ACTS: [(&str, &str); 16] = [
    ("look", "Look around"),
    ("snap", "Claw snaps"),
    ("tap", "Leg tap"),
    ("wipe", "Eye clean"),
    ("stretch", "Stretch"),
    ("shuffle", "Shell shuffle"),
    ("repair", "Rack repair"),
    ("bubbles", "Bubbles"),
    ("snack", "Snack"),
    ("stroll", "Little stroll"),
    ("dance", "Dance"),
    ("nap", "Nap"),
    ("startle", "Startled"),
    ("dizzy", "Dizzy"),
    ("coffee", "Coffee at night"),
    ("snowflake", "Snowflake"),
];

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    position: Option<(i32, i32)>,
    style: String,
    rotate: bool,
    muted: bool,
}

/// The menu, shared by the tray icon and right-clicking the crab.
struct CrabMenu {
    menu: Menu<Wry>,
    styles: Vec<CheckMenuItem<Wry>>,
}

type SharedSettings = Mutex<Settings>;

#[derive(Deserialize)]
struct Style {
    id: String,
    name: String,
}

fn settings_path(app: &AppHandle) -> PathBuf {
    app.path().app_config_dir().unwrap().join("settings.json")
}

fn load_settings(app: &AppHandle) -> Settings {
    fs::read(settings_path(app))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn update_settings(app: &AppHandle, change: impl FnOnce(&mut Settings)) {
    let state = app.state::<SharedSettings>();
    let mut settings = state.lock().unwrap();
    change(&mut settings);
    let path = settings_path(app);
    let _ = fs::create_dir_all(path.parent().unwrap());
    if let Err(error) = fs::write(path, serde_json::to_vec_pretty(&*settings).unwrap()) {
        eprintln!("could not save settings: {error}");
    }
}

/// Window positions that keep the crab inside one screen and above the taskbar.
struct Limits {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// The limits of the screen the window is on when its corner is at x, y.
fn limits(window: &WebviewWindow, x: i32, y: i32) -> tauri::Result<Option<Limits>> {
    let size = window.outer_size()?;
    let (width, height) = (size.width as i32, size.height as i32);
    let monitor = window
        .monitor_from_point((x + width / 2) as f64, (y + height / 2) as f64)?
        .or(window.primary_monitor()?);
    let Some(monitor) = monitor else {
        return Ok(None);
    };
    let area = monitor.work_area();
    let margin = (SIDE_MARGIN * monitor.scale_factor()) as i32;
    Ok(Some(Limits {
        left: area.position.x - margin,
        top: area.position.y,
        right: area.position.x + area.size.width as i32 - width + margin,
        bottom: area.position.y + area.size.height as i32 - height,
    }))
}

/// Moves the window as close to x, y as the limits allow.
fn place(window: &WebviewWindow, x: i32, y: i32) -> tauri::Result<()> {
    let Some(limits) = limits(window, x, y)? else {
        return Ok(());
    };
    let x = x.max(limits.left).min(limits.right);
    let y = y.max(limits.top).min(limits.bottom);
    window.set_position(PhysicalPosition::new(x, y))?;

    // The crab always looks towards the middle of the screen, so it never walks off it.
    window.emit("faces-left", x > (limits.left + limits.right) / 2)
}

/// Walks to the nearest bottom corner of the screen, or back to where the user left the crab.
#[tauri::command(async)]
fn walk(window: WebviewWindow, settings: State<SharedSettings>, to_corner: bool) -> tauri::Result<()> {
    let this_walk = WALK.fetch_add(1, Ordering::Relaxed) + 1;
    let from = window.outer_position()?;
    let home = match settings.lock().unwrap().position {
        Some(position) => position,
        None => default_position(&window)?,
    };
    let (to, faces_left) = match limits(&window, from.x, from.y)? {
        Some(limits) if to_corner => {
            let left_corner = from.x < (limits.left + limits.right) / 2;
            let x = if left_corner { limits.left } else { limits.right };
            ((x, limits.bottom), left_corner)
        }
        _ => (home, home.0 < from.x),
    };
    window.emit("faces-left", faces_left)?;

    let (dx, dy) = ((to.0 - from.x) as f64, (to.1 - from.y) as f64);
    let seconds = dx.hypot(dy) / (WALK_SPEED * window.scale_factor()?);
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < seconds {
        if WALK.load(Ordering::Relaxed) != this_walk {
            return Ok(());
        }
        let done = start.elapsed().as_secs_f64() / seconds;
        let (x, y) = (from.x + (dx * done) as i32, from.y + (dy * done) as i32);
        window.set_position(PhysicalPosition::new(x, y))?;
        thread::sleep(Duration::from_millis(16));
    }
    if to_corner {
        window.set_position(PhysicalPosition::new(to.0, to.1))
    } else {
        place(&window, to.0, to.1)
    }
}

/// Called once the page has loaded. The page owns the list of styles.
#[tauri::command]
fn start(
    app: AppHandle,
    window: WebviewWindow,
    settings: State<SharedSettings>,
    styles: Vec<Style>,
) -> tauri::Result<Settings> {
    let mut settings = settings.lock().unwrap().clone();
    if !styles.iter().any(|style| style.id == settings.style) {
        settings.style = styles[0].id.clone();
    }

    build_tray(&app, &styles, &settings)?;
    let (x, y) = match settings.position {
        Some(position) => position,
        None => default_position(&window)?,
    };
    place(&window, x, y)?;
    window.set_ignore_cursor_events(true)?;
    watch_desktop(window)?;
    rotate_styles(app.clone());
    update::watch_releases(app);
    Ok(settings)
}

/// `id` is a menu item id, such as "style:flat".
fn set_style(app: &AppHandle, id: &str) {
    for item in &app.state::<CrabMenu>().styles {
        let _ = item.set_checked(item.id().as_ref() == id);
    }
    let style = id.trim_start_matches("style:");
    update_settings(app, |settings| settings.style = style.into());
    let _ = app.emit("style", style);
}

fn rotate_styles(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(ROTATE_EVERY);
        let settings = app.state::<SharedSettings>().lock().unwrap().clone();
        if !settings.rotate {
            continue;
        }
        let current = format!("style:{}", settings.style);
        let crab_menu = app.state::<CrabMenu>();
        let ids: Vec<&str> = crab_menu.styles.iter().map(|item| item.id().as_ref()).collect();
        let index = ids.iter().position(|id| *id == current).unwrap_or(0);
        set_style(&app, ids[(index + 1) % ids.len()]);
    });
}

fn default_position(window: &WebviewWindow) -> tauri::Result<(i32, i32)> {
    let Some(monitor) = window.primary_monitor()? else {
        return Ok((0, 0));
    };
    let area = monitor.work_area();
    let width = area.size.width as i32;
    // `place` pulls y back up to the taskbar.
    Ok((
        area.position.x + width * 3 / 4,
        area.position.y + area.size.height as i32 - window.outer_size()?.height as i32,
    ))
}

fn build_tray(app: &AppHandle, styles: &[Style], settings: &Settings) -> tauri::Result<()> {
    let style_items = styles
        .iter()
        .map(|style| {
            let checked = style.id == settings.style;
            CheckMenuItem::with_id(app, format!("style:{}", style.id), &style.name, true, checked, None::<&str>)
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let style_menu = Submenu::new(app, "Style", true)?;
    for item in &style_items {
        style_menu.append(item)?;
    }
    let rotate = CheckMenuItem::with_id(app, "rotate", "Change every hour", true, settings.rotate, None::<&str>)?;
    style_menu.append(&PredefinedMenuItem::separator(app)?)?;
    style_menu.append(&rotate)?;

    let menu = Menu::new(app)?;
    menu.append(&style_menu)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    let mute = CheckMenuItem::with_id(app, "mute", "Mute", true, settings.muted, None::<&str>)?;
    menu.append(&mute)?;
    let debug_menu = Submenu::new(app, "Debug", true)?;
    for (id, label) in BEHAVIOURS {
        debug_menu.append(&MenuItem::with_id(app, format!("mood:{id}"), label, true, None::<&str>)?)?;
    }
    let acts_menu = Submenu::new(app, "Animations", true)?;
    for (id, label) in ACTS {
        acts_menu.append(&MenuItem::with_id(app, format!("act:{id}"), label, true, None::<&str>)?)?;
    }
    debug_menu.append(&acts_menu)?;
    menu.append(&debug_menu)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;

    TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .tooltip(format!("pagu {}", app.package_info().version))
        .menu(&menu)
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            if id.starts_with("style:") {
                set_style(app, id);
            } else if id == "rotate" {
                let on = rotate.is_checked().unwrap_or(false);
                update_settings(app, |settings| settings.rotate = on);
            } else if let Some(mood) = id.strip_prefix("mood:") {
                let _ = app.emit("mood", mood);
            } else if let Some(act) = id.strip_prefix("act:") {
                let _ = app.emit("act", act);
            } else if id == "mute" {
                let muted = mute.is_checked().unwrap_or(false);
                update_settings(app, |settings| settings.muted = muted);
                let _ = app.emit("muted", muted);
            } else if id == "quit" {
                log::write("Quit was picked in the menu");
                app.exit(0);
            }
        })
        .build(app)?;
    app.manage(CrabMenu { menu, styles: style_items });
    Ok(())
}

/// Async because the menu blocks the main thread until it closes, and a sync command
/// would also block the page's other calls.
#[tauri::command(async)]
fn open_menu(window: WebviewWindow, crab_menu: State<CrabMenu>) -> tauri::Result<()> {
    window.popup_menu(&crab_menu.menu)
}

/// Shows the window unless something is fullscreen on its screen, and tells the page where the cursor is.
///
/// The page needs that because a click-through window gets no mouse events, so it could
/// never notice the cursor arriving on the crab.
fn watch_desktop(window: WebviewWindow) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as isize;
    let scale = window.scale_factor()?;
    thread::spawn(move || {
        let mut visible = false;
        let mut was_inside = false;
        for tick in 0u64.. {
            if tick % 10 == 0 && visible == is_covered(hwnd as _) {
                visible = !visible;
                let _ = if visible { window.show() } else { window.hide() };
                let _ = window.emit("visible", visible);
            }

            let mut cursor = POINT::default();
            let mut rect = RECT::default();
            let found = unsafe { GetCursorPos(&mut cursor) != 0 && GetWindowRect(hwnd as _, &mut rect) != 0 };
            let inside = found
                && visible
                && (rect.left..rect.right).contains(&cursor.x)
                && (rect.top..rect.bottom).contains(&cursor.y);
            if inside || was_inside {
                let x = (cursor.x - rect.left) as f64 / scale;
                let y = (cursor.y - rect.top) as f64 / scale;
                let _ = window.emit("cursor", (x, y));
            }
            was_inside = inside;
            thread::sleep(Duration::from_millis(33));
        }
    });
    Ok(())
}

/// Whether something is fullscreen on the screen the crab is on. Other screens don't matter.
///
/// It looks at five spots, so a small window on top of a fullscreen one makes no difference.
fn is_covered(crab: HWND) -> bool {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(MonitorFromWindow(crab, MONITOR_DEFAULTTONEAREST), &mut info) };
    let screen = info.rcMonitor;
    let (width, height) = (screen.right - screen.left, screen.bottom - screen.top);

    [(1, 1), (3, 1), (2, 2), (1, 3), (3, 3)].into_iter().any(|(x, y)| {
        let spot = POINT { x: screen.left + width * x / 4, y: screen.top + height * y / 4 };
        let mut rect = RECT::default();
        let mut class = [0; 16];
        let length = unsafe {
            let window = GetAncestor(WindowFromPoint(spot), GA_ROOT);
            GetWindowRect(window, &mut rect);
            GetClassNameW(window, class.as_mut_ptr(), class.len() as i32)
        };
        let is_desktop = matches!(String::from_utf16_lossy(&class[..length as usize]).as_str(), "Progman" | "WorkerW");
        let fills_screen = rect.left <= screen.left
            && rect.top <= screen.top
            && rect.right >= screen.right
            && rect.bottom >= screen.bottom;
        fills_screen && !is_desktop
    })
}

#[tauri::command]
fn set_clickable(window: WebviewWindow, clickable: bool) -> tauri::Result<()> {
    window.set_ignore_cursor_events(!clickable)
}

/// `grab` is the point of the window (CSS px) that the user is holding.
#[tauri::command]
fn drag(window: WebviewWindow, grab: (f64, f64)) -> tauri::Result<()> {
    WALK.fetch_add(1, Ordering::Relaxed);
    let cursor = window.cursor_position()?;
    let scale = window.scale_factor()?;
    place(
        &window,
        (cursor.x - grab.0 * scale) as i32,
        (cursor.y - grab.1 * scale) as i32,
    )
}

#[tauri::command]
fn drop_here(app: AppHandle, window: WebviewWindow) -> tauri::Result<()> {
    let position = window.outer_position()?;
    update_settings(&app, |settings| settings.position = Some((position.x, position.y)));
    Ok(())
}

#[tauri::command]
fn open_link(url: String) {
    if !["https://", "http://", "t3code://new?"].iter().any(|start| url.starts_with(start)) {
        return;
    }
    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    unsafe {
        ShellExecuteW(ptr::null_mut(), ptr::null(), url.as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL);
    }
}

/// Waits a little, because after an update the old version may still be closing.
fn is_already_open(identifier: &str) -> bool {
    let name: Vec<u16> = identifier.encode_utf16().chain([0]).collect();
    // The mutex is never closed: Windows frees it when pagu ends.
    unsafe { WaitForSingleObject(CreateMutexW(ptr::null(), 0, name.as_ptr()), 5000) == WAIT_TIMEOUT }
}

fn main() {
    // The updater asks a new version for its number before trusting it.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let context = tauri::generate_context!();
    if is_already_open(&context.config().identifier) {
        eprintln!("pagu is already open");
        return;
    }
    log::start(&context.config().identifier);
    tauri::Builder::default()
        .setup(|app| {
            app.manage(SharedSettings::new(load_settings(app.handle())));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![start, set_clickable, walk, drag, drop_here, open_link, open_menu, update::install_update])
        .build(context)
        .expect("pagu could not start")
        .run(|_, event| match event {
            RunEvent::WindowEvent { event: WindowEvent::CloseRequested { .. }, .. } => {
                log::write("Windows or another program asked the window to close");
            }
            RunEvent::Exit => log::closed(),
            _ => {}
        });
}
