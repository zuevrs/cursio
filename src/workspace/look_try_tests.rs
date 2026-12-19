//! A look that the settings point at is worn by the window while they do (`try_choice`) and is not kept: `untry_choice` puts back the look the window wore, the
//! way the picker's Escape does, and a look that was chosen while it was on is the one that stays.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::theme::custom::edit::{TRYING_ID, TRYING_NAME};
use crate::theme::{Appearance, schemes};
use alacritty_terminal::vte::ansi::Rgb;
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

/// Colours of the kind that the editor of a scheme tries on: Nord's, with a background of their own, under the id that no list of looks has.
fn typed(background: Rgb) -> Scheme {
    let nord = *schemes::find("nord").expect("Nord is built in");
    let mut colours = Scheme { id: TRYING_ID, name: TRYING_NAME, ..nord };
    colours.term.bg = background;
    colours
}

fn try_colours(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, colours: Scheme) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.try_colours(&colours, window, cx))).expect("the window is open");
}

fn put_colours_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.put_colours_back(window, cx))).expect("the window is open");
}

/// The colours of the window now, and what the window makes of `look` with the settings it has: the two are the same when the window wears `look`.
fn dressed_in(cx: &mut TestAppContext, workspace: &Entity<Workspace>, look: &Scheme) -> (Theme, Theme) {
    workspace.read_with(cx, |ws, _| (ws.theme, ws.look.dress(look)))
}

#[gpui_kit::test]
fn a_window_that_is_dressed_again_while_the_editor_tries_colours_keeps_them_and_goes_back_to_the_look_it_wore(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    choose(cx, handle, &workspace, ThemeChoice::from_word("gruvbox-dark"));
    let colours = typed(Rgb { r: 0x10, g: 0x20, b: 0x30 });
    try_colours(cx, handle, &workspace, colours);
    assert_eq!(worn(cx, &workspace), TRYING_ID);
    // Each thing that dresses the window again: the window itself (the style, the glass, the system's transparency), and the settings of the contrast of the words, of the tint,
    // of the colours of a change and of the terminals' table. A file taken up from another window or by a hand does any of them while the sheet is open.
    let dressings: [fn(&mut Workspace, &mut Window, &mut Context<Workspace>); 5] = [
        |ws, window, cx| ws.dress_again(window, cx),
        |ws, window, cx| ws.set_text_contrast(crate::config::TextContrast::Higher, window, cx),
        |ws, window, cx| ws.set_tint_with_theme(false, window, cx),
        |ws, window, cx| ws.set_diff_colours(crate::config::DiffColours::HighContrast, window, cx),
        |ws, window, cx| ws.set_extended_palettes(true, true, window, cx),
    ];
    for (at, dress) in dressings.into_iter().enumerate() {
        handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| dress(ws, window, cx))).expect("the window is open");
        assert_eq!(worn(cx, &workspace), TRYING_ID, "dressing {at}: the window is still in the colours that are tried, and not in Cursio's own look");
        let (theme, expected) = dressed_in(cx, &workspace, &colours);
        assert_eq!(theme, expected, "dressing {at}: and they are dressed as the window dresses a look now, with the setting that moved");
        assert_eq!(kept(cx, &workspace), "gruvbox-dark", "dressing {at}: what a save would write is still the look that was worn");
    }
    put_colours_back(cx, handle, &workspace);
    assert_eq!(worn(cx, &workspace), "gruvbox-dark", "the way back is the look that was worn before the first colour was tried");
    assert_eq!(kept(cx, &workspace), "gruvbox-dark");
    let (theme, expected) = dressed_in(cx, &workspace, schemes::find("gruvbox-dark").expect("built in"));
    assert_eq!(theme, expected, "and it is dressed with the settings that moved meanwhile");
}

/// The control of the one above: where nothing is tried by the editor, a window that is dressed again is dressed in the look it wears, and a look of the list that the picker or the
/// settings are on is found by its id as it always was, with the way back kept.
#[gpui_kit::test]
fn a_window_that_is_dressed_again_wears_the_look_it_wears_and_a_look_that_is_tried_stays_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    choose(cx, handle, &workspace, ThemeChoice::from_word("gruvbox-dark"));
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_text_contrast(crate::config::TextContrast::Higher, window, cx)))
        .expect("the window is open");
    let gruvbox = *schemes::find("gruvbox-dark").expect("built in");
    let (theme, expected) = dressed_in(cx, &workspace, &gruvbox);
    assert_eq!(worn(cx, &workspace), "gruvbox-dark");
    assert_eq!(theme, expected, "with nothing tried, the look that is worn is dressed again as it was");
    try_on(cx, handle, &workspace, ThemeChoice::from_word("nord"));
    handle
        .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_text_contrast(crate::config::TextContrast::Normal, window, cx)))
        .expect("the window is open");
    let nord = *schemes::find("nord").expect("built in");
    let (theme, expected) = dressed_in(cx, &workspace, &nord);
    assert_eq!(worn(cx, &workspace), "nord", "a look that is only tried is the one that is dressed again");
    assert_eq!(theme, expected);
    assert_eq!(kept(cx, &workspace), "gruvbox-dark", "and the look that a save would write is the one that was worn");
    put_back(cx, handle, &workspace);
    assert_eq!(worn(cx, &workspace), "gruvbox-dark");
}

#[gpui_kit::test]
fn a_window_that_is_made_while_a_look_or_colours_are_tried_is_made_in_the_look_that_is_kept(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    choose(cx, handle, &workspace, ThemeChoice::from_word("gruvbox-dark"));
    // What a computer that is reached and a window taken out for an agent are dressed in.
    let made_in = |cx: &mut TestAppContext| {
        handle
            .update(cx, |_, window, cx| workspace.update(cx, |ws, cx| (ws.scheme_for_a_new_window().id, ws.agent_setup(window, cx).scheme.id)))
            .expect("the window is open")
    };
    assert_eq!(made_in(cx), ("gruvbox-dark", "gruvbox-dark"), "at rest it is the look that is worn");
    try_on(cx, handle, &workspace, ThemeChoice::from_word("nord"));
    assert_eq!(worn(cx, &workspace), "nord");
    assert_eq!(made_in(cx), ("gruvbox-dark", "gruvbox-dark"), "a look that the settings or the picker are on is not handed on to a window that has no way back from it");
    put_back(cx, handle, &workspace);
    try_colours(cx, handle, &workspace, typed(Rgb { r: 0x10, g: 0x20, b: 0x30 }));
    assert_eq!(worn(cx, &workspace), TRYING_ID);
    assert_eq!(made_in(cx), ("gruvbox-dark", "gruvbox-dark"), "colours that the editor tries are no look at all, and are not handed on either");
    put_colours_back(cx, handle, &workspace);
    assert_eq!(made_in(cx), ("gruvbox-dark", "gruvbox-dark"), "and with nothing tried it is the look that is worn");
}
