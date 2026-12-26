//! What the two send keys of a Thread's field do while the agent works, and what the send button says of them (`build138_thread_send_models`, t1).
//!
//! A message that is written while a turn is at work waits for the turn to end: that is what Return and a press on the button do, and the message
//! stands in the strip over the field. Command and Return is the other way, where the agent has one: it sends the message INTO the turn at once, as
//! `Send now` on a message that waits does (`Engine::send_now`: the agent is asked to take it in, and a steer that is not answered in 10 seconds
//! goes back to the strip with a note). Where the agent cannot take a message into a turn, Command and Return does what Return does and the tip of
//! the button says so, so that no key of the field does nothing. With no turn at work nothing is changed: both keys send, and the tip is the one it
//! always had.
//!
//! Two rows of the settings move this (`send_with`, `send_while_working`): which key sends (Return, or Command and Return, with Return then a new line as Shift and
//! Return is) and what the key that sends does while the agent works (queue, or steer where the agent takes a message into a turn). The way it was is what an empty
//! file says, so nothing changes until a person picks.
//!
//! This file is the rule as plain data. `ChatView::send_with` (`view_draft.rs`) does it, `render.rs` draws the tip, and the `chat` step of a script
//! reads `ChatView::send_describe`.

use super::*;
use crate::config::{QueueSendNow, SendWhileWorking, SendWith};
use crate::keymap::live::chord_or;

/// What a press of `Send now` on a message that waits says to the program, for the choice `queue_send_now`: `interrupt` asks it to stop the turn and send the message first,
/// whichever agent it is; `steer` leaves it to the agent's own way (the message goes into the turn where the agent takes one in, and the turn is stopped where it does not).
pub(super) fn queue_send_input(way: QueueSendNow, at: usize, text: String) -> chat::Input {
    match way {
        QueueSendNow::Interrupt => chat::Input::SendNowStopping { at, text },
        QueueSendNow::Steer => chat::Input::SendNow { at, text },
    }
}

/// The tip of the `Send now` button of a line of the queue, which is also what decides its word (no tip: the line says `Steer`). Where the turn is stopped, which is every agent's way
/// under `interrupt`, it is the honest line that the message starts as a new turn; under `steer` it is what the agent's own way says (`ChatLog::send_now_tip`: none where the agent
/// takes the message into the turn that is at work).
pub(super) fn queue_send_tip(way: QueueSendNow, agents_own: Option<&'static str>) -> Option<&'static str> {
    match way {
        QueueSendNow::Interrupt => Some(crate::vendors::SEND_NOW_NEW_TURN_TIP),
        QueueSendNow::Steer => agents_own,
    }
}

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
            SendAs::Send => tr!("Send"),
            SendAs::Queue => tr!("Queue"),
            SendAs::Steer => tr!("Steer"),
        }
    }
}

/// Which of the two keys a press was: Return and the button, or Command and Return.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SendKey {
    Plain,
    Command,
}

/// What the person chose for the keys of the field: which key sends (`Config::send_with`), and what that key does while the agent works
/// (`Config::send_while_working`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) with: SendWith,
    pub(super) at_work: SendWhileWorking,
}

impl Choice {
    /// The keys as they were before the choice: Return sends, and it queues while the agent works.
    #[cfg(test)]
    pub(super) const TODAY: Choice = Choice { with: SendWith::Return, at_work: SendWhileWorking::Queue };

    /// What the config says.
    pub(super) fn of(config: &crate::config::Config) -> Choice {
        Choice { with: config.send_with(), at_work: config.send_while_working() }
    }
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
    /// The agent takes a message into a turn that is at work (`ChatLog::steering`): Codex and omp by what their cards say, Claude Code where its adapter said so in
    /// `initialize`; not where the agent refused it in this run.
    pub(super) steers: bool,
    /// The agent takes the whole of a message into the turn, files with it (the second of `ChatLog::steering`, which only an adapter that said so has). Codex's
    /// `turn/steer` and omp's follow-up carry words and nothing else, so for a message with files the engine would stop the turn to send it, and a key
    /// that says Steer must never do that.
    pub(super) takes_files: bool,
    /// The message that is written has files with it.
    pub(super) files: bool,
    /// The message that is written begins with `/` and no command of the window's own takes it (`ChatView::agent_command`): it is a command of the agent's screen, which the agent runs
    /// as its next prompt and does not run where it is put into the turn that is at work as words. It waits for the end of the turn, whatever key sends it.
    pub(super) slash: bool,
    /// What the person chose for the keys.
    pub(super) choice: Choice,
}

