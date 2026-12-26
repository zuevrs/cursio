//! A Thread that goes on by itself when its agent's limit resets, for the person who turned that on (`limit_go_on`; build137, t3, I03).
//!
//! `limit_resume.rs` says WHEN: a Thread whose last turn failed with the words of a limit, and whose reset is certain, is waited for until it
//! resets. This says WHAT happens then when the person asked for it: the word `continue` goes to the agent as the person's own Send says it
//! (the way `Continue` on the banner does), and a plain line in the Thread says that the window did it, and when.
//!
//! It is a message that nobody typed, so anything that says the person is in charge holds it back:
//! - a Stop in that Thread (`ChatView::stops_pressed`), a message of their own, or any turn after the stop: the Thread is not where the
//!   limit left it any more;
//! - a draft left in the field of the Thread;
//! - another account of the same agent, since the limit was the other one's;
//! - an agent that may do everything without asking, or whose power cannot be read (`vendors::power`, by the mode it is in now and else by
//!   the words it was started with): only `Safe` and `Edits` go on alone, and never with more than the Thread had when its stop was read (a
//!   mode chosen in between is not an order to say a word that nobody typed);
//! - the window being closed: the plan is kept in memory only, and a wait that the layout file gave back has no row of this run, so it never
//!   gets one;
//! - the switch being turned off before the reset.
//!
//! A Thread goes on at most `MOST_A_DAY` times in a day, so an agent that fails again at once with a reset a second away is not kept going
//! all night, and each reset is used once (`Waits::due` lets go of it, and the plan with it). What is held falls back to what there was
//! before: the banner, where the person asked for it. Time is never read here: every question takes it as an argument.

mod reset;

use super::limit_resume;
use super::*;
use crate::chat::ChatLog;
use crate::config::LimitWait;
use crate::vendors::power::{self, Level};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// How many times one Thread goes on by itself in a day. A window of five hours resets five times a day at the most, so six is room for a
/// busy day and no more.
pub(crate) const MOST_A_DAY: usize = 6;

/// A day, in seconds: how far back the goings of a Thread are counted.
const DAY: i64 = 86_400;

/// The longest id of a mode that is read: a real one is a word or two (`PaneInner::hear_mode` keeps the same bound at the server).
const MODE_ID: usize = 64;

// ---- what a Thread was like when its stop was read ---------------------------------------------------------------------------------

/// What a Thread was like when its stop was first seen with the switch on: what "nothing has happened since" is measured against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    target: [u8; 32],
    /// The row of the stop's footer: a plan is for ONE stop, and a Thread that stops again has a new plan.
    pub row: usize,
    /// How many Stops had been asked in the Thread (`ChatView::stops_pressed`).
    pub stops: u32,
    /// The folder of the account that the agent used, none where it has none (`account_of`: the project's account where its folder is in one that has one).
    pub account: Option<PathBuf>,
    /// What the Thread may do without asking when its stop was read: the reset goes on only with as much power as that or less (a mode that the
    /// person chose in between, or a restart of the agent with other words, never makes a message that nobody typed more powerful than the Thread was).
    pub level: Level,
}

/// The plans of the Threads that are waited for, and when each went on, kept by the table of waits.
#[derive(Default)]
pub(crate) struct Goings {
    pub(super) cancelled: std::collections::HashSet<String>,
    plans: HashMap<String, Plan>,
    /// For each Thread, the moments it went on in the last day.
    sent: HashMap<String, Vec<i64>>,
    /// The Threads that the person asked by hand (`Resume at 18:40`, `hand.rs`) to go on at their reset with the page's switch off: the row of the stop that was asked for and the
    /// reset that was offered. In memory only, like the plans.
    armed: HashMap<String, (usize, i64)>,
}

impl Goings {
    /// Whether the Thread has the plan of this very stop.
    fn planned(&self, thread: &str, row: usize) -> bool {
        self.plans.get(thread).is_some_and(|plan| plan.row == row)
    }

