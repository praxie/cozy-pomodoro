//! Timer rules. The current time is always passed in, so every rule can be tested.
use serde::{Deserialize, Serialize};

/// A longer silence than this between two updates means the PC was asleep.
const ASLEEP_MS: u64 = 10_000;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { Focus, Short, Long }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status { Idle, Running, Paused, Finished }

/// `ms` only moves forwards and measures durations; `unix` is the date and time in seconds.
#[derive(Clone, Copy)]
pub struct Now { pub ms: u64, pub unix: i64 }

/// Block lengths in milliseconds, and how many pomodoros earn a long break.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lengths { pub focus: u64, pub short: u64, pub long: u64, pub every: u32 }

/// What the windows show.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Snapshot {
    pub mode: Mode,
    pub status: Status,
    pub remaining: u64,
    pub overtime: u64,
    pub completed: u32,
    pub every: u32,
    pub next: Mode,
}

/// A block that is over, for the history.
#[derive(Clone, PartialEq, Debug)]
pub struct Ended { pub mode: Mode, pub started: i64, pub ended: i64, pub planned_secs: u64, pub completed: bool }

/// What is kept on disk to carry on after closing the app.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Saved {
    pub mode: Mode,
    pub status: Status,
    pub left: u64,
    pub planned: u64,
    pub started: Option<i64>,
    pub completed: u32,
}

pub struct Timer {
    lengths: Lengths,
    mode: Mode,
    status: Status,
    planned: u64,
    /// Time left, valid while idle or paused.
    left: u64,
    /// Moment the block ends, valid while running or finished.
    end: u64,
    started: Option<i64>,
    completed: u32,
    /// Last time the timer was updated.
    seen: u64,
    ended: Vec<Ended>,
}

impl Timer {
    pub fn new(lengths: Lengths) -> Self {
        Self {
            lengths, mode: Mode::Focus, status: Status::Idle, planned: lengths.focus, left: lengths.focus,
            end: 0, started: None, completed: 0, seen: 0, ended: Vec::new(),
        }
    }

    /// Carries on from a saved state. A running block comes back paused.
    /// On a new day the flowers start again, but an unfinished block is kept.
    pub fn restore(lengths: Lengths, saved: Saved, same_day: bool, now: Now) -> Self {
        let mut timer = Self::new(lengths);
        timer.seen = now.ms;
        if same_day { timer.completed = saved.completed; }
        match saved.status {
            Status::Running | Status::Paused => {
                timer.mode = saved.mode;
                timer.status = Status::Paused;
                timer.planned = saved.planned;
                timer.left = saved.left.max(1);
                timer.started = saved.started;
            }
            Status::Finished if same_day => {
                timer.mode = saved.mode;
                timer.status = Status::Finished;
                timer.planned = saved.planned;
                timer.end = now.ms;
            }
            Status::Idle if same_day => timer.load(saved.mode),
            _ => {}
        }
        timer
    }

    pub fn save(&self, now: Now) -> Saved {
        let left = if self.status == Status::Running { self.end.saturating_sub(now.ms) } else { self.left };
        Saved {
            mode: self.mode, status: self.status, left, planned: self.planned,
            started: self.started, completed: self.completed,
        }
    }

    /// New lengths apply at once if the block has not started; otherwise from the next one.
    pub fn set_lengths(&mut self, lengths: Lengths) {
        self.lengths = lengths;
        if self.status == Status::Idle { self.load(self.mode); }
    }

    /// Blocks that ended since the last call.
    pub fn take_ended(&mut self) -> Vec<Ended> { std::mem::take(&mut self.ended) }

    fn length(&self, mode: Mode) -> u64 {
        match mode {
            Mode::Focus => self.lengths.focus,
            Mode::Short => self.lengths.short,
            Mode::Long => self.lengths.long,
        }
    }

    /// What follows this block once it is completed.
    fn next(&self) -> Mode {
        let done = self.completed + u32::from(self.status != Status::Finished);
        match self.mode {
            Mode::Focus if done % self.lengths.every == 0 => Mode::Long,
            Mode::Focus => Mode::Short,
            _ => Mode::Focus,
        }
    }

