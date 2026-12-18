//! A message that a person puts together by speaking, typing and pasting, in the window, with the Thread of each of the three agents: the conversation holds one message, what the field says is
//! what goes, it goes once and only when the person sends it, and a voice turn follows in the same conversation. The microphone and the voice are stand-ins and nothing is run.

use super::*;
use crate::voice::turns::{Notice, Refusal};

/// A path, as a person pastes it into the field.
const PATH: &str = "/Users/me/app/src/lib.rs";

/// A block of code, as a person pastes it from the middle of a file: its first line is indented as the lines under it are, and a line break ends it.
const CODE: &str = "    fn main() {\n        println!(\"hi\");\n    }\n";

/// What the field tells after a stroke or a paste that leaves `text` in it with the caret at its end.
fn edited(text: &str) -> CallPanelEvent {
    CallPanelEvent::Edited { text: text.to_string(), caret: text.len(), composing: false }
}

fn message(s: &Scene, cx: &mut TestAppContext) -> Option<String> {
    s.snapshot(cx).message
}

/// A push-to-talk talk whose words are in the person's hands before the key is let go, a path is pasted after them, and the message is sent: one message, and a voice turn after it.
fn spoken_and_pasted_words_are_one_message(cx: &mut TestAppContext, who: &str, agent: Agent) {
    let s = scene(cx, who, true);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    s.hears("look at the error in");
    s.at(cx, 1400);
    s.press(cx, 1500, CallPanelEvent::Edit);
    assert_eq!(s.phase(cx), Phase::Editing, "{who}: the phrase is in the person's hands before the key is let go");
    // The last words of the talk come after, and go into the message. What was heard so far was never part of it.
    assert_eq!(message(&s, cx).as_deref(), Some(""), "{who}: nothing partial is text");
    s.said("look at the error in");
    s.at(cx, 1700);
    assert_eq!(message(&s, cx).as_deref(), Some("look at the error in"), "{who}");
    let whole = format!("look at the error in {PATH}");
    s.press(cx, 1800, edited(&whole));
    // Letting go of the key sends nothing of a message that is in hand, and neither does time.
    s.key(cx, 2000, false);
    s.at(cx, 2500);
    s.at(cx, 9000);
    assert!(spoken().is_empty(), "{who}: nothing goes by itself");
    assert_eq!(s.phase(cx), Phase::Editing, "{who}");
    s.press(cx, 9100, CallPanelEvent::Send);
    assert_eq!(spoken(), vec![whole.clone()], "{who}: one message, as the field showed it");
    assert_eq!(s.phase(cx), Phase::Sending, "{who}");
    // A late final of the talk that is long over, and a late stroke of the field that is gone, are nothing.
    s.said("look at the error in");
    s.press(cx, 9150, edited("something else"));
    s.at(cx, 9200);
    assert_eq!(spoken().len(), 1, "{who}: nothing that comes late is sent");
    assert_eq!(s.phase(cx), Phase::Sending, "{who}");
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 9300);
    assert_eq!(s.phase(cx), Phase::Waiting, "{who}");
    s.a_turn(cx, agent, &whole, REPLY);
    s.at(cx, 9600);
    assert_eq!(s.phase(cx), Phase::Speaking, "{who}");
    assert_eq!(s.voice.borrow().said.len(), 1, "{who}: the answer is said once");
    s.voice_ends(cx, 14_000);
    assert_eq!(s.phase(cx), Phase::Idle, "{who}: it is the person's turn again and the microphone is shut");
    assert_eq!(s.mic.borrow().opened.len(), 1, "{who}: only the one talk was heard");
    // A voice turn follows in the same conversation, as a message of its own.
    s.talk(cx, 20_000, 21_500, WORDS);
    assert_eq!(spoken(), vec![whole, WORDS.to_string()], "{who}: the spoken turn after it is a message of its own");
}

#[gpui_kit::test]
fn spoken_and_pasted_words_to_claude_code_are_one_message_and_a_voice_turn_follows(cx: &mut TestAppContext) {
    spoken_and_pasted_words_are_one_message(cx, AGENTS[0].0, AGENTS[0].1);
}