    fn plan(&mut self, thread: &str, plan: Plan) {
        self.cancelled.remove(thread);
        self.plans.insert(thread.to_string(), plan);
    }

    /// The plan of a Thread, which is used up by taking it: a reset is gone on at once or never.
    pub(super) fn take(&mut self, thread: &str) -> Option<Plan> {
        self.plans.remove(thread)
    }

    /// Lets go of every plan: the switch is off, so what was planned under it is not carried over to the time it is turned on again.
    pub(super) fn clear_plans(&mut self) {
        self.plans.clear();
    }

    /// Keeps only the plans of Threads that are still waited for.
    fn keep_only(&mut self, waited_for: &HashSet<String>) {
        self.plans.retain(|thread, _| waited_for.contains(thread));
        self.cancelled.retain(|thread| waited_for.contains(thread));
        self.armed.retain(|thread, _| waited_for.contains(thread));
    }

    /// How many times the Thread went on in the day before `now`; the older goings are forgotten.
    fn goings_in_a_day(&mut self, thread: &str, now: i64) -> usize {
        let Some(times) = self.sent.get_mut(thread) else { return 0 };
        times.retain(|at| *at > now - DAY);
        let count = times.len();
        if count == 0 {
            self.sent.remove(thread);
        }
        count
    }

    fn record(&mut self, thread: &str, now: i64) {
        self.sent.entry(thread.to_string()).or_default().push(now);
    }

    #[cfg(test)]
    pub(crate) fn plans_kept(&self) -> usize {
        self.plans.len()
    }
}

// ---- the verdict ----------------------------------------------------------------------------------------------------------------

/// What stands in the way of going on by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// The switch is off.
    Off,
    /// No plan was made for this stop: the wait came from a window that was closed since, or it was noted before the Thread could be read.
    NoPlan,
    /// The Thread is not where its limit left it: a message was said after it, a turn ended after it, or the conversation is another.
    Moved,
    /// A Stop was asked in the Thread after the plan was made.
    Stopped,
    /// Something is written in the field of the Thread.
    Drafting,
    /// The agent is using another account than the one that ran into the limit.
    Account,
    /// The agent may do everything without asking, what it may do cannot be read, or it may do more than it could when the stop was read.
    Power,
    /// It went on `MOST_A_DAY` times in the last day already.
    TooOften,
}

/// The facts that decide, read from the window by `Workspace::go_on_facts`, so that the rule is one function of them and a test can give each.
#[derive(Clone, Debug)]
pub(crate) struct Facts {
    pub on: bool,
    pub plan: Option<Plan>,
    /// The Thread still stands at the very stop that was waited for.
    pub standing: bool,
    pub stops_now: u32,
    pub account_now: Option<PathBuf>,
    pub drafting: bool,
    pub level: Level,
    pub goings_today: usize,
}

/// Whether the Thread goes on by itself, and if not, the first thing that holds it. The order is the order of what the person would be told:
/// that the switch is off, that it has moved, that they pressed Stop, and so on.
pub(crate) fn verdict(facts: &Facts) -> Result<(), Held> {
    if !facts.on {
        return Err(Held::Off);
    }
    let Some(plan) = &facts.plan else { return Err(Held::NoPlan) };
    if !facts.standing {
        return Err(Held::Moved);
    }
    if facts.stops_now != plan.stops {
        return Err(Held::Stopped);
    }
    if facts.drafting {
        return Err(Held::Drafting);
    }
    if facts.account_now != plan.account {
        return Err(Held::Account);
    }
    // Only a Thread that asks before it acts, or may change files and asks before commands, goes on alone. `Unknown` is not a low level.
    if !matches!(facts.level, Level::Safe | Level::Edits) {
        return Err(Held::Power);
    }
    // And never with more power than it had when the stop was read, as a helper never starts with more than its Manager (`server_power`): a mode
    // that the person chose in between is not an order to say a word that nobody typed. Less is fine, and what was not read then is not held.
    if facts.level.above(plan.level) {
        return Err(Held::Power);
    }
    if facts.goings_today >= MOST_A_DAY {
        return Err(Held::TooOften);
    }
    Ok(())
}

