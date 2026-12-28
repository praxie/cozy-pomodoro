//! Looks for new versions, and installs them only when the user says so.
//! Published builds get the address and the public key from tools/release.mjs. The rest never look.
use crate::{desktop, test_folder, timer::Status, Pomodoro};
use serde::Serialize;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const AGAIN: Duration = Duration::from_secs(6 * 3600);
/// Without internet, for instance right after turning the PC on.
const RETRY: Duration = Duration::from_secs(10 * 60);
const DOWNLOAD_LIMIT: Duration = Duration::from_secs(15 * 60);

#[derive(Default)]
pub struct Updates { found: Mutex<Option<Update>>, installing: tauri::async_runtime::Mutex<()> }

#[derive(Clone, Serialize)]
pub struct Found { version: String, notes: String }

impl From<&Update> for Found {
    fn from(u: &Update) -> Self { Self { version: u.version.clone(), notes: u.body.clone().unwrap_or_default() } }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Updates::default());
    if !app.config().plugins.0.contains_key("updater") { return Ok(()); }
    app.plugin(tauri_plugin_updater::Builder::new().build())?;
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(if test_folder().is_some() { 1 } else { 5 }));
        loop {
            let wait = match tauri::async_runtime::block_on(look(&app)) {
                Ok(()) => AGAIN,
                Err(error) => { eprintln!("update check: {error}"); RETRY }
            };
            std::thread::sleep(wait);
        }
    });
    Ok(())
}

async fn look(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    let saver = app.clone();
    let updater = app.updater_builder().timeout(Duration::from_secs(20)).on_before_exit(move || {
        desktop::save_all_places(&saver);
        saver.state::<Pomodoro>().save();
        saver.cleanup_before_exit();
    }).build()?;
    if let Some(mut update) = updater.check().await? {
        update.timeout = Some(DOWNLOAD_LIMIT);
        let found = Found::from(&update);
        // Kept first: a window that is still opening asks for it.
        *app.state::<Updates>().found.lock().unwrap() = Some(update);
        let _ = app.emit_to("main", "update", found);
    }
    Ok(())
}

#[tauri::command]
pub fn update_found(updates: State<Updates>) -> Option<Found> { updates.found.lock().unwrap().as_ref().map(Found::from) }

/// Downloads, checks the signature and hands over to the installer, which opens the app again.
#[tauri::command]
pub async fn install_update(app: AppHandle, updates: State<'_, Updates>) -> Result<(), String> {
    let Ok(_only_one) = updates.installing.try_lock() else { return Ok(()) };
    let update = updates.found.lock().unwrap().clone().ok_or("nothing to install")?;
    let (mut received, mut shown) = (0, 0);
    let progress = |chunk: usize, total: Option<u64>| {
        received += chunk as u64;
        let percent = total.filter(|t| *t > 0).map_or(0, |t| (received * 100 / t).min(100));
        if percent != shown { shown = percent; let _ = app.emit_to("main", "update-progress", percent); }
    };
    let installer = update.download(progress, || {}).await.map_err(|e| e.to_string())?;
    let state = app.state::<Pomodoro>();
    // A shortcut may have started a block during the download.
    if state.snapshot().status == Status::Running { return Err("a block is running".into()); }
    state.before_update().map_err(|e| e.to_string())?;
    update.install(installer).map_err(|e| e.to_string())
}
