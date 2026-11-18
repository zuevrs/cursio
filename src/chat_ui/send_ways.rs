//! What the two send keys of a Thread's field do while the agent works, and what the send button says of them (`build138_thread_send_models`, t1).
//!
//! A message that is written while a turn is at work waits for the turn to end: that is what Return and a press on the button do, and the message
//! stands in the strip over the field. Command and Return is the other way, where the agent has one: it sends the message INTO the turn at once, as
//! `Send now` on a message that waits does (`Engine::send_now`: the agent is asked to take it in, and a steer that is not answered in 10 seconds
//! goes back to the strip with a note). Where the agent cannot take a message into a turn, Command and Return does what Return does and the tip of
//! the button says so, so that no key of the field does nothing. With no turn at work nothing is changed: both keys send, and the tip is the one it
//! always had.
//!
//! This file is the rule as plain data. `ChatView::send_with` (`view_draft.rs`) does it, `render.rs` draws the tip, and the `chat` step of a script
//! reads `ChatView::send_describe`.

use super::*;
use crate::keymap::live::chord_or;

/// What a press of a send key does with the words that are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SendAs {
    /// No turn is at work: the message goes to the agent at once.
    Send,
    /// A turn is at work: the message waits in the strip until it ends.
    Queue,
    /// A turn is at work and the agent takes the message into it.
    Steer,
}

impl SendAs {
    /// The word of the key's row in the tip, and the name of the button to a screen reader.
    pub(super) fn word(self) -> &'static str {
        match self {
            SendAs::Send => "Send",
            SendAs::Queue => "Queue",
            SendAs::Steer => "Steer",
        }
    }
}

/// Which of the two keys a press was: Return and the button, or Command and Return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SendKey {
    Plain,
    Command,
}

/// What decides what the two keys do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SendFacts {
    /// A turn is at work.
    pub(super) working: bool,
    /// The turn is being stopped: a message is not taken into a turn that ends.
    pub(super) stopping: bool,
    /// A question of the agent waits for the person: a message lets it go first (`ask_gives_way`) and the turn is not in the state of one that
    /// takes a message in, so both keys do what Return does.
    pub(super) asked: bool,
    /// The agent takes a message into a turn that is at work (`ChatLog::send_now_tip` has no word against it): Codex and omp by what their cards say,
    /// Claude Code where its adapter said so in `initialize`.
    pub(super) steers: bool,
    /// The agent takes the whole of a message into the turn, files with it (`ChatLog::takes_in_turn`, which only an adapter that said so has). Codex's
    /// `turn/steer` and omp's follow-up carry words and nothing else, so for a message with files the engine would stop the turn to send it, and a key
    /// that says Steer must never do that.
    pub(super) takes_files: bool,
    /// The message that is written has files with it.
    pub(super) files: bool,
}

impl SendFacts {
    /// The facts of a Thread whose agent is asked: `files` is whether the message has any, `stopping` whether a stop is on its way.
    pub(super) fn of(log: &chat::ChatLog, files: bool, stopping: bool) -> SendFacts {
        SendFacts {
            working: log.working.is_some(),
            stopping,
            asked: log.asked().is_some(),
            steers: log.send_now_tip().is_none(),
            takes_files: log.takes_in_turn,
            files,
        }
    }

    /// Whether Command and Return may take the message into the turn: the agent does it, the turn is neither ending nor waiting for an answer, and the
    /// message is of a kind that the agent takes in.
    pub(super) fn may_steer(self) -> bool {
        self.steers && !self.stopping && !self.asked && (!self.files || self.takes_files)
    }
}

/// What each key does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ways {
    /// Return, and a press on the button.
    pub(super) plain: SendAs,
    /// Command and Return.
    pub(super) command: SendAs,
}

impl Ways {
    /// What a press of `key` does.
    pub(super) fn of_key(self, key: SendKey) -> SendAs {
        match key {
            SendKey::Plain => self.plain,
            SendKey::Command => self.command,
        }
    }
}

