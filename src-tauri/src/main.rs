#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod data;
mod desktop;
mod journal;
mod packs;
mod sound;
mod store;
mod timer;
mod update;

use std::{path::PathBuf, sync::Mutex, thread, time::{Duration, Instant}};
use store::{Profile, Settings, Store};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindowBuilder, WindowEvent};
use timer::{Lengths, Now, Snapshot, Status, Timer};

/// While a block runs, its time left is saved this often in case the app is killed.
const SAVE_EVERY: Duration = Duration::from_secs(5);

pub struct Core { timer: Timer, store: Store, saved: Instant, shown: Option<Snapshot> }

/// The new state, and whether a block has just ended by itself.
pub struct Change { shown: Snapshot, finished: bool }

pub struct Pomodoro { core: Mutex<Core>, started: Instant }

impl Pomodoro {
    fn open(store: Store) -> Self {
        let started = Instant::now();
        let now = Now { ms: 0, unix: chrono::Utc::now().timestamp() };
        let lengths = lengths(&store);
        let timer = match store.load_timer(now.unix) {
            Some((saved, same_day)) => Timer::restore(lengths, saved, same_day, now),
            None => Timer::new(lengths),
        };
        Self { core: Mutex::new(Core { timer, store, saved: started, shown: None }), started }
    }

    fn now(&self) -> Now {
        Now { ms: self.started.elapsed().as_millis() as u64, unix: chrono::Utc::now().timestamp() }
    }

    /// Runs a change, tells the windows if anything they show is different, and saves.
    fn change(&self, app: &AppHandle, save: bool, f: impl FnOnce(&mut Core, Now)) -> Change {
        let mut core = self.core.lock().unwrap();
        let now = self.now();
        f(&mut core, now);
        let shown = core.timer.snapshot(now);
        let new_state = core.shown.as_ref().is_none_or(|s| (s.status, s.mode) != (shown.status, shown.mode));
        let due = shown.status == Status::Running && core.saved.elapsed() >= SAVE_EVERY;
        if save || new_state || due { core.save(now); }
        let finished = shown.status == Status::Finished
            && core.shown.as_ref().is_some_and(|s| s.status == Status::Running);
        if core.shown.as_ref() != Some(&shown) {
            let _ = app.emit("timer", &shown);
            core.shown = Some(shown.clone());
        }
        Change { shown, finished }
    }

    fn snapshot(&self) -> Snapshot { self.core.lock().unwrap().timer.snapshot(self.now()) }

    fn save(&self) {
        let now = self.now();
        if let Ok(mut core) = self.core.lock() { core.save(now); }
    }

    /// A copy of everything, and a mark so that the new version opens in view.
    fn before_update(&self) -> rusqlite::Result<()> {
        self.save();
        let core = self.core.lock().unwrap();
        core.store.back_up()?;
        core.store.mark_updated()
    }
}

impl Core {
    fn save(&mut self, now: Now) {
        let ended = self.timer.take_ended();
        if let Err(error) = self.store.save_timer(&self.timer.save(now), now.unix, &ended) {
            eprintln!("could not save: {error}");
        }
        self.saved = Instant::now();
    }
}

/// POMODORO_SECONDS="10,5,8" shortens the blocks for testing.
fn lengths(store: &Store) -> Lengths {
    let profile = store.active().map(|p| p.lengths())
        .unwrap_or(Lengths { focus: 25 * 60_000, short: 5 * 60_000, long: 15 * 60_000, every: 4 });
    let test: Vec<u64> = std::env::var("POMODORO_SECONDS").unwrap_or_default()
        .split(',').filter_map(|s| s.trim().parse().ok()).filter(|s| *s > 0).collect();
    let [focus, short, long] = test[..] else { return profile };
    Lengths { focus: focus * 1000, short: short * 1000, long: long * 1000, every: profile.every }
}

#[tauri::command]
fn snapshot(state: State<Pomodoro>) -> Snapshot { state.snapshot() }

#[tauri::command]
fn toggle(app: AppHandle) { desktop::run(&app, "toggle") }

#[tauri::command]
fn skip(app: AppHandle) { desktop::run(&app, "skip") }

#[tauri::command]
fn reset(app: AppHandle) { desktop::run(&app, "reset") }

#[tauri::command]
fn settings(state: State<Pomodoro>) -> Result<Settings, String> {
    state.core.lock().unwrap().store.settings().map_err(|e| e.to_string())
}

