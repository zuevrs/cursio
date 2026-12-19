//! Which message the line that a call leaves in its Thread goes back to: the first one that the person SAID in that call, and no other, whatever was written between the spoken ones, however many calls
//! the Thread has had, whether a message never left or a question kept it from going, and after the Thread was opened again; and the same for the text button of the strip of a call that is on,
//! which never takes the words of a call before it for its own, though the agent tells them after it began. The engine is the real one with stand-ins for the microphone, the voice
//! and the clock; the Thread is the pane's stand-in whose program tells what an agent tells. Nothing is sent to an agent or run.

use super::*;
use crate::chat::call_note::{self, Ended};
use crate::chat::{ChatLog, Item};

const FIRST: &str = "check the build";
const TYPED: &str = "what about the docs";
const LAST: &str = "and then the lint";

/// What a line that a call left says of where its words begin, asked three ways that must agree: by the name that the Thread gave the row when the call ended, by what the line itself holds (which
/// is what a Thread that is opened again has), and by what the button of the Thread asks when it is pressed.
struct WayBack {
    /// The row of the line.
    note: usize,
    text: String,
    by_name: Option<usize>,
    by_note: Option<usize>,
    by_button: Option<usize>,
}

/// What the field tells after a stroke that leaves `text` in it with the caret at its end.
fn edited(text: &str) -> CallPanelEvent {
    CallPanelEvent::Edited { text: text.to_string(), caret: text.len(), composing: false }
}

/// A Thread that is opened again: it waits for the notes that the file of `file_session` holds, the agent says it is the Thread of `told_session`, and tells each message in `said` with the turn that
/// answers it, as it tells a session it loads.
fn opened_again(file_session: &str, notes: &[(usize, String)], told_session: &str, said: &[&str]) -> ChatLog {
    let mut log = ChatLog::default();
    log.wait_for_notes(file_session, notes.to_vec());
    log.apply(Event::Hello { who: "Codex".into(), cwd: "/w/voice-call/again".into(), ready: true, session: Some(told_session.into()) });
    for words in said {
        for event in fixtures::turn_of(Agent::Codex, words, REPLY) {
            log.apply(event);
        }
    }
    log
}

/// The row that a Thread's line of a call goes back to, asked of the line alone, and the rows of the Thread; None where it goes nowhere or where there is no such line.
fn way_in(log: &ChatLog) -> Option<usize> {
    let at = log.items.iter().position(|item| matches!(item, Item::Note { text, bad: false } if call_note::read(text).is_some()))?;
    let Item::Note { text, .. } = &log.items[at] else { return None };
    call_note::first_row(&log.items, at, call_note::opening(text)?)
}

fn row_of(rows: &[Item], words: &str) -> usize {
    rows.iter().position(|item| matches!(item, Item::User { text, .. } if text == words)).unwrap_or_else(|| panic!("{words:?} is a row of the Thread"))
}

impl Scene {
    /// Every line of a call that the Thread of `pane` holds, with where each goes back to.
    fn way_back(&self, cx: &mut TestAppContext, pane: PaneId) -> Vec<WayBack> {
        self.o.shell.read_with(cx, |shell, cx| {
            let workspace = shell.local();
            let (Some(chat), Some(terminal)) = (workspace.read(cx).voice_chat_to_stop(pane), workspace.read(cx).terminal_of(pane)) else { return Vec::new() };
            let Some(log) = terminal.read(cx).chat() else { return Vec::new() };
            log.items
                .iter()
                .enumerate()
                .filter_map(|(note, item)| {
                    let Item::Note { text, bad: false } = item else { return None };
                    call_note::read(text)?;
                    Some(WayBack {
                        note,
                        text: text.clone(),
                        by_name: log.call_start_of(note),
                        by_note: call_note::opening(text).and_then(|opening| call_note::first_row(&log.items, note, opening)),
                        by_button: chat.read(cx).call_start(note, cx),
                    })
                })
                .collect()
        })
    }

