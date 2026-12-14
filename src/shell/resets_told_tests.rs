//! What the settings are told when a reset of the Diagnostics page is done (`resets.rs`): whether the window had anything to take back, for the button says `Done` only where it had. The shell is
//! GPUI's test platform over sessions that are closed, with the settings window open on its own. What the panels of a window keep is walked in `workspace/resets_tests.rs`.

use super::settings_window_tests::{Opened, ask, open_the_settings, open_view, opened};
use super::*;
use gpui_kit::TestAppContext;

/// The settings are open on a window that has kept nothing: no answer was said yes to, and no panel was given a width by a hand.
fn nothing_kept(cx: &mut TestAppContext) -> (Opened, Entity<SettingsView>) {
    crate::links::apps::reset();
    let o = opened(cx);
    open_the_settings(cx, &o);
    let view = open_view(cx, &o).expect("the settings are open");
    (o, view)
}

fn said_nothing(cx: &mut TestAppContext, view: &Entity<SettingsView>, sizes: bool) -> bool {
    cx.update(|cx| view.read(cx).reset_found_nothing(sizes))
}

#[gpui_kit::test]
fn the_settings_are_told_whether_a_saved_answer_was_forgotten(cx: &mut TestAppContext) {
    let (o, view) = nothing_kept(cx);
    ask(cx, &o, |shell, _, cx| shell.forget_saved_answers(cx));
    assert!(said_nothing(cx, &view, false), "nothing was said yes to: the button says that there was nothing to forget");
    // A kind of link was said yes to: forgetting it is something, and the button says `Done` as it did.
    assert!(crate::links::apps::trust("vscode"));
    ask(cx, &o, |shell, _, cx| shell.forget_saved_answers(cx));
    assert!(!said_nothing(cx, &view, false), "there was one to forget");
    assert!(!crate::links::apps::is_trusted("vscode"), "and it was forgotten");
}
