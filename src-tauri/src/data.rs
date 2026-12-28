//! A daily copy of everything in a folder the user chooses, and bringing one back.
//! If that folder is in OneDrive or Google Drive, the copies outlive the PC.
use crate::{desktop, store::{day, Store}, Pomodoro};
use chrono::{NaiveDate, Utc};
use rusqlite::{Connection, Result};
use serde::Serialize;
use std::{fs, io, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, Mutex, MutexGuard}, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

const NAME: &str = "Cozy Pomodoro";
/// Copies of this PC that are kept, one per day.
const KEEP: usize = 7;
/// The copy of today is made again when something changed, but not more often than this.
const REFRESH_SECS: i64 = 30 * 60;
/// Without copies for this long, the user is told.
const WORRY_SECS: i64 = 3 * 86_400;
const UNDO_SECS: i64 = 86_400;
const LOOK_EVERY: Duration = Duration::from_secs(60);
const RETRY: Duration = Duration::from_secs(10 * 60);
/// Copies are tiny. Anything this big is some other file.
const TOO_BIG: u64 = 200 * 1024 * 1024;
/// Raise it, and set it as user_version, when an older app could not read the data any more.
const FORMAT: i64 = 0;

pub struct Data {
    /// Where the app keeps its own files.
    home: PathBuf,
    /// Only one copy or restore at a time. Holds what the last copy had in it.
    busy: Mutex<Option<String>>,
    /// A checked file waits in `staged` until the user confirms.
    ready: AtomicBool,
    failed: AtomicBool,
}

impl Data {
    fn staged(&self) -> PathBuf { self.home.join("pomodoro-restoring.db") }
    fn before_restore(&self) -> PathBuf { self.home.join("pomodoro-before-restore.db") }
}

#[derive(Serialize)]
pub struct DataView { folder: Option<String>, last: Option<i64>, failed: bool, undo: bool }

/// What is inside a copy, so the user can tell if it is the right one.
#[derive(PartialEq, Debug, Serialize)]
pub struct Summary { notes: u32, pomodoros: u32, last_day: Option<String> }

type Answer<T> = std::result::Result<T, String>;
fn text(error: impl std::fmt::Display) -> String { error.to_string() }

impl Store {
    fn number(&self, key: &str) -> Option<i64> { self.get(key).ok()??.parse().ok() }
    fn copy_folder(&self) -> Option<PathBuf> { self.get("copy-folder").ok()?.map(PathBuf::from) }

