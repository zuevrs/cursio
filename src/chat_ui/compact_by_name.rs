//! `Compact context` by name, and what stands in the way of it. The tray that the context ring opens has the one button that sums a Thread's context up (`/compact`, or `/compress` for an agent that has only
//! that) and, for omp, the one that asks what the context is made of (`/context`); a person whose bar has no room for the ring (`calm::RING_FROM` keeps it out of a narrow one) or who does not know where
//! it is had no door to type the word at. The palette asks the tray's own question (`cursor::compact_of`, with the same `Blocker`) and makes the tray's own press (`tell_to_compact`, which the card that
//! offers to compact a quiet Thread presses as well), so that the doors cannot disagree about whether there is anything to press, or about why not.
//!
//! What stands in the way is ONE decision (`ChatView::compact_blocker`): a turn at work, an agent that is not connected, a session that ended, or a compaction under way, whether the agent says it or the
//! press that this window sent a moment ago is still waiting for its answer (`Asked`). It is read again wherever it matters: the tray reads it at every frame that it is open (`cursor::Live`), and a
//! press asks it once more when it is made, so that a tray that was drawn a moment before sends nothing to an agent that has gone busy, ended or been changed since. Only the command goes: what stands
//! in the field and what waits in the queue stay where they are, and the window never sends it again by itself.

use super::*;
use crate::chat::parts::Fresh;
use crate::chat_offer::Talk;
use crate::reasons::{Reason, Spot};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// What stands in the way of a press on the ring's tray (`Compact context`, `Context breakdown`) or of the palette's `Compact context`: the one fact that the Thread names, which `reason` says in one
/// sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blocker {
    /// A turn is at work in the Thread: the agent answers once it is done.
    Responding,
    /// The agent is not connected: its program is not up yet, its sign-in goes on, or the link to its Computer is being mended.
    NotConnected,
    /// The session has ended: nothing more is said in it, and nothing can be asked of it.
    Ended,
    /// The agent is compacting its context, as it says, or was told to by this window a moment ago and has not answered yet.
    Compacting,
}

impl Blocker {
    /// The sentence of the table of reasons that says it, which each spot that shows it asks for in its own words (`Reason::at`).
    pub(crate) fn reason(self) -> Reason {
        match self {
            Blocker::Responding => Reason::CompactNeedsIdleAgent,
            Blocker::NotConnected => Reason::CompactNeedsConnection,
            Blocker::Ended => Reason::CompactAgentEnded,
            Blocker::Compacting => Reason::CompactUnderWay,
        }
    }
}

/// What a press of the palette's `Compact context` meets in a Thread now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompactDoor {
    /// The agent has no command that it compacts by, or there is no agent to tell: the tray draws no button, and the palette lists no row.
    Nothing,
    /// The agent has one and it cannot be answered now, for the reason that is named: the tray draws its button off (or `Compacting…`) with the reason under it, and the palette's row is quiet, with the
    /// same reason under it.
    Waits(Blocker),
    /// A press is answered: the agent is told `/word`, which is `compact`, or `compress` for an agent that has only that.
    Ready(&'static str),
}

/// What stands in the way of a press on the tray's buttons by what the Thread's log says, the first that holds, in the order in which each makes the others moot. The agent is up as the chips of the bar
/// read it (`restarting` is a Thread that asked its program to start again, which the program that comes up takes); a compaction that the agent says it is at is the work that it is at.
pub(super) fn blocker_of(log: &chat::ChatLog, restarting: bool) -> Option<Blocker> {
    if log.over {
        Some(Blocker::Ended)
    } else if !(log.ready || restarting) {
        Some(Blocker::NotConnected)
    } else if cursor::is_compacting(log) {
        Some(Blocker::Compacting)
    } else if log.working.is_some() {
        Some(Blocker::Responding)
    } else {
        None
    }
}

/// The question that the tray asks of an agent and a Thread, for a log alone: the name the agent compacts by (`Talk::compact_word`) and what stands in the way of a press. The window asks it of
/// the Thread (`ChatView::compact_door`), which has the link and the press that was sent besides; the tests ask it of a log.
#[cfg(test)]
pub(super) fn door_of(log: &chat::ChatLog, restarting: bool) -> CompactDoor {
    door_with(Talk::of(log, true).compact_word(), blocker_of(log, restarting))
}

