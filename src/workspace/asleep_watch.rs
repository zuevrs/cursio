//! The window's side of letting an idle Thread sleep (`g_asleep`): it watches every Thread pane, keeps how long each has been quiet, and
//! asks the agent of one to go when `asleep::decide` says it may. The rule is `asleep.rs` (pure, one test for each reason to stay) and
//! what the engine does with the request is `acp/engine/asleep.rs`; this is only where the facts of a pane are gathered.
//!
//! Time is the window's own clock (`widgets::clock_elapsed`), which a script moves with `tick` and a test with `advance_clock`, so a
//! quiet half hour is never waited for. The look is made now and then by the timer that looks for quiet agents (`look_for_quiet`).
//!
//! A Thread in view while the person types in another pane sleeps like one that is hidden: only the focused pane of the window that is in
//! front is kept awake (`Facts::in_front`), for the person is there.
//!
//! The first key typed into the field of a Thread that sleeps brings its agent back at once (b2409): the agent takes seconds to load, and
//! they pass while the person writes the message, not after it is sent. `wakes_at_a_key` is the rule; it asks the agent once for each sleep.
//!
//! An agent on its own screen in a terminal pane sleeps by the same wait (`screen_driver.rs`, with the rule in `screen.rs`): the window types the agent's own exit line at its prompt, and
//! brings it back with the line that a restart types, when a key is typed in the pane or its tab has been in front for a moment.

use super::*;
use super::asleep::{self, Cause, Facts, Stage, Verdict};
use crate::chat::{self, ChatLog};
use log::info;
use std::time::Duration;

/// How long a Thread must have been quiet for a telling of something to it to be written in the log (`look_at_threads`): shorter than any wait that Settings offers, and long enough that a Thread that is at work is not
/// written down at each of its rows.
const NOTE_QUIET: Duration = Duration::from_secs(30);

// The agent on its own screen in a terminal pane sleeps by its own exit line and wakes by the line a restart types (`g_asleep_terminal`).
mod screen;
mod screen_driver;

/// What the window keeps of each Thread pane to know how long it has been quiet.
#[derive(Default)]
pub(super) struct Idle {
    watched: HashMap<PaneId, Watch>,
    /// The Threads that a key was typed into while they slept, found by the look and not yet woken: the timer's look wakes them
    /// (`let_idle_threads_sleep`).
    to_wake: Vec<PaneId>,
    /// The terminal panes, each with how far along it is in letting the agent on its own screen go and bringing it back (`screen_driver.rs`).
    screens: HashMap<PaneId, screen::Screen>,
    /// What the window asked its server to type for an agent's end, and whether the record that brings the agent back was already kept when it did, for the tests (a window's session in a
    /// test is a closed stand-in that keeps nothing).
    #[cfg(test)]
    typed: Vec<(crate::wire::Request, bool)>,
}

#[cfg(test)]
impl Idle {
    /// The panes this keeps something for: the walk of the window's model looks that none is a pane that is gone (the walk runs where a shell script does, a test of the window on every system).
    #[cfg(any(unix, feature = "offscreen"))]
    pub(super) fn panes_kept(&self) -> Vec<(&'static str, Vec<PaneId>)> {
        vec![("idle.watched", self.watched.keys().copied().collect()), ("idle.screens", self.screens.keys().copied().collect())]
    }

    /// What the timer's look last found for the Thread in `id`, as it was written in the log (`note_verdict`).
    pub(super) fn noted(&self, id: PaneId) -> Option<Verdict> {
        self.watched.get(&id).and_then(|watch| watch.noted)
    }
}

/// One Thread pane, as it was when it was last looked at.
#[derive(Debug)]
struct Watch {
    /// How much the Thread had been told then (`ChatLog::told`): a different count is something that happened in it.
    told: u64,
    /// When something last did, on the window's clock.
    quiet_since: Duration,
    /// What the field held then, and when that last changed.
    draft: String,
    draft_touched: Option<Duration>,
    /// When the agent was last brought back, and when the engine was last asked to let it go.
    woke_at: Option<Duration>,
    asked_at: Option<Duration>,
    /// What the engine was last asked to let the agent go for: the chip of the Thread says it. It is forgotten at the wake.
    cause: Option<Cause>,
    /// Whether the agent was let go of then, to see a wake when it is not any more.
    was_asleep: bool,
    /// The field changed at the last look, and holds words now: a key (a cleared field is no key).
    keyed: bool,
    /// The agent was asked to come back for a key in this sleep: not again before it has been up and let go of once more. The agent's own
    /// answer (`Event::Asleep { on: false }`) may take longer than a look, and a second key must not ask twice in the meantime.
    woke_for_key: bool,
    /// What the timer's look last found for this Thread, and what its log said of it (`note_verdict`): a verdict is written once, where it changes.
    noted: Option<Verdict>,
}

