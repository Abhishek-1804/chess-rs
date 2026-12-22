//! Chess clocks: time controls such as 3+2 (3 minutes each, plus 2 seconds
//! for every move), and a clock that counts down for the side to move.

use std::time::{Duration, Instant};

use chess_engine::Color;

/// Minutes each and seconds added per move, e.g. 3+2.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TimeControl {
    pub base: Duration,
    pub increment: Duration,
}

/// The time controls offered as buttons: four Blitz, four Rapid.
pub const PRESETS: [TimeControl; 8] = [
    TimeControl::minutes(3, 0),
    TimeControl::minutes(3, 2),
    TimeControl::minutes(5, 0),
    TimeControl::minutes(5, 3),
    TimeControl::minutes(10, 0),
    TimeControl::minutes(10, 5),
    TimeControl::minutes(15, 10),
    TimeControl::minutes(30, 0),
];

/// Longest base time and increment the custom setting allows.
pub const MAX_MINUTES: u64 = 180;
pub const MAX_INCREMENT: u64 = 60;

impl TimeControl {
    pub const fn minutes(minutes: u64, increment_secs: u64) -> Self {
        TimeControl { base: Duration::from_secs(minutes * 60), increment: Duration::from_secs(increment_secs) }
    }

    /// Parse `3+2` (minutes + seconds), `5` (no increment) or `0.5+0` (30 s).
    pub fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let (base, inc) = s.split_once('+').unwrap_or((s, "0"));
        let minutes: f64 =
            base.trim().parse().map_err(|_| format!("'{s}' is not a time control like 3+2 (minutes+seconds)"))?;
        let inc: u64 = inc.trim().parse().map_err(|_| format!("'{s}': the increment must be whole seconds"))?;
        if !(minutes > 0.0 && minutes <= MAX_MINUTES as f64) {
            return Err(format!("the time must be more than 0 and at most {MAX_MINUTES} minutes"));
        }
        if inc > MAX_INCREMENT {
            return Err(format!("the increment can be at most {MAX_INCREMENT} seconds"));
        }
        Ok(TimeControl { base: Duration::from_secs_f64(minutes * 60.0), increment: Duration::from_secs(inc) })
    }

    /// `3+2`, as typed and as shown in the CLI.
    pub fn code(&self) -> String {
        let secs = self.base.as_secs_f64();
        let minutes = if secs % 60.0 == 0.0 { format!("{}", secs as u64 / 60) } else { format!("{}", secs / 60.0) };
        format!("{minutes}+{}", self.increment.as_secs())
    }

    /// Button label: "3 min" or "3 | 2".
    pub fn label(&self) -> String {
        let code = self.code();
        let (m, inc) = code.split_once('+').unwrap_or((&code, "0"));
        if inc == "0" { format!("{m} min") } else { format!("{m} | {inc}") }
    }

    /// The PGN `TimeControl` tag: seconds+increment, e.g. `180+2`.
    pub fn pgn(&self) -> String {
        format!("{}+{}", self.base.as_secs(), self.increment.as_secs())
    }

    /// Read a PGN `TimeControl` tag (`180+2`).
    pub fn from_pgn(tag: &str) -> Option<Self> {
        let (base, inc) = tag.split_once('+').unwrap_or((tag, "0"));
        let base: u64 = base.parse().ok().filter(|&b| b > 0 && b <= MAX_MINUTES * 60)?;
        let inc: u64 = inc.parse().ok().filter(|&i| i <= MAX_INCREMENT)?;
        Some(TimeControl { base: Duration::from_secs(base), increment: Duration::from_secs(inc) })
    }

    /// Bullet, Blitz, Rapid or Classical, by the expected time each player
    /// uses in a 40-move game (base + 40 increments): under 3 minutes, under
    /// 10, up to an hour, more.
    pub fn category(&self) -> &'static str {
        let expected = self.base.as_secs() + 40 * self.increment.as_secs();
        match expected {
            0..180 => "Bullet",
            180..600 => "Blitz",
            600..=3600 => "Rapid",
            _ => "Classical",
        }
    }

    /// How long the bot may think for one move with `left` on its clock:
    /// about a thirtieth of what's left plus most of the increment, never more
    /// than a third of what's left.
    pub fn bot_budget(&self, left: Duration) -> Duration {
        let budget = left / 30 + self.increment * 3 / 4;
        budget.min(left / 3).max(Duration::from_millis(20))
    }
}