    /// What a file of the Thread of `pane` holds now of the lines that the window put in it, and the session that it is of.
    fn kept_in(&self, cx: &mut TestAppContext, pane: PaneId) -> Option<(String, Vec<(usize, String)>)> {
        self.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).terminal_of(pane).and_then(|terminal| terminal.read(cx).chat().and_then(|log| log.notes_to_keep())))
    }

    /// The person says `words` in a conversation that is idle, the Thread takes them, the agent answers them, and the voice has said the answer: from `from` on, in milliseconds.
    fn a_spoken_turn(&self, cx: &mut TestAppContext, agent: Agent, words: &str, from: u64) {
        self.talk(cx, from, from + 1500, words);
        self.line_says(cx, Outcome::Heard);
        self.at(cx, from + 1700);
        self.a_turn(cx, agent, words, REPLY);
        self.at(cx, from + 2000);
        self.voice_ends(cx, from + 8000);
    }

    /// The row that the text button of the strip of the Thread in `PANE` would take the Thread to now: where the words of the conversation that is on begin, or none.
    fn text_row(&self, cx: &mut TestAppContext) -> Option<usize> {
        self.o.shell.read_with(cx, |shell, cx| {
            let chat = shell.local().read(cx).voice_chat_to_stop(PANE)?;
            chat.read(cx).call_text_row(cx)
        })
    }

    /// The person writes `words` in the Thread and the agent answers them: the conversation has no part in either.
    fn a_typed_turn(&self, cx: &mut TestAppContext, agent: Agent, words: &str, ms: u64) {
        self.agent_says(cx, PANE, fixtures::turn_of(agent, words, "Done."));
        self.at(cx, ms);
    }

    /// A conversation begins at `ms` where the Thread already had one that ended. The window keeps the engine of a conversation that ended (`Shell::end_call`) with the microphone and the voice that it was
    /// made with, and the next conversation is heard and said by those: `self.mic` and `self.voice` stay the stand-ins that tell what it did, and others handed to the window now would be opened by no one.
    fn begin_again(&self, cx: &mut TestAppContext, ms: u64) {
        self.set_time(ms);
        self.go_to(cx, PANE);
        ask(cx, &self.o, move |shell, window, cx| {
            let workspace = shell.local();
            shell.begin_call(&workspace, PANE, false, window, cx);
        });
    }
}

/// A call of a Codex Thread in which the person said `FIRST`, wrote `TYPED` in the Thread, and said `LAST`, which ends at 65 s.
fn the_mixed_call(cx: &mut TestAppContext) -> Scene {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.a_spoken_turn(cx, Agent::Codex, FIRST, 1000);
    s.a_typed_turn(cx, Agent::Codex, TYPED, 12_000);
    s.a_spoken_turn(cx, Agent::Codex, LAST, 20_000);
    s.press(cx, 65_000, CallPanelEvent::End);
    s
}

// ---- spoken, written, spoken ------------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_call_with_a_message_written_between_two_spoken_ones_goes_back_to_the_first_spoken_one(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.writes(cx, PANE, "half a sentence");
    let draft = s.draft_in(cx, PANE);
    assert!(draft.contains("half a sentence"), "the field holds what was written: {draft:?}");
    s.begin(cx, false);
    s.a_spoken_turn(cx, Agent::Codex, FIRST, 1000);
    s.a_typed_turn(cx, Agent::Codex, TYPED, 12_000);
    s.a_spoken_turn(cx, Agent::Codex, LAST, 20_000);
    s.press(cx, 65_000, CallPanelEvent::End);
    let rows = s.rows(cx, PANE);
    let (first, typed, last) = (row_of(&rows, FIRST), row_of(&rows, TYPED), row_of(&rows, LAST));
    assert!(first < typed && typed < last, "the rows are as they were said: {rows:?}");
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 65, messages: 2 }], "two messages were said in the call: the one that was written is not one of them");
    let back = s.way_back(cx, PANE);
    assert_eq!(back.len(), 1, "one line");
    let back = &back[0];
    assert_eq!(back.by_name, Some(first), "by the name of the row that the call began with");
    assert_eq!(back.by_note, Some(first), "by what the line holds, which is what a Thread that is opened again has");
    assert_eq!(back.by_button, Some(first), "and where the button goes");
    // The rule that this replaced counted the two nearest messages of the person's back from the line, and the fault that was reported is where it stopped.
    let counted_back = rows.iter().enumerate().take(back.note).rev().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).nth(1).map(|(row, _)| row);
    assert_eq!(counted_back, Some(typed), "counting back stops at the message that was written");
    assert_ne!(back.by_button, counted_back, "and the button does not go there");
    assert_eq!(s.draft_in(cx, PANE), draft, "what was in the field is in it still");
}

