//! The second question of the clean-up sheet (`Delete branches that are not merged?`) is answered by the same button, at the same place, as the first, and by the same
//! key. A key that repeats and the second click of a double click come at once, before anyone could read the question, and took it for the yes: branches that git does
//! not see as merged were deleted by a press that meant the one before it. For a moment after the question is put the button and Enter do nothing (Escape and
//! Cancel are not held), and a press after it answers as it always did.

use super::*;

#[gpui_kit::test]
fn a_second_click_right_behind_the_one_that_asked_the_second_question_is_no_answer_to_it(cx: &mut TestAppContext) {
    let (base, project) = project("quiet-click");
    let scene = scene(cx, &project, (1000.0, 700.0));
    open(cx, &scene);

    // The click that puts the question, and a second click at once on the same button, as a double click makes them.
    press(cx, &scene, "confirm");
    quiet(cx, &scene, true);
    press(cx, &scene, "confirm");
    let asked = until(cx, &scene, "second question");
    assert!(asked.contains("button: Delete 2 branches anyway"), "the question is still up: {asked}");
    assert!(has(&project, "gone-feature") && has(&project, "gone-merged"), "nothing was deleted by the press that came right behind the question");

    // The question has been read: the next press answers it.
    quiet(cx, &scene, false);
    press(cx, &scene, "confirm");
    until_gone(cx, &scene);
    assert!(!has(&project, "gone-feature") && !has(&project, "gone-merged"), "the press that came after the moment is the yes");
    drop(base);
}

#[gpui_kit::test]
fn a_second_enter_right_behind_the_first_is_no_answer_and_escape_and_cancel_are_not_held_back(cx: &mut TestAppContext) {
    let (base, project) = project("quiet-keys");
    let scene = scene(cx, &project, (1000.0, 700.0));
    open(cx, &scene);

    key(cx, &scene, "enter");
    quiet(cx, &scene, true);
    key(cx, &scene, "enter");
    key(cx, &scene, "enter");
    let asked = until(cx, &scene, "second question");
    assert!(asked.contains("title: Delete branches that are not merged?"), "{asked}");
    assert!(has(&project, "gone-feature") && has(&project, "gone-merged"), "nothing was deleted by the keys that came right behind the question");

    // Going back is not an answer, and is not held: Escape at once, and the question again by Enter, and Cancel at once.
    key(cx, &scene, "escape");
    assert!(report(cx, &scene).contains("task cleanup: project, list, 2 ticked"), "Escape goes back to the list at once");
    key(cx, &scene, "enter");
    quiet(cx, &scene, true);
    press(cx, &scene, "cancel");
    assert!(report(cx, &scene).contains("task cleanup: project, list, 2 ticked"), "Cancel goes back to the list at once");
    assert!(has(&project, "gone-feature") && has(&project, "gone-merged"));
    drop(base);
}

#[gpui_kit::test]
fn a_press_after_the_moment_of_the_clock_answers_the_second_question_as_it_did_before(cx: &mut TestAppContext) {
    let (base, project) = project("quiet-clock");
    let scene = scene(cx, &project, (1000.0, 700.0));
    open(cx, &scene);

    press(cx, &scene, "confirm");
    until(cx, &scene, "second question");
    // The real clock: a person who read the question and pressed is a second away, and half a second is more than the moment.
    std::thread::sleep(Duration::from_millis(600));
    press(cx, &scene, "confirm");
    until_gone(cx, &scene);
    assert!(!has(&project, "gone-feature") && !has(&project, "gone-merged"), "the press after the moment answered the question");
    drop(base);
}
