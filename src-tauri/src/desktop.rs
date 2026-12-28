//! Everything that touches Windows: tray, notifications, shortcuts, startup and window places.
use crate::{sound::{self, Chime}, store::Prefs, test_folder, timer::{Mode, Snapshot, Status}, Pomodoro};
use serde::Serialize;
use std::{collections::HashMap, path::Path, sync::{atomic::{AtomicBool, Ordering}, Mutex}, time::{Duration, Instant}};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_winrt_notification::Toast;
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const NAME: &str = "Cozy Pomodoro";
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub struct Desktop {
    menu: Menu<Wry>,
    action: MenuItem<Wry>,
    tooltip: Mutex<String>,
    /// Windows moved since the last save, and when.
    moved: Mutex<HashMap<String, ((i32, i32), Instant)>>,
    /// Shortcuts that another app already uses.
    taken: Mutex<Vec<String>>,
    /// The note goes everywhere with the main window. Otherwise it floats on its own.
    docked: AtomicBool,
}

/// The choices plus which shortcuts did not work.
#[derive(Serialize)]
pub struct PrefsView { #[serde(flatten)] prefs: Prefs, taken: Vec<String> }

fn state(app: &AppHandle) -> tauri::State<'_, Pomodoro> { app.state() }
fn desktop(app: &AppHandle) -> tauri::State<'_, Desktop> { app.state() }
fn log<T, E: std::fmt::Display>(what: &str, result: Result<T, E>) -> Option<T> {
    result.map_err(|e| eprintln!("{what}: {e}")).ok()
}

pub fn setup(app: &AppHandle, folder: &Path) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let action = item("toggle", "Start")?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[
        &action, &item("skip", "Skip")?, &item("reset", "Reset")?, &line()?,
        &item("show", "Open")?, &item("mini", "Mini window")?, &item("note", "Write a note")?, &item("journal", "Journal")?, &item("settings", "Settings")?, &line()?,
        &item("quit", "Quit")?,
    ])?;
    let mut tray = TrayIconBuilder::with_id("tray").tooltip(NAME).menu(&menu).show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() { tray = tray.icon(icon.clone()); }
    tray.build(app)?;
    // Covers the tray menu and the same menu opened from the mini window.
    app.on_menu_event(|app, event| run(app, event.id().as_ref()));
    app.manage(Desktop {
        menu, action, tooltip: Mutex::default(), moved: Mutex::default(), taken: Mutex::default(), docked: AtomicBool::new(false),
    });

    log("notifications", register_toasts(&app.config().identifier, folder));
    let prefs = state(app).core.lock().unwrap().store.prefs();
    set_shortcuts(app, &prefs);
    // Keeps the path right if the app was moved to another folder.
    if prefs.autostart { log("startup", set_autostart(true)); }
    Ok(())
}

pub fn run(app: &AppHandle, action: &str) {
    match action {
        "toggle" => state(app).change(app, true, |c, now| c.timer.toggle(now)),
        "skip" => state(app).change(app, true, |c, now| c.timer.skip(now)),
        "reset" => state(app).change(app, true, |c, now| c.timer.reset(now)),
        "show" => return show_main(app),
        "settings" | "journal" => { show_main(app); let _ = app.emit_to("main", "open", action); return; }
        "mini" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { log("mini window", toggle_mini(&app)) });
            return;
        }
        "note" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { log("note", show_note(&app, true)) });
            return;
        }
        "quit" => return app.exit(0),
        _ => return,
    };
}

/// Called often with the current state. Only this function writes to the tray.
pub fn refresh(app: &AppHandle, s: &Snapshot) {
    let words = |mode| match mode { Mode::Focus => "Back to reading", Mode::Short => "Take a break", Mode::Long => "Take a nap" };
    let action = match s.status {
        Status::Idle => "Start",
        Status::Running => "Pause",
        Status::Paused => "Resume",
        Status::Finished => words(s.next),
    };
    let block = match s.mode { Mode::Focus => "Study time", Mode::Short => "Break time", Mode::Long => "Sleepy time" };
    let tooltip = match s.status {
        Status::Idle => format!("{block}, ready to start"),
        Status::Running => format!("{block}, {} min left", s.remaining.div_ceil(60)),
        Status::Paused => format!("Paused, {} min left", s.remaining.div_ceil(60)),
        Status::Finished => format!("{block} is over"),
    };
    let desktop = desktop(app);
    let mut shown = desktop.tooltip.lock().unwrap();
    let full = format!("{action}|{tooltip}");
    if *shown != full {
        log("tray menu", desktop.action.set_text(action));
        if let Some(tray) = app.tray_by_id("tray") { log("tray", tray.set_tooltip(Some(&tooltip))); }
        *shown = full;
    }
    drop(shown);

    let mut settled = Vec::new();
    desktop.moved.lock().unwrap().retain(|label, (place, when)| {
        let done = when.elapsed() > Duration::from_millis(800);
        if done { settled.push((label.clone(), *place)); }
        !done
    });
    save_places(app, settled);
}

