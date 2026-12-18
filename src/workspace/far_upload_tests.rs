//! A file of this Mac chosen for a folder of another computer (`far_upload`): the system's panel is asked for ONE file and no folder, what it answers goes to the settings together with the
//! folder, and a panel that is closed with no file changes nothing. Nothing is sent from here: the sheet in the settings is shown, and its own press sends. The panel is GPUI's test platform's,
//! which a test answers.

use super::*;
use crate::settings_ui::Computing;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::workspace::agent_door_tests::window_of;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

type Heard = Rc<RefCell<Vec<(String, Computing)>>>;

/// The window of a Computer, and what it asks the settings to do.
fn window_of_a_computer(cx: &mut TestAppContext, home: &TestHome) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, Heard, gpui_kit::Subscription) {
    let (guard, handle, ws) = window_of(cx, home, &[(61, "zsh")], true);
    cx.update(|cx| ws.update(cx, |ws, _| ws.machine = Some("build-box".to_string())));
    let heard: Heard = Rc::default();
    let into = heard.clone();
    let sub = cx.update(|cx| {
        cx.subscribe(&ws, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::ComputerDo(name, what) = event {
                into.borrow_mut().push((name.clone(), what.clone()));
            }
        })
    });
    (guard, handle, ws, heard, sub)
}

#[gpui_kit::test]
fn the_panel_asks_for_one_file_and_what_it_gives_goes_to_the_settings_with_the_folder(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("far-upload-chosen");
    let home = TestHome::new("far-upload-chosen");
    let (_guard, _handle, ws, heard, _sub) = window_of_a_computer(cx, &home);
    assert!(!cx.did_prompt_for_paths());
    cx.update(|cx| ws.update(cx, |ws, cx| ws.choose_file_to_send("/srv/in".to_string(), cx)));
    assert!(cx.did_prompt_for_paths(), "the system's own panel is asked for");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple, "one file, and no folder: {options:?}");
        Some(vec![PathBuf::from("/Users/me/notes.txt")])
    });
    cx.run_until_parked();
    assert_eq!(*heard.borrow(), [("build-box".to_string(), Computing::Upload { file: "/Users/me/notes.txt".to_string(), folder: "/srv/in".to_string() })]);
}

#[gpui_kit::test]
fn a_panel_that_is_closed_with_no_file_changes_nothing(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("far-upload-closed");
    let home = TestHome::new("far-upload-closed");
    let (_guard, _handle, ws, heard, _sub) = window_of_a_computer(cx, &home);
    cx.update(|cx| ws.update(cx, |ws, cx| ws.choose_file_to_send("/srv/in".to_string(), cx)));
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    cx.run_until_parked();
    assert!(heard.borrow().is_empty(), "nothing is asked of the settings: {:?}", heard.borrow());
}
