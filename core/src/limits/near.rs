//! The earlier line of a limit (b2780): a window of an agent's plan that is `NEAR_PERCENT` used or more is told once, before the limit is hit, in the place where a person already reads what a
//! limit says, the Thread of that agent (`workspace/limit_near.rs` puts the line there). This file is the rule and what it keeps, with no window: which windows are near at a moment, and which of
//! them were told already.
//!
//! A window is one stretch of a limit, the 5 hours or the week or the month, and what names it is the moment it ends (`resets_at`): the next stretch ends at another moment, is a new window and may be
//! told again. An agent says that moment in seconds, and one that is worked out from "in so many seconds" moves by the seconds a read takes, so two ends within `SAME_WINDOW` of each other are one
//! window. What was told is kept in a small file of Cursio's, so that a window told before the app was closed is not told again when it opens, and a file that cannot be read is no memory (a line that
//! comes twice is better than one that never comes).

use super::{Limits, Shown, said_live};
use crate::sessions::Product;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How much of a window is used when the line is told: the number that the sentence of the row which turns the line on says (`page_words::LIMIT_NEAR_ABOUT`); a test holds the two together.
pub const NEAR_PERCENT: u32 = 80;

/// How far apart two ends of a window may be, in seconds, and still be the one window: the reads of one window differ by a few seconds, and the next window is hours away.
const SAME_WINDOW: i64 = 600;

/// The file in the data folder that keeps what was told.
const FILE: &str = "limits-near.json";

/// Which stretch of a plan: the period of the window (`limits::Period`, the one list of them).
pub use super::Period as Span;

impl Span {
    /// What it is called in the file that keeps what was told: a word that stays whatever the window is called on the screen.
    fn word(self) -> &'static str {
        match self {
            Span::Five => "five",
            Span::Week => "week",
            Span::Month => "month",
        }
    }
}

/// A window that has gone as far as `NEAR_PERCENT`.
#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    pub span: Span,
    /// How much of it is used, in whole per cent as the bars say it (a figure with a fraction is cut).
    pub percent: u32,
    /// When it ends, in Unix seconds: what makes it this window and no other.
    pub resets_at: i64,
    /// How long until then and when on the clock, in the words of the card and the tip (`reset_in`, `reset_clock`).
    pub resets_in: String,
    pub at: String,
}

/// The windows of `limits` that are `NEAR_PERCENT` used or more at `now` (on a clock `offset` seconds ahead of UTC), the 5 hours first. A window that has reset is not there, and nothing is near
/// on the word of an old read: what the agent said a while ago (`STALE`) may be more or less by now, and a line that is told once is not to be told on a guess.
pub fn near(limits: &Limits, now: i64, offset: i64) -> Vec<Near> {
    let Some(live) = limits.live(now) else { return Vec::new() };
    let (five, week, month) = (live.five_hour, live.week, live.month);
    let said = said_live(live, now, |_| offset);
    if said.old.is_some() {
        return Vec::new();
    }
    [(Span::Five, said.five, five), (Span::Week, said.week, week), (Span::Month, said.month, month)]
        .into_iter()
        .filter_map(|(span, part, window)| {
            let (part, window) = (part?, window?);
            (part.percent >= NEAR_PERCENT).then_some(Near { span, percent: part.percent, resets_at: window.resets_at, resets_in: part.resets_in, at: part.at })
        })
        .collect()
}

/// The agent of this name, as the file that keeps what was told calls it, and what it said of its limits, when it has said any.
pub fn told_by<'a>(shown: &'a Shown, name: &str) -> Option<(&'static str, &'a Limits)> {
    Some((Product::named(name)?.key(), shown.of(name)?))
}

/// What was told, for each agent and stretch: the end of the window it was told for.
#[derive(Debug, Default)]
pub struct Told {
    ends: BTreeMap<String, i64>,
    file: Option<PathBuf>,
    opened: bool,
}

impl Told {
    /// What was kept in `dir`: nothing where there is no folder or its file is not one that can be read.
    pub fn open(dir: Option<&Path>) -> Told {
        let file = dir.map(|dir| dir.join(FILE));
        let ends = file
            .as_deref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<BTreeMap<String, i64>>(&text).ok())
            .unwrap_or_default();
        Told { ends, file, opened: true }
    }

    /// A store that was made with `default` takes what the data folder kept the first time it is asked, not before: the window is made long before it has a line to tell.
    pub fn ensure_open(&mut self) {
        if !self.opened {
            *self = Told::open(state_dir().as_deref());
        }
    }

    fn key(agent: &str, span: Span) -> String {
        format!("{agent}:{}", span.word())
    }

    /// Whether this window of this agent has not been told: no end is kept for it, or the one that is kept is another window's.
    pub fn is_new(&self, agent: &str, near: &Near) -> bool {
        self.ends.get(&Self::key(agent, near.span)).is_none_or(|end| near.resets_at.abs_diff(*end) > SAME_WINDOW.unsigned_abs())
    }

    /// Keeps that this window was told, in the file when there is one. A file that cannot be written is no harm: the window is not told again while this window is open.
    pub fn remember(&mut self, agent: &str, near: &Near) {
        self.ends.insert(Self::key(agent, near.span), near.resets_at);
        if let Some(file) = &self.file
            && let Ok(text) = serde_json::to_string(&self.ends)
        {
            if let Some(folder) = file.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let _ = super::write_private(file, &text);
        }
    }
}