fn save_places(app: &AppHandle, places: Vec<(String, (i32, i32))>) {
    if places.is_empty() { return; }
    let state = state(app);
    let core = state.core.lock().unwrap();
    for (label, place) in places { log("window place", core.store.save_place(&label, place)); }
}

/// A block just ended.
pub fn alert(app: &AppHandle, s: &Snapshot) {
    let prefs = state(app).core.lock().unwrap().store.prefs();
    sound::play(if s.mode == Mode::Focus { Chime::FocusDone } else { Chime::BreakDone }, prefs.volume);
    let looking = ["main", "note"].iter().any(|l| app.get_webview_window(l).is_some_and(|w| w.is_focused().unwrap_or(false)));
    if !prefs.notify || looking { return; }
    let (title, text, button) = match (s.mode, s.next) {
        (Mode::Focus, Mode::Long) => ("All done, no rush!", "You've earned a long rest.", "Take a nap"),
        (Mode::Focus, _) => ("All done, no rush!", "Finish your page, then take a break.", "Take a break"),
        _ => ("Break's over", "Your book is waiting, whenever you're ready.", "Back to reading"),
    };
    toast(app, title, text, Some(button));
}

pub fn toast(app: &AppHandle, title: &str, text: &str, next: Option<&str>) {
    let handle = app.clone();
    let mut toast = Toast::new(&app.config().identifier).title(title).text1(text).sound(None);
    if let Some(label) = next { toast = toast.add_button(label, "next"); }
    let toast = toast.on_activated(move |action| {
        // The button only starts the next block if the finished one is still waiting.
        let waiting = state(&handle).snapshot().status == Status::Finished;
        match action.as_deref() {
            Some("next") => if waiting { run(&handle, "toggle") },
            _ => show_main(&handle),
        }
        Ok(())
    });
    log("notification", toast.show());
}

/// Windows only shows notifications from apps it knows. This works without an installer.
fn register_toasts(id: &str, folder: &Path) -> std::io::Result<()> {
    let icon = folder.join("icon.png");
    std::fs::write(&icon, include_bytes!("../icons/128x128.png"))?;
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"Software\Classes\AppUserModelId\{id}"))?;
    key.set_value("DisplayName", &NAME)?;
    key.set_value("IconUri", &icon.as_os_str())
}

fn set_autostart(on: bool) -> std::io::Result<()> {
    let name = if test_folder().is_some() { "Cozy Pomodoro (test)" } else { NAME };
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if on {
        return key.set_value(name, &format!("\"{}\" --tray", std::env::current_exe()?.display()));
    }
    match key.delete_value(name) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Registers both shortcuts again and notes the ones that are not available.
fn set_shortcuts(app: &AppHandle, prefs: &Prefs) {
    let keys = app.global_shortcut();
    log("shortcuts", keys.unregister_all());
    let mut taken = Vec::new();
    for (key, action) in [(&prefs.toggle_key, "toggle"), (&prefs.mini_key, "mini")] {
        if key.is_empty() { continue; }
        let result = keys.on_shortcut(key.as_str(), move |app, _, event| {
            if event.state == ShortcutState::Pressed { run(app, action); }
        });
        if log(&format!("shortcut {key}"), result).is_none() { taken.push(action.to_string()); }
    }
    *desktop(app).taken.lock().unwrap() = taken;
}

fn view(app: &AppHandle, prefs: Prefs) -> PrefsView { PrefsView { prefs, taken: desktop(app).taken.lock().unwrap().clone() } }

#[tauri::command]
pub fn prefs(app: AppHandle) -> PrefsView {
    let prefs = state(&app).core.lock().unwrap().store.prefs();
    view(&app, prefs)
}

#[tauri::command]
pub fn set_prefs(app: AppHandle, prefs: Prefs) -> Result<PrefsView, String> {
    let before = state(&app).core.lock().unwrap().store.prefs();
    if before.autostart != prefs.autostart { set_autostart(prefs.autostart).map_err(|e| e.to_string())?; }
    state(&app).core.lock().unwrap().store.save_prefs(&prefs).map_err(|e| e.to_string())?;
    set_shortcuts(&app, &prefs);
    let _ = app.emit("prefs", &prefs);
    Ok(view(&app, prefs))
}

/// Puts restored choices to work, as if the user had just made them here.
pub fn apply_prefs(app: &AppHandle) {
    let prefs = state(app).core.lock().unwrap().store.prefs();
    log("startup", set_autostart(prefs.autostart));
    set_shortcuts(app, &prefs);
    let _ = app.emit("prefs", &prefs);
}

/// Lets go of the shortcuts while the user is pressing a new one.
#[tauri::command]
pub fn free_shortcuts(app: AppHandle) { log("shortcuts", app.global_shortcut().unregister_all()); }

#[tauri::command]
pub fn play_chime(volume: u8) { sound::play(Chime::FocusDone, volume); }

#[tauri::command]
pub fn quit(app: AppHandle) { app.exit(0); }

#[tauri::command]
pub fn native_menu(app: AppHandle, window: tauri::Window) { log("menu", window.popup_menu(&desktop(&app).menu)); }

// Async because creating a window from a synchronous command can deadlock on Windows.
#[tauri::command(rename = "toggle_mini")]
pub async fn toggle_mini_command(app: AppHandle) -> Result<(), String> { toggle_mini(&app).map_err(|e| e.to_string()) }

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        if let Some(note) = docked_note(app) { let _ = note.show(); }
        let _ = window.set_focus();
    }
}

