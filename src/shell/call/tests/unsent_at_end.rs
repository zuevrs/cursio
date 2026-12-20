//! What a spoken conversation does with the words that it had not sent when it ends (`Shell::end_call`, `Turns::unsent`): a message that the person put together by speaking, typing and
//! pasting, and words that the Thread refused. They are kept over the field of the Thread that the conversation was held with, for the person to put in or let go of: nothing is sent by the end,
//! and what stands in the field of the Thread is as it was. Words that may have gone are never offered a second time. The microphone and the voice are stand-ins and nothing is run.

use super::*;

#[gpui_kit::test]
fn a_spoken_hang_up_releases_the_call_without_touching_the_thread_draft(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.writes(cx, PANE, "not part of this call");
    let draft = s.draft_in(cx, PANE);
    s.begin(cx, false);
    s.key(cx, 1000, true);
    s.hears("заверши звонок");
    s.at(cx, 1400);
    assert!(s.seat_is(cx).is_some());
    s.key(cx, 2000, false);
    s.said("Заверши звонок.");
    s.at(cx, 2100);
    assert_eq!(s.seat_is(cx), None);
    assert!(spoken().is_empty());
    assert_eq!(s.draft_in(cx, PANE), draft);
}

/// A path, as a person pastes it into the field.
const PATH: &str = "/Users/me/app/src/lib.rs";

/// A block of code, as a person pastes it from the middle of a file: its first line is indented as the lines under it are, and a line break ends it.
const CODE: &str = "    fn main() {\n        println!(\"hi\");\n    }\n";

/// What the field tells after a stroke or a paste that leaves `text` in it with the caret at its end.
fn edited(text: &str) -> CallPanelEvent {
    CallPanelEvent::Edited { text: text.to_string(), caret: text.len(), composing: false }
}

impl Scene {
    /// What the Thread of `pane` keeps over its field for the person to put in or let go of.
    pub(super) fn held_over(&self, cx: &mut TestAppContext, pane: PaneId) -> Option<String> {
        self.o.shell.read_with(cx, |shell, cx| shell.local().read(cx).voice_chat_to_stop(pane).and_then(|chat| chat.read(cx).kept_dictation_for_test()))
    }
}

/// A push-to-talk talk whose words are in the person's hands before the key is let go, and a path pasted after them: the message that is put together, and not sent. Returns it as the field says it.
fn put_together(s: &Scene, cx: &mut TestAppContext) -> String {
    s.begin(cx, false);
    s.key(cx, 1000, true);
    s.hears("look at the error in");
    s.at(cx, 1400);
    s.press(cx, 1500, CallPanelEvent::Edit);
    s.said("look at the error in");
    s.at(cx, 1700);
    let whole = format!("look at the error in {PATH}");
    s.press(cx, 1800, edited(&whole));
    s.key(cx, 2000, false);
    s.at(cx, 2500);
    whole
}

#[gpui_kit::test]
fn a_message_put_together_by_speaking_and_pasting_and_not_sent_is_kept_over_the_threads_field_when_the_call_ends(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.writes(cx, PANE, "a thought that is not finished");
    let draft = s.draft_in(cx, PANE);
    let whole = put_together(&s, cx);
    assert_eq!(s.phase(cx), Phase::Editing, "the message is in the person's hands");
    assert_eq!(s.held_over(cx, PANE), None, "nothing is kept while the call goes on: the message is in its own field");
    s.press(cx, 9000, CallPanelEvent::End);
    assert_eq!(s.seat_is(cx), None, "the call is over");
    assert!(spoken().is_empty(), "the end sends nothing");
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some(whole.as_str()), "what was said and pasted is kept as the field had it, for the person to put in or let go of");
    assert_eq!(s.draft_in(cx, PANE), draft, "what the person had written in the Thread before the call is as it was");
}

#[gpui_kit::test]
fn a_pasted_block_is_kept_as_it_was_pasted_with_its_indent_and_its_lines(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited(CODE));
    s.press(cx, 5000, CallPanelEvent::End);
    assert!(spoken().is_empty());
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some(CODE.trim_end()), "the first line keeps its indent and the line breaks stay: the lines at its ends are all that is taken off");
}

