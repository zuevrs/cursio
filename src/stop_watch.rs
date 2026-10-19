//! Watches a terminal pane for a few seconds after a key was typed into it,
//! so that an agent that does not report when it is stopped (or when a menu on
//! its screen is answered) is noticed from the output it prints rather than by
//! polling the screen on a fixed 250 ms timer.
//!
//! Time is always passed in by the caller (`Instant`), keeping the state
//! machine pure and deterministic under a fake clock in unit tests.

use std::time::{Duration, Instant};

/// How long after the last key a pane stays armed for a stop line or a cleared
/// menu: the 4 s window of the old 16 x 250 ms polling loop.
pub const STOP_WINDOW: Duration = Duration::from_secs(4);

/// The shortest gap between two screen checks while a program prints a burst of
/// output (at most 10 checks per second during a flood, plus one trailing look).
pub const LOOK_MIN: Duration = Duration::from_millis(100);

/// What the caller should do after telling the watch about output or a timer tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// Inspect the terminal screen now.
    Now,
    /// Too soon since the last look; wake the timer at this instant for a trailing look.
    Later(Instant),
    /// Nothing to do (not armed, or waiting for output).
    None,
}

/// Per-pane state armed when a key is typed while the pane's agent is working or waiting.
#[derive(Clone, Debug, Default)]
pub struct StopWatch {
    armed: Option<Armed>,
}

#[derive(Clone, Debug)]
struct Armed {
    /// Status serial when the watch was armed; if the agent reports a new status, it knows better.
    serial: u64,
    /// Number of stop lines already on the screen before the first key was typed.
    before: usize,
    /// Whether the agent was `Waiting` with a menu on the screen before the first key was typed.
    asked: bool,
    /// Four seconds after the most recent key.
    deadline: Instant,
    /// When the screen was last checked (`None` if no output has triggered a check yet).
    last_look: Option<Instant>,
    /// Trailing look scheduled when output arrived less than `LOOK_MIN` after `last_look`.
    trailing: Option<Instant>,
    /// Whether the previous look while `asked` found no menu on the screen and scheduled a
    /// confirmation look `LOOK_MIN` later (so a multi-chunk PTY redraw does not clear `Waiting`
    /// on the opening `\x1b[H\x1b[J` chunk before the rest of the menu frame arrives).
    menu_missing: bool,
}

impl StopWatch {
    pub const fn new() -> Self {
        Self { armed: None }
    }

    /// Arms the watch on a key press, or extends the deadline of an already-armed
    /// watch to `now + STOP_WINDOW` while keeping its original `before` and `asked`.
    pub fn key(&mut self, now: Instant, serial: u64, before: usize, asked: bool) {
        let deadline = now + STOP_WINDOW;
        match &mut self.armed {
            Some(armed) if now < armed.deadline && armed.serial == serial => {
                armed.deadline = deadline;
                armed.menu_missing = false;
                if armed.last_look.is_some() {
                    armed.last_look = Some(now);
                    armed.trailing = Some((now + LOOK_MIN).min(deadline));
                }
            }
            _ => {
                self.armed = Some(Armed {
                    serial,
                    before,
                    asked,
                    deadline,
                    last_look: None,
                    trailing: None,
                    menu_missing: false,
                });
            }
        }
    }

    /// Disarms the watch (a stop was found, the menu cleared, the status serial changed, or the pane exited).
    pub fn done(&mut self) {
        self.armed = None;
    }

    /// Returns `(serial, before, asked)` if currently armed.
    pub fn armed(&self) -> Option<(u64, usize, bool)> {
        self.armed.as_ref().map(|a| (a.serial, a.before, a.asked))
    }

    /// Any trailing look instant currently scheduled on this watch.
    pub fn trailing_wake(&self) -> Option<Instant> {
        self.armed.as_ref().and_then(|a| a.trailing)
    }

    /// Records that the menu is still on the screen on this look.
    pub fn saw_menu(&mut self) {
        if let Some(armed) = &mut self.armed {
            armed.menu_missing = false;
        }
    }

    /// Called when `asked` is true and no menu is found on the screen on a look at `now`.
    ///
    /// A TUI redraws its menu across several PTY `read()` chunks starting with `\x1b[H\x1b[J`, so the
    /// first look on the opening chunk sees a half-drawn screen with no menu yet. The first look that
    /// misses the menu schedules a trailing check `LOOK_MIN` later (`Some(at)`); if the menu is still
    /// gone on that second look, the watch is disarmed and `None` is returned so the pane becomes `Working`.
    pub fn confirm_menu_gone(&mut self, now: Instant) -> Option<Instant> {
        let armed = self.armed.as_mut()?;
        if armed.menu_missing {
            self.armed = None;
            return None;
        }
        armed.menu_missing = true;
        let at = now + LOOK_MIN;
        if at > armed.deadline {
            armed.deadline = at;
        }
        armed.last_look = Some(now);
        armed.trailing = Some(at);
        Some(at)
    }

