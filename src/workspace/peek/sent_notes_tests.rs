//! A note that was written on a line of a change stays on its line after it was handed to an agent (b2081, N26): it says to whom it went, the
//! words written over it make it ready again, and the button and the key hand over only what is ready. The scene is `add_key_tests`': a folder of
//! the test's own with real git, a Thread that has heard a conversation for the agent, the real keys bound.

use super::add_key_tests::{Scene, frame, notes, open, press, project, scene, told};
use super::*;
use gpui_kit::TestAppContext;

/// A note put down on the line that has `needle` in it, as a person does it: the place for the words opens under the line, the words go in, and
/// they are put down.
pub(super) fn write(cx: &mut TestAppContext, scene: &Scene, needle: &str, words: &str) {
    cx.update_window(scene.handle, |_, window, cx| {
        scene.workspace.update(cx, |ws, cx| {
            let (hunk, line) = {
                let peek = ws.files.card.peek.as_ref().expect("a change is looked at");
                let Looked::Shown(shown) = &peek.state else { panic!("the change is shown") };
                shown
                    .hunks
                    .iter()
                    .enumerate()
                    .find_map(|(at, hunk)| hunk.lines.iter().position(|line| line.text.contains(needle)).map(|place| (at, place)))
                    .expect("the line is in the change")
            };
            ws.comment_on(hunk, line, window, cx);
            let field = ws.files.card.field.clone().expect("the place for the words is there");
            field.update(cx, |field, cx| field.preset(words, window, cx));
            ws.comment_down(window, cx);
        })
    })
    .expect("the window is open");
    frame(cx, scene);
}

/// What the harness says of the review and the change: where each note stands is in it.
fn described(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.workspace.read_with(cx, |ws, cx| {
        let mut out = String::new();
        ws.peek_describe(&mut out, cx);
        out
    })
}

/// What the first agent of the window is called, where a note says it went.
fn agent_of(cx: &mut TestAppContext, scene: &Scene) -> String {
    scene.workspace.read_with(cx, |ws, cx| ws.agent_choices(cx).first().map(|choice| choice.name.clone())).expect("an agent is there")
}

#[gpui_kit::test]
fn a_note_stays_on_its_line_after_it_was_handed_over_and_says_to_whom(cx: &mut TestAppContext) {
    let folder = project("note-stays");
    let scene = scene(cx, &folder.0);
    open(cx, &scene);
    write(cx, &scene, "changed 5", "why was this changed?");
    assert!(told(cx, &scene).is_empty(), "nothing is on the line of the agent yet");
    let agent = agent_of(cx, &scene);
    press(cx, &scene, "cmd-l");
    assert!(told(cx, &scene).contains("why was this changed?"), "it went on the line of the agent");
    let kept = notes(cx, &scene);
    assert_eq!(kept.len(), 1, "the note stays after the button, it is not spent: {kept:?}");
    match &kept[0].sent {
        diff::Sent::To { who, .. } => assert_eq!(who, &agent, "and says whom it went to"),
        other => panic!("the note says that it went: {other:?}"),
    }
    assert!(!kept[0].is_ready(), "it is not handed over a second time");
    // The change that is looked at again has it on its line, and says where it went.
    open(cx, &scene);
    let said = described(cx, &scene);
    assert!(said.contains(&format!("(sent to {agent})")), "the note says where it went: {said}");
}

#[gpui_kit::test]
fn words_written_over_a_sent_note_make_it_ready_again_and_only_what_is_ready_goes_the_second_time(cx: &mut TestAppContext) {
    let folder = project("note-edited");
    let scene = scene(cx, &folder.0);
    open(cx, &scene);
    write(cx, &scene, "changed 5", "first words about five");
    write(cx, &scene, "line 6", "words about six");
    press(cx, &scene, "cmd-l");
    let once = told(cx, &scene);
    assert!(once.contains("first words about five") && once.contains("words about six"), "both went: {once:?}");
    // The note of line 5 is written over; the one of line 6 is as it was handed over.
    open(cx, &scene);
    write(cx, &scene, "changed 5", "other words about five");
    let kept = notes(cx, &scene);
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert_eq!(kept[0].sent, diff::Sent::Edited, "words written over a note that went make it ready again");
    assert!(matches!(kept[1].sent, diff::Sent::To { .. }), "the other is as it was handed over");
    assert_eq!(diff::tally(&kept).ready(), 1);
    assert!(described(cx, &scene).contains("(edited)"), "{}", described(cx, &scene));
    // The key hands over what is ready, and nothing that went already.
    press(cx, &scene, "cmd-l");
    let twice = told(cx, &scene);
    assert!(twice.contains("other words about five"), "the note that was written over went: {twice:?}");
    assert_eq!(twice.matches("words about six").count(), 1, "the one that was not written over did not go again: {twice:?}");
    let kept = notes(cx, &scene);
    assert!(kept.iter().all(|note| matches!(note.sent, diff::Sent::To { .. })), "both say that they went now: {kept:?}");
}