/// Closing the main window keeps the timer going next to the clock.
pub fn hide_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") { let _ = window.hide(); }
    if let Some(note) = docked_note(app) { let _ = note.hide(); }
    if state(app).core.lock().unwrap().store.first_time("tray") {
        toast(app, "Still here!", "The timer lives next to the clock now. Right-click it to quit.", None);
    }
}

fn toggle_mini(app: &AppHandle) -> tauri::Result<()> {
    if let Some(mini) = app.get_webview_window("mini") { return mini.close(); }
    let mut mini = WebviewWindowBuilder::new(app, "mini", WebviewUrl::default())
        .title("Cozy Pomodoro mini").inner_size(210.0, 84.0).resizable(false).decorations(false)
        .transparent(true).shadow(false).always_on_top(true).skip_taskbar(true).focused(false).visible(false);
    if let Some(folder) = test_folder() { mini = mini.data_directory(folder); }
    let mini = mini.build()?;
    put_back(&mini);
    mini.show()
}

fn docked_note(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("note").filter(|_| desktop(app).docked.load(Ordering::Relaxed))
}

// Async for the same reason as the mini window.
#[tauri::command]
pub async fn toggle_note(app: AppHandle) -> Result<(), String> { show_note(&app, true).map_err(|e| e.to_string()) }

#[tauri::command]
pub async fn open_note(app: AppHandle) -> Result<(), String> { show_note(&app, false).map_err(|e| e.to_string()) }

/// Shows the note of today: beside the main window if it is in view, or floating if not.
fn show_note(app: &AppHandle, or_close: bool) -> tauri::Result<()> {
    let Some(main) = app.get_webview_window("main") else { return Ok(()) };
    let open = app.get_webview_window("note");
    if let Some(note) = open.as_ref().filter(|n| n.is_visible().unwrap_or(false)) {
        return if or_close { note.close() } else { note.set_focus() };
    }
    let note = match open {
        Some(note) => note,
        None => {
            let mut note = WebviewWindowBuilder::new(app, "note", WebviewUrl::default())
                .title("Cozy Pomodoro note").inner_size(250.0, 310.0).resizable(false).decorations(false)
                .transparent(true).shadow(false).skip_taskbar(true).visible(false);
            if let Some(folder) = test_folder() { note = note.data_directory(folder); }
            note.build()?
        }
    };
    let docked = main.is_visible()? && !main.is_minimized()?;
    desktop(app).docked.store(docked, Ordering::Relaxed);
    set_owner(&note, docked.then_some(&main))?;
    note.set_always_on_top(!docked)?;
    if docked { place_beside(&main, &note) } else { put_back(&note) }
    note.show()?;
    note.set_focus()?;
    app.emit_to("main", "note", true)
}

/// Windows raises, lowers and minimizes a window together with its owner.
fn set_owner(window: &WebviewWindow, owner: Option<&WebviewWindow>) -> tauri::Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GWLP_HWNDPARENT};
    let hwnd = window.hwnd()?.0 as isize;
    let owner = owner.map(|o| o.hwnd()).transpose()?.map_or(0, |h| h.0 as isize);
    window.run_on_main_thread(move || {
        // SAFETY: both handles belong to windows of this process, and a stale one only makes the call fail.
        unsafe { SetWindowLongPtrW(hwnd as _, GWLP_HWNDPARENT, owner) };
    })
}