impl SendFacts {
    /// The facts of a Thread whose agent is asked: `files` is whether the message has any, `stopping` whether a stop is on its way.
    pub(super) fn of(log: &chat::ChatLog, files: bool, stopping: bool, choice: Choice) -> SendFacts {
        // What the agent takes into a turn, as the view of its session has it (`vendors::session_actions`): said in this run, or recorded by its card, and not refused in this run.
        let (words, whole) = log.steering();
        SendFacts {
            working: log.working.is_some(),
            stopping,
            asked: log.asked().is_some(),
            steers: words.confirmed_in_principle(),
            takes_files: whole.confirmed_in_principle(),
            files,
            // What is written is not known here: the field says it (`ChatView::send_facts`).
            slash: false,
            choice,
        }
    }

    /// Whether Command and Return may take the message into the turn: the agent does it, the turn is neither ending nor waiting for an answer, and the
    /// message is of a kind that the agent takes in (not a command of the agent's screen, and files only where the agent takes them).
    pub(super) fn may_steer(self) -> bool {
        self.steers && !self.stopping && !self.asked && !self.slash && (!self.files || self.takes_files)
    }
}

/// What each key does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ways {
    /// Return, and a press on the button. Where Command and Return is the key that sends, Return writes a line and sends nothing, so this is what the button does, which
    /// is what the key that sends does.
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

/// What the keys do: with no turn at work both send. While one is, the key that sends does what the person chose (queue, or steer where the agent may be
/// steered) and the other key does the other of the two; an agent that may not be steered queues with both. As it was before the choice: Return queues and Command
/// and Return steers where it may and queues where it may not. Where Command and Return is the key that sends there is no other key (Return writes a line).
pub(super) fn ways(facts: SendFacts) -> Ways {
    if !facts.working {
        return Ways { plain: SendAs::Send, command: SendAs::Send };
    }
    let (main, other) = match (facts.may_steer(), facts.choice.at_work) {
        (true, SendWhileWorking::Steer) => (SendAs::Steer, SendAs::Queue),
        (true, SendWhileWorking::Queue) => (SendAs::Queue, SendAs::Steer),
        (false, _) => (SendAs::Queue, SendAs::Queue),
    };
    match facts.choice.with {
        SendWith::Return => Ways { plain: main, command: other },
        SendWith::CommandReturn => Ways { plain: main, command: main },
    }
}

/// The line under the rows of the tip where Command and Return queues as Return does and the person may wonder why: the agent has no way to take a
/// message into a turn, or has none for files, or the message is a command of the agent's screen (`/compact`). None where the reason is plain (a turn that
/// is being stopped, a question that waits) or where there is no wonder.
pub(super) fn why_it_waits(facts: SendFacts) -> Option<&'static str> {
    if !facts.working || facts.stopping || facts.asked || facts.may_steer() {
        return None;
    }
    // Where Command and Return is the one key that sends and it was asked to queue, nothing was asked that the agent cannot do.
    if facts.choice.with == SendWith::CommandReturn && facts.choice.at_work == SendWhileWorking::Queue {
        return None;
    }
    Some(if !facts.steers {
        tr!(TURN_END_ONLY)
    } else if facts.slash {
        tr!(SLASH_WAITS)
    } else {
        tr!(FILES_WAIT)
    })
}

/// For an agent that has no way to take a message into a turn.
pub(super) const TURN_END_ONLY: &str = tr_const!("This agent takes it only when its turn ends");
/// For an agent that takes words into a turn and not files (Codex, omp).
pub(super) const FILES_WAIT: &str = tr_const!("Files wait for the turn to end");
/// For a message that is a command of the agent's screen (`/compact`): the agent runs it as a prompt, so it waits for the turn to end.
pub(super) const SLASH_WAITS: &str = tr_const!("A / command waits for the turn to end");

/// The keys of the tip, as the system says them: a Mac's glyphs, and on a PC the chord that the field takes there (`keymap::live::chord_or`). The field reads Return, Command and
/// Return (the library's secondary key: Control on a PC) and Shift and Return.
pub(super) fn return_key() -> &'static str {
    chord_or("\u{21a9}", "enter")
}

fn command_return() -> &'static str {
    chord_or("\u{2318}\u{21a9}", "ctrl-enter")
}

/// The key that sends where it is Command and Return, in words: for the line that the empty field says (`Tell it what to change, or press Command-Enter to implement`).
pub(super) fn command_return_words() -> &'static str {
    chord_or(tr!("Command-Enter"), "ctrl-enter")
}