impl Watch {
    fn new(now: Duration, told: u64, draft: &str, asleep: bool) -> Watch {
        Watch {
            told,
            quiet_since: now,
            draft: draft.to_string(),
            draft_touched: None,
            woke_at: None,
            asked_at: None,
            cause: None,
            was_asleep: asleep,
            keyed: false,
            woke_for_key: false,
            noted: None,
        }
    }

    /// Takes in what the pane is now. What changed in the Thread, and the wake itself, begin the quiet time again; a key in the field is
    /// the person's touch.
    fn see(&mut self, now: Duration, told: u64, draft: &str, asleep: bool) {
        if told != self.told {
            self.told = told;
            self.quiet_since = now;
        }
        self.keyed = false;
        if draft != self.draft {
            self.keyed = is_a_key(&self.draft, draft);
            self.draft = draft.to_string();
            self.draft_touched = Some(now);
        }
        if self.was_asleep && !asleep {
            self.woke_at = Some(now);
            self.asked_at = None;
            self.cause = None;
            self.quiet_since = now;
        }
        // Awake again: the next sleep has its own first key.
        if !asleep {
            self.woke_for_key = false;
        }
        self.was_asleep = asleep;
    }
}

/// Whether the field changed between two looks the way a key changes it: it does not hold what it held, and it holds words. A field that was
/// emptied (a message that was sent, a draft thrown away) is no sign of one that is being written, and a lone space is none either.
pub(super) fn is_a_key(before: &str, now: &str) -> bool {
    before != now && !now.trim().is_empty()
}

/// What decides whether a key typed into a Thread brings its agent back before the message is sent.
#[derive(Debug, Clone, Copy)]
pub(super) struct KeyFacts {
    /// The agent was let go of.
    pub asleep: bool,
    /// The Thread is over: it has no agent to bring back.
    pub over: bool,
    /// The Thread has a session that the agent can go back to; without one a wake would start a different conversation.
    pub session_known: bool,
    /// The pane has the keyboard of a window that is in front: only a key that is typed here is the person's.
    pub keyboard: bool,
    /// The field changed since the last look and holds words.
    pub keyed: bool,
    /// The agent was already asked to come back for a key, in this sleep.
    pub asked: bool,
}

/// Whether the agent of a Thread that sleeps is asked to come back now, for a key that was typed in its field: it is, once for each sleep. Not
/// for a draft that stood there when the Thread fell asleep (no key changed it), not for a pane that has not the keyboard of the window in front,
/// and not for a Thread that is over or has no session to go back to.
pub(super) fn wakes_at_a_key(facts: &KeyFacts) -> bool {
    facts.asleep && !facts.over && facts.session_known && facts.keyboard && facts.keyed && !facts.asked
}

/// What a Thread's log says of the facts of the rule.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct FromLog {
    pub stage: Stage,
    pub working: bool,
    pub asking: bool,
    pub queued: usize,
    pub runs_something: bool,
    pub session_known: bool,
    pub said_something: bool,
    pub asleep: bool,
    pub engine_can: bool,
}

impl FromLog {
    /// Something of the Thread is at work or waits: a turn, a question, a message in its queue, a tool or a helper of its own that runs.
    pub(super) fn at_work(&self) -> bool {
        self.working || self.asking || self.queued > 0 || self.runs_something
    }
}

/// Whether a helper is something that its Manager waits for, from what is known of it without a look at its processes: it works, it asks, or nothing says how it stands (it may be starting). A
/// helper that said it finished or failed, and whose own Thread has nothing at work, is not: its report is told to its Manager, and a report wakes a Manager that sleeps.
pub(super) fn helper_at_work(state: Option<crate::wire::AgentState>, own: Option<&FromLog>) -> bool {
    use crate::wire::AgentState;
    if matches!(state, Some(AgentState::Working | AgentState::Waiting)) {
        return true;
    }
    match own {
        Some(own) => match own.stage {
            Stage::Up => own.at_work(),
            Stage::Starting | Stage::SigningIn => true,
            Stage::Over => false,
        },
        None => state.is_none(),
    }
}

/// The facts of the rule that the Thread's own log has. A tool that is still running after its turn ended is what the agent says it keeps
/// running (the log ends the tools of a turn that was cut); a subagent that runs is a helper at work.
pub(super) fn from_log(log: &ChatLog) -> FromLog {
    use crate::acp::plan::AgentStatus;
    let stage = if log.over {
        Stage::Over
    } else if log.login {
        Stage::SigningIn
    } else if !log.ready {
        Stage::Starting
    } else {
        Stage::Up
    };
    // Asked of the rows in one pass that a Thread whose rows lie in a file answers without reading them back: this look is made every second at every Thread.
    let facts = log.items.facts();
    let runs_a_tool = facts.running_tool;
    let runs_a_helper = log.subagents.iter().any(|sub| matches!(sub.status, AgentStatus::Running | AgentStatus::Pending));
    FromLog {
        stage,
        working: log.working.is_some() || log.goal.as_ref().is_some_and(|goal| goal.goes_on()),
        asking: log.asked().is_some(),
        queued: facts.queued_users,
        runs_something: runs_a_tool || runs_a_helper,
        session_known: log.session.is_some(),
        said_something: log.resumed.is_some() || facts.footer,
        asleep: log.asleep,
        engine_can: log.can_wake,
    }
}