#[gpui_kit::test]
fn spoken_and_pasted_words_to_codex_are_one_message_and_a_voice_turn_follows(cx: &mut TestAppContext) {
    spoken_and_pasted_words_are_one_message(cx, AGENTS[1].0, AGENTS[1].1);
}

#[gpui_kit::test]
fn spoken_and_pasted_words_to_omp_are_one_message_and_a_voice_turn_follows(cx: &mut TestAppContext) {
    spoken_and_pasted_words_are_one_message(cx, AGENTS[2].0, AGENTS[2].1);
}

#[gpui_kit::test]
fn a_phrase_that_waits_to_go_is_taken_in_hand_and_the_end_of_the_pause_sends_nothing(cx: &mut TestAppContext) {
    let s = a_phrase_that_waits(cx, "Codex");
    s.press(cx, 2900, CallPanelEvent::Edit);
    assert_eq!(s.phase(cx), Phase::Editing);
    assert_eq!(message(&s, cx).as_deref(), Some(""), "what was heard so far is not text");
    s.said(WORDS);
    s.at(cx, 3000);
    assert_eq!(message(&s, cx).as_deref(), Some(WORDS), "the words that waited are the message once they are final");
    // The silence that would have sent them is long gone, and the microphone is not opened again by itself.
    s.at(cx, 6000);
    s.at(cx, 40_000);
    assert!(spoken().is_empty(), "no automatic dispatch while the message is in hand");
    assert_eq!(s.phase(cx), Phase::Editing);
    assert_eq!(s.mic.borrow().opened.len(), 1, "no recording that nobody asked for");
    let whole = format!("{WORDS} and {PATH}");
    s.press(cx, 41_000, edited(&whole));
    s.press(cx, 41_100, CallPanelEvent::Send);
    assert_eq!(spoken(), vec![whole], "one message");
}

#[gpui_kit::test]
fn words_pasted_while_the_recognizer_still_hears_keep_their_place_and_no_partial_goes(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    s.hears("open the file");
    s.at(cx, 1300);
    s.press(cx, 1400, CallPanelEvent::Edit);
    // The paste lands before the recognizer has said its last words: the message holds only the paste so far.
    s.press(cx, 1450, edited(PATH));
    assert_eq!(message(&s, cx).as_deref(), Some(PATH));
    s.said("open the file");
    s.at(cx, 1600);
    assert_eq!(message(&s, cx).as_deref(), Some(format!("open the file {PATH}").as_str()), "the words of the talk stand where the talk began, and the paste after them");
    s.at(cx, 12_000);
    assert!(spoken().is_empty(), "hands-free sends nothing of a message in hand, not at the end of a silence either");
    s.press(cx, 12_100, CallPanelEvent::Send);
    assert_eq!(spoken(), vec![format!("open the file {PATH}")]);
}

#[gpui_kit::test]
fn a_second_press_of_send_and_a_late_word_after_it_change_nothing(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("check the logs"));
    s.press(cx, 700, CallPanelEvent::Send);
    s.press(cx, 710, CallPanelEvent::Send);
    assert_eq!(spoken(), vec!["check the logs".to_string()], "double Enter is one message");
    // The field is told again of what it held after the message went: that is nothing.
    s.press(cx, 800, edited("check the logs and more"));
    s.at(cx, 900);
    assert_eq!(spoken().len(), 1, "nothing that comes late is sent");
    assert!(s.snapshot(cx).message.is_none(), "and nothing of the message that went is in hand again");
    assert!(s.mic.borrow().opened.is_empty(), "typing opened no microphone");
}