#[gpui_kit::test]
fn the_end_through_a_failure_of_the_call_keeps_the_message_too(cx: &mut TestAppContext) {
    let s = scene(cx, "omp", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("run the tests"));
    // The conversation cannot be held any more (its Thread is not the one it began with, say): the window ends it the way the person's button does.
    ask(cx, &s.o, |shell, window, cx| shell.call_failed(&Unavailable::Taken, window, cx));
    assert_eq!(s.seat_is(cx), None);
    assert!(spoken().is_empty(), "nothing is sent");
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some("run the tests"));
}

#[gpui_kit::test]
fn words_that_the_thread_refused_and_that_wait_for_the_person_are_kept_when_the_call_ends(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::NotSent);
    s.at(cx, 2700);
    assert!(s.snapshot(cx).kept.is_some_and(|kept| kept.text == WORDS), "the call keeps what did not go");
    s.press(cx, 3000, CallPanelEvent::End);
    assert_eq!(spoken(), vec![WORDS.to_string()], "the end sends nothing more than what was handed over before it");
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some(WORDS), "the words that never left are the Thread's to keep for the person");
}

#[gpui_kit::test]
fn words_that_may_have_gone_are_not_offered_a_second_time_when_the_call_ends(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Unsure);
    s.at(cx, 2700);
    assert!(s.snapshot(cx).kept.is_some_and(|kept| kept.text == WORDS), "the call keeps them, as it says they may have gone");
    s.press(cx, 3000, CallPanelEvent::End);
    assert_eq!(s.held_over(cx, PANE), None, "they are never brought back by chance: the Thread's own book has them");
}

#[gpui_kit::test]
fn a_message_that_went_is_the_threads_and_is_not_kept_again_when_the_call_ends(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.talk(cx, 1000, 2500, WORDS);
    s.line_says(cx, Outcome::Heard);
    s.at(cx, 2700);
    s.a_turn(cx, Agent::Claude, WORDS, REPLY);
    s.at(cx, 3000);
    s.press(cx, 9000, CallPanelEvent::End);
    assert_eq!(s.held_over(cx, PANE), None, "nothing was left in hand, so nothing is kept");
}

#[gpui_kit::test]
fn a_field_that_holds_nothing_but_blanks_is_no_message_and_nothing_is_kept(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("  \n\n  "));
    s.press(cx, 700, CallPanelEvent::End);
    assert!(spoken().is_empty());
    assert_eq!(s.held_over(cx, PANE), None, "blanks are not words");
}

#[gpui_kit::test]
fn a_call_that_is_ended_twice_keeps_the_message_once(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("fix the parser"));
    s.press(cx, 5000, CallPanelEvent::End);
    s.press(cx, 6000, CallPanelEvent::End);
    s.press(cx, 7000, CallPanelEvent::Close);
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some("fix the parser"), "the first end is the end: the second finds no conversation and adds nothing");
}

#[gpui_kit::test]
fn words_that_were_kept_over_the_field_before_keep_their_place_and_the_message_comes_after_them(cx: &mut TestAppContext) {
    let s = scene(cx, "Codex", true);
    s.o.shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, cx| workspace.voice_keep_unsent(PANE, "first", cx)));
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("second"));
    s.press(cx, 5000, CallPanelEvent::End);
    assert_eq!(s.held_over(cx, PANE).as_deref(), Some("first\nsecond"), "nothing that was kept is lost to the words after it");
}

#[gpui_kit::test]
fn a_thread_that_was_closed_has_no_place_to_keep_the_message_and_the_end_goes_on_without_it(cx: &mut TestAppContext) {
    let s = scene(cx, "Claude Code", true);
    s.begin(cx, false);
    s.press(cx, 500, CallPanelEvent::Edit);
    s.press(cx, 600, edited("fix the parser"));
    ask(cx, &s.o, |shell, window, cx| shell.local().update(cx, |workspace, cx| workspace.close_pane_of_test(PANE, window, cx)));
    s.at(cx, 1000);
    assert!(matches!(s.phase(cx), Phase::Ended(End::ThreadClosed)), "{:?}", s.phase(cx));
    s.press(cx, 2000, CallPanelEvent::Close);
    assert_eq!(s.seat_is(cx), None, "the strip goes");
    assert!(spoken().is_empty(), "and the words were sent nowhere");
    assert_eq!(s.held_over(cx, PANE), None, "there is no Thread of that pane to keep them");
}