/// What the keys do: with no turn at work both send; while one is, Return queues and Command and Return steers where it may and queues where it
/// may not.
pub(super) fn ways(facts: SendFacts) -> Ways {
    if !facts.working {
        return Ways { plain: SendAs::Send, command: SendAs::Send };
    }
    Ways { plain: SendAs::Queue, command: if facts.may_steer() { SendAs::Steer } else { SendAs::Queue } }
}

/// The line under the rows of the tip where Command and Return queues as Return does and the person may wonder why: the agent has no way to take a
/// message into a turn, or has none for files. None where the reason is plain (a turn that is being stopped, a question that waits) or where there
/// is no wonder.
pub(super) fn why_it_waits(facts: SendFacts) -> Option<&'static str> {
    if !facts.working || facts.stopping || facts.asked || facts.may_steer() {
        return None;
    }
    Some(if facts.steers { FILES_WAIT } else { TURN_END_ONLY })
}

/// For an agent that has no way to take a message into a turn.
pub(super) const TURN_END_ONLY: &str = "This agent takes it only when its turn ends";
/// For an agent that takes words into a turn and not files (Codex, omp).
pub(super) const FILES_WAIT: &str = "Files wait for the turn to end";

/// The keys of the tip, as the system says them: a Mac's glyphs, and on a PC the chord that the field takes there (`keymap::live::chord_or`). The field reads Return, Command and
/// Return (the library's secondary key: Control on a PC) and Shift and Return.
pub(super) fn return_key() -> &'static str {
    chord_or("\u{21a9}", "enter")
}

fn command_return() -> &'static str {
    chord_or("\u{2318}\u{21a9}", "ctrl-enter")
}

pub(super) fn shift_return() -> &'static str {
    chord_or("\u{21e7}\u{21a9}", "shift-enter")
}

/// What the tip of the button says: a row for each key, the first the key that the button itself is, and the line under them where there is one.
pub(super) struct Tip {
    pub(super) rows: Vec<(&'static str, Option<String>)>,
    pub(super) hint: Option<&'static str>,
}

/// The tip of the button for these facts. With no turn at work it is what it has always been (`Send` on Return, `New line` on Shift and Return).
pub(super) fn tip(facts: SendFacts) -> Tip {
    let ways = ways(facts);
    let mut rows = vec![(ways.plain.word(), Some(return_key().to_string()))];
    if ways.plain != SendAs::Send {
        rows.push((ways.command.word(), Some(command_return().to_string())));
    }
    rows.push(("New line", Some(shift_return().to_string())));
    Tip { rows, hint: why_it_waits(facts) }
}

impl ChatView {
    /// The facts of the field as it is now.
    pub(super) fn send_facts(&self, cx: &App) -> SendFacts {
        let files = !self.files.is_empty();
        let stopping = self.stopping(cx);
        match self.terminal.read(cx).chat() {
            Some(log) => SendFacts::of(log, files, stopping),
            None => SendFacts { working: false, stopping, asked: false, steers: false, takes_files: false, files },
        }
    }

