//! Where no rule and no note goes along with a switch, the card says so, and the words that the switch writes carry none (`chat_ui/handoff_preview.rs`, `handoff/recall.rs`): where nothing was written down,
//! and where what was written down is notes and the person left every one of them out of this one switch. The keepers are stand-ins that the test holds, and no agent is started.

use super::*;
use crate::handoff::recall::NONE_RECORDED;

fn none_on_the_card(cx: &mut TestAppContext, scene: &Scene) -> Option<String> {
    let chat = chat_of(cx, scene);
    cx.update(|cx| chat.read(cx).handoff_card_none())
}

/// Whether the words say that nothing was written down, or have no place for what was: the full brief says it, the leaner ones say nothing of it. Either way they carry no record.
fn carry_none(words: &str) -> bool {
    let places_none = words.contains(&format!("## Decisions\n\n{NONE_RECORDED}")) || !words.contains("## Decisions");
    places_none && !words.contains("Rules that must be kept") && !words.contains("Decisions that were written down")
}

#[gpui_kit::test]
fn where_nothing_was_written_down_the_card_says_that_none_goes_along_and_the_words_carry_none(cx: &mut TestAppContext) {
    let _store = no_accounts("records-none");
    let marker = "Marker records-none: split the parser";
    let scene = after_two_asks(cx, "records-none", marker);
    keeping(cx, &scene, &Notes::of(Vec::new()));

    look_at(cx, &scene, "Codex");
    assert!(records_on_the_card(cx, &scene).is_empty(), "nothing is listed");
    assert!(none_on_the_card(cx, &scene).is_some(), "the card says that no rule and no note goes along");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(carry_none(&words), "what would be sent carries none:\n{words}");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed");
}

#[gpui_kit::test]
fn where_every_note_is_left_out_the_card_says_that_none_goes_along_and_the_words_carry_none_of_them(cx: &mut TestAppContext) {
    let _store = no_accounts("records-none-left");
    let marker = "Marker records-none-left: split the parser";
    let scene = after_two_asks(cx, "records-none-left", marker);
    keeping(cx, &scene, &Notes::of(vec![note("small-commits", Kind::Memory, "Prefer small commits RECN-NOTE.")]));

    look_at(cx, &scene, "Codex");
    assert!(none_on_the_card(cx, &scene).is_none(), "a note goes along: the card has no word for none");
    leave_out(cx, &scene, "chat-handoff-leave-record-small-commits");
    assert_eq!(records_on_the_card(cx, &scene), ["memory:small-commits=out/none"], "the note is listed, and left out");
    assert!(none_on_the_card(cx, &scene).is_some(), "every note is left out and there is no rule: the card says that none goes along");
    let words = shown(cx, &scene).expect("the card has the words");
    assert!(!words.contains("RECN-NOTE") && carry_none(&words), "what would be sent has none of it:\n{words}");

    press_go(cx, &scene);
    assert_eq!(written_with(marker), vec![words], "what was written is what the card showed after the choice");
    assert!(written_with("RECN-NOTE").is_empty(), "the note that was left out is in no file");
}
