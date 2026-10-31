//! The window that moves with the system between two looks of the person's own (`theme_light`, `theme_dark`; `build104` t1): in `auto` with
//! either side said it wears the look of the side the system is on, follows it when it turns while the window is open, and leaves the
//! windows that are not in `auto` (a named theme, a look picked by hand) as they were. Plain `auto`, with no side said, follows too, in
//! Cursio's own two looks (`fix157` t2). The system is a value the tests hand over (`follow_system`): GPUI's test platform is always
//! light, and the real watcher is `system_look.rs`.
use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::theme::{Appearance, schemes};
use gpui_kit::{AnyWindowHandle, TestAppContext};

fn pair(light: &str, dark: &str) -> Config {
    Config { theme_light: ThemeChoice::from_word(light), theme_dark: ThemeChoice::from_word(dark), ..Config::default() }
}

fn worn(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> &'static str {
    workspace.read_with(cx, |ws, _| ws.theme.scheme)
}

/// What the system turning does to the window: whether the look changed.
fn system_is(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, system: Appearance) -> bool {
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.follow_system(system, window, cx))).expect("the window is open")
}

/// The window as the shell leaves it after the file said `config`: the config taken up, and the theme chosen again as `auto`.
fn in_auto_with(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, config: &Config) {
    workspace.update(cx, |ws, cx| ws.apply_config(config, cx));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_theme(config.theme, window, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn a_window_in_auto_with_a_pair_wears_the_side_the_system_is_on_and_moves_when_it_turns(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    in_auto_with(cx, handle, &workspace, &pair("solarized-light", "nord"));
    assert_eq!(worn(cx, &workspace), "solarized-light", "the system of a test is light");
    assert!(workspace.read_with(cx, |ws, _| ws.follows_the_system()));
    assert!(system_is(cx, handle, &workspace, Appearance::Dark), "the system turned dark: the look changed");
    assert_eq!(worn(cx, &workspace), "nord");
    assert!(!system_is(cx, handle, &workspace, Appearance::Dark), "told again of the same side, nothing changes");
    assert!(system_is(cx, handle, &workspace, Appearance::Light));
    assert_eq!(worn(cx, &workspace), "solarized-light");
    // Over and over, a hundred times: it ends where the system is.
    for flip in 0..100 {
        system_is(cx, handle, &workspace, if flip % 2 == 0 { Appearance::Dark } else { Appearance::Light });
    }
    assert_eq!(worn(cx, &workspace), "solarized-light");
}

#[gpui_kit::test]
fn a_side_that_is_not_said_is_cursios_own_and_the_window_still_follows(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    in_auto_with(cx, handle, &workspace, &pair("auto", "dracula"));
    assert_eq!(worn(cx, &workspace), schemes::default_for(Appearance::Light).id);
    system_is(cx, handle, &workspace, Appearance::Dark);
    assert_eq!(worn(cx, &workspace), "dracula");
    system_is(cx, handle, &workspace, Appearance::Light);
    assert_eq!(worn(cx, &workspace), schemes::default_for(Appearance::Light).id);
}

#[gpui_kit::test]
fn a_named_theme_and_a_look_picked_by_hand_are_the_persons_word_and_do_not_follow(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let named = Config { theme: ThemeChoice::from_word("gruvbox-dark"), ..pair("solarized-light", "nord") };
    in_auto_with(cx, handle, &workspace, &named);
    assert_eq!(worn(cx, &workspace), "gruvbox-dark");
    assert!(!system_is(cx, handle, &workspace, Appearance::Dark));
    assert_eq!(worn(cx, &workspace), "gruvbox-dark", "a named theme ignores the pair");

    // Back in auto, a look picked in the palette stays until Auto is chosen again.
    in_auto_with(cx, handle, &workspace, &pair("solarized-light", "nord"));
    assert_eq!(worn(cx, &workspace), "solarized-light");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.keep_scheme("dracula", window, cx))).unwrap();
    assert_eq!(worn(cx, &workspace), "dracula");
    assert!(!workspace.read_with(cx, |ws, _| ws.follows_the_system()), "a pick is the person's word");
    assert!(!system_is(cx, handle, &workspace, Appearance::Dark));
    assert_eq!(worn(cx, &workspace), "dracula");
    // Choosing Auto again hands the window back to the system.
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.choose_theme(ThemeChoice::Auto, window, cx))).unwrap();
    assert_eq!(worn(cx, &workspace), "solarized-light");
    assert!(system_is(cx, handle, &workspace, Appearance::Dark));
    assert_eq!(worn(cx, &workspace), "nord");
}

#[gpui_kit::test]
fn a_pair_that_is_edited_while_the_window_is_open_is_worn_for_the_side_the_system_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    in_auto_with(cx, handle, &workspace, &pair("solarized-light", "nord"));
    workspace.update(cx, |ws, cx| ws.apply_config(&pair("gruvbox-light", "nord"), cx));
    assert!(system_is(cx, handle, &workspace, Appearance::Light), "the shell tells the window after a change of the pair");
    assert_eq!(worn(cx, &workspace), "gruvbox-light");
}

#[gpui_kit::test]
fn a_look_that_is_gone_or_of_the_other_kind_is_worn_as_it_is_said_or_as_cursios_own(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    // A look of the person's own whose file was taken away: Cursio's own for that side, and nothing is broken.
    in_auto_with(cx, handle, &workspace, &pair("imported-ghostty-gone-for-good", "nord"));
    assert_eq!(worn(cx, &workspace), schemes::default_for(Appearance::Light).id);
    // A dark look in the light side is allowed.
    in_auto_with(cx, handle, &workspace, &pair("nord", "solarized-light"));
    assert_eq!(worn(cx, &workspace), "nord");
    system_is(cx, handle, &workspace, Appearance::Dark);
    assert_eq!(worn(cx, &workspace), "solarized-light");
}