#[gpui_kit::test]
fn the_words_that_say_where_a_call_began_are_not_among_the_words_that_the_thread_shows(cx: &mut TestAppContext) {
    let s = the_mixed_call(cx);
    let back = s.way_back(cx, PANE);
    let text = &back[0].text;
    assert!(call_note::opening(text).is_some(), "the line tells where the call began, for a Thread that is opened again: {text:?}");
    let shown = call_note::shown(text);
    assert_eq!(shown, call_note::words(Ended { secs: 65, messages: 2 }), "what the person reads, hears and finds is the words of the line and nothing else");
    // The clock of the line has the one colon that its words have (`1:05`); a place and the two digests are written with colons of their own, so any of them among the words is one more.
    assert_eq!(shown.matches(':').count(), 1, "no place and no digest: {shown:?}");
}

// ---- the Thread is opened again -------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_thread_that_is_told_as_it_was_finds_the_first_message_again_and_one_that_is_not_goes_nowhere(cx: &mut TestAppContext) {
    let s = the_mixed_call(cx);
    let (session, notes) = s.kept_in(cx, PANE).expect("the Thread keeps the line of its own for a window that is opened again");
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].0, 3, "after the three messages of the person that the Thread had");
    // As it was told: the first message is found, and it is the first spoken one.
    let same = opened_again(&session, &notes, &session, &[FIRST, TYPED, LAST]);
    let rows: Vec<Item> = same.items.iter().cloned().collect();
    assert_eq!(way_in(&same), Some(row_of(&rows, FIRST)), "the same Thread, told again, goes back to the same message");
    // The first message is told as another one, or one more is told before it, or the history begins later than the call did: there is no message to go back to, and the line has no way.
    for (told, why) in [
        (vec!["something else", TYPED, LAST], "the first message is another one"),
        (vec!["one more", FIRST, TYPED, LAST], "one more message stands before it"),
        (vec![TYPED, LAST, "one after"], "the history begins after the call did"),
    ] {
        let log = opened_again(&session, &notes, &session, &told);
        assert_eq!(way_in(&log), None, "{why}: {told:?}");
    }
    // The agent says it is another session than the file was of: the line of the call is not put back in it at all.
    let other = opened_again(&session, &notes, "voice-call-Codex-another", &[FIRST, TYPED, LAST]);
    assert_eq!(way_in(&other), None, "no line of a call is put into another session");
    assert!(!other.items.iter().any(|item| matches!(item, Item::Note { text, .. } if call_note::read(text).is_some())), "and none is in its rows");
}

// ---- more than one call in a Thread ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn each_of_two_calls_in_one_thread_goes_back_to_its_own_first_message(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.a_spoken_turn(cx, Agent::Codex, "begin the first call", 1000);
    s.press(cx, 20_000, CallPanelEvent::End);
    s.begin_again(cx, 100_000);
    s.a_spoken_turn(cx, Agent::Codex, "begin the second call", 101_000);
    s.a_typed_turn(cx, Agent::Codex, TYPED, 112_000);
    s.a_spoken_turn(cx, Agent::Codex, LAST, 120_000);
    s.press(cx, 160_000, CallPanelEvent::End);
    let rows = s.rows(cx, PANE);
    let (one, two) = (row_of(&rows, "begin the first call"), row_of(&rows, "begin the second call"));
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 20, messages: 1 }, Ended { secs: 60, messages: 2 }], "each call says its own length and its own count");
    let back = s.way_back(cx, PANE);
    assert_eq!(back.len(), 2);
    assert!(back[0].note < back[1].note);
    for (call, first) in [(&back[0], one), (&back[1], two)] {
        assert_eq!((call.by_name, call.by_note, call.by_button), (Some(first), Some(first), Some(first)), "the line at row {} goes to row {first}", call.note);
    }
    assert!(one < two, "and the second call's first message is after the first call's");
}