    /// Changes whenever a note, the history or a scene pack does. None if there is nothing to keep yet.
    fn contents(&self) -> Result<Option<String>> {
        self.db.query_row(
            "SELECT n, m, s, p, c FROM (SELECT COUNT(*) n, COALESCE(MAX(modified), 0) m FROM notes), (SELECT COUNT(*) s FROM sessions),
                 (SELECT COUNT(*) p, COALESCE(MAX(modified), 0) c FROM packs)",
            [], |r| {
                let (notes, modified, sessions): (i64, i64, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
                let (packs, changed): (i64, i64) = (r.get(3)?, r.get(4)?);
                Ok((notes + sessions + packs > 0).then(|| format!("{notes} {modified} {sessions} {packs} {changed}")))
            },
        )
    }

    fn summary_of_all(&self) -> Result<Summary> {
        self.db.query_row(
            "SELECT (SELECT COUNT(*) FROM notes), (SELECT COUNT(*) FROM sessions WHERE mode = 'focus' AND completed = 1),
                    (SELECT MAX(day) FROM (SELECT day FROM notes UNION SELECT day FROM sessions))",
            [], |r| Ok(Summary { notes: r.get(0)?, pomodoros: r.get(1)?, last_day: r.get(2)? }),
        )
    }

    /// Replaces notes, history, profiles, scene packs and choices with those of a checked copy, all or nothing.
    /// What belongs to this PC stays: window places, the block in progress and the folder for copies.
    fn bring_back(&mut self, from: &Path) -> Result<()> {
        self.db.execute("ATTACH ?1 AS copy", [from.to_string_lossy()])?;
        let result = self.db.transaction().and_then(|tx| {
            tx.execute_batch(
                "DELETE FROM main.notes;
                 INSERT INTO main.notes (day, text, modified) SELECT day, text, modified FROM copy.notes;
                 DELETE FROM main.sessions;
                 INSERT INTO main.sessions (id, mode, day, started, ended, planned_secs, completed)
                     SELECT id, mode, day, started, ended, planned_secs, completed FROM copy.sessions;
                 DELETE FROM main.profiles;
                 INSERT INTO main.profiles (id, name, focus, short, long, every)
                     SELECT id, name, focus, short, long, every FROM copy.profiles;
                 DELETE FROM main.settings WHERE key IN ('prefs', 'profile');
                 INSERT INTO main.settings (key, value) SELECT key, value FROM copy.settings WHERE key IN ('prefs', 'profile');",
            )?;
            // A copy from before there were packs leaves them as they are.
            if has_packs(&tx, "copy")? {
                tx.execute_batch(
                    "DELETE FROM main.packs;
                     INSERT INTO main.packs (id, pack, added, modified) SELECT id, pack, added, modified FROM copy.packs;",
                )?;
            }
            tx.commit()
        });
        let detached = self.db.execute("DETACH copy", []);
        result.and(detached.map(|_| ()))
    }
}

/// "Cozy Pomodoro LUIS-PC 2026-12-28.db". With the name of the PC, two of them can share a folder.
fn copy_name(pc: &str, day: &str) -> String { format!("{NAME} {pc} {day}.db") }

fn pc() -> String {
    let name: String = std::env::var("COMPUTERNAME").unwrap_or_default().chars().filter(|c| c.is_alphanumeric() || *c == '-').collect();
    if name.is_empty() { "PC".into() } else { name }
}

/// Puts the finished file in place in one step, so a half-written copy never replaces a good one.
fn deliver(file: &Path, folder: &Path, pc: &str, day: &str) -> io::Result<()> {
    let part = folder.join(format!("{NAME} {pc}.part"));
    let done = fs::copy(file, &part).and_then(|_| fs::rename(&part, folder.join(copy_name(pc, day))));
    if done.is_err() { let _ = fs::remove_file(&part); }
    done
}

/// Deletes the oldest copies of this PC. Nothing else in the folder is touched.
fn tidy(folder: &Path, pc: &str) -> io::Result<()> {
    let start = format!("{NAME} {pc} ");
    let mut days: Vec<String> = fs::read_dir(folder)?.flatten()
        .filter_map(|f| f.file_name().to_str()?.strip_prefix(&start)?.strip_suffix(".db").map(String::from))
        .filter(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok_and(|date| date.to_string() == *d))
        .collect();
    days.sort();
    for day in days.iter().rev().skip(KEEP) { fs::remove_file(folder.join(copy_name(pc, day)))?; }
    Ok(())
}

fn due(last: Option<i64>, now: i64, changed: bool) -> bool {
    last.is_none_or(|last| day(last) != day(now) || (changed && now - last >= REFRESH_SECS))
}

fn has_packs(db: &Connection, schema: &str) -> Result<bool> {
    db.query_row(&format!("SELECT COUNT(*) FROM {schema}.sqlite_master WHERE type = 'table' AND name = 'packs'"), [], |r| r.get(0))
}

/// Copies the picked file next to our data and checks it there. The original is never opened for writing.
fn check(file: &Path, staged: &Path) -> Answer<Summary> {
    if fs::metadata(file).map_err(text)?.len() > TOO_BIG { return Err("other".into()); }
    let _ = fs::remove_file(staged);
    fs::write(staged, fs::read(file).map_err(text)?).map_err(text)?;
    let other = |_| "other".to_string();
    let db = Connection::open(staged).map_err(text)?;
    let sound: String = db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0)).map_err(other)?;
    let ours: i64 = db.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('notes', 'sessions', 'profiles', 'settings')", [], |r| r.get(0),
    ).map_err(other)?;
    if sound != "ok" || ours != 4 { return Err("other".into()); }
    let format: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(other)?;
    if format > FORMAT { return Err("newer".into()); }
    // Brings a copy from an older version up to date.
    let packs = has_packs(&db, "main").map_err(other)?;
    let store = Store::prepare(db).map_err(other)?;
    // No packs at all is not the same as a copy that knows nothing of them.
    if !packs { store.db.execute_batch("DROP TABLE packs").map_err(other)?; }
    store.summary_of_all().map_err(other)
}