#[gpui_kit::test]
fn a_message_for_an_agent_at_work_waits_in_the_field_and_goes_once_when_it_can(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("check the logs"));
    s.agent_says(cx, PANE, vec![Event::Started, Event::Working { doing: Some("thinking".into()), secs: 0 }]);
    s.at(cx, 800);
    assert_eq!(s.snapshot(cx).message_blocked, Some(Refusal::Busy), "the strip says what stops it");
    s.press(cx, 900, CallPanelEvent::Send);
    assert!(spoken().is_empty(), "an agent at work is not sent to by a press of Send");
    assert_eq!(s.phase(cx), Phase::Editing);
    assert_eq!(message(&s, cx).as_deref(), Some("check the logs"), "the words stay in the field");
    assert!(matches!(s.snapshot(cx).notice, Some(Notice::NotSent(Refusal::Busy))), "and it says it was not sent");
    s.agent_says(cx, PANE, vec![fixtures::done(crate::chat::How::Fine)]);
    s.at(cx, 3000);
    assert_eq!(s.snapshot(cx).message_blocked, None);
    s.press(cx, 3100, CallPanelEvent::Send);
    assert_eq!(spoken(), vec!["check the logs".to_string()], "it goes once, when the person sends it again");
}

#[gpui_kit::test]
fn a_message_is_not_sent_while_a_permission_waits_and_never_answers_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("yes allow it"));
    s.agent_says(cx, PANE, vec![Event::Started, fixtures::ask(7)]);
    s.at(cx, 1000);
    s.press(cx, 1100, CallPanelEvent::Send);
    assert!(spoken().is_empty(), "it does not go while the question waits");
    assert_eq!(s.answers_told(), 0, "and the question is not answered by it");
    assert!(s.an_ask_waits(cx, PANE));
    assert_eq!(message(&s, cx).as_deref(), Some("yes allow it"), "the words are the person's still");
}

#[gpui_kit::test]
fn a_message_that_the_thread_refused_is_in_the_field_again_and_is_never_sent_by_itself(cx: &mut TestAppContext) {
    let s = scene(cx, "omp", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("run the tests"));
    s.press(cx, 700, CallPanelEvent::Send);
    assert_eq!(spoken(), vec!["run the tests".to_string()]);
    s.line_says(cx, Outcome::NotSent);
    s.at(cx, 900);
    assert_eq!(s.phase(cx), Phase::Editing, "it is in the person's hands again");
    assert_eq!(message(&s, cx).as_deref(), Some("run the tests"));
    s.at(cx, 30_000);
    assert_eq!(spoken().len(), 1, "no retry by itself");
    s.press(cx, 31_000, CallPanelEvent::Send);
    assert_eq!(spoken().len(), 2, "the person sent it again, and that is a message of its own");
}

#[gpui_kit::test]
fn a_message_that_may_or_may_not_have_gone_is_kept_and_is_written_over_or_sent_again_only_by_the_person(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("run the tests"));
    s.press(cx, 700, CallPanelEvent::Send);
    s.line_says(cx, Outcome::Unsure);
    s.at(cx, 900);
    assert_eq!(s.phase(cx), Phase::Paused(Pause::Uncertain));
    assert!(s.snapshot(cx).kept.is_some_and(|kept| kept.text == "run the tests"), "the words are kept");
    assert!(s.snapshot(cx).message.is_none(), "and are not also in a field");
    s.at(cx, 60_000);
    assert_eq!(spoken().len(), 1, "nothing is sent again by itself");
    // The person writes them over: they are in the field, nothing was sent a second time by that, and it goes when they say.
    s.press(cx, 61_000, CallPanelEvent::Edit);
    assert_eq!(s.phase(cx), Phase::Editing);
    assert_eq!(message(&s, cx).as_deref(), Some("run the tests"));
    assert!(s.snapshot(cx).kept.is_none());
    assert_eq!(spoken().len(), 1);
    s.press(cx, 61_100, edited("run the unit tests"));
    s.press(cx, 61_200, CallPanelEvent::Send);
    assert_eq!(spoken().len(), 2, "a message of its own");
    assert_eq!(spoken()[1], "run the unit tests");
}

