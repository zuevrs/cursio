//! A key that is held repeats, and a repeat is nobody's second press (`is_held`): Space on the list of the clean-up sheet ticked and unticked its row at every repeat, and an Enter that
//! was held over the second question answered it as soon as the quiet moment of `quiet_tests` was over, which a held key outlasts.

use super::*;

/// One key-down as a held key sends it: every one after the first has `is_held`.
fn held(cx: &mut TestAppContext, scene: &Scene, name: &str) {
    let event = gpui_kit::KeyDownEvent { keystroke: crate::testkit::keys::parse(name).expect("a key"), is_held: true, prefer_character_input: false };
    cx.update_window(scene.handle, |_, window, cx| scene.workspace.update(cx, |ws, cx| ws.task_key(&event, window, cx))).expect("the window is open");
    frame(cx, scene);
}

#[gpui_kit::test]
fn a_space_that_is_held_on_the_list_ticks_the_row_once_and_not_at_every_repeat(cx: &mut TestAppContext) {
    let (base, project) = project("held-space");
    let scene = scene(cx, &project, (1000.0, 700.0));
    let shown = open(cx, &scene);
    assert!(shown.contains("2 ticked"), "the two branches whose upstream is gone are ticked to begin with: {shown}");
    // The press puts the tick of the first row away, and five repeats come behind it: six turns of a tick are the tick it began with, so a repeat that acts leaves it as it was.
    key(cx, &scene, "space");
    for _ in 0..5 {
        held(cx, &scene, "space");
    }
    let shown = report(cx, &scene);
    assert!(shown.contains("1 ticked"), "the press ticked nothing again by repeating: {shown}");
    drop(base);
}

#[gpui_kit::test]
fn an_enter_that_is_held_over_the_second_question_does_not_answer_it_when_the_quiet_moment_is_over(cx: &mut TestAppContext) {
    let (base, project) = project("held-enter");
    let scene = scene(cx, &project, (1000.0, 700.0));
    open(cx, &scene);
    key(cx, &scene, "enter");
    let asked = until(cx, &scene, "second question");
    assert!(asked.contains("title: Delete branches that are not merged?"), "{asked}");
    // A key that is held for a second and more is held past the quiet moment: the repeats that come after it are not the yes either.
    quiet(cx, &scene, false);
    held(cx, &scene, "enter");
    held(cx, &scene, "enter");
    held(cx, &scene, "enter");
    let still = report(cx, &scene);
    assert!(still.contains("title: Delete branches that are not merged?"), "the question is still up: {still}");
    assert!(has(&project, "gone-feature") && has(&project, "gone-merged"), "nothing was deleted by a repeat");
    // A press that is a press answers it, as it always did.
    key(cx, &scene, "enter");
    until_gone(cx, &scene);
    assert!(!has(&project, "gone-feature") && !has(&project, "gone-merged"), "the press after the repeats is the yes");
    drop(base);
}