#[gpui_kit::test]
fn the_key_does_nothing_when_every_note_went_and_none_was_written_over(cx: &mut TestAppContext) {
    let folder = project("note-twice");
    let scene = scene(cx, &folder.0);
    open(cx, &scene);
    write(cx, &scene, "changed 5", "words about five");
    press(cx, &scene, "cmd-l");
    let once = told(cx, &scene);
    assert!(once.contains("words about five"), "{once:?}");
    open(cx, &scene);
    press(cx, &scene, "cmd-l");
    assert_eq!(told(cx, &scene), once, "nothing is ready, so nothing is added a second time");
    assert!(scene.workspace.read_with(cx, |ws, _| ws.files.card.peek.is_some()), "and the change is still looked at");
    assert_eq!(notes(cx, &scene).len(), 1, "and the note that went is still on its line");
}

#[gpui_kit::test]
fn edit_on_the_card_of_a_note_opens_its_words_under_its_line_to_be_written_over(cx: &mut TestAppContext) {
    let folder = project("note-edit");
    let scene = scene(cx, &folder.0);
    open(cx, &scene);
    write(cx, &scene, "changed 5", "words about five");
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.comment_edit(0, window, cx))).expect("the window is open");
    frame(cx, &scene);
    let (writing, text) = scene.workspace.read_with(cx, |ws, cx| {
        let writing = ws.files.card.peek.as_ref().is_some_and(|peek| peek.writing.is_some());
        (writing, ws.files.card.field.as_ref().map(|field| field.read(cx).text().to_string()))
    });
    assert!(writing, "the place for the words opened under the line of the note");
    assert_eq!(text.as_deref(), Some("words about five"), "with the words that were put down");
}

/// The notes of a hunk that has a line put in at the end and one taken out first: `lines[0]` is the old file's line 1, `lines[2]` the new file's line 2.
fn sample() -> diff::Diff {
    diff::parse("@@ -1,2 +1,2 @@\n-old line\n+new line\n context\n")
}

#[test]
fn the_card_of_a_note_says_its_line_and_how_it_stands_with_the_agent() {
    let shown = sample();
    let mut note = diff::Comment::on("README.md", &shown.hunks[0].lines[1], "Add the build command too.");
    let facts = kit::note_facts(&note);
    assert_eq!((facts.place.as_str(), facts.mood, facts.state.as_str()), ("line 1", kit::Mood::New, ""), "a note that is new says nothing of the agent");
    assert_eq!(facts.words, "Add the build command too.");

    note.hand_over("Alpha", std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000));
    let facts = kit::note_facts(&note);
    assert_eq!(facts.mood, kit::Mood::Sent);
    // The head line of the card says that it went and when, in a few words (it cut `added to Clau…` before); to whom is the tip's.
    // Mended: the word is `added`, as the button's is (`Add to prompt`): the comments go on the prompt, and nothing is sent until the person sends the message.
    assert!(facts.state.starts_with("added · "), "it went: {}", facts.state);
    assert_eq!(facts.state.chars().count(), "added · 16:02".chars().count(), "and when, as hours and minutes: {}", facts.state);
    assert!(facts.state_whole.starts_with("added to Alpha · "), "to whom, in the tip: {}", facts.state_whole);
    assert!(facts.state_whole.ends_with(&facts.state["added · ".len()..]), "at the same time: {}", facts.state_whole);

    note.rewrite("Add the build command, and the test one.".to_string());
    let facts = kit::note_facts(&note);
    assert_eq!((facts.mood, facts.state.as_str(), facts.words.as_str()), (kit::Mood::Edited, "edited, not added", "Add the build command, and the test one."));

    let old = diff::Comment::on("README.md", &shown.hunks[0].lines[0], "Why was this taken out?");
    assert_eq!(kit::note_facts(&old).place, "old line 1", "a line that was taken out has the number of the old file");
}

#[test]
fn the_time_a_note_went_is_the_hours_and_minutes_of_the_day() {
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let minutes = |words: String| -> u32 {
        let (hours, minutes) = words.split_once(':').expect("hours and minutes");
        hours.parse::<u32>().expect("hours") * 60 + minutes.parse::<u32>().expect("minutes")
    };
    let (here, later) = (kit::clock_of(at), kit::clock_of(at + std::time::Duration::from_secs(90 * 60)));
    assert_eq!(here.len(), 5, "two digits, a colon and two digits: {here}");
    assert_eq!((minutes(here) + 90) % 1440, minutes(later), "ninety minutes later is ninety minutes later on the clock");
}

#[test]
fn the_bar_says_how_many_notes_and_where_they_stand_with_the_agent() {
    let tally = |total, files, new, edited, sent| diff::Tally { total, files, new, edited, sent };
    // Mended: the review's lines are comments (not notes) and the state is `added`, not `sent` (see above).
    assert_eq!(review_words(&tally(1, 1, 1, 0, 0), false), "1 comment");
    assert_eq!(review_words(&tally(2, 1, 2, 0, 0), false), "2 comments");
    assert_eq!(review_words(&tally(1, 1, 0, 0, 1), false), "1 comment · added");
    assert_eq!(review_words(&tally(1, 1, 0, 1, 0), false), "1 comment · edited");
    assert_eq!(review_words(&tally(3, 2, 1, 1, 1), false), "3 comments · 1 added · 1 edited");
    assert_eq!(review_words(&tally(2, 2, 2, 0, 0), true), "2 comments in 2 files", "the banner over the changes says the files too");
    assert_eq!(review_words(&tally(1, 1, 0, 0, 1), true), "1 comment in 1 file · added");
}