// ---- what is read of a Thread ------------------------------------------------------------------------------------------------------

/// The id of the mode that the Thread says it is in: the first setting that is the mode, by its id or its category, as the server reads it for
/// the cap on a helper's power (`PaneInner::hear_mode`). None where it says none.
fn mode_of(log: &ChatLog) -> Option<&str> {
    log.settings.iter().find(|item| item.id == "mode" || item.category == "mode").map(|item| item.current.as_str()).filter(|id| !id.is_empty() && id.len() <= MODE_ID)
}

/// What a Thread may do without asking now: the reading of the line its pane was started with, by the mode it says it is in. `Unknown` where the
/// pane has no line of its own or the Thread no conversation yet.
fn level_of(line: Option<&str>, log: Option<&ChatLog>) -> Level {
    match (line, log) {
        (Some(line), Some(log)) => power::level_now_by(line, mode_of(log)),
        _ => Level::Unknown,
    }
}

/// The folder of the account that the agent of a Thread runs under now, none where the agent is none that has accounts or has not been given one: the account of the project that holds the folder
/// the Thread works in, where the project has one of its own, and the one in use everywhere else.
pub(super) fn account_of(who: &str, folder: Option<&Path>) -> Option<PathBuf> {
    let product = crate::accounts::product_for_command(&[], who)?;
    crate::accounts::active_env_kept(&crate::accounts::accounts_dir(), product, folder).map(|(_, dir)| dir)
}

/// The time of day on this computer's clock at a moment, `22:05`. A picture and a script that run with a clock of their own say the same time
/// on every machine (`widgets::deterministic_clock`: no zone), as the limits do.
pub(super) fn clock_at(at: i64) -> String {
    #[cfg(feature = "offscreen")]
    let offset = if crate::widgets::deterministic_clock() { 0 } else { zone_offset(at) };
    #[cfg(not(feature = "offscreen"))]
    let offset = zone_offset(at);
    let day = (at + offset).rem_euclid(DAY);
    format!("{:02}:{:02}", day / 3600, day % 3600 / 60)
}

/// How many seconds this computer's clock is ahead of UTC at a moment.
fn zone_offset(at: i64) -> i64 {
    crate::sessions::utc_offset(UNIX_EPOCH + Duration::from_secs(at.max(0) as u64))
}

/// What the Thread says of itself when it has gone on: that the window did it, and when.
pub(crate) fn went_on_words(now: i64) -> String {
    tr_f!("Went on by itself at {}, when the limit reset", clock_at(now))
}

// ---- the window ---------------------------------------------------------------------------------------------------------------------

impl Workspace {
    /// Makes the plan of each wait that was noted in this run and has none for its stop yet: what its Thread is like now, which is what
    /// the reset is held against. A wait that the layout file gave back has no row (`Waits::load`) and so no plan, which is how closing the
    /// window cancels. Plans of Threads that are not waited for any more are let go.
    pub(super) fn plan_go_ons(&mut self, cx: &mut Context<Self>) {
        let waiting: Vec<(String, Option<usize>)> = self.limit_waits.waiting().iter().map(|wait| (wait.thread.clone(), wait.row)).collect();
        let waited_for: HashSet<String> = waiting.iter().map(|(thread, _)| thread.clone()).collect();
        self.limit_waits.go_on.keep_only(&waited_for);
        for (thread, row) in waiting {
            let Some(row) = row else { continue };
            if self.limit_waits.go_on.cancelled.contains(&thread) || self.limit_waits.go_on.is_armed(&thread) {
                continue;
            }
            if !self.config.limit_go_on {
                self.limit_waits.go_on.take(&thread);
                continue;
            }
            if self.limit_waits.go_on.planned(&thread, row) {
                continue;
            }

            if let Some(plan) = self.go_on_baseline(&thread, row, cx) {
                self.limit_waits.go_on.plan(&thread, plan);
            }
        }
    }