/// The door for an agent that compacts by `word` (none: it has no such command, whatever state it is in) with `wait` in the way.
fn door_with(word: Option<&'static str>, wait: Option<Blocker>) -> CompactDoor {
    match (word, wait) {
        (None, _) => CompactDoor::Nothing,
        (Some(_), Some(blocker)) => CompactDoor::Waits(blocker),
        (Some(word), None) => CompactDoor::Ready(word),
    }
}

/// How long a press that the agent has not answered stands. Past it the window lets the press go: the buttons are pressed again by a press of the person's, and by nothing of the window's own.
const ASKED_FOR: Duration = Duration::from_secs(10);

/// The press of `/compact` or `/compress` that went to the agent and that it has not answered yet: what the Thread was when it went, so that the first sign of an answer ends the wait (a turn that
/// begins, news of the agent's work, a red note in the Thread, the end of the session, another session or another agent), and so does `ASKED_FOR`. While it stands a second press is not sent.
#[derive(Clone, Debug)]
pub(super) struct Asked {
    who: String,
    session: Option<String>,
    news: u64,
    rows: usize,
    at: Instant,
}

impl Asked {
    fn of(log: &chat::ChatLog, at: Instant) -> Asked {
        Asked { who: log.who.clone(), session: log.session.clone(), news: log.news, rows: log.items.len(), at }
    }

    /// Whether the press still waits for the agent at `now`.
    fn waits(&self, log: &chat::ChatLog, now: Instant) -> bool {
        // The row of the person's own words and the notes that the window says are no answer; a red note after the press is the agent's refusal or failure.
        let failed = log.items.len() > self.rows && matches!(log.items.last(), Some(chat::Item::Note { bad: true, .. }));
        log.who == self.who
            && log.session == self.session
            && !log.over
            && log.working.is_none()
            && log.news == self.news
            && !failed
            && now.saturating_duration_since(self.at) < ASKED_FOR
    }
}

/// How long a look at the parts of the context (`/context`) is waited for before it is said to have come to nothing, and how long that is said before the tray offers the look as if it had not been asked.
const LOOKED_FOR: Duration = Duration::from_secs(20);
const FAILED_FOR: Duration = Duration::from_secs(120);

/// The look at the parts of the context that this window sent (`/context`, only on a press of the person's) and that has not been answered: what the Thread held when it went, so that the answer is
/// known for the first snapshot that is not the one held then, and a turn that ends with none, or a wait that is too long, is known for a failure.
#[derive(Clone, Debug)]
struct Looked {
    who: String,
    session: Option<String>,
    /// The `at` of the snapshot that the Thread held when the look went, none if it held none: an answer is one that is another.
    before: Option<u64>,
    at: Instant,
    /// The agent has begun a turn for it.
    began: bool,
    /// When it was said to have come to nothing.
    failed: Option<Instant>,
}

/// What the Thread keeps for the buttons of the tray: the press that was sent and has not been answered (`Asked`), the look at the parts that was sent (`Looked`), what the buttons stand as now, which the
/// Thread writes at every frame and the tray that is open reads at every frame, what the Thread knows of the parts, which it writes in the same way, and how the tray stands (folded, what is pointed at).
#[derive(Default)]
pub(super) struct Kept {
    asked: Option<Asked>,
    looked: RefCell<Option<Looked>>,
    pub(super) buttons: cursor::Live,
    pub(super) seen: cursor::SeenParts,
    pub(super) ui: cursor::TrayUi,
}

/// The reason that a press which met `door` says, where it was not answered: what stood in the way, or that there is no such command now.
fn reason_of(door: CompactDoor) -> Reason {
    match door {
        CompactDoor::Waits(blocker) => blocker.reason(),
        // The agent has none now, or another one than the tray was drawn for: the tray is not this Thread's any more.
        CompactDoor::Nothing | CompactDoor::Ready(_) => Reason::NoAgentToCompact,
    }
}

