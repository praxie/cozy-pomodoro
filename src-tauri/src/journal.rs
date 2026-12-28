//! The calendar, the daily notes and the statistics. Only completed focus blocks count,
//! and each one belongs to the day it started.
use crate::store::Store;
use chrono::{Days, Local, NaiveDate};
use rusqlite::{params, OptionalExtension, Result};
use serde::Serialize;
use tauri::{Emitter, State};

const NOTE_LIMIT: usize = 2000;
const DONE: &str = "mode = 'focus' AND completed = 1";

#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct DaySummary { pub day: String, pub count: u32, pub minutes: u32, pub note: bool }

#[derive(PartialEq, Debug, Serialize)]
pub struct Month { pub today: String, pub days: Vec<DaySummary> }

#[derive(PartialEq, Debug, Serialize)]
pub struct Block { pub started: i64, pub minutes: u32 }

#[derive(PartialEq, Debug, Serialize)]
pub struct DayPage { pub today: String, pub day: String, pub minutes: u32, pub blocks: Vec<Block>, pub note: String }

/// `week` always has seven days, the last one is today.
#[derive(PartialEq, Debug, Serialize)]
pub struct Stats { pub week: Vec<DaySummary>, pub streak: u32 }

fn minutes(secs: i64) -> u32 { ((secs + 30) / 60) as u32 }