/// Both players' clocks. The side to move's clock runs; when a move is made
/// it stops, the increment is added, and the other clock starts.
///
/// Time is passed in (`now`) so the clock can be tested without waiting.
#[derive(Clone, Debug)]
pub struct Clock {
    pub control: TimeControl,
    /// Time left, indexed by `Color::idx`, as of the last start/stop.
    left: [Duration; 2],
    /// The clock that is running, and since when.
    running: Option<(Color, Instant)>,
    /// The time both had when the game began (or was continued), and after each
    /// move since, so taking a move back also gives the time back.
    start: [Duration; 2],
    after_move: Vec<[Duration; 2]>,
}

impl Clock {
    pub fn new(control: TimeControl) -> Self {
        Clock::resumed(control, [control.base; 2])
    }

    /// The clock of a saved game: `left` for White and Black.
    pub fn resumed(control: TimeControl, left: [Duration; 2]) -> Self {
        Clock { control, left, running: None, start: left, after_move: Vec::new() }
    }

    /// The last move was taken back: both clocks show what they did before it.
    /// They are stopped; the caller starts the right one.
    pub fn undo(&mut self) {
        self.running = None;
        self.after_move.pop();
        self.left = self.after_move.last().copied().unwrap_or(self.start);
    }

    /// Time `c` has left at `now`.
    pub fn left(&self, c: Color, now: Instant) -> Duration {
        match self.running {
            Some((r, since)) if r == c => self.left[c.idx()].saturating_sub(now.saturating_duration_since(since)),
            _ => self.left[c.idx()],
        }
    }

    pub fn running(&self) -> Option<Color> {
        self.running.map(|(c, _)| c)
    }

    /// Start `c`'s clock (stopping the other one).
    pub fn start(&mut self, c: Color, now: Instant) {
        self.stop(now);
        self.running = Some((c, now));
    }

    /// Stop whichever clock is running.
    pub fn stop(&mut self, now: Instant) {
        if let Some((c, _)) = self.running {
            self.left[c.idx()] = self.left(c, now);
            self.running = None;
        }
    }

    /// `mover` just moved: stop their clock and add the increment (only if
    /// their clock was running: the first move of each side is free). Returns
    /// the time they have left. The caller starts the other clock.
    pub fn moved(&mut self, mover: Color, now: Instant) -> Duration {
        if self.running() == Some(mover) {
            self.stop(now);
            self.left[mover.idx()] += self.control.increment;
        }
        self.after_move.push(self.left);
        self.left[mover.idx()]
    }

    /// Set `c`'s time (the online opponent reports theirs with each move).
    pub fn set_left(&mut self, c: Color, left: Duration, now: Instant) {
        let running = self.running() == Some(c);
        self.left[c.idx()] = left;
        if running {
            self.running = Some((c, now));
        }
    }

    /// The side whose time has run out, if any.
    pub fn flagged(&self, now: Instant) -> Option<Color> {
        self.running.map(|(c, _)| c).filter(|&c| self.left(c, now).is_zero())
    }
}