    /// The earliest instant at which the server's shared timer should call `quiet` for this watch.
    #[cfg(test)]
    pub fn next_wake(&self) -> Option<Instant> {
        let armed = self.armed.as_ref()?;
        Some(match armed.trailing {
            Some(at) if at < armed.deadline => at,
            _ => armed.deadline,
        })
    }

    /// Called when the pane's program prints bytes at `now`.
    pub fn heard(&mut self, now: Instant) -> Look {
        let Some(armed) = &mut self.armed else {
            return Look::None;
        };
        if now > armed.deadline {
            self.armed = None;
            return Look::None;
        }
        match armed.last_look {
            Some(last) if now.saturating_duration_since(last) < LOOK_MIN => {
                let at = (last + LOOK_MIN).min(armed.deadline);
                armed.trailing = Some(at);
                Look::Later(at)
            }
            _ => {
                armed.last_look = Some(now);
                armed.trailing = None;
                Look::Now
            }
        }
    }

    /// Called by the server's timer when nothing is printed and `now` reaches a wake deadline.
    pub fn quiet(&mut self, now: Instant) -> Look {
        let Some(armed) = &mut self.armed else {
            return Look::None;
        };
        if let Some(at) = armed.trailing
            && now >= at
        {
            armed.trailing = None;
            armed.last_look = Some(now);
            if now >= armed.deadline {
                self.armed = None;
            }
            return Look::Now;
        }
        if now >= armed.deadline {
            self.armed = None;
            return Look::None;
        }
        let next = match armed.trailing {
            Some(at) if at < armed.deadline => at,
            _ => armed.deadline,
        };
        Look::Later(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu;
    use crate::wire::AgentState;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// Pure harness driving `StopWatch` against a fake screen, fake status serial, and fake clock.
    struct Sim {
        start: Instant,
        watch: StopWatch,
        serial: u64,
        state: AgentState,
        message: Option<&'static str>,
        screen: String,
        looks: usize,
    }

    impl Sim {
        fn new(state: AgentState, screen: &str) -> Self {
            Self {
                start: Instant::now(),
                watch: StopWatch::new(),
                serial: 1,
                state,
                message: None,
                screen: screen.to_string(),
                looks: 0,
            }
        }

        fn at(&self, millis: u64) -> Instant {
            self.start + ms(millis)
        }

        fn press_key(&mut self, millis: u64) {
            if matches!(self.state, AgentState::Working | AgentState::Waiting) {
                let before = crate::server::stops_on(&self.screen);
                let asked = self.state == AgentState::Waiting && menu::find(&self.screen).is_some();
                self.watch.key(self.at(millis), self.serial, before, asked);
            }
        }

        fn agent_says(&mut self, state: AgentState, message: Option<&'static str>) {
            self.serial += 1;
            self.state = state;
            self.message = message;
        }

        fn print(&mut self, millis: u64, chunk: &str) -> Look {
            self.screen.push_str(chunk);
            let now = self.at(millis);
            if self.watch.armed().is_some_and(|(s, _, _)| s != self.serial) {
                self.watch.done();
                return Look::None;
            }
            let look = self.watch.heard(now);
            if look == Look::Now {
                self.inspect(now);
            }
            look
        }

        fn tick(&mut self, millis: u64) -> Look {
            let now = self.at(millis);
            if self.watch.armed().is_some_and(|(s, _, _)| s != self.serial) {
                self.watch.done();
                return Look::None;
            }
            let look = self.watch.quiet(now);
            if look == Look::Now {
                self.inspect(now);
            }
            look
        }

        fn inspect(&mut self, now: Instant) {
            let Some((serial, before, asked)) = self.watch.armed() else {
                return;
            };
            if serial != self.serial {
                self.watch.done();
                return;
            }
            self.looks += 1;
            if crate::server::stops_on(&self.screen) > before {
                self.state = AgentState::Done;
                self.message = Some("Interrupted");
                self.serial += 1;
                self.watch.done();
            } else if asked {
                if menu::find(&self.screen).is_none() {
                    if self.watch.confirm_menu_gone(now).is_none() {
                        self.state = AgentState::Working;
                        self.message = None;
                        self.serial += 1;
                    }
                } else {
                    self.watch.saw_menu();
                }
            }
        }
    }

    #[test]
    fn a_stop_line_within_the_window_is_found_and_one_past_the_deadline_is_not() {
        // (a) 300 ms after the key: found at once.
        let mut s = Sim::new(AgentState::Working, "thinking...\n");
        s.press_key(0);
        assert_eq!(s.print(300, "  ⎿  Interrupted · What should Claude do instead?\n"), Look::Now);
        assert_eq!((s.state, s.message, s.looks), (AgentState::Done, Some("Interrupted"), 1));
        assert!(s.watch.armed().is_none());

        // 3.9 s after the key: still inside the 4 s window, found.
        let mut s = Sim::new(AgentState::Working, "thinking...\n");
        s.press_key(0);
        assert_eq!(s.print(3900, "Conversation interrupted\n"), Look::Now);
        assert_eq!((s.state, s.message, s.looks), (AgentState::Done, Some("Interrupted"), 1));

        // 4.5 s after the key: past the 4 s window, not looked for.
        let mut s = Sim::new(AgentState::Working, "thinking...\n");
        s.press_key(0);
        assert_eq!(s.print(4500, "Conversation interrupted\n"), Look::None);
        assert_eq!((s.state, s.message, s.looks), (AgentState::Working, None, 0));
    }

    #[test]
    fn a_trailing_look_finds_a_stop_after_a_short_burst_and_silence_makes_zero_looks() {
        // (b) When nothing is printed at all for 4 s, zero looks are made.
        let mut idle = Sim::new(AgentState::Working, "thinking...\n");
        idle.press_key(0);
        assert_eq!(idle.tick(4000), Look::None);
        assert_eq!(idle.looks, 0);
        assert!(idle.watch.armed().is_none());

        // A program prints a partial line at 10 ms and the rest of the stop line at 50 ms, then nothing:
        // the first chunk looks at 10 ms, the second schedules a trailing look at 110 ms, and `quiet(110)` finds it.
        let mut burst = Sim::new(AgentState::Working, "");
        burst.press_key(0);
        assert_eq!(burst.print(10, "  ⎿  Interrupted · "), Look::Now);
        assert_eq!(burst.state, AgentState::Working);
        assert_eq!(burst.looks, 1);
        assert_eq!(
            burst.print(50, "What should Claude do instead?\n"),
            Look::Later(burst.at(110))
        );
        assert_eq!(burst.looks, 1, "not checked again within 100 ms");
        assert_eq!(burst.tick(110), Look::Now);
        assert_eq!((burst.state, burst.message, burst.looks), (AgentState::Done, Some("Interrupted"), 2));
    }

    #[test]
    fn two_keys_extend_one_watch_and_keep_the_original_baseline() {
        // (c) Two keys 2 s apart: one watch, deadline moves to 6 s (4 s after the second key),
        // and the first `before` count is preserved so a stop line at 5 s (3 s after the second key) is found.
        let mut s = Sim::new(AgentState::Working, "thinking...\n");
        s.press_key(0);
        assert_eq!(s.watch.next_wake(), Some(s.at(4000)));
        s.press_key(2000);
        assert_eq!(s.watch.next_wake(), Some(s.at(6000)));
        assert_eq!(s.print(5000, "interrupted by user\n"), Look::Now);
        assert_eq!((s.state, s.message, s.looks), (AgentState::Done, Some("Interrupted"), 1));
    }

    #[test]
    fn a_flood_of_ten_thousand_chunks_in_one_second_makes_at_most_ten_looks_plus_trailing() {
        // (d) 10,000 chunks across 1,000 ms (one every 0.1 ms on the fake clock):
        // checks happen at 0, 100, 200, ..., 900 ms (10 looks), plus 1 trailing look at 1,000 ms.
        let mut s = Sim::new(AgentState::Working, "");
        s.press_key(0);
        for i in 0..10_000u64 {
            let t = s.start + Duration::from_micros(i * 100);
            let look = s.watch.heard(t);
            if look == Look::Now {
                s.looks += 1;
            }
        }
        assert!(s.looks <= 10, "expected at most 10 looks during 1 s flood, got {}", s.looks);
        assert_eq!(s.tick(1000), Look::Now);
        assert_eq!(s.looks, 11);

        // Also verify 400 chunks over 4 s (one every 10 ms): at most 40 looks during the 4 s window.
        let mut s4 = Sim::new(AgentState::Working, "");
        s4.press_key(0);
        for i in 0..400u64 {
            let t = s4.start + Duration::from_millis(i * 10);
            let look = s4.watch.heard(t);
            if look == Look::Now {
                s4.looks += 1;
            }
        }
        assert_eq!(s4.looks, 40, "400 chunks at 10 ms intervals across 4 s make 40 looks");
    }

    #[test]
    fn a_status_change_from_the_agent_disarms_the_watch() {
        // (e) The agent reports its own status (serial changes): the watch is disarmed and a stop line
        // printed afterwards does not overwrite it with "Interrupted".
        let mut s = Sim::new(AgentState::Working, "");
        s.press_key(0);
        s.agent_says(AgentState::Done, Some("Completed task"));
        assert_eq!(s.print(200, "  ⎿  Interrupted · What should Claude do instead?\n"), Look::None);
        assert_eq!((s.state, s.message, s.looks), (AgentState::Done, Some("Completed task"), 0));
        assert!(s.watch.armed().is_none());
    }

    #[test]
    fn answering_a_menu_returns_to_working_once_when_the_menu_clears() {
        // (f) Menu on screen when key is typed; program clears it -> first look schedules confirmation
        // 100 ms later so a multi-chunk menu redraw does not clear `Waiting` on its opening chunk,
        // and the trailing look confirms the menu is gone -> Working again, once.
        let menu_screen = "Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel\n";
        let mut s = Sim::new(AgentState::Waiting, menu_screen);
        s.press_key(0);
        assert_eq!(s.watch.armed(), Some((1, 0, true)));
        s.screen.clear();
        assert_eq!(s.print(150, "running...\n"), Look::Now);
        assert_eq!(
            (s.state, s.watch.trailing_wake()),
            (AgentState::Waiting, Some(s.at(250))),
            "first missing-menu look waits 100 ms to confirm it is not a split-chunk redraw"
        );
        assert_eq!(s.tick(250), Look::Now);
        assert_eq!((s.state, s.message, s.looks), (AgentState::Working, None, 2));
        assert!(s.watch.armed().is_none());

        // A multi-page menu redrawing across two PTY chunks (first chunk clears and prints only the
        // heading, second chunk 5 ms later prints the options and footer) keeps `Waiting`.
        let mut redraw = Sim::new(AgentState::Waiting, menu_screen);
        redraw.press_key(0);
        redraw.screen.clear();
        assert_eq!(redraw.print(10, "Which parts should be checked? (2/2)\n"), Look::Now);
        assert_eq!(redraw.state, AgentState::Waiting);
        assert_eq!(
            redraw.print(15, " ❯ 1. Tests\n   2. Lints\n\n Esc to cancel\n"),
            Look::Later(redraw.at(110))
        );
        assert_eq!(redraw.tick(110), Look::Now);
        assert_eq!(redraw.state, AgentState::Waiting, "new menu page arrived before the trailing look");

        // Where the menu stays at the bottom of the screen, nothing happens.
        let mut stays = Sim::new(AgentState::Waiting, "thinking\n");
        stays.screen.push_str(menu_screen);
        stays.press_key(0);
        assert_eq!(stays.watch.armed(), Some((1, 0, true)));
        assert_eq!(stays.print(200, " Esc to cancel\n"), Look::Now);
        assert_eq!(stays.state, AgentState::Waiting);

        // And where no menu was on the screen when the key was typed, Waiting stays Waiting.
        let mut no_menu = Sim::new(AgentState::Waiting, "waiting for user input...\n");
        no_menu.press_key(0);
        assert_eq!(no_menu.watch.armed(), Some((1, 0, false)));
        assert_eq!(no_menu.print(200, "echoed line\n"), Look::Now);
        assert_eq!(no_menu.state, AgentState::Waiting);
    }

    #[test]
    fn a_stop_line_already_on_the_screen_before_the_key_is_not_news() {
        // (g) `before` counts the existing stop line, so printing unrelated text does not trigger "Interrupted",
        // while a second stop line printed later does.
        let existing = "  ⎿  Interrupted · What should Claude do instead?\n";
        let mut s = Sim::new(AgentState::Working, existing);
        s.press_key(0);
        assert_eq!(s.watch.armed(), Some((1, 1, false)));
        assert_eq!(s.print(200, "still working on next turn...\n"), Look::Now);
        assert_eq!(s.state, AgentState::Working);
        assert_eq!(s.print(500, existing), Look::Now);
        assert_eq!((s.state, s.message), (AgentState::Done, Some("Interrupted")));
    }
}
