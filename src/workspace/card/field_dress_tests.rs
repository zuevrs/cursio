//! The names and the title that a person is typing when the scheme changes (b304, fix95 p6): the name of a tab in the strip, the name in the menu of
//! marks, the name of a session or a tab in the Sessions card, the name of a new file or folder in the foot of the Files panel, and the title of a
//! pull request. Each is kept by what opened it for as long as it stays open, and each was told of nothing, so a window that follows the system from
//! light to dark while one is open drew its ink in the scheme it had been made in. `Workspace::set_scheme` tells the palette and the fields of the
//! Files panel; `fields_dress` tells these.

use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::files_choice::{Make, NewEntry};
use crate::workspace::popover_kit::window;
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn scene(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "main", window, cx);
        ws
    })
}

/// The window goes to the other family's own scheme, as it does when the system changes or a person picks one: what a field should be told.
fn change_scheme(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Theme {
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let other = if ws.theme.appearance == Appearance::Dark { Appearance::Light } else { Appearance::Dark };
            ws.set_scheme(crate::theme::schemes::default_for(other), window, cx);
            ws.theme
        })
    })
    .expect("the window is open")
}

/// The field is in the scheme that the window went to; and the scheme did change, or the test proves nothing.
fn told_after_a_change(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>, field: &Entity<Field>, what: &str) {
    let before = cx.update(|cx| field.read(cx).theme());
    let told = change_scheme(cx, handle, ws);
    assert_ne!(told, before, "{what}: the scheme changed");
    assert_eq!(cx.update(|cx| field.read(cx).theme()), told, "{what} is in the scheme that the window changed to");
}

#[gpui_kit::test]
fn the_name_of_a_tab_that_is_being_typed_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.start_rename(0, window, cx))).expect("the window is open");
    let field = cx.update(|cx| ws.read(cx).renaming.as_ref().expect("the name is being typed").field.clone());
    told_after_a_change(cx, handle, &ws, &field, "the name of a tab in the strip");
}

#[gpui_kit::test]
fn the_name_in_the_menu_of_marks_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.open_mark_menu(1, 100.0, window, cx))).expect("the window is open");
    let field = cx.update(|cx| ws.read(cx).mark_menu.as_ref().expect("the menu of marks is open").name.clone());
    told_after_a_change(cx, handle, &ws, &field, "the name in the menu of marks");
}

#[gpui_kit::test]
fn the_name_of_a_session_or_a_tab_in_the_card_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx);
    let tab = cx.update(|cx| ws.read(cx).tabs[0].id);
    // The naming is ended at a drawing when the panel of the sessions is shut, so the panel is open.
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            ws.files.sessions.open = true;
            ws.start_naming(NameFor::Tab(tab), "main", window, cx);
        })
    })
    .expect("the window is open");
    let field = cx.update(|cx| ws.read(cx).files.card.naming_field_here().expect("a name is being typed in the card"));
    told_after_a_change(cx, handle, &ws, &field, "the name in the Sessions card");
}

#[gpui_kit::test]
fn the_name_of_a_new_file_in_the_foot_of_the_files_panel_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx);
    // The line that `new_open` makes when the Files panel has a folder; the stand-in window has none, so the line is put where it would stand.
    cx.update_window(handle, |_, window, cx| {
        ws.update(cx, |ws, cx| {
            let theme = ws.theme;
            let field = cx.new(|cx| Field::new("Name it, like src/notes.md", theme, 12.5, window, cx));
            ws.files.card.new_entry = Some(NewEntry { field, trouble: None, make: Make::File });
        })
    })
    .expect("the window is open");
    let field = cx.update(|cx| ws.read(cx).files.card.new_entry.as_ref().expect("the line of the new file is open").field.clone());
    told_after_a_change(cx, handle, &ws, &field, "the name of a new file");
}

#[gpui_kit::test]
fn the_title_of_a_pull_request_in_its_sheet_is_told_when_the_scheme_changes(cx: &mut TestAppContext) {
    let (_guard, handle, ws) = scene(cx);
    cx.update_window(handle, |_, window, cx| ws.update(cx, |ws, cx| ws.ship_open_sheet(window, cx))).expect("the window is open");
    let field = cx.update(|cx| ws.read(cx).files.card.ship.sheet.as_ref().expect("the sheet is open").title.clone());
    told_after_a_change(cx, handle, &ws, &field, "the title of a pull request");
}
