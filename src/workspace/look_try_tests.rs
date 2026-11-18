//! A look that the settings point at is worn by the window while they do (`try_choice`) and is not kept: `untry_choice` puts back the look the window wore, the
//! way the picker's Escape does, and a look that was chosen while it was on is the one that stays.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::theme::{Appearance, schemes};
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn worn(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> &'static str {
    workspace.read_with(cx, |ws, _| ws.theme.scheme)
}

fn kept(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> &'static str {
    workspace.read_with(cx, |ws, _| ws.kept_scheme())
}

fn try_on(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, choice: ThemeChoice) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.try_choice(choice, window, cx))).expect("the window is open");
}

fn put_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.untry_choice(window, cx))).expect("the window is open");
}

fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, choice: ThemeChoice) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_theme(choice, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_look_that_is_tried_is_worn_and_not_kept_and_what_was_worn_comes_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    choose(cx, handle, &workspace, ThemeChoice::from_word("gruvbox-dark"));
    try_on(cx, handle, &workspace, ThemeChoice::from_word("nord"));
    assert_eq!(worn(cx, &workspace), "nord", "the look that is tried is on the window");
    assert_eq!(kept(cx, &workspace), "gruvbox-dark", "and a save would still write the look that was worn");
    // From one look to the next the way back is still the first one.
    try_on(cx, handle, &workspace, ThemeChoice::from_word("dracula"));
    assert_eq!(worn(cx, &workspace), "dracula");
    put_back(cx, handle, &workspace);
    assert_eq!(worn(cx, &workspace), "gruvbox-dark", "put back, the window wears what it wore before the first look was tried");
    put_back(cx, handle, &workspace);
    assert_eq!(worn(cx, &workspace), "gruvbox-dark", "with nothing tried, putting back moves nothing");
}

#[gpui_kit::test]
fn auto_is_tried_as_the_setting_is_read_and_cursios_own_looks_are_tried_by_their_names(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    choose(cx, handle, &workspace, ThemeChoice::from_word("nord"));
    // The system of a test is light, and no pair is said: Auto is Cursio's own light look.
    try_on(cx, handle, &workspace, ThemeChoice::Auto);
    assert_eq!(worn(cx, &workspace), schemes::default_for(Appearance::Light).id);
    try_on(cx, handle, &workspace, ThemeChoice::Dark);
    assert_eq!(worn(cx, &workspace), schemes::default_for(Appearance::Dark).id);
    put_back(cx, handle, &workspace);
    assert_eq!(worn(cx, &workspace), "nord");
}

#[gpui_kit::test]
fn a_look_that_is_chosen_while_it_is_tried_stays_and_nothing_is_put_back_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    choose(cx, handle, &workspace, ThemeChoice::from_word("gruvbox-dark"));
    try_on(cx, handle, &workspace, ThemeChoice::from_word("nord"));
    choose(cx, handle, &workspace, ThemeChoice::from_word("nord"));
    assert_eq!(kept(cx, &workspace), "nord", "the pick keeps the look that is on");
    put_back(cx, handle, &workspace);
    assert_eq!(worn(cx, &workspace), "nord", "the pointer leaving the look afterwards takes nothing off");
    assert_eq!(kept(cx, &workspace), "nord");
}