impl ChatView {
    /// What stands in the way of a press on the tray's buttons, and of the palette's `Compact context`, in this Thread now: what its log says (`blocker_of`), the link to its Computer and the agent's
    /// sign-in, and a press of `compact` that this window sent and the agent has not answered yet (`Asked`).
    fn compact_blocker(&self, cx: &App) -> Option<Blocker> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        blocker_of(log, self.restarting)
            .or_else(|| (terminal.reconnecting_for().is_some() || terminal.signing_in()).then_some(Blocker::NotConnected))
            .or_else(|| self.compact.kept.asked.as_ref().filter(|asked| asked.waits(log, widgets::now())).map(|_| Blocker::Compacting))
            // A look at the parts that this window sent is a command that the agent has not answered yet: another press waits for it, as it does for a turn.
            .or_else(|| (self.look_of(log, widgets::now()) == cursor::Look::Asking).then_some(Blocker::Responding))
    }

    /// How the look at the parts that the person asked for stands now: none asked (or what was asked came), the question is out, or it came to nothing. It is read from the log and the clock each time it
    /// is asked, so a tray that is open follows it; nothing is asked again by it: a look is sent by a press and by nothing else.
    fn look_of(&self, log: &chat::ChatLog, now: Instant) -> cursor::Look {
        let mut slot = self.compact.kept.looked.borrow_mut();
        let Some(looked) = slot.as_mut() else {
            return cursor::Look::Idle;
        };
        // The answer is a snapshot that is from now and is not the one that the Thread held when the look went.
        let answered = log.context_parts().is_some_and(|held| held.fresh == Fresh::Current && Some(held.snapshot.at) != looked.before);
        if log.who != looked.who || log.session != looked.session || log.over || answered {
            *slot = None;
            return cursor::Look::Idle;
        }
        if let Some(since) = looked.failed {
            if now.saturating_duration_since(since) < FAILED_FOR {
                return cursor::Look::Failed;
            }
            *slot = None;
            return cursor::Look::Idle;
        }
        if log.working.is_some() {
            looked.began = true;
            return cursor::Look::Asking;
        }
        if looked.began || now.saturating_duration_since(looked.at) >= LOOKED_FOR {
            looked.failed = Some(now);
            return cursor::Look::Failed;
        }
        cursor::Look::Asking
    }

    /// Writes down that a look at the parts was sent, with what the Thread held of them, and has the tray drawn again when the wait for it is over (a Thread at rest draws nothing by itself).
    pub(super) fn note_look(&mut self, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        *self.compact.kept.looked.borrow_mut() = Some(Looked { who: log.who.clone(), session: log.session.clone(), before: log.context_parts().map(|held| held.snapshot.at), at: widgets::now(), began: false, failed: None });
        cx.notify();
        if !widgets::step_mode() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LOOKED_FOR + Duration::from_millis(50)).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
        }
    }

    /// What the Thread knows of the parts of its context, written into the cell that the open tray reads at every frame (`cursor::SeenParts`): the snapshot is shared, so this copies a pointer, and only
    /// when what the Thread holds has changed.
    pub(super) fn keep_parts_seen(&self, cx: &App) {
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let mut seen = self.compact.kept.seen.borrow_mut();
        let same = match (seen.held.as_ref(), log.context_parts()) {
            (Some(kept), Some(held)) => std::sync::Arc::ptr_eq(&kept.snapshot, &held.snapshot) && kept.fresh == held.fresh,
            (None, None) => true,
            _ => false,
        };
        if !same {
            seen.held = log.context_parts().cloned();
        }
        if seen.who != log.who {
            seen.who = log.who.clone();
        }
    }

    /// What the tray's buttons stand as in this Thread now, from the same question as the palette's row (`compact_door`).
    pub(super) fn tray_buttons(&self, cx: &App) -> cursor::Buttons {
        let Some(log) = self.terminal.read(cx).chat() else {
            return cursor::Buttons::NONE;
        };
        let (talk, wait) = (Talk::of(log, true), self.compact_blocker(cx));
        cursor::Buttons { compact: cursor::compact_of(talk.compact_word(), wait), parts: cursor::parts_of(talk.shows_context(), wait), look: self.look_of(log, widgets::now()) }
    }

    /// What a press of `Compact context` would meet in this Thread now: the one question that the row of the palette asks, which is the tray's own.
    pub(crate) fn compact_door(&self, cx: &App) -> CompactDoor {
        let Some(log) = self.terminal.read(cx).chat() else {
            return CompactDoor::Nothing;
        };
        door_with(Talk::of(log, true).compact_word(), self.compact_blocker(cx))
    }

    /// The agent is told `/word`, as any words of the person's are: the one send that the tray's button, the card that offers to compact a quiet Thread and the palette's row make, each after it asked
    /// `compact_door`. It is the command and nothing else: what stands in the field and what waits in the queue stay where they are. Whether it was sent; where it was not (the link is down) the Thread
    /// says so in a note and nothing is waited for. Where it was, the Thread waits for the answer (`Asked`), a second press is not sent while it does, and nothing is sent again by the window.
    pub(super) fn tell_to_compact(&mut self, word: &str, cx: &mut Context<Self>) -> bool {
        let sent = self.say_again(format!("/{word}"), Vec::new(), cx);
        if sent {
            self.compact.kept.asked = self.terminal.read(cx).chat().map(|log| Asked::of(log, widgets::now()));
            // The tray and the palette read it again now, and again when the wait is over: a Thread at rest draws nothing by itself.
            cx.notify();
            if !widgets::step_mode() {
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(ASKED_FOR + Duration::from_millis(50)).await;
                    this.update(cx, |_, cx| cx.notify()).ok();
                })
                .detach();
            }
        }
        sent
    }

    /// A press on the tray's `Compact context`, or on the card that offers it, made on what was drawn some time before: asked of the Thread as it is now, for the agent can have gone busy, ended, been
    /// changed or begun a compaction meanwhile. Only a press that is answered, and for the command that the button says (`drawn`), is sent; one that is not says why in one quiet line of the Thread, once,
    /// and nothing is sent. Whether it was sent.
    pub(super) fn press_compact(&mut self, drawn: &'static str, cx: &mut Context<Self>) -> bool {
        match self.compact_door(cx) {
            CompactDoor::Ready(word) if word == drawn => self.tell_to_compact(word, cx),
            met => {
                self.say_why_not(reason_of(met), cx);
                false
            }
        }
    }

    /// A press on the tray's `Context breakdown`, made on what was drawn some time before: it asks omp for `/context` where nothing stands in the way, and says why not where something does. Whether it
    /// was sent.
    pub(super) fn press_context_parts(&mut self, cx: &mut Context<Self>) -> bool {
        match self.compact_blocker(cx) {
            Some(blocker) => {
                self.say_why_not(blocker.reason(), cx);
                false
            }
            None => self.ask_context_parts(cx),
        }
    }

    /// The one quiet line that a press which was refused leaves in the Thread, in the table's words; not twice in a row, so that a press made again does not fill the Thread with it.
    fn say_why_not(&mut self, reason: Reason, cx: &mut Context<Self>) {
        self.quiet_once(reason.at(Spot::Note), cx);
        cx.notify();
    }

    /// The press that the palette makes for `Compact context`, made only where the tray's button would be answered. What it met: only `Ready` is a press that was made, and the other two are for the
    /// caller to say.
    pub(crate) fn compact_by_name(&mut self, cx: &mut Context<Self>) -> CompactDoor {
        let door = self.compact_door(cx);
        if let CompactDoor::Ready(word) = door {
            self.tell_to_compact(word, cx);
        }
        door
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{ChatLog, Command, Event};
    use crate::vendors::VendorId;

    /// A Thread of `agent`, up, that says it has the commands `says`: the facts that the window reads of it.
    fn thread_of(agent: VendorId, says: &[&str]) -> ChatLog {
        let mut log = ChatLog::default();
        log.apply(Event::Hello { who: agent.spec().display_name.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) });
        log.apply(Event::Commands { items: says.iter().map(|name| Command { name: (*name).into(), about: String::new(), hint: None }).collect() });
        log
    }

    /// The same Thread in each state that the row meets, with what the row is in it for an agent that compacts by `word` (none: it has no such command, whatever state it is in).
    fn states_of(agent: VendorId, says: &[&str], word: Option<&'static str>) -> Vec<(&'static str, CompactDoor, CompactDoor)> {
        let at_rest = thread_of(agent, says);
        let mut at_work = thread_of(agent, says);
        at_work.apply(Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() });
        at_work.apply(Event::Started);
        at_work.apply(Event::Working { doing: Some("thinking".into()), secs: 3 });
        let mut compacting = thread_of(agent, says);
        compacting.apply(Event::Started);
        compacting.apply(Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 1 });
        let mut starting = thread_of(agent, says);
        starting.ready = false;
        let answered = word.map_or(CompactDoor::Nothing, CompactDoor::Ready);
        // Mended to the new fact: a row that waits says what it waits for (`Blocker`), each state its own; it was one `Waits` for them all.
        let waits = |blocker| if word.is_some() { CompactDoor::Waits(blocker) } else { CompactDoor::Nothing };
        vec![
            ("at rest", door_of(&at_rest, false), answered),
            ("at work", door_of(&at_work, false), waits(Blocker::Responding)),
            ("compacting", door_of(&compacting, false), waits(Blocker::Compacting)),
            ("not up yet", door_of(&starting, false), waits(Blocker::NotConnected)),
            ("not up yet but its program is being started again", door_of(&starting, true), answered),
        ]
    }

    #[test]
    fn each_agent_and_state_has_the_row_the_tray_has_the_button_for() {
        // The five that compact when they are told it say `compact` whatever they list; Hermes Agent has only `/compress`; Grok, Antigravity and Devin list `compact`; the others have neither.
        let table: [(VendorId, &[&str], Option<&'static str>); 15] = [
            (VendorId::Claude, &[], Some("compact")),
            (VendorId::Codex, &[], Some("compact")),
            (VendorId::Omp, &[], Some("compact")),
            (VendorId::Pi, &[], Some("compact")),
            (VendorId::OpenCode, &[], Some("compact")),
            (VendorId::Hermes, &["compress"], Some("compress")),
            (VendorId::Grok, &["compact"], Some("compact")),
            (VendorId::Antigravity, &["compact"], Some("compact")),
            (VendorId::Devin, &["compact"], Some("compact")),
            (VendorId::Hermes, &["help", "model"], None),
            (VendorId::Gemini, &[], None),
            (VendorId::Droid, &[], None),
            (VendorId::Dsh, &[], None),
            (VendorId::Cursor, &[], None),
            (VendorId::Grok, &[], None),
        ];
        for (agent, says, word) in table {
            for (state, door, wanted) in states_of(agent, says, word) {
                assert_eq!(door, wanted, "{} saying {says:?}, {state}", agent.spec().display_name);
            }
        }
    }

    #[test]
    fn the_row_is_the_tray_button_and_a_press_that_is_answered_is_the_one_that_the_tray_makes() {
        let log = thread_of(VendorId::Hermes, &["compress"]);
        assert_eq!(door_of(&log, false), CompactDoor::Ready("compress"), "the word of the agent, as the tray's button says and presses it");
        assert_eq!(blocker_of(&log, false), None);
        let mut waiting = thread_of(VendorId::Hermes, &["compress"]);
        waiting.over = true;
        assert_eq!(blocker_of(&waiting, true), Some(Blocker::Ended), "a program that ended is not asked, restarting or not");
        // Mended to the new fact: the wait says that the session ended.
        assert_eq!(door_of(&waiting, false), CompactDoor::Waits(Blocker::Ended));
    }

    /// The Thread of an agent that compacts, in each of the four ways that a press of its tray cannot be answered: a turn at work, a program that ended, an agent that is not up, and one that is
    /// compacting already. What the log says of each is told apart; what the door says of it is the question of the tests below.
    fn kept_from_a_press() -> [(&'static str, ChatLog); 4] {
        let mut at_work = thread_of(VendorId::Claude, &[]);
        at_work.apply(Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() });
        at_work.apply(Event::Started);
        at_work.apply(Event::Working { doing: Some("thinking".into()), secs: 3 });
        let mut ended = thread_of(VendorId::Claude, &[]);
        ended.over = true;
        let mut not_up = thread_of(VendorId::Claude, &[]);
        not_up.ready = false;
        let mut compacting = thread_of(VendorId::Claude, &[]);
        compacting.apply(Event::Started);
        compacting.apply(Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 1 });
        [("at work", at_work), ("ended", ended), ("not up", not_up), ("compacting", compacting)]
    }

    #[test]
    fn the_four_ways_that_a_press_is_not_answered_are_four_things_in_the_log() {
        let [(_, at_work), (_, ended), (_, not_up), (_, compacting)] = kept_from_a_press();
        assert!(at_work.working.is_some() && !at_work.over && at_work.ready && !cursor::is_compacting(&at_work));
        assert!(ended.over && ended.working.is_none());
        assert!(!not_up.ready && !not_up.over && not_up.working.is_none());
        assert!(cursor::is_compacting(&compacting) && !compacting.over && compacting.ready);
        for (state, log) in kept_from_a_press() {
            assert!(blocker_of(&log, false).is_some(), "{state}: nothing is answered");
        }
    }

    #[test]
    fn each_way_that_a_press_is_not_answered_is_told_apart_and_has_a_sentence_of_its_own() {
        // Mended to the new fact: an agent that ended, one that is not up, one at work and one that is compacting each have a blocker of their own, and the tray's button and the palette's row say it; it
        // was one `Waits` for all of them, and the tray's `Waits until the agent is done` whatever it waited for.
        let [(_, at_work), (_, ended), (_, not_up), (_, compacting)] = kept_from_a_press();
        let mut sentences = Vec::new();
        for (state, log, blocker) in [("at work", &at_work, Blocker::Responding), ("ended", &ended, Blocker::Ended), ("not up", &not_up, Blocker::NotConnected), ("compacting", &compacting, Blocker::Compacting)] {
            assert_eq!(blocker_of(log, false), Some(blocker), "{state}");
            assert_eq!(door_of(log, false), CompactDoor::Waits(blocker), "{state}");
            assert_eq!(cursor::parts_of(true, Some(blocker)), cursor::Parts::Row { wait: Some(blocker) }, "{state}");
            let row = if blocker == Blocker::Compacting { cursor::Compact::Busy } else { cursor::Compact::Row { wait: Some(blocker), word: "compact" } };
            assert_eq!(cursor::compact_of(Some("compact"), Some(blocker)), row, "{state}");
            sentences.push(blocker.reason().at(Spot::Tray));
        }
        let mut distinct = sentences.clone();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), 4, "each of the four says its own thing: {sentences:?}");
    }

    #[test]
    fn a_program_that_is_being_started_again_is_asked_and_one_that_ended_is_not() {
        let [_, (_, ended), (_, not_up), _] = kept_from_a_press();
        assert_eq!(blocker_of(&not_up, true), None, "the pane asked its program to start again: the press is taken by the one that comes up");
        assert_eq!(door_of(&not_up, true), CompactDoor::Ready("compact"));
        assert_eq!(blocker_of(&ended, true), Some(Blocker::Ended), "an ended session is not asked, restarting or not");
        assert_eq!(door_of(&ended, true), CompactDoor::Waits(Blocker::Ended));
    }

    #[test]
    fn a_compaction_that_the_agent_is_at_is_the_one_blocker_even_though_it_is_work_too() {
        let [_, _, _, (_, compacting)] = kept_from_a_press();
        assert!(compacting.working.is_some(), "the agent says it is at work");
        assert_eq!(blocker_of(&compacting, false), Some(Blocker::Compacting), "and what it is at is said, and not only that it is at work");
        let mut ended = thread_of(VendorId::Claude, &[]);
        ended.over = true;
        ended.apply(Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 1 });
        assert_eq!(blocker_of(&ended, false), Some(Blocker::Ended), "a session that ended is not at anything");
    }

    #[test]
    fn a_press_that_was_sent_waits_until_the_agent_says_something_and_is_let_go_after_ten_seconds() {
        let at = Instant::now();
        let log = thread_of(VendorId::Claude, &[]);
        let asked = Asked::of(&log, at);
        assert!(asked.waits(&log, at), "just sent");
        assert!(asked.waits(&log, at + ASKED_FOR - Duration::from_millis(1)));
        assert!(!asked.waits(&log, at + ASKED_FOR), "past the wait the press is let go, and nothing is sent again by the window");

        let mut said = thread_of(VendorId::Claude, &[]);
        let asked = Asked::of(&said, at);
        said.apply(Event::Said { text: "Compacted.".into(), fresh: true });
        assert!(!asked.waits(&said, at), "the agent said something");

        let mut begun = thread_of(VendorId::Claude, &[]);
        let asked = Asked::of(&begun, at);
        begun.apply(Event::Started);
        begun.apply(Event::Working { doing: Some("Compacting context\u{2026}".into()), secs: 0 });
        assert!(!asked.waits(&begun, at), "a turn began: the log says what it is");

        let mut failed = thread_of(VendorId::Claude, &[]);
        let asked = Asked::of(&failed, at);
        failed.say_here("The agent could not compact");
        assert!(!asked.waits(&failed, at), "a red note after the press is the refusal");

        let mut quiet = thread_of(VendorId::Claude, &[]);
        let asked = Asked::of(&quiet, at);
        quiet.say_plainly("The agent is at work: try again once it is done");
        assert!(asked.waits(&quiet, at), "a quiet line of the window's own is no answer");

        let mut ended = thread_of(VendorId::Claude, &[]);
        let asked = Asked::of(&ended, at);
        ended.over = true;
        assert!(!asked.waits(&ended, at), "the session ended");

        let mut other = thread_of(VendorId::Claude, &[]);
        let asked = Asked::of(&other, at);
        other.apply(Event::Hello { who: VendorId::Claude.spec().display_name.into(), cwd: "/w".into(), ready: true, session: Some("s2".into()) });
        assert!(!asked.waits(&other, at), "another session is another context");
    }
}