pub(super) fn shift_return() -> &'static str {
    chord_or("\u{21e7}\u{21a9}", "shift-enter")
}

/// The key that sends, as the word that a tip says under the arrow of a small field (the cards of a side question): `Return` on a Mac, and on a PC `Enter`, the name that its
/// keyboard has for the key.
pub(super) fn return_words() -> &'static str {
    chord_or(tr!("Return"), "enter")
}

/// What the tip of the button says: a row for each key, the first the key that the button itself is, and the line under them where there is one.
pub(super) struct Tip {
    pub(super) rows: Vec<(&'static str, Option<String>)>,
    pub(super) hint: Option<&'static str>,
}

/// The word of the row of the tip that writes a line.
const NEW_LINE: &str = tr_const!("New line");

/// The rows of the tip of a send button that has nothing at work to say: `Send` on the key that sends and `New line` on the one that writes a line (Shift and Return, and
/// Return where Command and Return is the key that sends). Only the tests read it: the tip builds its own rows in `tip`.
#[cfg(test)]
pub(super) fn idle_rows(with: SendWith) -> Vec<(&'static str, Option<String>)> {
    let send = SendAs::Send.word();
    match with {
        SendWith::Return => vec![(send, Some(return_key().to_string())), (tr!(NEW_LINE), Some(shift_return().to_string()))],
        SendWith::CommandReturn => vec![(send, Some(command_return().to_string())), (tr!(NEW_LINE), Some(return_key().to_string()))],
    }
}

/// The tip of the button for these facts. With no turn at work it is what it has always been (`Send` on Return, `New line` on Shift and Return).
pub(super) fn tip(facts: SendFacts) -> Tip {
    let ways = ways(facts);
    let rows = match facts.choice.with {
        SendWith::Return => {
            let mut rows = vec![(ways.plain.word(), Some(return_key().to_string()))];
            if ways.plain != SendAs::Send {
                rows.push((ways.command.word(), Some(command_return().to_string())));
            }
            rows.push((tr!(NEW_LINE), Some(shift_return().to_string())));
            rows
        }
        SendWith::CommandReturn => vec![(ways.command.word(), Some(command_return().to_string())), (tr!(NEW_LINE), Some(return_key().to_string()))],
    };
    Tip { rows, hint: why_it_waits(facts) }
}

impl ChatView {
    /// The facts of the field as it is now.
    pub(super) fn send_facts(&self, cx: &App) -> SendFacts {
        let files = !self.files.is_empty();
        let stopping = self.stopping(cx);
        let choice = self.send_choice;
        let facts = match self.terminal.read(cx).chat() {
            Some(log) => SendFacts { slash: self.agent_command(cx), ..SendFacts::of(log, files, stopping, choice) },
            None => SendFacts { working: false, stopping, asked: false, steers: false, takes_files: false, files, slash: false, choice },
        };
        // With the caret in a block of code Return is a line, so the keys are read for the one that sends (`view_code::for_code`): the tip says it and the keys do it.
        if self.code.here() { super::view_code::for_code(facts) } else { facts }
    }

    /// What the person chose for the keys, as this Thread has it.
    pub(super) fn send_choice(&self) -> Choice {
        self.send_choice
    }

    /// The two rows of the settings about the keys of the field, as a Thread that is open takes them up (`Config::send_with`, `Config::send_while_working`): the tip of the
    /// button and the words of the field say the new keys in the next frame, and a press does what they say, with no restart.
    pub fn set_send_keys(&mut self, with: SendWith, at_work: SendWhileWorking, cx: &mut Context<Self>) {
        let wanted = Choice { with, at_work };
        if wanted == self.send_choice {
            return;
        }
        self.send_choice = wanted;
        cx.notify();
    }

    /// What `Send now` on a message that waits does, as the settings say it (`Config::queue_send_now`): a Thread that is open takes it up at once, with no restart. The word and the tip
    /// of the button follow it in the next frame (`queue_send_tip`).
    pub fn set_queue_send(&mut self, way: QueueSendNow, cx: &mut Context<Self>) {
        if way == self.queue_send {
            return;
        }
        self.queue_send = way;
        cx.notify();
    }

    /// A press of Return (`Plain`) or of Command and Return (`Command`) in a field that sends on Return. Where Command and Return is the key that sends, Return writes another
    /// line as Shift and Return does: the library's field sends on Return and writes no line, so the line is written here, in place of what is selected as a letter would be.
    pub(super) fn entered(&mut self, key: SendKey, window: &mut Window, cx: &mut Context<Self>) {
        if key == SendKey::Plain && (self.send_choice.with == SendWith::CommandReturn || self.code.here()) {
            self.composer.update(cx, |input, cx| input.replace("\n", window, cx));
            return;
        }
        if !self.offer_new_chat(cx) {
            self.send_with(key, window, cx);
        }
    }