fn data(app: &AppHandle) -> State<'_, Data> { app.state() }
fn busy<'a>(data: &'a State<'_, Data>) -> MutexGuard<'a, Option<String>> { data.busy.lock().unwrap_or_else(|e| e.into_inner()) }

pub fn setup(app: &AppHandle, home: &Path) {
    app.manage(Data { home: home.into(), busy: Mutex::default(), ready: AtomicBool::new(false), failed: AtomicBool::new(false) });
    let app = app.clone();
    std::thread::spawn(move || {
        let mut warned = false;
        loop {
            std::thread::sleep(LOOK_EVERY);
            if let Err(error) = copy(&app, false) {
                eprintln!("copy: {error}");
                let last = app.state::<Pomodoro>().core.lock().unwrap().store.number("copy-last");
                if !warned && last.is_some_and(|last| Utc::now().timestamp() - last > WORRY_SECS) {
                    warned = true;
                    desktop::toast(&app, "Your notes aren't being copied", "The app can't reach your folder. Take a look at Settings, Data.", None);
                }
                std::thread::sleep(RETRY);
            }
        }
    });
}

/// Makes the copy of today, if there is a folder and something to keep.
/// The folder may be slow or gone, so the timer is not held while writing there.
fn copy(app: &AppHandle, even_if_not_due: bool) -> Answer<()> {
    let data = data(app);
    let mut before = busy(&data);
    let state = app.state::<Pomodoro>();
    let now = Utc::now().timestamp();
    let file = data.home.join("pomodoro-copy.db");
    let (folder, contents) = {
        let core = state.core.lock().unwrap();
        let Some(folder) = core.store.copy_folder() else { return Ok(()) };
        let Some(contents) = core.store.contents().map_err(text)? else { return Ok(()) };
        if !even_if_not_due && !due(core.store.number("copy-last"), now, before.as_ref() != Some(&contents)) { return Ok(()); }
        core.store.copy_into(&file).map_err(text)?;
        (folder, contents)
    };
    let (pc, today) = (pc(), day(now));
    let done = deliver(&file, &folder, &pc, &today).map_err(text);
    let _ = fs::remove_file(&file);
    data.failed.store(done.is_err(), Ordering::Relaxed);
    done?;
    if let Err(error) = tidy(&folder, &pc) { eprintln!("old copies: {error}"); }
    *before = Some(contents);
    let core = state.core.lock().unwrap();
    core.store.set("copy-last", &now.to_string()).map_err(text)
}

/// Saves what there is now, brings the checked copy back and tells every window.
fn restore(app: &AppHandle, undo: bool) -> Answer<()> {
    let data = data(app);
    let _one_at_a_time = busy(&data);
    let staged = data.staged();
    if undo { check(&data.before_restore(), &staged)?; }
    else if !data.ready.swap(false, Ordering::Relaxed) { return Err("nothing to restore".into()); }
    // It would keep showing the note of before.
    if let Some(note) = app.get_webview_window("note") { let _ = note.close(); }
    let state = app.state::<Pomodoro>();
    state.save();
    let mut result = Ok(());
    state.change(app, true, |core, now| {
        result = core.store.copy_into(&data.before_restore()).and_then(|_| core.store.bring_back(&staged));
        if result.is_err() { return; }
        let mark = if undo { core.store.forget("restored") } else { core.store.set("restored", &now.unix.to_string()) };
        if let Err(error) = mark { eprintln!("restored: {error}"); }
        let lengths = crate::lengths(&core.store);
        core.timer.set_lengths(lengths);
    });
    let _ = fs::remove_file(&staged);
    result.map_err(text)?;
    desktop::apply_prefs(app);
    let _ = app.emit("packs", ());
    Ok(())
}