impl Store {
    fn summary(&self, day: &str) -> Result<DaySummary> {
        let (count, secs) = self.db.query_row(
            &format!("SELECT COUNT(*), COALESCE(SUM(planned_secs), 0) FROM sessions WHERE {DONE} AND day = ?1"),
            [day], |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let note = self.db.query_row("SELECT EXISTS (SELECT 1 FROM notes WHERE day = ?1)", [day], |r| r.get(0))?;
        Ok(DaySummary { day: day.into(), count, minutes: minutes(secs), note })
    }

    /// The days of a month ("2026-12") that have something in them.
    fn month(&self, month: &str, today: &str) -> Result<Month> {
        let days: Vec<String> = self.db
            .prepare(&format!(
                "SELECT day FROM sessions WHERE {DONE} AND substr(day, 1, 7) = ?1
                 UNION SELECT day FROM notes WHERE substr(day, 1, 7) = ?1 ORDER BY day"
            ))?
            .query_map([month], |r| r.get(0))?
            .collect::<Result<_>>()?;
        Ok(Month { today: today.into(), days: days.iter().map(|d| self.summary(d)).collect::<Result<_>>()? })
    }

    fn day_page(&self, day: &str, today: &str) -> Result<DayPage> {
        let blocks = self.db
            .prepare(&format!("SELECT started, planned_secs FROM sessions WHERE {DONE} AND day = ?1 ORDER BY started, id"))?
            .query_map([day], |r| Ok(Block { started: r.get(0)?, minutes: minutes(r.get(1)?) }))?
            .collect::<Result<_>>()?;
        let note = self.db.query_row("SELECT text FROM notes WHERE day = ?1", [day], |r| r.get(0)).optional()?;
        Ok(DayPage {
            today: today.into(), day: day.into(), minutes: self.summary(day)?.minutes, blocks,
            note: note.unwrap_or_default(),
        })
    }

    /// An empty note is removed.
    fn save_note(&self, day: &str, text: &str, now: i64) -> Result<()> {
        if text.trim().is_empty() {
            return self.db.execute("DELETE FROM notes WHERE day = ?1", [day]).map(|_| ());
        }
        let text: String = text.chars().take(NOTE_LIMIT).collect();
        self.db.execute("INSERT OR REPLACE INTO notes (day, text, modified) VALUES (?1, ?2, ?3)", params![day, text, now]).map(|_| ())
    }

    fn stats(&self, today: NaiveDate) -> Result<Stats> {
        let back = |n: u64| (today - Days::new(n)).to_string();
        let week = (0..7).rev().map(|n| self.summary(&back(n))).collect::<Result<_>>()?;
        let days: Vec<String> = self.db
            .prepare(&format!("SELECT DISTINCT day FROM sessions WHERE {DONE} AND day <= ?1 ORDER BY day DESC"))?
            .query_map([back(0)], |r| r.get(0))?
            .collect::<Result<_>>()?;
        // Today does not break the streak until it is over.
        let first = u64::from(days.first() != Some(&back(0)));
        let streak = days.iter().zip(first..).take_while(|(day, n)| **day == back(*n)).count() as u32;
        Ok(Stats { week, streak })
    }
}

type Answer<T> = std::result::Result<T, String>;

fn text(error: impl std::fmt::Display) -> String { error.to_string() }
fn today() -> NaiveDate { Local::now().date_naive() }
/// Only real days, written the one way they are stored.
fn valid(day: &str) -> Answer<String> { NaiveDate::parse_from_str(day, "%Y-%m-%d").map(|d| d.to_string()).map_err(text) }

#[tauri::command]
pub fn journal_month(state: State<crate::Pomodoro>, month: String) -> Answer<Month> {
    valid(&format!("{month}-01"))?;
    state.core.lock().unwrap().store.month(&month, &today().to_string()).map_err(text)
}

#[tauri::command]
pub fn journal_day(state: State<crate::Pomodoro>, day: String) -> Answer<DayPage> {
    state.core.lock().unwrap().store.day_page(&valid(&day)?, &today().to_string()).map_err(text)
}

#[tauri::command]
pub fn save_note(app: tauri::AppHandle, state: State<crate::Pomodoro>, day: String, text: String) -> Answer<()> {
    let now = chrono::Utc::now().timestamp();
    let day = valid(&day)?;
    state.core.lock().unwrap().store.save_note(&day, &text, now).map_err(self::text)?;
    let _ = app.emit("note-saved", day);
    Ok(())
}

#[tauri::command]
pub fn journal_stats(state: State<crate::Pomodoro>) -> Answer<Stats> {
    state.core.lock().unwrap().store.stats(today()).map_err(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::day;
    use crate::timer::{Ended, Mode, Saved, Status};
    use chrono::TimeZone;

    fn at(day: &str, time: &str) -> i64 {
        let when = chrono::NaiveDateTime::parse_from_str(&format!("{day} {time}"), "%Y-%m-%d %H:%M").unwrap();
        Local.from_local_datetime(&when).unwrap().timestamp()
    }

    fn add(s: &mut Store, mode: Mode, started: i64, mins: u64, completed: bool) {
        let saved = Saved { mode, status: Status::Idle, left: 0, planned: 0, started: None, completed: 0 };
        let ended = Ended { mode, started, ended: started + mins as i64 * 60, planned_secs: mins * 60, completed };
        s.save_timer(&saved, started, &[ended]).unwrap();
    }
    fn focus(s: &mut Store, day: &str) { add(s, Mode::Focus, at(day, "10:00"), 25, true); }
    fn date(day: &str) -> NaiveDate { day.parse().unwrap() }

    #[test]
    fn only_completed_focus_counts() {
        let mut s = Store::memory();
        focus(&mut s, "2026-03-10");
        add(&mut s, Mode::Focus, at("2026-03-10", "12:00"), 50, true);
        add(&mut s, Mode::Focus, at("2026-03-10", "13:00"), 25, false);
        add(&mut s, Mode::Short, at("2026-03-10", "13:30"), 5, true);
        let page = s.day_page("2026-03-10", "2026-03-10").unwrap();
        assert_eq!((page.blocks.len(), page.minutes), (2, 75));
    }

    #[test]
    fn block_across_midnight_belongs_to_the_day_it_started() {
        let mut s = Store::memory();
        add(&mut s, Mode::Focus, at("2026-02-28", "23:50"), 25, true);
        add(&mut s, Mode::Focus, at("2026-03-01", "00:00"), 25, true);
        assert_eq!(day(at("2026-02-28", "23:59")), "2026-02-28");
        let feb = s.month("2026-02", "2026-03-01").unwrap().days;
        let mar = s.month("2026-03", "2026-03-01").unwrap().days;
        assert_eq!((feb.len(), feb[0].day.as_str(), feb[0].count), (1, "2026-02-28", 1));
        assert_eq!((mar.len(), mar[0].count), (1, 1));
        assert_eq!(s.stats(date("2026-03-01")).unwrap().streak, 2);
    }

    #[test]
    fn week_includes_empty_days_and_crosses_the_year() {
        let mut s = Store::memory();
        for d in ["2025-12-27", "2025-12-28", "2026-01-02"] { focus(&mut s, d); }
        let week = s.stats(date("2026-01-03")).unwrap().week;
        assert_eq!(week.iter().map(|d| d.count).collect::<Vec<_>>(), [1, 0, 0, 0, 0, 1, 0]);
        assert_eq!((week[0].day.as_str(), week[6].day.as_str()), ("2025-12-28", "2026-01-03"));
    }

    #[test]
    fn streak() {
        let mut s = Store::memory();
        let streak = |s: &Store, d: &str| s.stats(date(d)).unwrap().streak;
        assert_eq!(streak(&s, "2026-03-10"), 0);
        for d in ["2026-03-05", "2026-03-07", "2026-03-08", "2026-03-09"] { focus(&mut s, d); }
        assert_eq!(streak(&s, "2026-03-10"), 3, "today is not over");
        assert_eq!(streak(&s, "2026-03-11"), 0, "a whole day was missed");
        focus(&mut s, "2026-03-10");
        focus(&mut s, "2026-03-10");
        assert_eq!(streak(&s, "2026-03-10"), 4);
        s.save_note("2026-03-11", "only a note", 0).unwrap();
        assert_eq!(streak(&s, "2026-03-12"), 0);
    }

    #[test]
    fn notes() {
        let s = Store::memory();
        s.save_note("2026-03-10", "Leí 📖 y 日本語\nsecond line", 1).unwrap();
        s.save_note("2026-03-10", &"é".repeat(2100), 2).unwrap();
        assert_eq!(s.day_page("2026-03-10", "").unwrap().note.chars().count(), NOTE_LIMIT);
        assert_eq!(s.month("2026-03", "").unwrap().days, [DaySummary { day: "2026-03-10".into(), count: 0, minutes: 0, note: true }]);
        s.save_note("2026-03-10", " \n ", 3).unwrap();
        assert!(s.month("2026-03", "").unwrap().days.is_empty());
    }

    #[test]
    fn strange_days_are_refused() {
        for bad in ["", "2026-02-30", "2026-13-01", "today", "' OR 1=1"] { assert!(valid(bad).is_err(), "{bad}"); }
        assert_eq!(valid("2028-02-29").unwrap(), "2028-02-29");
    }
}