#[gpui_kit::test]
fn a_message_in_hand_stays_where_it_is_when_the_thread_is_not_the_one_the_call_began_with(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("fix the parser"));
    // The pane is given to another agent: the call stands still, the field shows the words and takes no change, and Send sends nothing anywhere.
    s.agent_says(cx, PANE, vec![Event::Reset, hello("Codex", 5000 + s.number)]);
    s.at(cx, 1000);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "{:?}", s.phase(cx));
    assert_eq!(message(&s, cx).as_deref(), Some("fix the parser"), "the words are not lost");
    s.press(cx, 1100, edited("fix the parser now"));
    s.press(cx, 1200, CallPanelEvent::Send);
    assert!(spoken().is_empty(), "nothing is sent to an agent that was not spoken to");
    assert_eq!(message(&s, cx).as_deref(), Some("fix the parser"), "a conversation that stands still takes no change");
    s.press(cx, 1300, CallPanelEvent::Resume);
    assert!(matches!(s.phase(cx), Phase::Paused(Pause::Target)), "it is not carried over to the new agent");
}

#[gpui_kit::test]
fn a_hands_free_message_in_hand_waits_for_the_person_when_the_window_is_left_and_comes_back_whole(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    s.hears("look at");
    s.at(cx, 1200);
    s.press(cx, 1300, CallPanelEvent::Edit);
    s.said("look at");
    s.at(cx, 1350);
    s.press(cx, 1400, edited(&format!("look at {PATH}")));
    s.o.shell.update(cx, |shell, _| shell.visible = false);
    s.at(cx, 1600);
    s.o.shell.update(cx, |shell, _| shell.visible = true);
    s.at(cx, 1800);
    s.at(cx, 20_000);
    assert!(spoken().is_empty(), "leaving the window and coming back sends nothing");
    assert_eq!(message(&s, cx).as_deref(), Some(format!("look at {PATH}").as_str()), "the message is where it was left");
    if matches!(s.phase(cx), Phase::Paused(_)) {
        s.press(cx, 20_100, CallPanelEvent::Resume);
    }
    assert_eq!(s.phase(cx), Phase::Editing);
    s.press(cx, 20_200, CallPanelEvent::Send);
    assert_eq!(spoken(), vec![format!("look at {PATH}")]);
}

#[gpui_kit::test]
fn a_hands_free_conversation_listens_again_after_a_message_that_was_put_together_was_answered(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, true);
    s.press(cx, 1000, CallPanelEvent::Listen);
    s.press(cx, 1100, CallPanelEvent::Edit);
    // The recognizer that was asked to stop has nothing to say.
    s.said("");
    s.at(cx, 1150);
    s.press(cx, 1200, edited("run the tests"));
    s.press(cx, 1300, CallPanelEvent::Send);
    assert_eq!(spoken(), vec!["run the tests".to_string()]);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 1500);
    s.a_turn(cx, Agent::Codex, "run the tests", REPLY);
    s.at(cx, 1800);
    assert_eq!(s.phase(cx), Phase::Speaking);
    s.voice_ends(cx, 5000);
    s.at(cx, 5900);
    assert_eq!(s.phase(cx), Phase::Listening, "the mode it was in before is the mode it comes back to");
    assert_eq!(s.mic.borrow().opened.len(), 2);
}

#[gpui_kit::test]
fn throwing_away_a_message_in_hand_and_ending_the_call_send_nothing_and_a_script_is_told_of_the_message(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("a path /tmp/x"));
    let described = s.o.shell.read_with(cx, |shell, cx| shell.describe(cx));
    assert!(described.contains("Editing") && described.contains("a path /tmp/x"), "{described}");
    s.press(cx, 700, CallPanelEvent::Discard);
    assert!(s.snapshot(cx).message.is_none(), "it is gone");
    s.press(cx, 800, CallPanelEvent::Edit);
    s.press(cx, 900, edited("another"));
    s.press(cx, 1000, CallPanelEvent::End);
    s.at(cx, 2000);
    assert!(spoken().is_empty(), "nothing of it was sent");
    assert_eq!(s.seat_is(cx), None);
}

#[gpui_kit::test]
fn code_pasted_into_the_message_goes_to_the_thread_with_the_indent_of_its_first_line_as_the_typed_way_sends_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited(CODE));
    s.press(cx, 700, CallPanelEvent::Send);
    assert_eq!(spoken(), vec!["    fn main() {\n        println!(\"hi\");\n    }".to_string()], "the first line keeps its four spaces and the line break at the end is gone");
}
