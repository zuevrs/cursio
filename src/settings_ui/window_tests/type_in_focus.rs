//! `settingstyping`, the one step that types into the field of the settings that has the keyboard (`typing.rs`): a field is pressed first, as a script presses it, and the text goes
//! into that field and into no other, in place of what was there, whether it is a one-line field of the kit or one of the text areas; with the keyboard in no field nothing is typed
//! and it says so. Nothing here pins a size, a colour or a word.

use super::keyboard_page::touch;
use super::*;

fn type_in_focus(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) -> bool {
    let typed = cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_in_focus(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
    typed
}

fn held_by_branch_prefix(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).fields.branch_prefix.read(cx).text().to_string())
}

fn held_by_search(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).search.read(cx).text().to_string())
}

#[gpui_kit::test]
fn the_text_goes_into_the_field_that_was_pressed_in_place_of_what_was_there_and_into_no_other(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    fold_open(cx, handle, &view, super::roots::MORE_ID);
    super::agent_list::scrolled_to(cx, handle, &view, "branch-prefix-field");
    touch(cx, handle, &view, "branch-prefix-field");
    assert!(type_in_focus(cx, handle, &view, "a b/"), "the field that was pressed has the keyboard");
    assert_eq!(held_by_branch_prefix(cx, &view), "a b/");
    // The field was told as it is by typing: the refusal of a prefix that git would not take is drawn.
    assert!(said(cx, &view).contains("worktrees: branch prefix typed \"a b/\" (refused)"), "{}", said(cx, &view));
    assert!(type_in_focus(cx, handle, &view, "feature/"));
    assert_eq!(held_by_branch_prefix(cx, &view), "feature/", "what was there is replaced");
    assert_eq!(held_by_search(cx, &view), "", "no other field was typed in");
}

#[gpui_kit::test]
fn a_text_area_is_typed_in_as_a_field_is_and_what_listens_is_told(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picks, _listening) = listen(cx, &view);
    // The area is on the tab Workers & access (the tabs of the Agents page), which is shown as a person shows it.
    super::agents_calm::open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    touch(cx, handle, &view, "custom-instructions-field");
    assert!(type_in_focus(cx, handle, &view, "Answer in French."));
    assert_eq!(cx.update(|cx| view.read(cx).instructions.read(cx).value().to_string()), "Answer in French.");
    assert_eq!(cx.update(|cx| view.read(cx).custom_instructions_used(cx)), "Answer in French.".chars().count(), "the count under the area follows what was typed");
    assert!(type_in_focus(cx, handle, &view, "Keep replies short."));
    assert_eq!(cx.update(|cx| view.read(cx).instructions.read(cx).value().to_string()), "Keep replies short.");
    // The step's Return is a new line in a text area.
    assert!(type_in_focus(cx, handle, &view, "one\rtwo"));
    assert_eq!(cx.update(|cx| view.read(cx).instructions.read(cx).value().to_string()), "one\ntwo");
    assert!(picks.borrow().is_empty(), "typing writes nothing; the keyboard leaving or Use does: {:?}", picks.borrow());
}

#[gpui_kit::test]
fn with_the_keyboard_in_no_field_nothing_is_typed_and_it_says_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Projects, &Config::default());
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.take_keyboard(window, cx))).expect("the window is open");
    drawn(cx, handle);
    let prefix = held_by_branch_prefix(cx, &view);
    assert!(!type_in_focus(cx, handle, &view, "typed nowhere"), "the keyboard is on the page, in no field");
    assert_eq!(held_by_branch_prefix(cx, &view), prefix);
    assert_eq!(held_by_search(cx, &view), "");
}