/// The wait for a Thread when the system asks for a shorter one: the person's own wait, or `quiet` where that is shorter; none where the person said Off, which is their word and stands.
pub(super) fn quiet_wait(person: Option<Duration>, quiet: Duration) -> Option<Duration> {
    person.map(|wait| wait.min(quiet))
}

/// What one look found of a Thread: what the rule says of it, and what would put it to sleep (`asleep::cause`).
struct Found {
    id: PaneId,
    verdict: Verdict,
    cause: Cause,
}

impl Workspace {
    /// How long a Thread must be quiet before it is let go of: none when the person said Off.
    fn idle_after(&self) -> Option<Duration> {
        self.config.thread_sleep().after()
    }

    /// Asks the agent of each Thread that may sleep to go, and brings back the agent of each Thread that a key was typed into while it
    /// slept. Called by the timer that looks for quiet agents, so at most once a second.
    pub(super) fn let_idle_threads_sleep(&mut self, window: &Window, cx: &mut Context<Self>) {
        let after = self.idle_after();
        self.let_threads_sleep_after(after, window, cx);
    }

    /// The same look with a shorter wait, for when the system says it is short of memory: a Thread that has been quiet for `quiet` is asked to sleep, where the person lets Threads
    /// sleep at all (`off` is their word and stands). Every other reason to stay is still one: a turn, a command that runs, a draft, a session that the agent cannot go back to.
    pub(super) fn let_quiet_threads_sleep(&mut self, quiet: Duration, window: &Window, cx: &mut Context<Self>) {
        let after = quiet_wait(self.idle_after(), quiet);
        self.let_threads_sleep_after(after, window, cx);
    }

    fn let_threads_sleep_after(&mut self, after: Option<Duration>, window: &Window, cx: &mut Context<Self>) {
        let now = widgets::clock_elapsed();
        for found in self.look_at_threads(after, None, window, cx) {
            if found.verdict == Verdict::Sleep {
                self.ask_to_sleep(found.id, found.cause, now, cx);
            }
        }
        // The look found these while it looked at the sleeping Threads: the person began to write, and the agent loads while they do.
        for id in std::mem::take(&mut self.idle.to_wake) {
            self.wake_thread(id, cx);
        }
        // The agents on their own screens, in the panes of a terminal, by the same wait.
        self.look_at_screens(after, window, cx);
    }

