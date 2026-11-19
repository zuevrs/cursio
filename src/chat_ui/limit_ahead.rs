//! The limit that is known before the first message (`b2853`, his A1011b): a NEW Thread of an agent whose plan is full says so, in ONE quiet line over the field with the button of an
//! agent that is ready, before the person has written a word.
//!
//! The agent tells how much of its plan is used (`limits::said_for`: only Claude Code and Codex do), and a window of it that is full and has not reset is a limit that the first
//! message would run into: the turn would fail and the failure line would say `Plan limit reached. Try again in 2h 10m` with `Continue with Codex` beside it
//! (`cards::failure_ways`). A person who opens a Thread of an agent that is out finds that out after writing. So the same line, in the same words and with the same button, is
//! over the field of the empty Thread: nothing here has a second set of words (`chat_states::words::limit` writes both) and the press is the failure line's (`ChatEvent::PickAgent`,
//! `Workspace::pick_agent`, which goes on in the same pane at once where nothing was said). Nothing starts by itself: the line tells and the button waits for the press.
//!
//! WHEN it is there: the Thread is new and plain (`ChatStates::plain_fresh`: nothing said in it, no card of the room), the agent runs on this computer (the limits are read here), it tells its
//! plan (`limits::tells_plan_usage`) and a window of it is full with its reset ahead (`continue_with::is_full`: `limits::said` leaves out a window that has reset), and the window knows an
//! agent that is ready to take the Thread (`ChatView::next_agent`: the agent itself, an agent that is not here or is signed out, and an agent whose plan is full are not). Where there is no
//! such agent there is no line: it would say that the way is shut and give no other. It is gone with the first word said in the Thread, and with the reset.
//!
//! The wait it says is the failure line's: of the full windows the one that frees the agent LAST (the agent can be used when every full window has reset), in the words of
//! `elapsed::span_fine` that `Part::resets_in` already holds.

use super::*;
use crate::chat_states::{self, Action, LimitKind, continue_with};
use crate::limits::{self, Said};

/// What the strip is called to a script and to the tests; its button is `NAME-continue`.
pub(super) const NAME: &str = "chat-limit-ahead";

/// What the button is called.
pub(super) const CONTINUE: &str = "chat-limit-ahead-continue";

/// How many seconds a length of time stands for as `elapsed::span_fine` writes it: `3d 4h`, `2h 10m`, `35m`, `42s`. A piece that is not one of these counts for nothing.
fn seconds_of(span: &str) -> u64 {
    span.split_whitespace()
        .filter_map(|piece| {
            let unit = piece.chars().last()?;
            let number: u64 = piece[..piece.len() - unit.len_utf8()].parse().ok()?;
            let each = match unit {
                'd' => 86_400,
                'h' => 3_600,
                'm' => 60,
                's' => 1,
                _ => return None,
            };
            Some(number * each)
        })
        .sum()
}

/// How long until the plan has room again: of the windows that are full, the one that resets last, as the failure line writes a wait. None where no window is full.
pub(super) fn wait_of(said: &Said) -> Option<String> {
    [&said.five, &said.week, &said.month]
        .into_iter()
        .flatten()
        .filter(|part| part.percent >= 100)
        .max_by_key(|part| seconds_of(&part.resets_in))
        .map(|part| part.resets_in.clone())
}

/// What the strip says of a plan that is full: the line of a plan limit with its wait, as the failure line says it.
pub(super) fn words_of(said: &Said) -> Option<String> {
    wait_of(said).map(|wait| chat_states::words::limit(LimitKind::Plan, Some(&wait)))
}

impl ChatView {
    /// What the strip says for this Thread now and the agent its button names, when it is there (see the top of this file).
    fn limit_ahead(&self, cx: &App) -> Option<(String, continue_with::Ready)> {
        if !self.agent_is_here() || !self.states.read(cx).plain_fresh(cx) {
            return None;
        }
        let who = self.terminal.read(cx).chat()?.who.clone();
        if !limits::tells_plan_usage(&who) {
            return None;
        }
        let said = limits::said_for(&who)?;
        if !continue_with::is_full(Some(&said)) {
            return None;
        }
        let words = words_of(&said)?;
        Some((words, self.next_agent(cx)?))
    }