    fn load(&mut self, mode: Mode) {
        self.mode = mode;
        self.planned = self.length(mode);
        self.left = self.planned;
        self.status = Status::Idle;
        self.started = None;
    }

    fn run(&mut self, now: Now) {
        self.end = now.ms + self.left;
        self.seen = now.ms;
        self.status = Status::Running;
        self.started.get_or_insert(now.unix);
    }

    fn record(&mut self, now: Now, completed: bool) {
        if let Some(started) = self.started.take() {
            self.ended.push(Ended {
                mode: self.mode, started, ended: now.unix, planned_secs: self.planned / 1000, completed,
            });
        }
    }

    /// Marks the block as finished when its time is up. Never starts the next one.
    pub fn update(&mut self, now: Now) {
        let gap = now.ms.saturating_sub(self.seen);
        let asleep = gap > ASLEEP_MS;
        match self.status {
            Status::Running if asleep => {
                self.left = self.end.saturating_sub(self.seen).max(1);
                self.status = Status::Paused;
            }
            Status::Running if now.ms >= self.end => {
                self.status = Status::Finished;
                if self.mode == Mode::Focus { self.completed += 1; }
                self.record(now, true);
            }
            // Sleeping is not overtime.
            Status::Finished if asleep => self.end += gap,
            _ => {}
        }
        self.seen = now.ms;
    }

    pub fn toggle(&mut self, now: Now) {
        self.update(now);
        match self.status {
            Status::Idle | Status::Paused => self.run(now),
            Status::Running => {
                self.left = self.end - now.ms;
                self.status = Status::Paused;
            }
            Status::Finished => {
                self.load(self.next());
                self.run(now);
            }
        }
    }

    /// Moves to the next block without starting it. A skipped focus block does not count.
    pub fn skip(&mut self, now: Now) {
        self.update(now);
        let next = if self.mode == Mode::Focus && self.status != Status::Finished {
            Mode::Short
        } else {
            self.next()
        };
        self.record(now, false);
        self.load(next);
    }

    pub fn reset(&mut self, now: Now) {
        self.update(now);
        self.record(now, false);
        self.load(self.mode);
    }

