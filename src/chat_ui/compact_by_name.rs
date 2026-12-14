//! `Compact context` by name. The tray that the context ring opens has the one button that sums a Thread's context up (`/compact`, or `/compress` for an agent that has only that); a person whose
//! bar has no room for the ring (`calm::RING_FROM` keeps it out of a narrow one) or who does not know where it is had no door to type the word at. The palette asks the tray's own question
//! (`cursor::compact_of`, with the same `ready` that the bar draws the ring with) and makes the tray's own press (`tell_to_compact`, which the card that offers to compact a quiet Thread presses as
//! well), so that the doors cannot disagree about whether there is anything to press.

use super::*;
use crate::chat_offer::Talk;

/// What a press of the palette's `Compact context` meets in a Thread now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CompactDoor {
    /// The agent has no command that it compacts by, or there is no agent to tell: the tray draws no button, and the palette lists no row.
    Nothing,
    /// The agent has one and it cannot be answered now: it is not up, something is at work in the Thread, or it is compacting already. The tray draws its button off (or `Compacting…`), and the
    /// palette's row is quiet, with the reason under it.
    Waits,
    /// A press is answered: the agent is told `/word`, which is `compact`, or `compress` for an agent that has only that.
    Ready(&'static str),
}

/// Whether pressing a button of the ring's tray is answered now: the agent is up, as the chips of the bar read it (`restarting` is a Thread that asked its program to start again), and nothing is at
/// work in the Thread. The bar draws the ring with this, and the palette lists `Compact context` by it.
pub(super) fn answers_now(log: &chat::ChatLog, restarting: bool) -> bool {
    (log.ready || restarting) && !log.over && log.working.is_none()
}

/// The question that the tray asks of an agent and a Thread, for a log: the name the agent compacts by (`Talk::compact_word`), whether a press is answered now, and whether it compacts already.
pub(super) fn door_of(log: &chat::ChatLog, restarting: bool) -> CompactDoor {
    let word = Talk::of(log, true).compact_word();
    match cursor::compact_of(word, answers_now(log, restarting), cursor::is_compacting(log)) {
        cursor::Compact::No => CompactDoor::Nothing,
        // An agent with no such command that compacts by itself: the tray says `Compacting…`, and there is nothing to ask of it.
        cursor::Compact::Busy if word.is_none() => CompactDoor::Nothing,
        cursor::Compact::Busy | cursor::Compact::Row { ready: false, .. } => CompactDoor::Waits,
        cursor::Compact::Row { ready: true, word } => CompactDoor::Ready(word),
    }
}

impl ChatView {
    /// Whether a press on the tray's buttons is answered now: what the bar draws the ring with (`render`).
    pub(super) fn tray_answers(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| answers_now(log, self.restarting))
    }

    /// What a press of `Compact context` would meet in this Thread now: the one question that the row of the palette asks, which is the tray's own.
    pub(crate) fn compact_door(&self, cx: &App) -> CompactDoor {
        self.terminal.read(cx).chat().map_or(CompactDoor::Nothing, |log| door_of(log, self.restarting))
    }

    /// The agent is told `/word`, as any words of the person's are: the one press that the tray's button, the card that offers to compact a quiet Thread and the palette's row make. Whether it
    /// was sent; where it was not (the link is down) the Thread says so in a note.
    pub(super) fn tell_to_compact(&mut self, word: &str, cx: &mut Context<Self>) -> bool {
        self.say_again(format!("/{word}"), Vec::new(), cx)
    }

    /// The press that the palette makes for `Compact context`, made only where the tray's button would be answered. What it met: only `Ready` is a press that was made, and the other two are
    /// for the caller to say.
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
        let held = if word.is_some() { CompactDoor::Waits } else { CompactDoor::Nothing };
        vec![
            ("at rest", door_of(&at_rest, false), answered),
            ("at work", door_of(&at_work, false), held),
            ("compacting", door_of(&compacting, false), held),
            ("not up yet", door_of(&starting, false), held),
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
        assert!(answers_now(&log, false));
        let mut waiting = thread_of(VendorId::Hermes, &["compress"]);
        waiting.over = true;
        assert!(!answers_now(&waiting, true), "a program that ended is not asked, restarting or not");
        assert_eq!(door_of(&waiting, false), CompactDoor::Waits);
    }
}