/// Time left as the PGN clock tags write it: `0:04:59`.
pub fn pgn_clock(left: Duration) -> String {
    let secs = left.as_secs();
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

/// Read a PGN clock tag (`0:04:59`).
pub fn parse_pgn_clock(tag: &str) -> Option<Duration> {
    let mut parts = tag.split(':').map(|p| p.parse::<u64>().ok().filter(|&n| n < 1000));
    let (h, m, s) = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then(|| Duration::from_secs(h * 3600 + m * 60 + s))
}

/// `4:59`, `0:42`, and tenths in the last 20 seconds: `0:08.3`.
pub fn format_clock(left: Duration) -> String {
    let ms = left.as_millis() as u64;
    let secs = ms / 1000;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else if ms < 20_000 {
        format!("0:{:02}.{}", secs, ms % 1000 / 100)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_controls() {
        let tc = TimeControl::parse("3+2").unwrap();
        assert_eq!(tc, TimeControl::minutes(3, 2));
        assert_eq!(
            (tc.code(), tc.label(), tc.pgn(), tc.category()),
            ("3+2".into(), "3 | 2".into(), "180+2".into(), "Blitz")
        );
        assert_eq!(TimeControl::parse("10").unwrap().label(), "10 min");
        assert_eq!(TimeControl::parse("0.5+0").unwrap().pgn(), "30+0");
        assert_eq!(TimeControl::parse("0.5+0").unwrap().code(), "0.5+0");
        assert_eq!(TimeControl::from_pgn("600+5"), Some(TimeControl::minutes(10, 5)));
        assert_eq!(TimeControl::from_pgn("-"), None);
        assert_eq!(TimeControl::from_pgn("18446744073709551615+5"), None);
        for bad in ["", "x", "0+2", "3+x", "3+61", "181"] {
            assert!(TimeControl::parse(bad).is_err(), "{bad}");
        }
        let cats: Vec<_> = PRESETS.iter().map(|t| t.category()).collect();
        assert_eq!(cats, ["Blitz", "Blitz", "Blitz", "Blitz", "Rapid", "Rapid", "Rapid", "Rapid"]);
        assert_eq!(TimeControl::minutes(1, 0).category(), "Bullet");
        assert_eq!(TimeControl::minutes(90, 30).category(), "Classical");
    }

    #[test]
    fn clock_counts_down_and_adds_the_increment() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut c = Clock::new(TimeControl::minutes(1, 2));
        assert_eq!(c.left(Color::White, t0 + s(30)), s(60), "not running yet");
        c.start(Color::White, t0);
        assert_eq!(c.left(Color::White, t0 + s(10)), s(50));
        assert_eq!(c.moved(Color::White, t0 + s(10)), s(52));
        assert_eq!(c.moved(Color::Black, t0 + s(10)), s(60), "no increment when the clock wasn't running");
        c.start(Color::Black, t0 + s(10));
        assert_eq!(c.left(Color::White, t0 + s(40)), s(52), "stopped while Black thinks");
        assert_eq!(c.left(Color::Black, t0 + s(40)), s(30));
        assert_eq!(c.flagged(t0 + s(69)), None);
        assert_eq!(c.flagged(t0 + s(70)), Some(Color::Black));
        assert_eq!(c.left(Color::Black, t0 + s(99)), Duration::ZERO);
        c.set_left(Color::Black, s(5), t0 + s(20));
        assert_eq!(c.left(Color::Black, t0 + s(22)), s(3));
        c.stop(t0 + s(22));
        assert_eq!(c.running(), None);
    }

    #[test]
    fn bot_budget_and_display() {
        let tc = TimeControl::minutes(3, 2);
        assert_eq!(tc.bot_budget(Duration::from_secs(180)), Duration::from_millis(7500));
        assert!(tc.bot_budget(Duration::from_secs(1)) <= Duration::from_millis(334));
        assert_eq!(format_clock(Duration::from_secs(299)), "4:59");
        assert_eq!(format_clock(Duration::from_millis(8_340)), "0:08.3");
        assert_eq!(format_clock(Duration::from_secs(5400)), "1:30:00");
    }

    #[test]
    fn taking_moves_back_gives_the_time_back() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut c = Clock::new(TimeControl::minutes(1, 0));
        c.moved(Color::White, at(0));
        c.moved(Color::Black, at(0));
        c.start(Color::White, at(0));
        c.moved(Color::White, at(10));
        c.start(Color::Black, at(10));
        assert_eq!(c.flagged(at(70)), Some(Color::Black));
        c.undo();
        assert_eq!((c.running(), c.left(Color::White, at(70))), (None, Duration::from_secs(60)));
        assert_eq!(c.left(Color::Black, at(70)), Duration::from_secs(60));
        for _ in 0..5 {
            c.undo(); // past the start: the starting time
        }
        assert_eq!(c.left(Color::Black, at(70)), Duration::from_secs(60));
    }

    #[test]
    fn clock_tags_round_trip() {
        for s in [0, 59, 299, 3601] {
            let d = Duration::from_secs(s);
            assert_eq!(parse_pgn_clock(&pgn_clock(d)), Some(d));
        }
        for bad in ["", "1:2", "a:b:c", "1:2:3:4", "99999999999:0:0"] {
            assert_eq!(parse_pgn_clock(bad), None, "{bad}");
        }
    }
}
