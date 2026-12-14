//! The two resets of the Diagnostics page on the window's side (`resets.rs`, his b6168): the widths that a hand gave to the panels are let go of and the pages they show stay, and the yes that the
//! window kept (a kind of link that opens without asking, a line of a key that runs a program) is taken back from the layout it writes while the rest of that layout is as it was.

use super::door_tests::{quiet_workspace, tab_of};
use super::files_panel::Made;
use super::popover_kit::window;
use super::*;
use crate::config::PanelState;
use gpui_kit::TestAppContext;

fn open(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws
    })
}

#[gpui_kit::test]
fn every_width_that_a_hand_gave_is_let_go_of_and_the_page_of_the_panel_stays(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.sidebar.width = Some(420.0);
            ws.sidebar.width_right = Some(310.0);
            ws.files.width = Made::of_saved(Some(0.7), None);
            ws.files.tree_width = Some(333.0);
            // A Tab that is not in front put its own width and page away.
            ws.files.memory.restore(99, &PanelState { width: None, ratio: Some(0.2), page: Some("changes".to_string()) });
            let before = ws.state(cx);
            assert_eq!((before.sidebar_width, before.sidebar_width_right, before.files_tree_width), (Some(420.0), Some(310.0), Some(333.0)));
            assert!(before.files_ratio.is_some(), "the panel was made wider than it begins");

            assert!(ws.reset_panel_sizes(cx), "a hand had given widths: the Settings say `Done`");

            let after = ws.state(cx);
            assert_eq!((after.sidebar_width, after.sidebar_width_right, after.files_tree_width), (None, None, None));
            assert_eq!((after.files_ratio, after.files_width), (None, None));
            let other = ws.panel_saved_for(99).expect("the Tab that put its panel away still has it");
            assert_eq!((other.ratio, other.width), (None, None), "its width went too");
            assert_eq!(other.page.as_deref(), Some("changes"), "and its page stayed");
            // Nothing else of the layout changed.
            assert_eq!(after.tabs.len(), before.tabs.len());
            assert_eq!(after.active, before.active);
            assert_eq!(after.files, before.files);
            assert!(!ws.reset_panel_sizes(cx), "none is kept the second time: the Settings say that there was nothing to reset");
        })
    });
}

#[gpui_kit::test]
fn a_kept_yes_is_taken_back_from_the_layout_and_the_rest_of_the_layout_is_as_it_was(cx: &mut TestAppContext) {
    crate::links::apps::reset();
    let (_guard, _handle, view) = open(cx);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            assert!(crate::links::apps::trust("vscode") && crate::links::apps::trust("slack"));
            assert!(ws.key_run.allow("~/bin/thing --now"));
            let before = ws.state(cx);
            assert_eq!(before.trusted_link_schemes, ["vscode", "slack"]);
            assert_eq!(before.key_runs_allowed, ["~/bin/thing --now"]);

            assert!(ws.forget_saved_answers(cx), "there was something to forget");

            let after = ws.state(cx);
            assert!(after.trusted_link_schemes.is_empty(), "{:?}", after.trusted_link_schemes);
            assert!(after.key_runs_allowed.is_empty(), "{:?}", after.key_runs_allowed);
            assert!(!ws.key_run.is_allowed("~/bin/thing --now"), "the line asks again");
            assert!(!crate::links::apps::is_trusted("vscode"), "and so does the kind of link");
            assert_eq!(after.tabs.len(), before.tabs.len());
            assert_eq!(after.projects, before.projects);
            assert!(!ws.forget_saved_answers(cx), "nothing is left to forget the second time");
        })
    });
}