    // A session id can be reused by another assistant or by a reconnected pane.
    // Keep only a digest of the retry payload and launch command in the plan.
    fn reset_target(&self, id: PaneId, row: usize, cx: &gpui_kit::App) -> Option<[u8; 32]> {
        use sha2::{Digest, Sha256};
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        let log = terminal.chat()?;
        let retry = log.retry()?;
        let (at, words) = limit_resume::failure_of(log)?;
        if at != row || !crate::accounts::is_rate_limit_error(words) {
            return None;
        }
        let mut digest = Sha256::new();
        let tie = self.space_tie(id, cx);
        let folder = terminal.cwd.clone().or_else(|| log.folder());
        let identity = (id, pane.terminal.entity_id(), pane.chat.as_ref()?.entity_id(), tie, folder, &log.cwd, &log.who, log.account_told(), terminal.chat_command());
        digest.update(format!("{identity:?}").as_bytes());
        for value in [words, retry.text.as_str()].into_iter().chain(retry.files.iter().map(String::as_str)) {
            digest.update(value.len().to_le_bytes());
            digest.update(value.as_bytes());
        }
        Some(digest.finalize().into())
    }

    /// What the Thread that holds `thread` is like, when it stands at the stop in `row`.
    fn go_on_baseline(&self, thread: &str, row: usize, cx: &gpui_kit::App) -> Option<Plan> {
        let id = self.pane_of_thread(thread, cx)?;
        let pane = self.panes.get(&id)?;
        let chat = pane.chat.as_ref()?;
        let terminal = pane.terminal.read(cx);
        let log = terminal.chat()?;
        if !limit_resume::stands_at(log, Some(row)) {
            return None;
        }
        if terminal.signing_in() || Self::account_moved_for_send(terminal, true) {
            return None;
        }
        let level = level_of(terminal.chat_command(), Some(log));
        let folder = terminal.cwd.clone().or_else(|| log.folder());
        Some(Plan { target: self.reset_target(id, row, cx)?, row, stops: chat.read(cx).stops_pressed(), account: account_of(&log.who, folder.as_deref()), level })
    }