/// Changes the profiles, then uses the active one from the next block on.
fn edit(app: &AppHandle, state: &Pomodoro, f: impl FnOnce(&Store) -> rusqlite::Result<()>) -> Result<Settings, String> {
    let mut result = Ok(());
    state.change(app, true, |c, _| {
        result = f(&c.store);
        let lengths = lengths(&c.store);
        c.timer.set_lengths(lengths);
    });
    result.map_err(|e| e.to_string())?;
    state.core.lock().unwrap().store.settings().map_err(|e| e.to_string())
}

#[tauri::command]
fn select_profile(app: AppHandle, state: State<Pomodoro>, id: i64) -> Result<Settings, String> {
    edit(&app, &state, |s| s.select(id))
}

/// Saves the profile and makes it the active one.
#[tauri::command]
fn save_profile(app: AppHandle, state: State<Pomodoro>, profile: Profile) -> Result<Settings, String> {
    edit(&app, &state, |s| s.save_profile(&profile).and_then(|id| s.select(id)))
}

#[tauri::command]
fn delete_profile(app: AppHandle, state: State<Pomodoro>, id: i64) -> Result<Settings, String> {
    edit(&app, &state, |s| s.delete_profile(id))
}

/// POMODORO_DATA keeps test runs away from the real data.
pub fn test_folder() -> Option<PathBuf> { std::env::var_os("POMODORO_DATA").map(PathBuf::from) }

const ATTEMPT: &str = "POMODORO_ATTEMPT";

/// After a crash, WebView2 can keep its data folder locked for a moment and the
/// window cannot be created. Start again in a fresh process, a few times at most.
fn open_main_window(app: &tauri::App) -> tauri::Result<()> {
    let mut window = WebviewWindowBuilder::from_config(app.handle(), &app.config().app.windows[0])?;
    if let Some(folder) = test_folder() { window = window.data_directory(folder); }
    let error = match window.build() {
        Ok(window) => {
            desktop::put_back(&window);
            // Started by Windows: stay next to the clock.
            // After an update the window comes back even if Windows had started the old version.
            let updated = app.state::<Pomodoro>().core.lock().unwrap().store.take_updated();
            return if !updated && std::env::args().any(|a| a == "--tray") { Ok(()) } else { window.show() };
        }
        Err(error) => error,
    };
    let attempt: u32 = std::env::var(ATTEMPT).ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    if attempt >= 8 { return Err(error); }
    eprintln!("window not created (attempt {attempt}): {error}");
    std::process::Command::new(std::env::current_exe()?).args(std::env::args().skip(1)).env(ATTEMPT, (attempt + 1).to_string()).spawn()?;
    std::process::exit(0);
}

fn main() {
    // A retry waits for the previous process to go, or it would look like a second copy.
    if std::env::var_os(ATTEMPT).is_some() { thread::sleep(Duration::from_millis(700)); }

    let mut builder = tauri::Builder::default().plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init());
    if test_folder().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| desktop::show_main(app)));
    }
    builder
        .invoke_handler(tauri::generate_handler![
            snapshot, toggle, skip, reset, settings, select_profile, save_profile, delete_profile,
            desktop::toggle_mini_command, desktop::toggle_note, desktop::open_note, desktop::prefs, desktop::set_prefs, desktop::free_shortcuts,
            desktop::play_chime, desktop::quit, desktop::native_menu,
            journal::journal_month, journal::journal_day, journal::save_note, journal::journal_stats,
            data::data_view, data::choose_copy_folder, data::copy_now, data::stop_copies, data::pick_copy, data::restore_copy, data::undo_restore,
            packs::packs, packs::save_pack, packs::delete_pack,
            update::update_found, update::install_update
        ])
        .setup(|app| {
            let folder = test_folder().map_or_else(|| app.path().app_data_dir(), Ok)?;
            std::fs::create_dir_all(&folder)?;
            app.manage(Pomodoro::open(Store::open(&folder.join("pomodoro.db"))));
            open_main_window(app)?;
            desktop::setup(app.handle(), &folder)?;
            data::setup(app.handle(), &folder);
            update::setup(app.handle())?;
            let app = app.handle().clone();
            thread::spawn(move || loop {
                thread::sleep(Duration::from_millis(200));
                let change = app.state::<Pomodoro>().change(&app, false, |c, now| c.timer.update(now));
                desktop::refresh(&app, &change.shown);
                if change.finished { desktop::alert(&app, &change.shown); }
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                api.prevent_close();
                desktop::hide_main(window.app_handle());
            }
            WindowEvent::Destroyed if window.label() == "note" => { let _ = window.app_handle().emit_to("main", "note", false); }
            WindowEvent::Moved(place) => desktop::window_moved(window.app_handle(), window.label(), *place),
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("error while starting the app")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                desktop::save_all_places(app);
                app.state::<Pomodoro>().save();
            }
        });
}
