//! A press of the library that waits for its answer says what it is doing where the answer will come: the card of the change is there while the look is made and while the change
//! is made, and it goes when the lines are in. Nothing here reads a word of the card: only that the page says it is working, and when it stops.

use super::*;
use crate::settings_ui::customize::Stand;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

#[gpui_kit::test]
fn a_press_of_the_library_says_that_it_works_until_the_lines_are_in(cx: &mut TestAppContext) {
    let stand = Stand::new("library-working");
    stand.file("library/skills/hollow/notes.txt", "kept in the library by hand\n");
    stand.file("library/skills/fine/SKILL.md", "---\nname: fine\ndescription: Reads\n---\nSteps\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(!seen.contains("library working"), "nothing waits when the page is opened: {seen}");

    // The look comes first, and while it is made the page says so.
    click(cx, handle, "library-remove-skill-hollow");
    let seen = said(cx, &view);
    assert!(seen.contains("library working"), "a press that waits says so at once: {seen}");
    assert!(!seen.contains("library preview: "), "the look is not in yet: {seen}");
    drawn(cx, handle);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(!seen.contains("library working"), "the look is in, so the page is not waiting: {seen}");
    assert!(seen.contains("library preview: "), "{seen}");

    // Apply does it, and while it is made the page says so; when it ends the page says what was done.
    click(cx, handle, "library-apply");
    let seen = said(cx, &view);
    assert!(seen.contains("library working"), "{seen}");
    assert!(!seen.contains("library preview: "), "the question is answered: {seen}");
    drawn(cx, handle);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(!seen.contains("library working"), "the change is made, so the page is not waiting: {seen}");
    assert!(!stand.home().join("library/skills/hollow").exists());
    assert!(stand.home().join("library/skills/fine/SKILL.md").is_file(), "what can be read is not touched");
}

#[gpui_kit::test]
fn a_page_opened_again_lets_go_of_a_wait_whose_answer_will_not_come(cx: &mut TestAppContext) {
    let stand = Stand::new("library-working-let-go");
    stand.file("library/skills/hollow/notes.txt", "kept in the library by hand\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "library-remove-skill-hollow");
    assert!(said(cx, &view).contains("library working"), "the press waits for the look");
    // The page is opened again before the look is in: the read that follows takes the place of the look, so the page must not go on waiting for it.
    cx.update(|cx| view.update(cx, |view, cx| view.library_open(cx)));
    let seen = said(cx, &view);
    assert!(!seen.contains("library working"), "{seen}");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(!seen.contains("library working") && !seen.contains("library preview: "), "nothing waits and no look appears from a press that was let go: {seen}");
}