fn place_beside(main: &WebviewWindow, note: &WebviewWindow) {
    let (Ok(at), Ok(size), Ok(own), Ok(Some(monitor))) = (main.outer_position(), main.outer_size(), note.outer_size(), main.current_monitor()) else { return };
    let area = monitor.work_area();
    let (x, y) = beside(
        (at.x, at.y, size.width as i32, size.height as i32), (own.width as i32, own.height as i32),
        (area.position.x, area.position.y, area.size.width as i32, area.size.height as i32),
        (8.0 * monitor.scale_factor()) as i32,
    );
    log("note place", note.set_position(PhysicalPosition::new(x, y)));
}

/// To the right of the window, or to the left when it does not fit. Rectangles are x, y, width and height.
fn beside(main: (i32, i32, i32, i32), (w, h): (i32, i32), area: (i32, i32, i32, i32), gap: i32) -> (i32, i32) {
    let (right, left) = (main.0 + main.2 + gap, main.0 - gap - w);
    let fits = |x: i32| x >= area.0 && x + w <= area.0 + area.2;
    let x = if fits(right) || !fits(left) { right } else { left };
    let inside = |v: i32, start: i32, length: i32, size: i32| v.min(start + length - size).max(start);
    (inside(x, area.0, area.2, w), inside(main.1 + (main.3 - h) / 2, area.1, area.3, h))
}

pub fn window_moved(app: &AppHandle, label: &str, place: PhysicalPosition<i32>) {
    // Windows parks minimized windows at -32000.
    if place.x <= -30_000 { return; }
    if let Some(desktop) = app.try_state::<Desktop>() {
        if let Some(note) = docked_note(app) {
            match label {
                "main" => if let Some(main) = app.get_webview_window("main") { place_beside(&main, &note) },
                // Its own place is only remembered while it floats.
                "note" => return,
                _ => {}
            }
        }
        desktop.moved.lock().unwrap().insert(label.into(), ((place.x, place.y), Instant::now()));
    }
}

/// Saves what was moved in the last moment before leaving.
pub fn save_all_places(app: &AppHandle) {
    let places = desktop(app).moved.lock().unwrap().drain().map(|(label, (place, _))| (label, place)).collect();
    save_places(app, places);
}

/// Moves a window where it was left, if that spot is still on a screen.
/// Otherwise the mini window goes to the bottom right corner, and the note above it.
pub fn put_back(window: &WebviewWindow) {
    let Ok(size) = window.outer_size() else { return };
    let (w, h) = (size.width as i32, size.height as i32);
    let monitors = window.available_monitors().unwrap_or_default();
    let place = state(window.app_handle()).core.lock().unwrap().store.place(window.label()).filter(|(x, y)| {
        let (cx, cy) = (x + w / 2, y + h / 2);
        monitors.iter().any(|m| {
            let (p, s) = (m.position(), m.size());
            cx >= p.x && cy >= p.y && cx < p.x + s.width as i32 && cy < p.y + s.height as i32
        })
    });
    let place = place.or_else(|| {
        if window.label() == "main" { return None; }
        let monitor = window.primary_monitor().ok()??;
        let area = monitor.work_area();
        let gap = (16.0 * monitor.scale_factor()) as i32;
        let below = if window.label() == "note" { (100.0 * monitor.scale_factor()) as i32 } else { 0 };
        Some((area.position.x + area.size.width as i32 - w - gap, area.position.y + area.size.height as i32 - h - gap - below))
    });
    if let Some((x, y)) = place { log("window place", window.set_position(PhysicalPosition::new(x, y))); }
}

#[cfg(test)]
mod tests {
    use super::beside;

    #[test]
    fn note_goes_where_it_fits() {
        let screen = (0, 0, 1920, 1040);
        let put = |x, y| beside((x, y, 340, 474), (250, 310), screen, 8);
        assert_eq!(put(100, 100), (448, 182));
        assert_eq!(put(1500, 100), (1242, 182), "no room on the right");
        assert_eq!(put(100, 900), (448, 730), "stays above the taskbar");
        assert_eq!(beside((-1800, 0, 340, 474), (250, 310), (-1920, 0, 1920, 1040), 8), (-1452, 82), "screen on the left");
        assert_eq!(beside((50, 0, 340, 474), (250, 310), (0, 0, 500, 600), 8).0, 250, "tiny screen");
    }
}