    /// What the two keys do while a turn is at work, in a line, for the `chat` step of a script (`Return Queue, Command-Return Steer`); none while no
    /// turn is at work, where both send (and Return is the key that sends).
    pub fn send_describe(&self, cx: &App) -> Option<String> {
        let facts = self.send_facts(cx);
        let ways = ways(facts);
        // Where Command and Return is the key that sends there is something to say with the agent idle: Return is a line.
        (ways.plain != SendAs::Send || facts.choice.with == SendWith::CommandReturn).then(|| {
            // Where Command and Return is the key that sends, Return is a line, and the line says so in the words of what a key does.
            let (return_does, command_does) = match facts.choice.with {
                SendWith::Return => (ways.plain.word(), ways.command.word()),
                SendWith::CommandReturn => (NEW_LINE, ways.command.word()),
            };
            let mut line = format!("Return {return_does}, Command-Return {command_does}");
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
    const STEERS: SendFacts = SendFacts { working: true, stopping: false, asked: false, steers: true, takes_files: false, files: false, slash: false, choice: Choice::TODAY };

    /// The same facts for a person who chose these keys.
    fn chose(facts: SendFacts, with: SendWith, at_work: SendWhileWorking) -> SendFacts {
        SendFacts { choice: Choice { with, at_work }, ..facts }
    }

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
    fn the_key_that_sends_is_said_in_the_words_of_a_pc_under_the_arrow_of_the_card_of_a_side_question() {
        // A PC's keyboard has no key called Return: the tip of the card says the name that the key has there, as the rows of the settings do.
        crate::keymap::windows::as_a_pc(|| assert_eq!(return_words(), "Enter"));
    }

    #[test]
    fn a_question_that_waits_is_let_go_by_either_key_and_neither_steers() {
        let facts = SendFacts { asked: true, ..STEERS };
        assert_eq!(ways(facts), Ways { plain: SendAs::Queue, command: SendAs::Queue });
        assert_eq!(tip(facts).hint, None, "the card says what waits");
    }

    #[test]
    fn a_command_of_the_agent_waits_for_the_turn_whatever_key_sent_it() {
        // `/compact` and the like go to the agent as its next prompt: put into the turn as words they are words, and not the command.
        let slash = SendFacts { slash: true, ..STEERS };
        assert_eq!(ways(slash), Ways { plain: SendAs::Queue, command: SendAs::Queue }, "Command and Return, which steers words, queues it as Return does");
        // Where the person chose that the key that sends steers, and where Command and Return is that key, it is still the end of the turn that it waits for.
        for with in [SendWith::Return, SendWith::CommandReturn] {
            let facts = chose(slash, with, SendWhileWorking::Steer);
            assert_eq!(ways(facts), Ways { plain: SendAs::Queue, command: SendAs::Queue }, "{with:?}");
        }
        // The tip says so, in the line that tells why a key queues; where nothing is at work and where the reason is plain it says nothing new.
        assert_eq!(tip(slash).hint, Some(SLASH_WAITS));
        assert_eq!(rows_of(slash), ["Queue \u{21a9}", "Queue \u{2318}\u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(ways(SendFacts { working: false, ..slash }), Ways { plain: SendAs::Send, command: SendAs::Send });
        assert_eq!(tip(SendFacts { working: false, ..slash }).hint, None);
        assert_eq!(tip(SendFacts { stopping: true, ..slash }).hint, None);
        assert_eq!(tip(SendFacts { asked: true, ..slash }).hint, None);
        // Where Command and Return is the one key that sends and it was asked to queue, it is queued as asked: nothing to wonder at.
        assert_eq!(tip(chose(slash, SendWith::CommandReturn, SendWhileWorking::Queue)).hint, None);
        // An agent that cannot steer says what it said before, and a message that is no command steers as it did.
        assert_eq!(tip(SendFacts { steers: false, ..slash }).hint, Some(TURN_END_ONLY));
        assert_eq!(ways(STEERS).command, SendAs::Steer);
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
        for words in [TURN_END_ONLY, FILES_WAIT, SLASH_WAITS] {
            assert!(words.chars().count() <= 44, "a tip is one line: {words}");
            assert!(!words.contains('!') && words.is_ascii(), "{words}");
        }
    }

    #[test]
    fn what_an_empty_file_says_is_the_keys_as_they_were() {
        assert_eq!(Choice::default(), Choice::TODAY);
        assert_eq!(Choice::of(&crate::config::Config::default()), Choice::TODAY);
    }

    #[test]
    fn steer_as_the_choice_makes_return_steer_and_command_return_queue_where_the_agent_takes_a_message_in() {
        let facts = chose(STEERS, SendWith::Return, SendWhileWorking::Steer);
        assert_eq!(ways(facts), Ways { plain: SendAs::Steer, command: SendAs::Queue });
        assert_eq!(rows_of(facts), ["Steer \u{21a9}", "Queue \u{2318}\u{21a9}", "New line \u{21e7}\u{21a9}"]);
        assert_eq!(tip(facts).hint, None, "where it steers there is nothing to explain");
    }

    #[test]
    fn an_agent_that_cannot_be_steered_queues_whatever_was_chosen_and_the_tip_says_why() {
        let facts = chose(SendFacts { steers: false, ..STEERS }, SendWith::Return, SendWhileWorking::Steer);
        assert_eq!(ways(facts), Ways { plain: SendAs::Queue, command: SendAs::Queue }, "no key of the field does nothing");
        assert_eq!(tip(facts).hint, Some(TURN_END_ONLY), "the person asked for a steer, and is told why it waits");
        let files = chose(SendFacts { files: true, ..STEERS }, SendWith::Return, SendWhileWorking::Steer);
        assert_eq!((ways(files).plain, tip(files).hint), (SendAs::Queue, Some(FILES_WAIT)), "files wait where the agent takes words only");
    }

    #[test]
    fn the_choice_changes_nothing_while_no_turn_is_at_work() {
        for with in [SendWith::Return, SendWith::CommandReturn] {
            for at_work in [SendWhileWorking::Queue, SendWhileWorking::Steer] {
                let facts = chose(SendFacts { working: false, ..STEERS }, with, at_work);
                assert_eq!(ways(facts), Ways { plain: SendAs::Send, command: SendAs::Send }, "{with:?} {at_work:?}");
            }
        }
    }

    #[test]
    fn where_command_return_is_the_key_that_sends_the_button_and_the_key_do_one_thing() {
        let queues = chose(STEERS, SendWith::CommandReturn, SendWhileWorking::Queue);
        assert_eq!(ways(queues), Ways { plain: SendAs::Queue, command: SendAs::Queue });
        let steers = chose(STEERS, SendWith::CommandReturn, SendWhileWorking::Steer);
        assert_eq!(ways(steers), Ways { plain: SendAs::Steer, command: SendAs::Steer });
        assert_eq!(steers.choice.with, SendWith::CommandReturn);
        let stuck = chose(SendFacts { steers: false, ..STEERS }, SendWith::CommandReturn, SendWhileWorking::Steer);
        assert_eq!(ways(stuck), Ways { plain: SendAs::Queue, command: SendAs::Queue });
    }

    #[test]
    fn the_tip_where_command_return_sends_puts_the_line_on_return() {
        let idle = chose(SendFacts { working: false, ..STEERS }, SendWith::CommandReturn, SendWhileWorking::Queue);
        assert_eq!(rows_of(idle), ["Send \u{2318}\u{21a9}", "New line \u{21a9}"]);
        assert_eq!(rows_of(chose(STEERS, SendWith::CommandReturn, SendWhileWorking::Queue)), ["Queue \u{2318}\u{21a9}", "New line \u{21a9}"]);
        assert_eq!(rows_of(chose(STEERS, SendWith::CommandReturn, SendWhileWorking::Steer)), ["Steer \u{2318}\u{21a9}", "New line \u{21a9}"]);
        assert_eq!(idle_rows(SendWith::Return).len(), 2);
        assert_eq!(idle_rows(SendWith::CommandReturn)[1], ("New line", Some("\u{21a9}".to_string())));
    }

    #[test]
    fn where_command_return_sends_and_queues_there_is_no_wonder_to_explain_for_an_agent_that_cannot_steer() {
        let queues = chose(SendFacts { steers: false, ..STEERS }, SendWith::CommandReturn, SendWhileWorking::Queue);
        assert_eq!(tip(queues).hint, None);
        let steer = chose(SendFacts { steers: false, ..STEERS }, SendWith::CommandReturn, SendWhileWorking::Steer);
        assert_eq!(tip(steer).hint, Some(TURN_END_ONLY));
    }
}