#[gpui_kit::test]
fn the_text_button_of_the_next_call_never_goes_to_the_late_words_of_the_call_before(cx: &mut TestAppContext) {
    const SECOND: &str = "begin the second call";
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    let first_call = s.snapshot(cx).call;
    // The first call says a message and the line reads it, and the call is over before the agent has told it.
    s.talk(cx, 1000, 2500, FIRST);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.press(cx, 20_000, CallPanelEvent::End);
    // The next call begins in the same Thread and has said nothing.
    s.begin_again(cx, 100_000);
    assert_ne!(s.snapshot(cx).call, first_call, "it is another call: the number of the first is not its own");
    assert_eq!(s.text_row(cx), None, "the call has said nothing, and the first one's message is not a row yet");
    // The agent tells the first call's message now, before the second has said a word: it is a row after the one that the second call began at.
    s.a_turn(cx, Agent::Codex, FIRST, REPLY);
    s.at(cx, 100_500);
    let late = row_of(&s.rows(cx, PANE), FIRST);
    assert_eq!(s.text_row(cx), None, "those words are the first call's: the press moves nothing, and no message of the call before is taken for the start of this one");
    // The second call speaks: its text begins at its own first message, and not at the late one that stands before it.
    s.a_spoken_turn(cx, Agent::Codex, SECOND, 101_000);
    let own = row_of(&s.rows(cx, PANE), SECOND);
    assert!(late < own, "the late words stand before the call's own");
    assert_eq!(s.text_row(cx), Some(own), "the text begins at the first message that this call said");
    s.press(cx, 160_000, CallPanelEvent::End);
}

// ---- a call that said nothing ---------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_call_with_no_spoken_message_has_no_way_back_whether_it_was_silent_or_only_wrote(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.at(cx, 4000);
    s.press(cx, 9000, CallPanelEvent::End);
    s.begin_again(cx, 20_000);
    s.a_typed_turn(cx, Agent::Codex, TYPED, 25_000);
    s.press(cx, 30_000, CallPanelEvent::End);
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 9, messages: 0 }, Ended { secs: 10, messages: 0 }], "nothing was said in either, and the message that was written is not counted");
    let back = s.way_back(cx, PANE);
    assert_eq!(back.len(), 2);
    for call in &back {
        assert_eq!((call.by_name, call.by_note, call.by_button), (None, None, None), "there is no message of the call to go to");
        assert!(call_note::opening(&call.text).is_none(), "and the line does not pretend to tell where one began: {:?}", call.text);
    }
}

// ---- a message that did not go ---------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_message_that_never_left_is_no_message_of_the_call_and_the_one_sent_again_is_counted_once(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited(FIRST));
    s.press(cx, 700, CallPanelEvent::Send);
    s.line_says(cx, Outcome::NotSent);
    s.at(cx, 900);
    assert_eq!(s.phase(cx), Phase::Editing, "it is in the person's hands again");
    s.at(cx, 30_000);
    assert_eq!(spoken().len(), 1, "nothing is sent again by itself");
    s.press(cx, 31_000, CallPanelEvent::Send);
    assert_eq!(spoken(), vec![FIRST.to_string(), FIRST.to_string()], "the person sent it again, and that is a message of its own");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 31_200);
    s.a_turn(cx, Agent::Codex, FIRST, REPLY);
    s.at(cx, 31_500);
    s.press(cx, 40_000, CallPanelEvent::End);
    let rows = s.rows(cx, PANE);
    assert_eq!(rows.iter().filter(|item| matches!(item, Item::User { .. })).count(), 1, "the Thread has the one message");
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 40, messages: 1 }], "one message was said, though the words were handed over twice");
    let back = s.way_back(cx, PANE);
    assert_eq!(back.len(), 1);
    let first = row_of(&rows, FIRST);
    assert_eq!((back[0].by_name, back[0].by_note, back[0].by_button), (Some(first), Some(first), Some(first)), "it goes back to the message that the Thread has");
}

