//! Scene packs of the user, kept with the notes so that the daily copy has them too.
//! The windows check what is inside (src/theme-pack.ts): here a pack is only text.
use crate::{store::Store, Pomodoro};
use rusqlite::{params, Result};
use tauri::State;

impl Store {
    pub(crate) fn packs(&self) -> Result<Vec<String>> {
        self.db.prepare("SELECT pack FROM packs ORDER BY added, id")?.query_map([], |r| r.get(0))?.collect()
    }

    /// `now` is in milliseconds.
    pub(crate) fn save_pack(&self, id: &str, pack: &str, now: i64) -> Result<()> {
        self.db.execute(
            "INSERT INTO packs (id, pack, added, modified) VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT (id) DO UPDATE SET pack = excluded.pack, modified = excluded.modified",
            params![id, pack, now],
        ).map(|_| ())
    }

    pub(crate) fn delete_pack(&self, id: &str) -> Result<()> { self.db.execute("DELETE FROM packs WHERE id = ?1", [id]).map(|_| ()) }
}

// Async because packs may be big, so that the windows keep working in the meantime.

#[tauri::command]
pub async fn packs(state: State<'_, Pomodoro>) -> std::result::Result<Vec<String>, String> {
    state.core.lock().unwrap().store.packs().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_pack(state: State<'_, Pomodoro>, id: String, pack: String) -> std::result::Result<(), String> {
    state.core.lock().unwrap().store.save_pack(&id, &pack, chrono::Utc::now().timestamp_millis()).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_pack(state: State<'_, Pomodoro>, id: String) -> std::result::Result<(), String> {
    state.core.lock().unwrap().store.delete_pack(&id).map_err(|e| e.to_string())
}