    /// What the two keys do while a turn is at work, in a line, for the `chat` step of a script (`Return Queue, Command-Return Steer`); none while no
    /// turn is at work, where both send.
    pub fn send_describe(&self, cx: &App) -> Option<String> {
        let facts = self.send_facts(cx);
        let ways = ways(facts);
        (ways.plain != SendAs::Send).then(|| {
            let mut line = format!("Return {}, Command-Return {}", ways.plain.word(), ways.command.word());
            if let Some(why) = why_it_waits(facts) {
                line.push_str(&format!(" ({why})"));
            }
            line
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn at work, an agent that steers the words of a message, and a message of words alone.
    const STEERS: SendFacts = SendFacts { working: true, stopping: false, asked: false, steers: true, takes_files: false, files: false };

    #[test]
    fn with_no_turn_at_work_both_keys_send() {
        for steers in [false, true] {
            let facts = SendFacts { working: false, steers, ..STEERS };
            assert_eq!(ways(facts), Ways { plain: SendAs::Send, command: SendAs::Send }, "nothing changes when the agent is idle (steers {steers})");
        }
    }

    #[test]
    fn at_work_return_queues_and_command_return_steers_where_the_agent_takes_a_message_in() {
        assert_eq!(ways(STEERS), Ways { plain: SendAs::Queue, command: SendAs::Steer });
    }

    #[test]
    fn at_work_an_agent_that_cannot_steer_gets_the_same_of_both_keys() {
        let facts = SendFacts { steers: false, ..STEERS };
        assert_eq!(ways(facts), Ways { plain: SendAs::Queue, command: SendAs::Queue }, "no key of the field does nothing: it queues, as Return does");
    }

    #[test]
    fn files_are_steered_only_by_an_agent_that_takes_them_into_a_turn() {
        let codex = SendFacts { files: true, ..STEERS };
        assert_eq!(ways(codex).command, SendAs::Queue, "Codex and omp take words into a turn, and the engine would stop the turn for files");
        let claude = SendFacts { files: true, takes_files: true, ..STEERS };
        assert_eq!(ways(claude).command, SendAs::Steer, "Claude Code's steering request carries the whole message");
    }

    #[test]
    fn a_turn_that_is_being_stopped_is_not_steered_into() {
        assert_eq!(ways(SendFacts { stopping: true, ..STEERS }).command, SendAs::Queue);
    }

    #[test]
    fn a_question_that_waits_is_let_go_by_either_key_and_neither_steers() {
        let facts = SendFacts { asked: true, ..STEERS };
        assert_eq!(ways(facts), Ways { plain: SendAs::Queue, command: SendAs::Queue });
        assert_eq!(tip(facts).hint, None, "the card says what waits");
    }

    #[test]
    fn a_press_does_what_its_key_does() {
        let steers = ways(STEERS);
        assert_eq!(steers.of_key(SendKey::Plain), SendAs::Queue);
        assert_eq!(steers.of_key(SendKey::Command), SendAs::Steer);
    }

    #[test]
    fn the_words_of_the_three_ways() {
        assert_eq!((SendAs::Send.word(), SendAs::Queue.word(), SendAs::Steer.word()), ("Send", "Queue", "Steer"));
    }

    /// The rows of the tip as one string each: the words, a space and the caps.
    fn rows_of(facts: SendFacts) -> Vec<String> {
        tip(facts).rows.iter().map(|(words, key)| format!("{words} {}", key.as_deref().unwrap_or(""))).collect()
    }

    #[test]
    fn the_tip_of_an_idle_thread_is_the_one_it_always_had() {
        let idle = SendFacts { working: false, ..STEERS };
        assert_eq!(rows_of(idle), ["Send \u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(tip(idle).hint, None);
    }

    #[test]
    fn the_tip_of_a_thread_at_work_names_what_each_key_does() {
        assert_eq!(rows_of(STEERS), ["Queue \u{21a9}", "Steer \u{2318}\u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(tip(STEERS).hint, None, "where it steers there is nothing to explain");
    }

    #[test]
    fn the_tip_of_an_agent_that_cannot_steer_says_so_and_why() {
        let facts = SendFacts { steers: false, ..STEERS };
        assert_eq!(rows_of(facts), ["Queue \u{21a9}", "Queue \u{2318}\u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(tip(facts).hint, Some(TURN_END_ONLY));
    }

    #[test]
    fn the_tip_of_a_message_with_files_to_codex_says_that_files_wait() {
        let facts = SendFacts { files: true, ..STEERS };
        assert_eq!(rows_of(facts)[1], "Queue \u{2318}\u{21a9}");
        assert_eq!(tip(facts).hint, Some(FILES_WAIT));
    }

    #[test]
    fn a_turn_that_is_ending_needs_no_word_of_why_the_message_waits() {
        let facts = SendFacts { stopping: true, ..STEERS };
        assert_eq!(rows_of(facts)[1], "Queue \u{2318}\u{21a9}");
        assert_eq!(tip(facts).hint, None);
    }

    #[test]
    fn the_words_of_the_tip_are_plain_and_short() {
        for words in [TURN_END_ONLY, FILES_WAIT] {
            assert!(words.chars().count() <= 44, "a tip is one line: {words}");
            assert!(!words.contains('!') && words.is_ascii(), "{words}");
        }
    }
}