    /// What the strip says, for a test to read.
    #[cfg(test)]
    pub(crate) fn limit_ahead_describe(&self, cx: &App) -> Option<String> {
        self.limit_ahead(cx).map(|(words, next)| format!("{words} | {}", Action::ContinueWith(next.vendor).label()))
    }

    /// The strip over the field: one dim line (the failure line's own words) and the button of the agent that is ready, drawn only while it is there and no card of a question takes the
    /// place. Its names are let go of when it is not drawn, so that a script does not find a box that is not.
    pub(super) fn limit_ahead_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named(NAME);
        let (words, next) = self.limit_ahead(cx).filter(|_| !asking)?;
        let theme = self.theme;
        let id = next.id.clone();
        let label = Action::ContinueWith(next.vendor).label().into_owned();
        let press = named(
            widgets::button(CONTINUE, SharedString::from(label), widgets::Kind::Secondary, theme)
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(ChatEvent::PickAgent { id: id.clone(), alt: false }))),
            || CONTINUE.to_string(),
        );
        let strip = div()
            .w_full()
            .min_w_0()
            .pb(px(S2))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(S3))
            .child(div().text_size(px(META)).text_color(theme.text_dim).child(SharedString::from(words)))
            .child(press);
        Some(named(strip, || NAME.to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::{Pace, Part};

    fn part(percent: u32, resets_in: &str) -> Option<Part> {
        Some(Part { percent, fill: percent as f32 / 100.0, pace: Pace::On, resets_in: resets_in.into(), at: "17:00".into() })
    }

    fn said(five: Option<Part>, week: Option<Part>, month: Option<Part>) -> Said {
        Said { five, week, month, resets: None, old: None }
    }

    #[test]
    fn a_length_of_time_is_counted_as_the_ladder_of_elapsed_writes_it() {
        for (span, seconds) in [("42s", 42), ("35m", 2100), ("1h", 3600), ("2h 10m", 7800), ("3d", 259_200), ("3d 4h", 273_600), ("", 0), ("soon", 0), ("now", 0), ("h", 0), ("5x", 0)] {
            assert_eq!(seconds_of(span), seconds, "{span:?}");
        }
        // What the ladder writes is read back as what it was made from, for every length that it writes whole (a minute's steps, two units).
        for secs in [1_i64, 59, 60, 3600, 7800, 90_000, 259_200, 273_600, 31 * 86_400] {
            let written = crate::elapsed::span_fine(secs);
            assert_eq!(seconds_of(&written), secs as u64, "{written} for {secs}");
        }
    }

    #[test]
    fn the_wait_is_the_one_that_frees_the_agent_last_and_only_a_full_window_counts() {
        assert_eq!(wait_of(&said(part(100, "2h 10m"), part(40, "3d"), None)).as_deref(), Some("2h 10m"), "only the five hours are full");
        assert_eq!(wait_of(&said(part(100, "2h 10m"), part(100, "3d 4h"), None)).as_deref(), Some("3d 4h"), "both are full: the week is the later");
        assert_eq!(wait_of(&said(part(100, "4h"), part(100, "50m"), None)).as_deref(), Some("4h"), "and where the week resets first, the five hours are the later");
        assert_eq!(wait_of(&said(None, None, part(100, "12d 3h"))).as_deref(), Some("12d 3h"), "a month alone");
        assert_eq!(wait_of(&said(part(99, "2h"), part(10, "3d"), None)), None, "nothing is full");
        assert_eq!(wait_of(&said(None, None, None)), None, "nothing is told");
    }

    #[test]
    fn the_words_are_the_failure_lines_own_and_no_second_set() {
        let full = said(part(100, "2h 10m"), None, None);
        assert_eq!(words_of(&full).as_deref(), Some(chat_states::words::limit(LimitKind::Plan, Some("2h 10m")).as_str()));
        assert_eq!(words_of(&full).as_deref(), Some("Plan limit reached. Try again in 2h 10m"));
        assert_eq!(words_of(&said(part(10, "2h"), None, None)), None);
    }
}