    /// An explicit reset retries an unanswered turn. Only an accepted send is recorded.
    pub(super) fn go_on_by_itself(&mut self, wait: &LimitWait, now: i64, cx: &mut Context<Self>) -> bool {
        let plan = self.limit_waits.go_on.take(&wait.thread);
        // A Thread that the person asked for by hand goes on as the page's switch would have it go, and the ask is used up whether it went or was held.
        let armed = self.limit_waits.go_on.armed.remove(&wait.thread);
        if self.limit_waits.go_on.cancelled.remove(&wait.thread) {
            return false;
        }
        let Some(row) = wait.row else { return false };
        let Some(id) = self.pane_of_thread(&wait.thread, cx) else { return false };
        let Some(original) = plan.as_ref() else { return false };
        if original.row != row || self.reset_target(id, row, cx) != Some(original.target) {
            return false;
        }
        let goings_today = self.limit_waits.go_on.goings_in_a_day(&wait.thread, now);
        let Some(pane) = self.panes.get(&id) else { return false };
        let (Some(chat), terminal) = (pane.chat.clone(), pane.terminal.clone()) else { return false };
        let (facts, action) = {
            let terminal = terminal.read(cx);
            let Some(log) = terminal.chat() else { return false };
            if terminal.signing_in() || Self::account_moved_for_send(terminal, true) {
                return false;
            }
            if self.machine.is_none() {
                let refused = self.signed_out_here(&[], cx);
                if refused.iter().any(|name| crate::agents::same_agent(name, &log.who))
                    || self.agents_on().iter().any(|(name, out)| *out && crate::agents::same_agent(name, &log.who))
                {
                    return false;
                }
                // A later reading can extend the block beyond the time printed by the failed turn.
                let told = crate::limits::shown_on(&log.who, log.account_told());
                if told.as_ref().and_then(|limits| limit_resume::full_window_resets(limits, now)).is_some() {
                    return false;
                }
            }
            let folder = terminal.cwd.clone().or_else(|| log.folder());
            let account_now = account_of(&log.who, folder.as_deref());
            // Project profiles can have a separate stored block even when the global feed is clear.
            if self.machine.is_none() && let Some(dir) = &account_now {
                let Some(product) = crate::accounts::product_for_command(&[], &log.who) else { return false };
                let profiles = crate::accounts::list_in(&crate::accounts::accounts_dir(), Some(product), now);
                if !profiles.iter().any(|profile| profile.dir == *dir && !profile.status.is_exhausted(now)) {
                    return false;
                }
            }
            // Output or tool activity means the turn may already have acted.
            let unanswered = log.turn_start() == row;
            let Some(action) = reset::claim(armed, self.config.limit_go_on, row, wait.resets_at, now, unanswered) else {
                return false;
            };
            let facts = Facts {
                on: self.config.limit_go_on || armed.is_some(),
                plan,
                standing: limit_resume::stands_at(log, wait.row),
                stops_now: chat.read(cx).stops_pressed(),
                account_now,
                drafting: !chat.read(cx).draft(cx).is_empty() || chat.read(cx).has_draft(cx) || chat.read(cx).editing_draft(cx).is_some(),
                level: level_of(terminal.chat_command(), Some(log)),
                goings_today,
            };
            (facts, action)
        };
        if verdict(&facts).is_err() {
            return false;
        }
        let sent = chat.update(cx, |chat, cx| match action {
            reset::Action::Retry => chat.retry_limit(cx),
            reset::Action::Continue => chat.continue_from_banner(&wait.thread, cx).is_ok(),
        });
        if !sent {
            return false;
        }
        self.limit_waits.go_on.record(&wait.thread, now);
        let words = went_on_words(now);
        terminal.update(cx, |terminal, cx| terminal.note_plainly(&words, cx));
        true
    }
}

// What the person's own press on the limit line asks for (`Resume at 18:40`, b2064): the same going on, for one Thread and one stop.
mod hand;

#[cfg(test)]
mod tests {
    use super::*;

    /// The facts of a Thread that nothing holds back: the switch is on, its stop was planned, it stands there, no Stop, no draft, the same account,
    /// an agent that asks before it acts and has not gone on today.
    fn clear() -> Facts {
        Facts {
            on: true,
            plan: Some(Plan { target: [0; 32], row: 4, stops: 0, account: Some(PathBuf::from("/accounts/claude/alpha")), level: Level::Safe }),
            standing: true,
            stops_now: 0,
            account_now: Some(PathBuf::from("/accounts/claude/alpha")),
            drafting: false,
            level: Level::Safe,
            goings_today: 0,
        }
    }

    #[test]
    fn a_thread_that_nothing_holds_back_goes_on_and_one_that_may_change_files_does_too() {
        assert_eq!(verdict(&clear()), Ok(()));
        // Mended to the new fact of build150 (t1): a Thread that changes files at the reset goes on when it did at the stop too; one that asked before
        // everything at the stop is held (the table below).
        let edits_at_the_stop = Facts { plan: Some(Plan { target: [0; 32], row: 4, stops: 0, account: Some(PathBuf::from("/accounts/claude/alpha")), level: Level::Edits }), ..clear() };
        assert_eq!(verdict(&Facts { level: Level::Edits, ..edits_at_the_stop }), Ok(()), "files change without asking, commands still ask: it goes on");
        // An agent that has no account (or that is not given one) is the same one before and after.
        let none = Facts { plan: Some(Plan { target: [0; 32], row: 4, stops: 0, account: None, level: Level::Safe }), account_now: None, ..clear() };
        assert_eq!(verdict(&none), Ok(()));
    }

