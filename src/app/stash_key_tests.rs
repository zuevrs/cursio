//! Control-S is the key of the field of a Thread and of no other place (`chat_ui::draft_stash`, bound as `Composer > Input` by `bind_keys_with`): where a program runs in a pane (a shell, an
//! editor in it that saves with this key or stops the output with it), in the field of a page, the Files panel and a Find box, the key reaches what is there as it always did, on a PC and on a
//! Mac, and a command that a person gave the key in the window still runs. The window has the app's own keys bound as the app binds them (`prefix_tests`).

use super::prefix_tests::{keys_with, open};
use gpui_kit::TestAppContext;

/// What a pane or a field is when it is not the field of a Thread: a program, a field of a page, the Files panel, a Find box, a page of Settings.
const NOT_A_THREAD: [&str; 5] = ["Terminal", "Input", "FilesPanel", "Find", "Settings"];

/// Every place that is not a Thread's field is told the keys in `pressed`, and no command of the window takes them.
fn every_other_place_hears(cx: &mut TestAppContext, pressed: &[&str]) {
    let _guard = crate::probe::lock_window();
    for place in NOT_A_THREAD {
        let one = open(cx, &keys_with(None, &[]), place);
        for keys in pressed {
            one.press(cx, keys);
        }
        assert_eq!(one.program(), pressed, "{place}: the keys reach what is there");
        assert!(one.ran().is_empty(), "{place}: and no command of the window runs: {:?}", one.ran());
    }
}

#[gpui_kit::test]
fn control_s_and_command_s_reach_a_program_in_a_pane_and_every_field_that_is_not_a_threads_on_a_mac(cx: &mut TestAppContext) {
    every_other_place_hears(cx, &["ctrl-s", "cmd-s"]);
}

#[gpui_kit::test]
fn control_s_reaches_a_program_in_a_pane_and_every_field_that_is_not_a_threads_on_a_pc(cx: &mut TestAppContext) {
    crate::testkit::pc_keys::as_a_pc(|| every_other_place_hears(cx, &["ctrl-s"]));
}

#[gpui_kit::test]
fn a_command_that_a_person_gave_control_s_runs_in_a_pane_as_it_ran_before_every_thread_had_the_key(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let one = open(cx, &keys_with(None, &[("zoom-pane", &["ctrl-s"])]), "Terminal");
    one.press(cx, "ctrl-s");
    assert_eq!(one.ran(), ["zoom pane"], "the person's command ran");
    assert!(one.program().is_empty(), "and the program in the pane did not hear the key: {:?}", one.program());
}