#[gpui_kit::test]
fn a_message_that_the_line_told_as_lost_in_the_last_breath_of_the_call_is_not_counted(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.a_spoken_turn(cx, Agent::Codex, FIRST, 1000);
    s.talk(cx, 12_000, 13_500, LAST);
    s.line_says(cx, Outcome::NotSent);
    // The call ends before the next beat has seen what the line said.
    s.press(cx, 13_600, CallPanelEvent::End);
    assert_eq!(spoken(), vec![FIRST.to_string(), LAST.to_string()], "both were handed over");
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 13, messages: 1 }], "the one that never left is not counted");
    let rows = s.rows(cx, PANE);
    let first = row_of(&rows, FIRST);
    let back = s.way_back(cx, PANE);
    assert_eq!((back[0].by_name, back[0].by_note, back[0].by_button), (Some(first), Some(first), Some(first)));
}

#[gpui_kit::test]
fn a_phrase_that_was_cancelled_is_no_message_of_the_call(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    s.hears("never mind this");
    s.at(cx, 1500);
    s.at(cx, 2800);
    assert_eq!(s.phase(cx), Phase::Pending, "the phrase waits");
    s.press(cx, 3000, CallPanelEvent::CancelPhrase);
    s.press(cx, 4000, CallPanelEvent::Listen);
    s.hears(FIRST);
    s.at(cx, 4500);
    s.at(cx, 5800);
    s.at(cx, 7900);
    s.said(FIRST);
    s.at(cx, 8000);
    assert_eq!(spoken(), vec![FIRST.to_string()], "only the phrase that was left to go went");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 8200);
    s.a_turn(cx, Agent::Codex, FIRST, REPLY);
    s.at(cx, 8500);
    s.press(cx, 20_000, CallPanelEvent::End);
    let rows = s.rows(cx, PANE);
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 20, messages: 1 }], "the cancelled phrase is not counted");
    let first = row_of(&rows, FIRST);
    let back = s.way_back(cx, PANE);
    assert_eq!((back[0].by_name, back[0].by_note, back[0].by_button), (Some(first), Some(first), Some(first)));
}

// ---- a question that kept the words from going ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn words_that_a_question_kept_from_going_are_no_message_of_the_call(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.a_spoken_turn(cx, Agent::Codex, FIRST, 1000);
    // The agent asks while the person talks again: the words are kept for the person and do not go.
    s.key(cx, 12_000, true);
    s.hears("yes allow it");
    s.at(cx, 12_200);
    s.agent_says(cx, PANE, vec![Event::Started, fixtures::ask(8)]);
    s.at(cx, 12_600);
    s.key(cx, 13_000, false);
    s.said("yes allow it");
    s.at(cx, 13_100);
    assert_eq!(spoken(), vec![FIRST.to_string()], "the words did not go");
    assert!(s.snapshot(cx).kept.is_some(), "they are kept for the person");
    s.press(cx, 20_000, CallPanelEvent::End);
    assert_eq!(s.ended_in(cx, PANE), vec![Ended { secs: 20, messages: 1 }], "one message was said, and the words that did not go are not one more");
    let rows = s.rows(cx, PANE);
    let first = row_of(&rows, FIRST);
    let back = s.way_back(cx, PANE);
    assert_eq!((back[0].by_name, back[0].by_note, back[0].by_button), (Some(first), Some(first), Some(first)));
}
