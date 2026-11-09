//! The window's side of letting an idle Thread sleep (`g_asleep`): it watches every Thread pane, keeps how long each has been quiet, and
//! asks the agent of one to go when `asleep::decide` says it may. The rule is `asleep.rs` (pure, one test for each reason to stay) and
//! what the engine does with the request is `acp/engine/asleep.rs`; this is only where the facts of a pane are gathered.
//!
//! Time is the window's own clock (`widgets::clock_elapsed`), which a script moves with `tick` and a test with `advance_clock`, so a
//! quiet half hour is never waited for. The look is made now and then by the timer that looks for quiet agents (`look_for_quiet`).
//!
//! A Thread in view while the person types in another pane sleeps like one that is hidden: only the focused pane of the window that is in
//! front is kept awake (`Facts::in_front`), for the person is there.

use super::*;
use super::asleep::{self, Facts, Stage, Verdict};
use crate::chat::{self, ChatLog, Item, ToolState};
use std::time::Duration;

/// What the window keeps of each Thread pane to know how long it has been quiet.
#[derive(Default)]
pub(super) struct Idle {
    watched: HashMap<PaneId, Watch>,
}

#[cfg(test)]
impl Idle {
    /// The panes this keeps something for: the walk of the window's model looks that none is a pane that is gone.
    #[cfg(unix)]
    pub(super) fn panes_kept(&self) -> Vec<(&'static str, Vec<PaneId>)> {
        vec![("idle.watched", self.watched.keys().copied().collect())]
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
    /// Whether the agent was let go of then, to see a wake when it is not any more.
    was_asleep: bool,
}

impl Watch {
    fn new(now: Duration, told: u64, draft: &str, asleep: bool) -> Watch {
        Watch { told, quiet_since: now, draft: draft.to_string(), draft_touched: None, woke_at: None, asked_at: None, was_asleep: asleep }
    }

    /// Takes in what the pane is now. What changed in the Thread, and the wake itself, begin the quiet time again; a key in the field is
    /// the person's touch.
    fn see(&mut self, now: Duration, told: u64, draft: &str, asleep: bool) {
        if told != self.told {
            self.told = told;
            self.quiet_since = now;
        }
        if draft != self.draft {
            self.draft = draft.to_string();
            self.draft_touched = Some(now);
        }
        if self.was_asleep && !asleep {
            self.woke_at = Some(now);
            self.asked_at = None;
            self.quiet_since = now;
        }
        self.was_asleep = asleep;
    }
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
    let runs_a_tool = log.items.iter().any(|item| matches!(item, Item::Tool(tool) if tool.state == ToolState::Running));
    let runs_a_helper = log.subagents.iter().any(|sub| matches!(sub.status, AgentStatus::Running | AgentStatus::Pending));
    FromLog {
        stage,
        working: log.working.is_some() || log.goal.as_ref().is_some_and(|goal| goal.goes_on()),
        asking: log.asked().is_some(),
        queued: log.items.iter().filter(|item| matches!(item, Item::User { queued: true, .. })).count(),
        runs_something: runs_a_tool || runs_a_helper,
        session_known: log.session.is_some(),
        said_something: log.resumed.is_some() || log.items.iter().any(|item| matches!(item, Item::Footer { .. })),
        asleep: log.asleep,
        engine_can: log.can_wake,
    }
}

impl Workspace {
    /// How long a Thread must be quiet before it is let go of: none when the person said Off.
    fn idle_after(&self) -> Option<Duration> {
        self.config.thread_sleep().after()
    }

    /// Asks the agent of each Thread that may sleep to go. Called by the timer that looks for quiet agents, so at most once a second.
    pub(super) fn let_idle_threads_sleep(&mut self, window: &Window, cx: &mut Context<Self>) {
        let now = widgets::clock_elapsed();
        for id in self.threads_to_let_go(window, cx) {
            let asked = self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).send_chat(&chat::Input::Sleep));
            if let Some(watch) = self.idle.watched.get_mut(&id).filter(|_| asked) {
                watch.asked_at = Some(now);
            }
        }
    }

    /// The Threads whose agents may be let go of now, and the look that finds them: it keeps how long each has been quiet (`Watch`), and it is
    /// cheap, for what runs in a pane's process list is looked at only for a Thread that every other fact lets go.
    pub(super) fn threads_to_let_go(&mut self, window: &Window, cx: &mut Context<Self>) -> Vec<PaneId> {
        let now = widgets::clock_elapsed();
        let after = self.idle_after();
        let mut go = Vec::new();
        let keyboard = self.tabs.get(self.active).map(|tab| tab.focused);
        let here = notify::window_active(window) && self.in_front;
        self.idle.watched.retain(|id, _| self.panes.contains_key(id));
        let ids: Vec<PaneId> = self.panes.keys().copied().collect();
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
            watch.see(now, told, &draft, own.asleep);
            let mut facts = Facts {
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
                in_front: here && keyboard == Some(id),
            };
            if asleep::decide(&facts) != Verdict::Sleep {
                continue;
            }
            // Every other fact lets it go: now what runs for it outside the Thread's own rows, which costs a look at the processes.
            facts.runs_something = self.runs_for(id, cx);
            if asleep::decide(&facts) != Verdict::Sleep {
                continue;
            }
            go.push(id);
        }
        go
    }

    /// Whether anything runs for the agent of a pane that its end would cut short: a program that it started in the pane (a server, a
    /// build), or a pane that it started and that has not ended (a helper, a terminal).
    fn runs_for(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        let programs = self.pane_rows(id, false, cx).iter().any(|row| row.runs());
        let kids = self
            .panes
            .iter()
            .any(|(kid, pane)| *kid != id && self.session.parent_pane(*kid) == Some(id) && pane.terminal.read(cx).exited.is_none());
        programs || kids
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
    fn a_tool_that_the_agent_still_runs_when_its_turn_ended_well_is_something_that_runs_and_one_that_ended_is_not() {
        let began = Event::ToolBegan { id: "t1".into(), title: "Run the server".into(), kind: "execute".into(), parent: None, agent: None, args: None };
        let ended = Event::ToolEnded { id: "t1".into(), title: "Run the server".into(), ok: true, details: Vec::new(), stopped: false };
        let mut events = vec![hello(true), Event::Started, began];
        events.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
        assert!(from_log(&log_of(events.clone())).runs_something, "the agent says that it still runs");
        events.insert(3, ended);
        assert!(!from_log(&log_of(events)).runs_something, "it ended");
        // A turn that was stopped ends what it had at work.
        let began = Event::ToolBegan { id: "t2".into(), title: "Run the server".into(), kind: "execute".into(), parent: None, agent: None, args: None };
        let stopped = vec![hello(true), Event::Started, began, Event::Done { how: How::Stopped, words: "stopped".into(), secs: 2 }];
        assert!(!from_log(&log_of(stopped)).runs_something);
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
        // It fell asleep (the engine told it), and woke: the wake is when the grace begins, and a request that was made is forgotten.
        watch.asked_at = Some(t(950));
        watch.see(t(1000), 7, "hel", true);
        assert_eq!((watch.was_asleep, watch.woke_at), (true, None));
        watch.see(t(2000), 9, "hel", false);
        assert_eq!((watch.woke_at, watch.asked_at, watch.quiet_since), (Some(t(2000)), None, t(2000)));
    }
}
