//! Everything kept on disk: profiles, settings, history and the block in progress.
use crate::timer::{Ended, Lengths, Mode, Saved};
use chrono::{Local, TimeZone};
use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Lengths are in minutes.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Profile { pub id: i64, pub name: String, pub focus: u32, pub short: u32, pub long: u32, pub every: u32 }

impl Profile {
    pub fn lengths(&self) -> Lengths {
        let ms = |minutes: u32| u64::from(minutes) * 60_000;
        Lengths { focus: ms(self.focus), short: ms(self.short), long: ms(self.long), every: self.every }
    }

    fn cleaned(&self) -> Profile {
        let name: String = self.name.trim().chars().take(20).collect();
        Profile {
            id: self.id,
            name: if name.is_empty() { "Untitled".into() } else { name },
            focus: self.focus.clamp(1, 180),
            short: self.short.clamp(1, 60),
            long: self.long.clamp(1, 120),
            every: self.every.clamp(2, 8),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Settings { pub profiles: Vec<Profile>, pub active: i64 }

/// Choices about the app itself. An empty shortcut is off.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub volume: u8, pub notify: bool, pub autostart: bool, pub toggle_key: String, pub mini_key: String,
    pub look: Look,
    /// Still pictures and no transitions.
    pub calm: bool,
}

/// Day or night colours. Auto follows the clock.
#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look { Day, Night, #[default] #[serde(other)] Auto }

impl Default for Prefs {
    fn default() -> Self {
        Self { volume: 60, notify: true, autostart: false, toggle_key: "Ctrl+Alt+P".into(), mini_key: "Ctrl+Alt+F".into(), look: Look::Auto, calm: false }
    }
}

pub struct Store { pub(crate) db: Connection }

/// The calendar day of a moment, in the PC's time zone.
pub fn day(unix: i64) -> String {
    Local.timestamp_opt(unix, 0).earliest().map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

impl Store {
    /// Opens the file. If it is damaged it is set aside, never deleted, and a new one is made.
    pub fn open(path: &Path) -> Self {
        let open = || Connection::open(path).and_then(Self::prepare);
        open()
            .or_else(|error| {
                eprintln!("could not read {}: {error}", path.display());
                let aside = path.with_extension(format!("damaged-{}", Local::now().format("%Y%m%d-%H%M%S")));
                let _ = std::fs::rename(path, aside);
                open()
            })
            .or_else(|_| Connection::open_in_memory().and_then(Self::prepare))
            .expect("SQLite works in memory")
    }

    #[cfg(test)]
    pub fn memory() -> Self { Self::prepare(Connection::open_in_memory().unwrap()).unwrap() }

    pub(crate) fn prepare(db: Connection) -> Result<Self> {
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        db.execute_batch(
            "BEGIN;
             CREATE TABLE IF NOT EXISTS profiles (
                 id INTEGER PRIMARY KEY, name TEXT NOT NULL,
                 focus INTEGER NOT NULL, short INTEGER NOT NULL, long INTEGER NOT NULL, every INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS sessions (
                 id INTEGER PRIMARY KEY, mode TEXT NOT NULL, day TEXT NOT NULL,
                 started INTEGER NOT NULL, ended INTEGER NOT NULL,
                 planned_secs INTEGER NOT NULL, completed INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS notes (day TEXT PRIMARY KEY, text TEXT NOT NULL, modified INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS packs (id TEXT PRIMARY KEY, pack TEXT NOT NULL, added INTEGER NOT NULL, modified INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS sessions_by_day ON sessions (day);
             COMMIT;",
        )?;
        let store = Self { db };
        if store.profiles()?.is_empty() {
            store.save_profile(&Profile { id: 0, name: "Study".into(), focus: 25, short: 5, long: 15, every: 4 })?;
            store.save_profile(&Profile { id: 0, name: "Deep work".into(), focus: 50, short: 10, long: 20, every: 4 })?;
        }
        Ok(store)
    }

    pub(crate) fn get(&self, key: &str) -> Result<Option<String>> {
        self.db.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()
    }

    pub(crate) fn set(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", [key, value]).map(|_| ())
    }

    pub(crate) fn forget(&self, key: &str) -> Result<()> { self.db.execute("DELETE FROM settings WHERE key = ?1", [key]).map(|_| ()) }

    pub fn prefs(&self) -> Prefs {
        self.get("prefs").ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
    }

    pub fn save_prefs(&self, prefs: &Prefs) -> Result<()> {
        self.set("prefs", &serde_json::to_string(prefs).expect("plain data"))
    }

    /// Where a window was left, in screen pixels.
    pub fn place(&self, window: &str) -> Option<(i32, i32)> {
        serde_json::from_str(&self.get(&format!("place-{window}")).ok()??).ok()
    }

    pub fn save_place(&self, window: &str, place: (i32, i32)) -> Result<()> {
        self.set(&format!("place-{window}"), &serde_json::to_string(&place).expect("plain data"))
    }

    /// Copies the whole file next to it. Only the last copy is kept.
    pub fn back_up(&self) -> Result<()> {
        let Some(file) = self.db.path().filter(|p| !p.is_empty()) else { return Ok(()) };
        self.copy_into(&Path::new(file).with_file_name("pomodoro-before-update.db"))
    }

    /// A copy of everything in one file, replacing the one that was there.
    pub(crate) fn copy_into(&self, file: &Path) -> Result<()> {
        let _ = std::fs::remove_file(file);
        self.db.execute("VACUUM INTO ?1", [file.to_string_lossy()]).map(|_| ())
    }

    pub fn mark_updated(&self) -> Result<()> { self.set("updated", "yes") }
    pub fn take_updated(&self) -> bool {
        self.db.execute("DELETE FROM settings WHERE key = 'updated'", []).is_ok_and(|n| n > 0)
    }

    /// True only the first time it is asked for each name.
    pub fn first_time(&self, name: &str) -> bool {
        let key = format!("seen-{name}");
        matches!(self.get(&key), Ok(None)) && self.set(&key, "1").is_ok()
    }

    fn profiles(&self) -> Result<Vec<Profile>> {
        self.db
            .prepare("SELECT id, name, focus, short, long, every FROM profiles ORDER BY id")?
            .query_map([], |r| {
                Ok(Profile { id: r.get(0)?, name: r.get(1)?, focus: r.get(2)?, short: r.get(3)?, long: r.get(4)?, every: r.get(5)? })
            })?
            .collect()
    }

    pub fn settings(&self) -> Result<Settings> {
        let profiles = self.profiles()?;
        let chosen = self.get("profile")?.and_then(|v| v.parse().ok());
        let active = profiles.iter().find(|p| Some(p.id) == chosen).or(profiles.first()).map_or(0, |p| p.id);
        Ok(Settings { profiles, active })
    }

    pub fn active(&self) -> Result<Profile> {
        let settings = self.settings()?;
        settings.profiles.into_iter().find(|p| p.id == settings.active).ok_or(rusqlite::Error::QueryReturnedNoRows)
    }

    pub fn select(&self, id: i64) -> Result<()> { self.set("profile", &id.to_string()) }

    /// Creates the profile if its id is 0. Returns the id.
    pub fn save_profile(&self, profile: &Profile) -> Result<i64> {
        let p = profile.cleaned();
        if p.id == 0 {
            self.db.execute(
                "INSERT INTO profiles (name, focus, short, long, every) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![p.name, p.focus, p.short, p.long, p.every],
            )?;
            return Ok(self.db.last_insert_rowid());
        }
        self.db.execute(
            "UPDATE profiles SET name = ?2, focus = ?3, short = ?4, long = ?5, every = ?6 WHERE id = ?1",
            params![p.id, p.name, p.focus, p.short, p.long, p.every],
        )?;
        Ok(p.id)
    }

    /// The last profile cannot be deleted.
    pub fn delete_profile(&self, id: i64) -> Result<()> {
        self.db.execute("DELETE FROM profiles WHERE id = ?1 AND (SELECT COUNT(*) FROM profiles) > 1", [id]).map(|_| ())
    }

    /// Saves the current block and the ones that just ended, all or nothing.
    pub fn save_timer(&mut self, saved: &Saved, now: i64, ended: &[Ended]) -> Result<()> {
        let state = serde_json::to_string(&(day(now), saved)).expect("plain data");
        let tx = self.db.transaction()?;
        tx.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('timer', ?1)", [state])?;
        for e in ended {
            let mode = match e.mode { Mode::Focus => "focus", Mode::Short => "short", Mode::Long => "long" };
            tx.execute(
                "INSERT INTO sessions (mode, day, started, ended, planned_secs, completed) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![mode, day(e.started), e.started, e.ended, e.planned_secs as i64, e.completed],
            )?;
        }
        tx.commit()
    }

    /// The saved block, and whether it was saved today.
    pub fn load_timer(&self, now: i64) -> Option<(Saved, bool)> {
        let (saved_day, saved): (String, Saved) = serde_json::from_str(&self.get("timer").ok()??).ok()?;
        Some((saved, saved_day == day(now)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::Status;

    fn memory() -> Store { Store::memory() }

    #[test]
    fn profiles_can_be_added_changed_and_chosen() {
        let s = memory();
        assert_eq!(s.active().unwrap().name, "Study");
        let mut p = Profile { id: 0, name: "  Exam  ".into(), focus: 999, short: 0, long: 30, every: 1 };
        p.id = s.save_profile(&p).unwrap();
        s.select(p.id).unwrap();
        assert_eq!(s.active().unwrap(), Profile { id: p.id, name: "Exam".into(), focus: 180, short: 1, long: 30, every: 2 });
        s.delete_profile(p.id).unwrap();
        assert_eq!(s.active().unwrap().name, "Study");
    }

    #[test]
    fn prefs_and_places_are_kept() {
        let s = memory();
        assert_eq!(s.prefs(), Prefs::default());
        let p = Prefs { volume: 10, toggle_key: String::new(), look: Look::Night, calm: true, ..Prefs::default() };
        s.save_prefs(&p).unwrap();
        assert_eq!(s.prefs(), p);
        s.set("prefs", r#"{"volume":5,"look":"from the future"}"#).unwrap();
        assert_eq!(s.prefs(), Prefs { volume: 5, ..Prefs::default() });
        assert_eq!(s.place("mini"), None);
        s.save_place("mini", (-300, 40)).unwrap();
        assert_eq!(s.place("mini"), Some((-300, 40)));
        assert_eq!((s.first_time("x"), s.first_time("x")), (true, false));
    }

    #[test]
    fn copy_before_an_update() {
        let folder = std::env::temp_dir().join(format!("pomodoro-copy-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let s = Store::open(&folder.join("pomodoro.db"));
        s.save_place("main", (1, 2)).unwrap();
        s.back_up().unwrap();
        s.save_place("main", (3, 4)).unwrap();
        s.back_up().unwrap();
        s.mark_updated().unwrap();
        assert_eq!((s.take_updated(), s.take_updated()), (true, false));
        assert_eq!(Store::open(&folder.join("pomodoro-before-update.db")).place("main"), Some((3, 4)));
        drop(s);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn last_profile_stays() {
        let s = memory();
        for p in s.settings().unwrap().profiles { s.delete_profile(p.id).unwrap(); }
        assert_eq!(s.settings().unwrap().profiles.len(), 1);
    }

    #[test]
    fn timer_and_history_survive_reopening_the_file() {
        let path = std::env::temp_dir().join(format!("pomodoro-test-{}.db", std::process::id()));
        let saved = Saved { mode: Mode::Focus, status: Status::Running, left: 5, planned: 9, started: Some(1), completed: 3 };
        let ended = Ended { mode: Mode::Focus, started: 1_700_000_000, ended: 1_700_001_500, planned_secs: 1500, completed: true };
        let now = 1_700_002_000;
        Store::open(&path).save_timer(&saved, now, &[ended]).unwrap();
        let s = Store::open(&path);
        assert_eq!(s.load_timer(now), Some((saved.clone(), true)));
        assert_eq!(s.load_timer(now + 3 * 86_400), Some((saved, false)));
        let row: (String, i64) = s.db.query_row("SELECT day, planned_secs FROM sessions", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(row, (day(1_700_000_000), 1500));
        drop(s);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn damaged_file_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("pomodoro-damaged-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.db");
        std::fs::write(&path, "this is not a database, just some text that is long enough to be checked").unwrap();
        assert_eq!(Store::open(&path).active().unwrap().name, "Study");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
