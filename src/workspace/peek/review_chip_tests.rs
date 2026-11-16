//! The review that is put on the line of a Thread is ONE chip in its field and no word of it is in the draft (b2077, N22): what the agent reads is the same
//! words, from the file under the chip. The scene is `add_key_tests`': a folder of the test's own with real git, a Thread that has heard a conversation for
//! the agent, the real keys bound.

use super::add_key_tests::{Scene, open, press, project, scene};
use super::sent_notes_tests::write;
use super::*;
use gpui_kit::TestAppContext;

/// What the field of the Thread holds: the words in it, and the files that go along with the message.
fn held(cx: &mut TestAppContext, scene: &Scene) -> (String, Vec<String>) {
    scene.workspace.read_with(cx, |ws, cx| {
        let chat = ws.panes[&1].chat.as_ref().expect("a Thread").read(cx);
        (chat.draft(cx), chat.attached())
    })
}

/// The files of a field that are the file under a chip of a review, by the name that such a file has.
fn reviews(files: &[String]) -> Vec<&String> {
    files
        .iter()
        .filter(|file| std::path::Path::new(file).file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("review-") && name.ends_with(".md")))
        .collect()
}

#[gpui_kit::test]
fn the_comments_of_a_review_are_one_chip_in_the_field_and_no_word_of_them_is_in_the_draft(cx: &mut TestAppContext) {
    let folder = project("review-chip");
    let scene = scene(cx, &folder.0, false);
    open(cx, &scene);
    write(cx, &scene, "changed 5", "why was this changed?");
    write(cx, &scene, "line 6", "and this one?");
    press(cx, &scene, "cmd-l");
    let (draft, files) = held(cx, &scene);
    assert!(draft.trim().is_empty(), "no word of the review is put in the field: {draft:?}");
    let chips = reviews(&files);
    assert_eq!(chips.len(), 1, "ONE chip for the whole review: {files:?}");
    let words = std::fs::read_to_string(chips[0]).expect("the file under the chip");
    assert!(words.starts_with(diff::REVIEW_HEAD), "{words}");
    assert!(words.contains("why was this changed?") && words.contains("and this one?"), "the agent is told every comment, in the words that it always was: {words}");
}

#[gpui_kit::test]
fn a_second_hand_over_is_a_second_chip_with_only_the_notes_that_were_not_handed_over(cx: &mut TestAppContext) {
    let folder = project("review-chips");
    let scene = scene(cx, &folder.0, false);
    open(cx, &scene);
    write(cx, &scene, "changed 5", "first words");
    press(cx, &scene, "cmd-l");
    open(cx, &scene);
    write(cx, &scene, "line 6", "second words");
    press(cx, &scene, "cmd-l");
    let (draft, files) = held(cx, &scene);
    assert!(draft.trim().is_empty(), "{draft:?}");
    let chips = reviews(&files);
    assert_eq!(chips.len(), 2, "each hand-over is a chip: {files:?}");
    let all: Vec<String> = chips.iter().map(|chip| std::fs::read_to_string(chip).expect("the file under a chip")).collect();
    assert!(all.iter().any(|words| words.contains("first words") && !words.contains("second words")), "the first review holds the first note only: {all:?}");
    assert!(all.iter().any(|words| words.contains("second words") && !words.contains("first words")), "and the second only the one that was not handed over: {all:?}");
}