    /// Asks the engine of the Thread in `id` to let its agent go, and keeps when and what for (the chip says it). Whether it was asked: a pane with no engine to ask is not.
    fn ask_to_sleep(&mut self, id: PaneId, cause: Cause, now: Duration, cx: &mut Context<Self>) -> bool {
        let asked = self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).send_chat(&chat::Input::Sleep));
        if let Some(watch) = self.idle.watched.get_mut(&id).filter(|_| asked) {
            watch.asked_at = Some(now);
            watch.cause = Some(cause);
        }
        asked
    }

    /// The Threads whose agents may be let go of now, and the look that finds them: it keeps how long each has been quiet (`Watch`), and it is
    /// cheap, for what runs in a pane's process list is looked at only for a Thread that every other fact lets go. The tests ask it by hand, as the timer does.
    #[cfg(test)]
    pub(super) fn threads_to_let_go(&mut self, window: &Window, cx: &mut Context<Self>) -> Vec<PaneId> {
        let after = self.idle_after();
        self.threads_to_let_go_after(after, window, cx)
    }

    /// The same look with the wait set by the caller (`None` lets none go): the person's own wait, or a shorter one when the system is short of memory.
    #[cfg(test)]
    pub(super) fn threads_to_let_go_after(&mut self, after: Option<Duration>, window: &Window, cx: &mut Context<Self>) -> Vec<PaneId> {
        let found = self.look_at_threads(after, None, window, cx);
        found.into_iter().filter(|found| found.verdict == Verdict::Sleep).map(|found| found.id).collect()
    }

    /// The look at every Thread pane: it keeps how long each has been quiet (`Watch`), gathers the facts of each and has the rule (`asleep::decide`) say what it says. `asked` is none for the timer's
    /// look, which finds the Threads to let go of by the clock and by the count (`Found` for each that goes, and for no other); with the panes of the person's own word (`sleep_thread`,
    /// `sleep_idle_tabs`) it finds an answer for each of them, and the reason where one stays. The look at a pane's processes, which costs, is made for a Thread that every other fact lets
    /// go, and for the Threads that are idle when there are more of them than the window keeps awake.
    fn look_at_threads(&mut self, after: Option<Duration>, asked: Option<&[PaneId]>, window: &Window, cx: &mut Context<Self>) -> Vec<Found> {
        let now = widgets::clock_elapsed();
        let setting = self.idle_after();
        let keyboard = self.tabs.get(self.active).map(|tab| tab.focused);
        let here = notify::window_active(window) && self.in_front;
        self.idle.watched.retain(|id, _| self.panes.contains_key(id));
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
        let mut looked: Vec<(PaneId, Facts)> = Vec::new();
        for id in ids {
            let Some(pane) = self.panes.get(&id) else {
                continue;
            };
            let terminal = pane.terminal.read(cx);
            let Some(log) = terminal.chat() else {
                self.idle.watched.remove(&id);
                continue;
            };
            let own = from_log(log);
            let (told, who, command) = (log.told, log.who.clone(), terminal.chat_command().map(str::to_string));
            let draft = pane.chat.as_ref().map(|chat| chat.read(cx).draft(cx)).unwrap_or_default();
            let watch = self.idle.watched.entry(id).or_insert_with(|| Watch::new(now, told, &draft, own.asleep));
            let (told_before, quiet_before) = (watch.told, watch.quiet_since);
            watch.see(now, told, &draft, own.asleep);
            // A Thread that had rested for a while and was told something is the one that never gets quiet for as long as Settings says: the log says when it happened and how many rows were told.
            if asked.is_none() && watch.told != told_before && now.saturating_sub(quiet_before) >= NOTE_QUIET {
                info!("idle: pane {id}: told {} times after {} s of quiet", watch.told.saturating_sub(told_before), now.saturating_sub(quiet_before).as_secs());
            }
            let at_the_keyboard = here && keyboard == Some(id);
            let key = KeyFacts {
                asleep: own.asleep,
                over: own.stage == Stage::Over,
                session_known: own.session_known,
                keyboard: at_the_keyboard,
                keyed: watch.keyed,
                asked: watch.woke_for_key,
            };
            if wakes_at_a_key(&key) {
                watch.woke_for_key = true;
                self.idle.to_wake.push(id);
            }
            // A helper that finished and whose tab was seen (`activity::Stand::Done`: its report is told, and what a report does is the Manager's to take up).
            let state = terminal.status.as_ref().map(|status| status.state);
            let finished_helper = self.session.parent_pane(id).is_some() && crate::activity::Stand::of(state, pane.attention) == crate::activity::Stand::Done;
            let facts = Facts {
                after,
                now,
                quiet_since: watch.quiet_since,
                draft_touched: watch.draft_touched,
                woke_at: watch.woke_at,
                asked_at: watch.asked_at,
                card: asleep::card_of(command.as_deref(), &who),
                engine_can: own.engine_can,
                stage: own.stage,
                working: own.working,
                asking: own.asking,
                queued: own.queued,
                runs_something: own.runs_something,
                session_known: own.session_known,
                said_something: own.said_something,
                asleep: own.asleep,
                in_front: at_the_keyboard,
                person_asked: asked.is_some_and(|asked| asked.contains(&id)),
                crowded: false,
                finished_helper,
            };
            looked.push((id, facts));
        }
        // More agents awake, idle and out of front than the window keeps: the ones quiet the longest go. Only the timer's look counts them, and where the person said Off, not at all.
        let crowd = if asked.is_none() && after.is_some() { self.crowd_of(&looked, cx) } else { Vec::new() };
        let mut found = Vec::new();
        for (id, mut facts) in looked {
            if asked.is_some_and(|asked| !asked.contains(&id)) {
                continue;
            }
            facts.crowded = crowd.contains(&id);
            let mut verdict = asleep::decide(&facts);
            if verdict == Verdict::Sleep {
                // Every other fact lets it go: now what runs for it outside the Thread's own rows, which costs a look at the processes.
                facts.runs_something = self.runs_for(id, cx);
                verdict = asleep::decide(&facts);
            }
            if asked.is_none() {
                self.note_verdict(id, verdict, &facts);
            }
            if asked.is_some() || verdict == Verdict::Sleep {
                found.push(Found { id, verdict, cause: asleep::cause(&facts, setting) });
            }
        }
        found
    }

    /// Writes down what the timer's look found for the Thread in `id` where it is not what it found the last time: a Thread that stays says why, so that a window left alone that keeps its
    /// agents says which reason keeps each of them (`CURSIO_LOG=1` or a log level of Info; the line has numbers and the name of a reason and nothing of the conversation).
    fn note_verdict(&mut self, id: PaneId, verdict: Verdict, facts: &Facts) {
        let Some(watch) = self.idle.watched.get_mut(&id) else {
            return;
        };
        if watch.noted == Some(verdict) {
            return;
        }
        watch.noted = Some(verdict);
        info!(
            "idle: pane {id}: {verdict:?}; quiet for {} s of the {} s that Settings says",
            facts.now.saturating_sub(facts.quiet_since).as_secs(),
            facts.after.map_or(0, |after| after.as_secs())
        );
    }

    /// The Threads that are more than the window keeps awake (`memory::pressure::awake_limit`): of those that stand awake, idle and out of front, the ones quiet the longest. What runs in a pane's
    /// processes is looked at here, for an agent that runs a program is no idle one, and only when there are more than the window keeps, so that a window with few Threads does not pay for it.
    fn crowd_of(&self, looked: &[(PaneId, Facts)], cx: &gpui_kit::App) -> Vec<PaneId> {
        let limit = crate::memory::pressure::awake_limit();
        let idle: Vec<&(PaneId, Facts)> = looked.iter().filter(|(_, facts)| asleep::counts_as_idle(facts)).collect();
        if idle.len() <= limit {
            return Vec::new();
        }
        let idle: Vec<(PaneId, Duration, bool)> =
            idle.into_iter().filter(|(id, _)| !self.runs_for(*id, cx)).map(|(id, facts)| (*id, facts.quiet_since, asleep::could_go(facts))).collect();
        asleep::crowd(&idle, limit)
    }

    /// Whether anything runs for the agent of a pane that its end would cut short: a program that it started in the pane (a server, a
    /// build), or a pane that it started and that is still something to wait for (`helper_is_busy`): a helper at work, one that asks, or one that runs a command.
    pub(super) fn runs_for(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let programs = self.pane_rows(id, false, cx).iter().any(|row| row.runs());
        let kids = self.panes.iter().any(|(kid, pane)| *kid != id && self.session.parent_pane(*kid) == Some(id) && self.helper_is_busy(*kid, pane, cx));
        programs || kids
    }

    /// Whether the helper in `pane` is something its Manager waits for. A helper that has finished or failed (its report is told, and a report wakes a Manager that sleeps) is not, unless a
    /// command that it started still runs in its pane; one that has ended is not either. What is not known of a helper is a reason to wait, as it always was.
    fn helper_is_busy(&self, kid: PaneId, pane: &Pane, cx: &gpui_kit::App) -> bool {
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() {
            return false;
        }
        let state = terminal.status.as_ref().map(|status| status.state);
        let own = terminal.chat().map(from_log);
        // What is known of the helper first; the look at its processes, which costs, only for a helper that has finished.
        helper_at_work(state, own.as_ref()) || self.pane_rows(kid, false, cx).iter().any(|row| row.runs() && !row.is_agent())
    }

    /// The press on the chip of a Thread that sleeps, or the line of the pane's menu: the agent is brought back now, with no message. A
    /// message does the same by itself (the engine wakes at the first one).
    pub(super) fn wake_thread(&mut self, id: PaneId, cx: &mut Context<Self>) {
        if let Some(pane) = self.panes.get(&id) {
            let _ = pane.terminal.read(cx).send_chat(&chat::Input::Wake);
        }
        cx.notify();
    }

    /// Whether the pane shows a Thread whose agent was let go of: the head says so in a chip.
    pub(super) fn is_asleep(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).chat().is_some_and(|log| log.asleep && !log.over))
    }

    /// Whether the pane shows a Thread whose agent is up, so that the person's own `Sleep` has something to let go of (the line of the pane's menu and the two of the palette are there for it).
    /// Whether it may go now is `sleep_thread`'s to say, with the reason: a line that is there to be pressed says why it does nothing.
    pub(super) fn can_be_put_to_sleep(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).chat().is_some_and(|log| !log.asleep && !log.over))
    }

    /// What put the Thread in `id` to sleep, where the window asked for it: the chip's tip says it. None for a Thread that fell asleep before this window knew it.
    pub(super) fn slept_for(&self, id: PaneId) -> Option<Cause> {
        self.idle.watched.get(&id).and_then(|watch| watch.cause)
    }

    /// A pane that is closed has nothing kept here. Its watch goes with it, and not at the next look of the timer: that look is rarer while every Thread is quiet, and a table that
    /// kept a closed pane's number until then is what the walk of the window's model finds (`panes_kept`).
    pub(super) fn idle_pane_gone(&mut self, id: PaneId) {
        self.idle.watched.remove(&id);
        self.idle.to_wake.retain(|woken| *woken != id);
        // A pane that is closed while its agent slept does not bring it back: the record that was kept for the wake goes with the pane.
        if self.idle.screens.remove(&id).is_some_and(|screen| screen.stage.keeps_a_record()) {
            self.pending_carry_on.remove(&id);
        }
    }

    /// The person's own `Sleep` for the Thread in `id`: the agent is asked to go now, with no wait and though the pane is in front. Every fact of the Thread that the rule holds to still holds: where
    /// one does, the line that says which (`Why::not_now`) is said on the pane and told to the window, and the agent stays. Where it goes, nothing is said: the chip says the rest.
    pub(super) fn sleep_thread(&mut self, id: PaneId, window: &Window, cx: &mut Context<Self>) {
        let after = self.idle_after();
        let now = widgets::clock_elapsed();
        let found = self.look_at_threads(after, Some(&[id]), window, cx).into_iter().find(|found| found.id == id);
        match found {
            Some(Found { verdict: Verdict::Stay(why), .. }) => self.say_of_sleep(id, why.not_now().to_string(), cx),
            Some(Found { cause, .. }) => {
                self.ask_to_sleep(id, cause, now, cx);
            }
            None => {}
        }
    }

    /// The palette's `Sleep idle tabs`: every Thread whose agent is up, but the one that has the keyboard, is asked as `sleep_thread` asks one (the one with the keyboard is `Sleep`'s: the person is in
    /// it). Those that may not go stay, each for its own reason, and the window says how many went.
    pub(super) fn sleep_idle_tabs(&mut self, window: &Window, cx: &mut Context<Self>) {
        let keyboard = self.tabs.get(self.active).map(|tab| tab.focused);
        let these: Vec<PaneId> = self.panes.keys().copied().filter(|id| Some(*id) != keyboard && self.can_be_put_to_sleep(*id, cx)).collect();
        let after = self.idle_after();
        let now = widgets::clock_elapsed();
        let mut asked = 0usize;
        for found in self.look_at_threads(after, Some(&these), window, cx) {
            if found.verdict == Verdict::Sleep && self.ask_to_sleep(found.id, found.cause, now, cx) {
                asked += 1;
            }
        }
        let words = if asked == 0 {
            tr!("No idle tab could sleep now").to_string()
        } else {
            tr_n!(asked, "{n} idle tab put to sleep", "{n} idle tabs put to sleep")
        };
        match keyboard.filter(|front| self.panes.contains_key(front)) {
            Some(front) => self.say_of_sleep(front, words, cx),
            None => cx.emit(WorkspaceEvent::Tell(words)),
        }
    }

    /// One line of what the person's `Sleep` did not do or did: on the pane that the person is at, and told to the window as the other one-line answers of the window are.
    fn say_of_sleep(&mut self, id: PaneId, words: String, cx: &mut Context<Self>) {
        self.say(id, words.clone(), false, cx);
        cx.emit(WorkspaceEvent::Tell(words));
    }

    // ---- a wake that found no session ---------------------------------------------------------------------------------------

    /// `New Thread` on the card of a Thread that did not open: a new Thread of the same agent in the place of the old one (`new_chat_in_place`). Where the card is the one of a session that the
    /// agent no longer has and the Thread kept words of the person's (a Thread that slept and could not come back has all its rows), the brief of those rows goes with the new Thread as the
    /// pointer of a switch of agent does (`handoff::quiet_prelude`): the card of the pointer stands in the Thread now, and the brief goes in front of the person's first words, or of the
    /// message that waited for the agent that did not come up. The person pressed the button and that is all that was asked: nothing is said to the agent until they say something (a
    /// wake is a billed request, and a Thread that began by itself with a turn that nobody asked for would be one more).
    pub(super) fn new_thread_with_brief(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let prelude = self.panes.get(&id).and_then(|pane| {
            let terminal = pane.terminal.read(cx);
            let log = terminal.chat()?;
            let folder = terminal.cwd.clone().or_else(|| log.folder()).unwrap_or_default();
            crate::thread_states::ended::new_thread_brief(log, &folder.to_string_lossy()).map(|pointer| crate::handoff::quiet_prelude(&pointer))
        });
        // What the person had begun in the field of the old Thread, and what waited in it for an agent that did not come up, goes on with the brief (as `carry_on_in_place` carries it).
        // A new conversation with the same assistant keeps its draft even where the agent had no history to load.
        let assistant = self.assistant_waits_for_tie(id);
        let seed = self.panes.get(&id).filter(|_| assistant).and_then(|pane| {
            let terminal = pane.terminal.read(cx);
            let log = terminal.chat()?;
            Some((log.who.clone(), log.cwd.clone()))
        });
        let carry = self.panes.get(&id).filter(|_| assistant || prelude.is_some()).and_then(|pane| pane.chat.as_ref().map(|chat| chat.read(cx).carry_over(cx)));
        let Some(new) = self.new_chat_in_place(id, window, cx) else { return };
        if prelude.is_none() && !assistant {
            return;
        }
        // A fresh pane has no ChatView until its agent speaks. Make the field now, after the assistant binding moved, so the draft has a destination.
        if let (Some(pane), Some((who, folder))) = (self.panes.get(&new), seed) {
            pane.terminal.update(cx, |terminal, cx| terminal.seed_chat_meta(who, folder, cx));
        }
        if let (Some(pane), Some(prelude)) = (self.panes.get(&new), prelude.as_deref()) {
            pane.terminal.update(cx, |terminal, cx| terminal.waits_with_pointer(prelude, cx));
        }
        self.chat_changed(new, window, cx);
        if let Some(chat) = self.panes.get(&new).and_then(|pane| pane.chat.clone()) {
            let carry = carry.unwrap_or_default();
            chat.update(cx, |chat, cx| chat.restore_after_restart(carry, prelude, window, cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Event, How};

    fn log_of(events: Vec<Event>) -> ChatLog {
        let mut log = ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    fn hello(ready: bool) -> Event {
        Event::Hello { who: "Claude Code".into(), cwd: "/work".into(), ready, session: Some("s1".into()) }
    }

    fn a_turn() -> Vec<Event> {
        vec![
            Event::User { text: "hi".into(), queued: false, files: Vec::new() },
            Event::Started,
            Event::Said { text: "hello".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        ]
    }

    #[test]
    fn a_thread_that_finished_a_turn_and_waits_is_up_and_has_said_something() {
        let mut events = vec![hello(true), Event::Wakeable { can: true }];
        events.extend(a_turn());
        let own = from_log(&log_of(events));
        assert_eq!(
            own,
            FromLog {
                stage: Stage::Up,
                working: false,
                asking: false,
                queued: 0,
                runs_something: false,
                session_known: true,
                said_something: true,
                asleep: false,
                engine_can: true,
            }
        );
    }

    #[test]
    fn what_is_at_work_waits_runs_or_is_not_up_is_told_to_the_rule() {
        let mut events = vec![hello(true)];
        events.extend(a_turn());
        events.push(Event::Started);
        let working = from_log(&log_of(events.clone()));
        assert!(working.working, "a turn that began");
        events.push(Event::User { text: "next".into(), queued: true, files: Vec::new() });
        assert_eq!(from_log(&log_of(events)).queued, 1, "a message that waits");
        assert_eq!(from_log(&log_of(vec![hello(false)])).stage, Stage::Starting);
        assert_eq!(from_log(&log_of(vec![hello(true), Event::Login { on: true }])).stage, Stage::SigningIn);
        assert_eq!(from_log(&log_of(vec![hello(true), Event::Over])).stage, Stage::Over);
    }

    #[test]
    fn a_call_at_work_is_something_that_runs_and_the_end_of_its_turn_ends_what_nobody_ended() {
        let began = Event::ToolBegan { id: "t1".into(), title: "Run the server".into(), kind: "execute".into(), parent: None, agent: None, args: None };
        let ended = Event::ToolEnded { id: "t1".into(), title: "Run the server".into(), ok: true, details: Vec::new(), stopped: false };
        let mut events = vec![hello(true), Event::Started, began];
        assert!(from_log(&log_of(events.clone())).runs_something, "a call of the turn that runs is at work");
        // MENDED to the new fact: a good end of the turn is the agent's word that nothing of it is at work, so a call that nobody said the end of is stopped (`ChatLog::settle_plain_calls`);
        // what goes on after a turn is a job that the roster says runs apart (`a_job_that_runs_apart_after_the_turn_is_something_that_runs`).
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
        assert!(!from_log(&log_of(events.clone())).runs_something, "the turn ended well, and the call that nobody ended is stopped with it");
        events.insert(3, ended);
        assert!(!from_log(&log_of(events)).runs_something, "it ended");
        // A turn that was stopped ends what it had at work.
        let began = Event::ToolBegan { id: "t2".into(), title: "Run the server".into(), kind: "execute".into(), parent: None, agent: None, args: None };
        let stopped = vec![hello(true), Event::Started, began, Event::Done { how: How::Stopped, words: "stopped".into(), secs: 2 }];
        assert!(!from_log(&log_of(stopped)).runs_something);
    }

    #[test]
    fn a_job_that_runs_apart_after_the_turn_is_something_that_runs() {
        let job = |status| crate::acp::plan::Subagent {
            id: "srv".into(),
            index: 0,
            agent: "shell".into(),
            description: "Run the server".into(),
            status,
            parent_call: Some("srv".into()),
            detached: true,
            ..Default::default()
        };
        let mut events = vec![hello(true), Event::Started, Event::Subagents { items: vec![job(crate::acp::plan::AgentStatus::Running)] }];
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
        assert!(from_log(&log_of(events.clone())).runs_something, "the roster says that it runs on, and the end of the turn leaves it");
        events.push(Event::Subagents { items: vec![job(crate::acp::plan::AgentStatus::Completed)] });
        assert!(!from_log(&log_of(events)).runs_something, "the roster says that it ended");
    }

    #[test]
    fn a_subagent_that_runs_is_a_helper_at_work() {
        let mut log = log_of(vec![hello(true)]);
        log.apply(Event::Subagents {
            items: vec![crate::acp::plan::Subagent {
                id: "a1".into(),
                index: 0,
                agent: "explore".into(),
                source: String::new(),
                description: String::new(),
                status: crate::acp::plan::AgentStatus::Running,
                ..Default::default()
            }],
        });
        assert!(from_log(&log).runs_something);
    }

    #[test]
    fn a_thread_with_no_turn_of_its_own_and_no_session_loaded_has_said_nothing() {
        let own = from_log(&log_of(vec![hello(true)]));
        assert!(!own.said_something);
        let resumed = from_log(&log_of(vec![hello(true), Event::Resumed { loaded: true, told: 4 }]));
        assert!(resumed.said_something, "a session that was gone back to has something on the agent's disk");
        let nobody = from_log(&log_of(vec![Event::Hello { who: "A".into(), cwd: "/".into(), ready: true, session: None }]));
        assert!(!nobody.session_known);
    }

    #[test]
    fn a_wake_is_a_change_and_so_is_the_asleep_word_itself() {
        let mut events = vec![hello(true), Event::Wakeable { can: true }];
        events.extend(a_turn());
        let mut log = log_of(events);
        assert!(!from_log(&log).asleep);
        log.apply(Event::Asleep { on: true });
        assert!(from_log(&log).asleep);
        log.apply(Event::Asleep { on: false });
        let waking = from_log(&log);
        assert!((waking.asleep, waking.engine_can) == (false, true));
        log.apply(hello(false));
        assert_eq!(from_log(&log).stage, Stage::Starting, "a Thread that wakes is a Thread that loads");
        log.apply(hello(true));
        assert_eq!(from_log(&log).stage, Stage::Up);
        assert!(!log.waking, "the wake is over when the agent is up");
    }

    #[test]
    fn the_quiet_time_begins_again_at_every_change_and_at_a_wake_and_a_key_in_the_field_is_the_persons_touch() {
        let t = Duration::from_secs;
        let mut watch = Watch::new(t(10), 5, "", false);
        // Nothing changed: the quiet time is what it was.
        watch.see(t(500), 5, "", false);
        assert_eq!((watch.quiet_since, watch.draft_touched), (t(10), None));
        // The Thread was told something.
        watch.see(t(600), 6, "", false);
        assert_eq!(watch.quiet_since, t(600));
        // A key in the field.
        watch.see(t(700), 6, "hel", false);
        assert_eq!((watch.quiet_since, watch.draft_touched), (t(600), Some(t(700))));
        // The same text is no touch.
        watch.see(t(900), 6, "hel", false);
        assert_eq!(watch.draft_touched, Some(t(700)));
        // It fell asleep (the engine told it), and woke: the wake is when the grace begins, and a request that was made is forgotten, with what it was made for.
        watch.asked_at = Some(t(950));
        watch.cause = Some(Cause::Crowd);
        watch.see(t(1000), 7, "hel", true);
        assert_eq!((watch.was_asleep, watch.woke_at, watch.cause), (true, None, Some(Cause::Crowd)), "what put it to sleep is kept while it sleeps: the chip says it");
        watch.see(t(2000), 9, "hel", false);
        assert_eq!((watch.woke_at, watch.asked_at, watch.quiet_since, watch.cause), (Some(t(2000)), None, t(2000), None));
    }

    #[test]
    fn a_helper_is_waited_for_while_it_works_asks_runs_a_command_or_nothing_is_known_of_it_and_not_when_it_has_finished() {
        use crate::wire::AgentState::{Done, Error, Waiting, Working};
        let mut events = vec![hello(true), Event::Wakeable { can: true }];
        events.extend(a_turn());
        let idle = from_log(&log_of(events.clone()));
        assert!(!idle.at_work(), "a turn behind it and nothing else");
        // What the server says of the agent in a terminal: that is all that is known of it.
        assert!(helper_at_work(Some(Working), None) && helper_at_work(Some(Waiting), None), "it works, or it asks");
        assert!(!helper_at_work(Some(Done), None) && !helper_at_work(Some(Error), None), "it finished, or it failed");
        assert!(helper_at_work(None, None), "nothing says how it stands: it may be starting, and its Manager waits as it did");
        // A helper that is a Thread: its own log says what is at work, and the server's word that it works counts as well.
        assert!(!helper_at_work(Some(Done), Some(&idle)) && !helper_at_work(None, Some(&idle)), "a Thread with nothing at work");
        assert!(helper_at_work(Some(Working), Some(&idle)) && helper_at_work(Some(Waiting), Some(&idle)));
        let mut working = events.clone();
        working.push(Event::Started);
        assert!(helper_at_work(Some(Done), Some(&from_log(&log_of(working)))), "its own turn is at work");
        let mut queued = events.clone();
        queued.push(Event::User { text: "next".into(), queued: true, files: Vec::new() });
        assert!(helper_at_work(None, Some(&from_log(&log_of(queued)))), "a message waits for it");
        let mut runs = events;
        runs.insert(
            5,
            Event::ToolBegan { id: "t1".into(), title: "Run the server".into(), kind: "execute".into(), parent: None, agent: None, args: None },
        );
        // MENDED to the new fact: the turn ended well, and a command that nobody said the end of is stopped with it (`a_job_that_runs_apart_after_the_turn_is_something_that_runs` has what goes on).
        assert!(!helper_at_work(Some(Done), Some(&from_log(&log_of(runs)))), "a command that nobody ended is stopped by the end of its turn");
        // Not up yet: it is starting, or signing in; and one that is over has nothing to wait for.
        assert!(helper_at_work(None, Some(&from_log(&log_of(vec![hello(false)])))));
        assert!(helper_at_work(None, Some(&from_log(&log_of(vec![hello(true), Event::Login { on: true }])))));
        assert!(!helper_at_work(Some(Error), Some(&from_log(&log_of(vec![hello(true), Event::Over])))));
    }
}

#[cfg(test)]
mod failed_wake_tests;

#[cfg(test)]
mod screen_reads_tests;

#[cfg(test)]
mod screen_tests;