    #[test]
    fn each_thing_that_says_the_person_is_in_charge_holds_it_back_by_itself() {
        let held: [(&str, Facts, Held); 8] = [
            ("the switch is off", Facts { on: false, ..clear() }, Held::Off),
            ("no plan for this stop (the window was closed and opened since)", Facts { plan: None, ..clear() }, Held::NoPlan),
            ("a message of their own, or any turn after the stop", Facts { standing: false, ..clear() }, Held::Moved),
            ("a Stop was asked in the Thread after the plan", Facts { stops_now: 1, ..clear() }, Held::Stopped),
            ("a draft waits in the field", Facts { drafting: true, ..clear() }, Held::Drafting),
            ("another account of the agent", Facts { account_now: Some(PathBuf::from("/accounts/claude/beta")), ..clear() }, Held::Account),
            ("the agent may do everything without asking", Facts { level: Level::Full, ..clear() }, Held::Power),
            ("it went on six times in the last day", Facts { goings_today: MOST_A_DAY, ..clear() }, Held::TooOften),
        ];
        for (why, facts, expected) in held {
            assert_eq!(verdict(&facts), Err(expected), "{why}");
        }
    }

    #[test]
    fn a_power_that_is_not_read_is_not_a_low_power_and_the_account_that_was_none_and_is_one_now_is_another() {
        assert_eq!(verdict(&Facts { level: Level::Unknown, ..clear() }), Err(Held::Power), "only Safe and Edits go on alone");
        // The agent had no account when the stop was read and has one now (the person added it): not the account that ran into the limit.
        let moved = Facts { plan: Some(Plan { target: [0; 32], row: 4, stops: 0, account: None, level: Level::Safe }), ..clear() };
        assert_eq!(verdict(&moved), Err(Held::Account));
        let back = Facts { account_now: None, ..clear() };
        assert_eq!(verdict(&back), Err(Held::Account), "and the other way round");
    }

    #[test]
    fn a_thread_that_may_do_more_than_it_could_when_the_stop_was_read_is_held_and_one_that_may_do_the_same_or_less_is_not() {
        let stopped_at = |level| Facts { plan: Some(Plan { target: [0; 32], row: 4, stops: 0, account: Some(PathBuf::from("/accounts/claude/alpha")), level }), ..clear() };
        let table: [(&str, Level, Level, Result<(), Held>); 7] = [
            ("asks first at the stop and now", Level::Safe, Level::Safe, Ok(())),
            ("asks first at the stop, changes files without asking now (a mode chosen in between)", Level::Safe, Level::Edits, Err(Held::Power)),
            ("changes files at the stop and now", Level::Edits, Level::Edits, Ok(())),
            ("changes files at the stop, asks first now", Level::Edits, Level::Safe, Ok(())),
            ("everything at the stop, asks first now: less is never held", Level::Full, Level::Safe, Ok(())),
            ("everything now is held whatever it was: the one rule of Safe and Edits", Level::Safe, Level::Full, Err(Held::Power)),
            ("not read at the stop: nothing is held for what was not known, and the rule of Safe and Edits is the rest", Level::Unknown, Level::Edits, Ok(())),
        ];
        for (why, was, now, expected) in table {
            assert_eq!(verdict(&Facts { level: now, ..stopped_at(was) }), expected, "{why}");
        }
    }