fn view(app: &AppHandle) -> DataView {
    let state = app.state::<Pomodoro>();
    let core = state.core.lock().unwrap();
    let restored = core.store.number("restored");
    DataView {
        folder: core.store.copy_folder().map(|f| f.display().to_string()),
        last: core.store.number("copy-last"),
        failed: data(app).failed.load(Ordering::Relaxed),
        undo: restored.is_some_and(|at| Utc::now().timestamp() - at < UNDO_SECS) && data(app).before_restore().exists(),
    }
}

/// A file dialog over the main window, starting in OneDrive if there is one.
fn dialog(app: &AppHandle, start: Option<PathBuf>) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") { dialog = dialog.set_parent(&window); }
    let start = start.or_else(|| std::env::var_os("OneDrive").map(PathBuf::from)).filter(|f| f.is_dir());
    if let Some(folder) = start { dialog = dialog.set_directory(folder); }
    dialog
}

// Everything below is async so that the windows keep working in the meantime.

#[tauri::command]
pub async fn data_view(app: AppHandle) -> DataView { view(&app) }

/// The copies go in a folder of their own inside the chosen one.
#[tauri::command]
pub async fn choose_copy_folder(app: AppHandle) -> Answer<DataView> {
    let Some(chosen) = dialog(&app, None).set_title("Where should the copies go?").blocking_pick_folder() else { return Ok(view(&app)) };
    let mut folder = chosen.into_path().map_err(text)?;
    if folder.file_name().is_none_or(|n| n != NAME) { folder.push(NAME); }
    fs::create_dir_all(&folder).map_err(text)?;
    // Fails now, and not tomorrow, if the app may not write there.
    let probe = folder.join(format!("{NAME} {}.part", pc()));
    fs::write(&probe, "").and_then(|_| fs::remove_file(&probe)).map_err(text)?;
    {
        let state = app.state::<Pomodoro>();
        let core = state.core.lock().unwrap();
        core.store.set("copy-folder", &folder.to_string_lossy()).map_err(text)?;
        // It speaks of the old folder.
        core.store.forget("copy-last").map_err(text)?;
    }
    data(&app).failed.store(false, Ordering::Relaxed);
    copy(&app, true)?;
    Ok(view(&app))
}

#[tauri::command]
pub async fn copy_now(app: AppHandle) -> Answer<DataView> { copy(&app, true).map(|_| view(&app)) }

/// The copies already made are left where they are.
#[tauri::command]
pub async fn stop_copies(app: AppHandle) -> Answer<DataView> {
    app.state::<Pomodoro>().core.lock().unwrap().store.forget("copy-folder").map_err(text)?;
    data(&app).failed.store(false, Ordering::Relaxed);
    Ok(view(&app))
}

/// Asks for a file and says what is in it. Nothing changes until restore_copy.
#[tauri::command]
pub async fn pick_copy(app: AppHandle) -> Answer<Option<Summary>> {
    let folder = app.state::<Pomodoro>().core.lock().unwrap().store.copy_folder();
    let Some(file) = dialog(&app, folder).set_title("Choose a copy").add_filter("Copies", &["db"]).blocking_pick_file() else { return Ok(None) };
    let data = data(&app);
    let _one_at_a_time = busy(&data);
    data.ready.store(false, Ordering::Relaxed);
    let summary = check(&file.into_path().map_err(text)?, &data.staged());
    data.ready.store(summary.is_ok(), Ordering::Relaxed);
    if summary.is_err() { let _ = fs::remove_file(data.staged()); }
    summary.map(Some)
}

#[tauri::command]
pub async fn restore_copy(app: AppHandle) -> Answer<DataView> { restore(&app, false).map(|_| view(&app)) }