    pub fn snapshot(&self, now: Now) -> Snapshot {
        let left = match self.status {
            Status::Idle | Status::Paused => self.left,
            _ => self.end.saturating_sub(now.ms),
        };
        let overtime = if self.status == Status::Finished { now.ms.saturating_sub(self.end) / 1000 } else { 0 };
        Snapshot {
            mode: self.mode, status: self.status, remaining: left.div_ceil(1000), overtime,
            completed: self.completed, every: self.lengths.every, next: self.next(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTHS: Lengths = Lengths { focus: 25_000, short: 5_000, long: 15_000, every: 4 };

    fn at(ms: u64) -> Now { Now { ms, unix: 1_000_000 + ms as i64 / 1000 } }

    /// Updates once a second, like a PC that is awake.
    fn awake(t: &mut Timer, from: u64, to: u64) {
        for ms in (from..=to).step_by(1000) { t.update(at(ms)); }
    }

    fn finished_focus() -> Timer {
        let mut t = Timer::new(LENGTHS);
        t.toggle(at(0));
        awake(&mut t, 0, 25_000);
        t
    }

    #[test]
    fn finished_block_waits_and_counts_overtime() {
        let mut t = finished_focus();
        awake(&mut t, 26_000, 90_000);
        let s = t.snapshot(at(90_000));
        assert_eq!((s.mode, s.status, s.remaining, s.overtime, s.completed), (Mode::Focus, Status::Finished, 0, 65, 1));
    }

    #[test]
    fn pause_keeps_time_left() {
        let mut t = Timer::new(LENGTHS);
        t.toggle(at(0));
        awake(&mut t, 0, 10_000);
        t.toggle(at(10_000));
        assert_eq!(t.snapshot(at(500_000)).remaining, 15);
        t.toggle(at(500_000));
        awake(&mut t, 500_000, 505_000);
        let s = t.snapshot(at(505_000));
        assert_eq!((s.status, s.remaining), (Status::Running, 10));
    }

    #[test]
    fn long_break_comes_after_the_chosen_number() {
        for every in [2, 4] {
            let mut t = Timer::new(Lengths { every, ..LENGTHS });
            let mut now = 0;
            for i in 1..=every * 2 {
                t.toggle(at(now));
                awake(&mut t, now, now + 25_000);
                now += 25_000;
                t.toggle(at(now));
                assert_eq!(t.snapshot(at(now)).mode, if i % every == 0 { Mode::Long } else { Mode::Short });
                awake(&mut t, now, now + 15_000);
                now += 15_000;
            }
        }
    }

    #[test]
    fn skipped_and_reset_blocks_do_not_count() {
        let mut t = Timer::new(LENGTHS);
        t.toggle(at(0));
        t.reset(at(5_000));
        assert_eq!(t.snapshot(at(5_000)).remaining, 25);
        t.toggle(at(5_000));
        t.skip(at(6_000));
        let s = t.snapshot(at(6_000));
        assert_eq!((s.mode, s.status, s.completed), (Mode::Short, Status::Idle, 0));
        assert_eq!(t.take_ended().iter().map(|e| e.completed).collect::<Vec<_>>(), [false, false]);
    }

    #[test]
    fn history_gets_each_block_once() {
        let mut t = finished_focus();
        awake(&mut t, 26_000, 40_000);
        t.skip(at(40_000));
        t.skip(at(40_000));
        let ended = Ended { mode: Mode::Focus, started: 1_000_000, ended: 1_000_025, planned_secs: 25, completed: true };
        assert_eq!(t.take_ended(), [ended]);
    }

    #[test]
    fn sleep_pauses_a_running_block() {
        let mut t = Timer::new(LENGTHS);
        t.toggle(at(0));
        awake(&mut t, 0, 5_000);
        t.update(at(3_600_000));
        let s = t.snapshot(at(3_600_000));
        assert_eq!((s.status, s.remaining, s.completed), (Status::Paused, 20, 0));
    }

    #[test]
    fn sleep_is_not_overtime() {
        let mut t = finished_focus();
        awake(&mut t, 26_000, 30_000);
        t.update(at(3_600_000));
        assert_eq!(t.snapshot(at(3_600_000)).overtime, 5);
    }

    #[test]
    fn running_block_comes_back_paused() {
        let mut t = Timer::new(LENGTHS);
        t.toggle(at(0));
        awake(&mut t, 0, 10_000);
        let saved = t.save(at(10_000));
        for same_day in [true, false] {
            let mut back = Timer::restore(LENGTHS, saved.clone(), same_day, at(50));
            back.update(at(60));
            let s = back.snapshot(at(60));
            assert_eq!((s.status, s.remaining), (Status::Paused, 15));
            back.skip(at(70));
            assert_eq!(back.take_ended()[0].started, 1_000_000);
        }
    }

    #[test]
    fn finished_block_comes_back_waiting_only_the_same_day() {
        let mut t = finished_focus();
        let saved = t.save(at(25_000));
        t.take_ended();
        let s = Timer::restore(LENGTHS, saved.clone(), true, at(9)).snapshot(at(9));
        assert_eq!((s.status, s.overtime, s.completed), (Status::Finished, 0, 1));
        let s = Timer::restore(LENGTHS, saved, false, at(9)).snapshot(at(9));
        assert_eq!((s.mode, s.status, s.completed), (Mode::Focus, Status::Idle, 0));
    }

    #[test]
    fn new_lengths_never_touch_a_started_block() {
        let longer = Lengths { focus: 50_000, ..LENGTHS };
        let mut t = Timer::new(LENGTHS);
        t.set_lengths(longer);
        assert_eq!(t.snapshot(at(0)).remaining, 50);
        t.toggle(at(0));
        t.set_lengths(LENGTHS);
        assert_eq!(t.snapshot(at(0)).remaining, 50);
        t.reset(at(1_000));
        assert_eq!(t.snapshot(at(1_000)).remaining, 25);
    }
}