    #[test]
    fn the_first_thing_that_holds_it_is_the_one_that_is_told() {
        let everything = Facts {
            on: true,
            plan: Some(Plan { target: [0; 32], row: 4, stops: 0, account: None, level: Level::Safe }),
            standing: false,
            stops_now: 3,
            account_now: Some(PathBuf::from("/a")),
            drafting: true,
            level: Level::Full,
            goings_today: 9,
        };
        assert_eq!(verdict(&everything), Err(Held::Moved), "that the Thread moved is said before anything about it");
        assert_eq!(verdict(&Facts { standing: true, ..everything.clone() }), Err(Held::Stopped));
        assert_eq!(verdict(&Facts { standing: true, stops_now: 0, ..everything.clone() }), Err(Held::Drafting));
        assert_eq!(verdict(&Facts { standing: true, stops_now: 0, drafting: false, ..everything.clone() }), Err(Held::Account));
        assert_eq!(
            verdict(&Facts { standing: true, stops_now: 0, drafting: false, account_now: None, ..everything.clone() }),
            Err(Held::Power)
        );
        assert_eq!(verdict(&Facts { on: false, ..everything }), Err(Held::Off), "the switch is first of all");
    }

    #[test]
    fn a_thread_goes_on_six_times_in_a_day_and_the_seventh_is_held_and_the_day_is_a_day_back_from_now() {
        let mut goings = Goings::default();
        let now = 1_790_000_000;
        assert_eq!(goings.goings_in_a_day("t", now), 0);
        for n in 0..MOST_A_DAY as i64 {
            goings.record("t", now + n * 3600);
        }
        let at = now + (MOST_A_DAY as i64 - 1) * 3600;
        assert_eq!(goings.goings_in_a_day("t", at), MOST_A_DAY, "all of them are within the day before the last");
        assert_eq!(verdict(&Facts { goings_today: goings.goings_in_a_day("t", at), ..clear() }), Err(Held::TooOften));
        // A day after the first, it is forgotten; the others are still counted.
        assert_eq!(goings.goings_in_a_day("t", now + DAY + 1), MOST_A_DAY - 1);
        assert_eq!(goings.goings_in_a_day("t", now + DAY + 6 * 3600), 0, "a day after the last, none is counted and the Thread has no row any more");
        // Another Thread is counted on its own.
        goings.record("other", now);
        assert_eq!(goings.goings_in_a_day("other", now), 1);
    }

    #[test]
    fn a_plan_is_for_one_stop_it_is_used_up_by_being_taken_and_lets_go_of_a_thread_that_is_not_waited_for() {
        let mut goings = Goings::default();
        let plan = |row| Plan { target: [0; 32], row, stops: 2, account: None, level: Level::Safe };
        goings.plan("a", plan(4));
        assert!(goings.planned("a", 4) && !goings.planned("a", 9), "a Thread that stopped again has not been planned for that stop");
        goings.plan("a", plan(9));
        assert!(goings.planned("a", 9) && !goings.planned("a", 4), "the new stop's plan takes the place of the old one");
        goings.plan("b", plan(1));
        goings.keep_only(&HashSet::from(["a".to_string()]));
        assert_eq!(goings.plans_kept(), 1);
        assert_eq!(goings.take("a"), Some(plan(9)));
        assert_eq!(goings.take("a"), None, "a reset is gone on at once or never");
        goings.plan("c", plan(2));
        goings.clear_plans();
        assert_eq!(goings.plans_kept(), 0);
    }

    #[test]
    fn the_line_in_the_thread_says_that_the_window_did_it_and_when() {
        let words = went_on_words(1_790_000_000);
        let (head, rest) = words.split_at("Went on by itself at ".len());
        assert_eq!(head, "Went on by itself at ");
        let (clock, tail) = rest.split_at(5);
        let digits: Vec<char> = clock.chars().collect();
        assert!(digits[..2].iter().all(char::is_ascii_digit) && digits[2] == ':' && digits[3..].iter().all(char::is_ascii_digit), "{words}");
        assert_eq!(tail, ", when the limit reset");
        let hour: u32 = clock[..2].parse().unwrap();
        let minute: u32 = clock[3..].parse().unwrap();
        assert!(hour < 24 && minute < 60, "{words}");
        assert!(!words.contains('!') && words.is_ascii(), "plain words: {words}");
    }
}