#[tauri::command]
pub async fn undo_restore(app: AppHandle) -> Answer<DataView> { restore(&app, true).map(|_| view(&app)) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{store::{Prefs, Profile}, timer::{Ended, Mode, Saved, Status}};

    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("pomodoro-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.0).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
            names.sort();
            names
        }
    }
    impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    fn note(s: &Store, day: &str, text: &str) {
        s.db.execute("INSERT OR REPLACE INTO notes VALUES (?1, ?2, 1)", [day, text]).unwrap();
    }
    fn notes(s: &Store) -> Vec<String> {
        s.db.prepare("SELECT text FROM notes ORDER BY day").unwrap().query_map([], |r| r.get(0)).unwrap().map(|t| t.unwrap()).collect()
    }
    fn pomodoro(s: &mut Store) {
        let saved = Saved { mode: Mode::Short, status: Status::Paused, left: 7, planned: 9, started: None, completed: 1 };
        let ended = Ended { mode: Mode::Focus, started: 1_700_000_000, ended: 1_700_001_500, planned_secs: 1500, completed: true };
        s.save_timer(&saved, 1_700_001_500, &[ended]).unwrap();
    }

    #[test]
    fn moving_to_another_pc() {
        let f = Folder::new("move");
        let mut old = Store::open(&f.0.join("old.db"));
        note(&old, "2026-12-27", "Chapter 3 🌼 \"done\"");
        note(&old, "2026-12-28", "two\nlines");
        pomodoro(&mut old);
        let exam = old.save_profile(&Profile { id: 0, name: "Exam".into(), focus: 40, short: 5, long: 20, every: 3 }).unwrap();
        old.select(exam).unwrap();
        old.save_prefs(&Prefs { volume: 5, ..Prefs::default() }).unwrap();
        old.set("copy-folder", "C:/old").unwrap();
        old.save_place("main", (9, 9)).unwrap();
        old.copy_into(&f.0.join("made.db")).unwrap();
        deliver(&f.0.join("made.db"), &f.0, "OLD", "2026-12-28").unwrap();

        let mut new = Store::open(&f.0.join("new.db"));
        note(&new, "2026-12-29", "written here before");
        new.set("copy-folder", "D:/new").unwrap();
        new.save_place("main", (1, 2)).unwrap();
        let picked = f.0.join("Cozy Pomodoro OLD 2026-12-28.db");
        let original = fs::read(&picked).unwrap();
        let staged = f.0.join("staged.db");
        assert_eq!(check(&picked, &staged).unwrap(), Summary { notes: 2, pomodoros: 1, last_day: Some("2026-12-28".into()) });
        new.copy_into(&f.0.join("before.db")).unwrap();
        new.bring_back(&staged).unwrap();

        assert_eq!(notes(&new), ["Chapter 3 🌼 \"done\"", "two\nlines"]);
        assert_eq!((new.active().unwrap(), new.prefs()), (old.active().unwrap(), old.prefs()));
        assert_eq!(new.summary_of_all(), old.summary_of_all());
        assert_eq!((new.copy_folder(), new.place("main")), (Some("D:/new".into()), Some((1, 2))));
        assert_eq!(new.load_timer(0), None, "the block of the other PC stays there");
        assert_eq!(fs::read(&picked).unwrap(), original);

        // And back, as if it had been the wrong file.
        check(&f.0.join("before.db"), &staged).unwrap();
        new.bring_back(&staged).unwrap();
        assert_eq!((notes(&new), new.active().unwrap().name), (vec!["written here before".to_string()], "Study".to_string()));
    }

    #[test]
    fn scene_packs_travel_too() {
        let f = Folder::new("packs");
        let staged = f.0.join("staged.db");
        let old = Store::open(&f.0.join("old.db"));
        assert_eq!(old.contents().unwrap(), None);
        old.save_pack("b", "first", 1).unwrap();
        old.save_pack("a", "second", 2).unwrap();
        let before = old.contents().unwrap();
        assert!(before.is_some());
        old.save_pack("b", "changed", 3).unwrap();
        assert_ne!(old.contents().unwrap(), before, "a changed pack is copied again");
        assert_eq!(old.packs().unwrap(), ["changed", "second"], "the order stays");

        let mut new = Store::open(&f.0.join("new.db"));
        new.save_pack("c", "mine", 1).unwrap();
        check(&f.0.join("old.db"), &staged).unwrap();
        new.bring_back(&staged).unwrap();
        assert_eq!(new.packs().unwrap(), ["changed", "second"]);

        // From a version without packs: the ones here stay.
        old.db.execute_batch("DROP TABLE packs").unwrap();
        check(&f.0.join("old.db"), &staged).unwrap();
        new.bring_back(&staged).unwrap();
        assert_eq!(new.packs().unwrap(), ["changed", "second"]);

        // Someone who deleted all of theirs.
        check(&{ let empty = f.0.join("empty.db"); drop(Store::open(&empty)); empty }, &staged).unwrap();
        new.bring_back(&staged).unwrap();
        assert!(new.packs().unwrap().is_empty());
    }

    #[test]
    fn other_files_are_refused() {
        let f = Folder::new("other");
        let staged = f.0.join("staged.db");
        let file = f.0.join("file.db");
        for content in ["", "just some text that is long enough to be read as a database header, or so it seems"] {
            fs::write(&file, content).unwrap();
            assert_eq!(check(&file, &staged), Err("other".into()));
        }
        fs::remove_file(&file).unwrap();
        Connection::open(&file).unwrap().execute_batch("CREATE TABLE notes (id)").unwrap();
        assert_eq!(check(&file, &staged), Err("other".into()));
        assert!(check(&f.0.join("missing.db"), &staged).is_err());
        let newer = f.0.join("newer.db");
        Store::open(&newer).db.execute_batch(&format!("PRAGMA user_version = {}", FORMAT + 1)).unwrap();
        assert_eq!(check(&newer, &staged), Err("newer".into()));

        // Cut short, as when a sync did not finish.
        let whole = f.0.join("whole.db");
        let s = Store::open(&whole);
        for n in 0..200 { note(&s, &format!("{n}"), &"x".repeat(900)); }
        drop(s);
        let bytes = fs::read(&whole).unwrap();
        fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
        assert_eq!(check(&file, &staged), Err("other".into()));
    }

    #[test]
    fn a_failed_restore_changes_nothing() {
        let f = Folder::new("fail");
        let mut s = Store::open(&f.0.join("own.db"));
        note(&s, "2026-12-28", "mine");
        let bad = f.0.join("bad.db");
        Store::open(&bad).db.execute_batch("DROP TABLE profiles").unwrap();
        for _ in 0..2 { assert!(s.bring_back(&bad).is_err()); }
        assert_eq!(notes(&s), ["mine"]);
        s.bring_back(&f.0.join("bad.db")).unwrap_err();
        assert!(s.active().is_ok());
    }

    #[test]
    fn only_old_copies_of_this_pc_are_deleted() {
        let f = Folder::new("tidy");
        let file = f.0.join("mine.txt");
        fs::write(&file, "x").unwrap();
        for d in 10..20 { deliver(&file, &f.0, "A", &format!("2026-12-{d}")).unwrap(); }
        deliver(&file, &f.0, "A", "2026-12-19").unwrap();
        deliver(&file, &f.0, "A B", "2020-01-01").unwrap();
        fs::write(f.0.join("Cozy Pomodoro A 2020-01-01 (1).db"), "x").unwrap();
        tidy(&f.0, "A").unwrap();
        let mut expected: Vec<_> = (13..20).map(|d| copy_name("A", &format!("2026-12-{d}"))).collect();
        expected.extend(["Cozy Pomodoro A 2020-01-01 (1).db".into(), copy_name("A B", "2020-01-01"), "mine.txt".into()]);
        expected.sort();
        assert_eq!(f.names(), expected);
        assert!(deliver(&file, &f.0.join("gone"), "A", "2026-12-20").is_err());
    }

    #[test]
    fn once_a_day_and_after_changes() {
        let noon = 1_700_000_000;
        assert!(due(None, noon, false));
        assert!(due(Some(noon - 86_400), noon, false));
        assert!(!due(Some(noon - 60), noon, true));
        assert_eq!(due(Some(noon - REFRESH_SECS), noon, true), true);
        assert_eq!(due(Some(noon - REFRESH_SECS), noon, false), day(noon - REFRESH_SECS) != day(noon));
        let s = Store::memory();
        assert_eq!(s.contents().unwrap(), None, "nothing to keep");
        note(&s, "2026-12-28", "a");
        assert!(s.contents().unwrap().is_some());
    }
}