/// Where what was told is kept: the data folder of Cursio. In a test only the folder that the test gave (`keep_in`), so that no test reads what another told or writes where the person's own is.
#[cfg(not(any(test, test_support)))]
fn state_dir() -> Option<PathBuf> {
    Some(crate::config::data_dir())
}

#[cfg(any(test, test_support))]
fn state_dir() -> Option<PathBuf> {
    KEPT_IN_TEST.with(|slot| slot.borrow().clone())
}

#[cfg(any(test, test_support))]
thread_local! {
    static KEPT_IN_TEST: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Makes `ensure_open` read and write in `dir` for this test; the folder is let go when what this returns is dropped.
#[cfg(any(test, test_support))]
pub struct KeptIn;

#[cfg(any(test, test_support))]
pub fn keep_in(dir: &Path) -> KeptIn {
    KEPT_IN_TEST.with(|slot| *slot.borrow_mut() = Some(dir.to_path_buf()));
    KeptIn
}

#[cfg(any(test, test_support))]
impl Drop for KeptIn {
    fn drop(&mut self) {
        KEPT_IN_TEST.with(|slot| *slot.borrow_mut() = None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::Window;

    const NOW: i64 = 1_790_000_000;

    fn told(five: Option<(f32, i64)>, week: Option<(f32, i64)>, seen_at: i64) -> Limits {
        let window = |pair: Option<(f32, i64)>| pair.map(|(used, resets_in)| Window { used, resets_at: NOW + resets_in });
        Limits { pools: Vec::new(), five_hour: window(five), week: window(week), month: None, seen_at, plan: None }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-limits-near-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The first window that is near, as the rule says it.
    fn first(limits: &Limits) -> Near {
        near(limits, NOW, 0).into_iter().next().expect("a window is near")
    }

    #[test]
    fn a_window_is_near_from_eighty_used_and_not_at_seventy_nine_and_nine_tenths() {
        assert!(near(&told(Some((79.9, 3600)), None, NOW), NOW, 0).is_empty(), "79.9 is 79 on the bars, and the line goes by the bars");
        let at = near(&told(Some((80.0, 3600)), None, NOW), NOW, 0);
        assert_eq!(at.iter().map(|near| (near.span, near.percent)).collect::<Vec<_>>(), [(Span::Five, 80)]);
        assert_eq!(near(&told(Some((100.0, 3600)), None, NOW), NOW, 0).len(), 1, "a window that is all used is near as well");
        assert_eq!(NEAR_PERCENT, 80, "the sentence of the row says this number");
    }

    #[test]
    fn each_window_that_is_near_is_named_in_the_order_of_the_card() {
        let both = near(&told(Some((91.0, 600)), Some((83.0, 86_400)), NOW), NOW, 0);
        assert_eq!(both.iter().map(|near| (near.span, near.percent)).collect::<Vec<_>>(), [(Span::Five, 91), (Span::Week, 83)]);
        let week_only = near(&told(Some((10.0, 600)), Some((83.0, 86_400)), NOW), NOW, 0);
        assert_eq!(week_only.iter().map(|near| near.span).collect::<Vec<_>>(), [Span::Week]);
        assert_eq!(week_only[0].resets_at, NOW + 86_400);
        assert_eq!(week_only[0].resets_in, crate::limits::reset_in(Window { used: 0.0, resets_at: NOW + 86_400 }, NOW), "the words are the card's own");
    }

    #[test]
    fn a_window_that_has_reset_is_not_near_and_an_old_read_is_not_believed() {
        assert!(near(&told(Some((95.0, -1)), None, NOW), NOW, 0).is_empty(), "the window ended a second ago: what is used now is not known");
        assert!(near(&told(Some((95.0, 3600)), None, NOW - crate::limits::STALE - 1), NOW, 0).is_empty(), "told longer ago than the cards say `as of`");
        assert_eq!(near(&told(Some((95.0, 3600)), None, NOW - crate::limits::STALE), NOW, 0).len(), 1, "told ten minutes ago is still news");
        assert_eq!(near(&told(Some((95.0, 3600)), None, 0), NOW, 0).len(), 1, "an agent that does not say when it told is taken as it is, as the cards take it");
    }

    #[test]
    fn a_window_is_told_once_and_the_next_window_is_another() {
        let mut kept = Told::default();
        let five = first(&told(Some((85.0, 3600)), None, NOW));
        assert!(kept.is_new("claude", &five));
        kept.remember("claude", &five);
        assert!(!kept.is_new("claude", &five), "told");
        let later = Near { percent: 97, resets_at: five.resets_at + 5, ..five.clone() };
        assert!(!kept.is_new("claude", &later), "the same window read again, a few seconds off, is the same window");
        let next = Near { resets_at: five.resets_at + 5 * 3600, ..five.clone() };
        assert!(kept.is_new("claude", &next), "the next five hours are a window of their own");
        assert!(kept.is_new("codex", &five), "another agent has its own windows");
        assert!(kept.is_new("claude", &Near { span: Span::Week, ..five.clone() }), "and the week is not the five hours");
        let early = Near { resets_at: five.resets_at - 3600, ..five.clone() };
        assert!(kept.is_new("claude", &early), "an end that is an hour away from the one told is not that window");
    }

    #[test]
    fn what_was_told_is_there_when_the_window_opens_again() {
        let dir = folder("kept");
        let five = first(&told(Some((85.0, 3600)), None, NOW));
        let mut before = Told::open(Some(&dir));
        before.remember("claude", &five);
        let after = Told::open(Some(&dir));
        assert!(!after.is_new("claude", &five), "the window that was told is not told again after a restart");
        assert!(after.is_new("claude", &Near { resets_at: five.resets_at + 5 * 3600, ..five.clone() }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_no_memory_and_a_folder_that_is_not_there_is_made() {
        let dir = folder("broken");
        std::fs::write(dir.join(FILE), "{ not json").unwrap();
        let five = first(&told(Some((85.0, 3600)), None, NOW));
        let mut broken = Told::open(Some(&dir));
        assert!(broken.is_new("claude", &five), "a line that comes twice is better than one that never comes");
        std::fs::write(dir.join(FILE), "[1, 2]").unwrap();
        assert!(Told::open(Some(&dir)).is_new("claude", &five), "a file of another shape says nothing either");
        let inside = dir.join("not-yet");
        let mut made = Told::open(Some(&inside));
        made.remember("claude", &five);
        assert!(!Told::open(Some(&inside)).is_new("claude", &five), "the folder was made for it");
        broken.remember("claude", &five);
        assert!(!Told::open(Some(&dir)).is_new("claude", &five), "and a broken file is written over");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_end_in_the_file_that_no_clock_gives_is_no_window_that_was_told_and_is_no_sum_past_what_a_number_holds() {
        // The file is in the data folder, where a program or a person may have put anything that is a number: an end at either edge of what a number holds is the
        // end of no window, and the distance to it is no number that can be taken.
        let dir = folder("edges");
        let five = first(&told(Some((85.0, 3600)), None, NOW));
        for end in [i64::MIN, i64::MIN + 1, -NOW, i64::MAX] {
            std::fs::write(dir.join(FILE), format!(r#"{{"claude:five": {end}}}"#)).unwrap();
            assert!(Told::open(Some(&dir)).is_new("claude", &five), "an end of {end} was taken for the window that ends at {}", five.resets_at);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_store_with_no_folder_keeps_what_it_was_told_while_the_window_is_open() {
        let mut kept = Told::open(None);
        let five = first(&told(Some((85.0, 3600)), None, NOW));
        kept.remember("claude", &five);
        assert!(!kept.is_new("claude", &five));
        assert!(Told::open(None).is_new("claude", &five), "and nothing outlives it");
    }

    #[test]
    fn a_store_asks_the_data_folder_once_and_at_the_first_use() {
        let dir = folder("ensure");
        let five = first(&told(Some((85.0, 3600)), None, NOW));
        let mut first_run = Told::open(Some(&dir));
        first_run.remember("claude", &five);
        let _kept_in = keep_in(&dir);
        let mut second_run = Told::default();
        assert!(second_run.is_new("claude", &five), "before it is opened it knows nothing");
        second_run.ensure_open();
        assert!(!second_run.is_new("claude", &five), "opened, it has what the first run kept");
        second_run.remember("claude", &Near { resets_at: five.resets_at + 5 * 3600, ..five.clone() });
        second_run.ensure_open();
        assert!(!second_run.is_new("claude", &Near { resets_at: five.resets_at + 5 * 3600, ..five }), "opened again, it does not forget what it was told since");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_two_agents_that_tell_their_plan_have_something_to_be_near() {
        let limits = told(Some((90.0, 3600)), None, NOW);
        let shown = Shown { claude: Some(limits.clone()), codex: None, antigravity: None, cursor: None, grok: None, omp: None };
        assert_eq!(told_by(&shown, "Claude Code").map(|(agent, _)| agent), Some("claude"));
        assert!(told_by(&shown, "Codex").is_none(), "Codex has told nothing");
        assert!(told_by(&shown, "Cursor Agent").is_none(), "Cursor Agent tells no limits that are read here");
        assert!(told_by(&shown, "not an agent").is_none());
    }
}
