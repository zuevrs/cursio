//! The step `settingsautomation FIELD TEXT` of a script (b893) types into the form of an Automation through `SettingsView::type_schedule`, which these tests use too. The
//! scene `golden_automation_agents` could not draw the line under the agent field for a word that no card names, because `type` goes to the focused pane and never into
//! the form. What the step relies on: the text of the field is REPLACED, no text empties it (a scene does that before a plain picture), a word that no card names has its
//! line under the field, and a field that the form has not is refused with false and not with a panic.

use super::*;

fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, field: &str, text: &str) -> bool {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_schedule(field, text, window, cx))).expect("the window is open")
}

#[gpui_kit::test]
fn the_step_of_a_script_replaces_the_agent_field_and_a_word_no_card_names_has_its_line_until_the_field_is_emptied(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    drawn(cx, handle);
    let told = said(cx, &view);
    assert!(told.contains("agent \"\"") && !told.contains("agent says:"), "an empty field has no line under it: {told}");

    assert!(typed(cx, handle, &view, "agent", "claudee"));
    let told = said(cx, &view);
    assert!(told.contains("agent \"claudee\"") && told.contains("agent says:"), "a word that no card names is told under the field: {told}");

    assert!(typed(cx, handle, &view, "agent", "claude"));
    let told = said(cx, &view);
    assert!(told.contains("agent \"claude\"") && !told.contains("claudee"), "the word is replaced and not added to: {told}");
    assert!(!told.contains("agent says:"), "and a word that a card names has no line: {told}");

    assert!(typed(cx, handle, &view, "agent", "claudee"));
    assert!(typed(cx, handle, &view, "agent", ""));
    let told = said(cx, &view);
    assert!(told.contains("agent \"\"") && !told.contains("agent says:"), "no text empties the field, which is what a scene does before a plain picture: {told}");
}

#[gpui_kit::test]
fn a_field_that_the_form_has_not_is_refused_and_nothing_changes(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Schedules, &a_schedule());
    drawn(cx, handle);
    click(cx, handle, "schedule-new");
    drawn(cx, handle);
    let before = said(cx, &view);
    for field in ["agnet", "", "Agent", "schedule-form-agent"] {
        assert!(!typed(cx, handle, &view, field, "x"), "{field:?} is no field of the form");
    }
    assert_eq!(said(cx, &view), before, "and the form is as it was");
    for field in ["name", "when", "project", "agent", "prompt", "command"] {
        assert!(typed(cx, handle, &view, field, ""), "{field} is a field of the form");
    }
}