#[gpui_kit::test]
fn a_picker_that_was_trying_a_look_on_when_the_system_turned_is_not_put_back_over_the_new_one(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    in_auto_with(cx, handle, &workspace, &pair("solarized-light", "nord"));
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.preview_scheme("dracula", window, cx))).unwrap();
    system_is(cx, handle, &workspace, Appearance::Dark);
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.end_preview(window, cx))).unwrap();
    assert_eq!(worn(cx, &workspace), "nord", "the picker's Escape has nothing old to put back");
}

#[gpui_kit::test]
fn every_machines_window_follows_and_each_keeps_its_own_look_of_the_two_sides(cx: &mut TestAppContext) {
    let (_guard, handle, first) = window(cx, quiet_workspace);
    let second = handle.update(cx, |_, window, cx| cx.new(|cx| quiet_workspace(window, cx))).expect("the window is open");
    for workspace in [&first, &second] {
        in_auto_with(cx, handle, workspace, &pair("catppuccin-latte", "tokyo-night"));
    }
    for workspace in [&first, &second] {
        system_is(cx, handle, workspace, Appearance::Dark);
    }
    assert_eq!((worn(cx, &first), worn(cx, &second)), ("tokyo-night", "tokyo-night"));
    // The key that switches light and dark goes to the look each side was last in, which here are the two of the pair.
    handle.update(cx, |_, window, cx| first.update(cx, |ws, cx| ws.apply_theme(Appearance::Light, window, cx))).unwrap();
    assert_eq!(worn(cx, &first), "catppuccin-latte");
    assert!(!first.read_with(cx, |ws, _| ws.follows_the_system()), "pressing it is a pick, and a pick stays");
    assert_eq!(worn(cx, &second), "tokyo-night", "the other machine is not asked");
}

// `fix157` t2: plain `auto`, no side said, follows the Mac too. This test is the old pin `plain_auto_is_what_it_was_and_does_not_follow_while_the_window_is_open`
// mended to the new fact: `build104` pinned that the look is read once, when Cursio opens, and does not move while the window is open; a person who never set a
// pair expects the window to turn with the Mac as every other app does. It goes through the same place as the pair does, `follow_system`, and the two looks are
// Cursio's own.
#[gpui_kit::test]
fn plain_auto_wears_cursios_own_for_the_side_the_system_is_on_and_moves_when_it_turns(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    in_auto_with(cx, handle, &workspace, &Config::default());
    let (light, dark) = (schemes::default_for(Appearance::Light).id, schemes::default_for(Appearance::Dark).id);
    assert_eq!(worn(cx, &workspace), light, "the system of a test is light");
    assert!(system_is(cx, handle, &workspace, Appearance::Dark), "the Mac turned dark: a window in plain auto moved with it");
    assert_eq!(worn(cx, &workspace), dark);
    assert!(workspace.read_with(cx, |ws, _| ws.follows_the_system()), "plain auto is the system's, with or without a pair");
    assert!(!system_is(cx, handle, &workspace, Appearance::Dark), "told again of the same side, nothing changes");
    assert!(system_is(cx, handle, &workspace, Appearance::Light));
    assert_eq!(worn(cx, &workspace), light);
    for flip in 0..100 {
        system_is(cx, handle, &workspace, if flip % 2 == 0 { Appearance::Dark } else { Appearance::Light });
    }
    assert_eq!(worn(cx, &workspace), light, "a hundred turns end where the system is");
}

#[gpui_kit::test]
fn two_windows_in_plain_auto_both_follow_and_the_one_whose_look_was_picked_by_hand_stays(cx: &mut TestAppContext) {
    let (_guard, handle, first) = window(cx, quiet_workspace);
    let second = handle.update(cx, |_, window, cx| cx.new(|cx| quiet_workspace(window, cx))).expect("the window is open");
    for workspace in [&first, &second] {
        in_auto_with(cx, handle, workspace, &Config::default());
    }
    handle.update(cx, |_, window, cx| second.update(cx, |ws, cx| ws.keep_scheme("dracula", window, cx))).unwrap();
    for workspace in [&first, &second] {
        system_is(cx, handle, workspace, Appearance::Dark);
    }
    assert_eq!(worn(cx, &first), schemes::default_for(Appearance::Dark).id, "the window in plain auto moved");
    assert_eq!(worn(cx, &second), "dracula", "a look picked by hand is the person's word and stays");
    for workspace in [&first, &second] {
        system_is(cx, handle, workspace, Appearance::Light);
    }
    assert_eq!(worn(cx, &first), schemes::default_for(Appearance::Light).id);
    assert_eq!(worn(cx, &second), "dracula");
}

#[gpui_kit::test]
fn a_named_theme_with_no_pair_never_follows_the_system(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    for word in ["nord", "dark", "light"] {
        in_auto_with(cx, handle, &workspace, &Config { theme: ThemeChoice::from_word(word), ..Config::default() });
        let before = worn(cx, &workspace);
        assert!(!workspace.read_with(cx, |ws, _| ws.follows_the_system()), "{word} is named");
        assert!(!system_is(cx, handle, &workspace, Appearance::Dark), "{word}: the Mac turned dark");
        assert!(!system_is(cx, handle, &workspace, Appearance::Light), "{word}: the Mac turned light");
        assert_eq!(worn(cx, &workspace), before, "{word} stays");
    }
}
