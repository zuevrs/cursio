//! What closing a tab does with what runs in it, as the window reads it (`close_words.rs` over the table of `close_rule.rs`): a program in front of a shell asks first, a shell at its
//! prompt asks nothing and has nothing to say, and where the person said not to ask the close says after it what it ended. The table itself is tested where it is
//! (`close_rule.rs`); these tests are for the reading of the panes and the switch. No tab here is in a real folder, and no program runs: a pane says which program is in front, as the
//! server of a window tells it (`ask_first_tests.rs`). The test server reads the request to keep a program alive, so where the file says nothing a program here is kept; the tests of what is said about a stop
//! say `closed_tab_keep_secs = 0`, as the file of a person does who wants a close to end what runs.

use super::close_rule::{Plan, Quiet};
use super::*;
use crate::config::{Config, State};
use crate::session::Session;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::Appearance;
use crate::workspace::popover_kit;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// A window with no pane of its own, made with `text` as its file.
fn a_workspace(cx: &mut TestAppContext, text: &str) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let config = Config::parse(text).expect("the file is right");
    popover_kit::window(cx, move |window, cx| {
        let session = Session::connect(false).expect("test session");
        session.close();
        let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
        let scheme = crate::theme::schemes::default_for(Appearance::Dark);
        let mut ws = Workspace::new(scheme, config, session, State::default(), None, machines, window, cx);
        ws._scan = None;
        ws._quiet = None;
        ws._news = None;
        ws.files.watch = None;
        ws.projects.watch = None;
        let ids: Vec<PaneId> = ws.panes.keys().copied().collect();
        for id in ids {
            ws.session.unregister(id);
        }
        ws.tabs.clear();
        ws.panes.clear();
        ws
    })
}

/// A tab of one pane that the server of the test never heard of, with `process` in front: a program (`cursio`) or a shell at its prompt (`zsh`, which holds nothing).
fn attach(ws: &mut Workspace, id: PaneId, process: &str, window: &mut Window, cx: &mut Context<Workspace>) {
    let info = PaneInfo { pid: id + 100, process: process.to_string(), cwd: Some("/tmp".to_string()), ..pane_info_for_test(id) };
    let attached = ws.attach_pane(&info, window, cx);
    ws.session.unregister(attached);
    let tab = ws.next_tab;
    ws.next_tab += 1;
    ws.tabs.push(Tab { id: tab, root: Node::Leaf(attached), focused: attached, name: None, kept_with: None, pinned: false, zoomed: None });
}

#[gpui_kit::test]
fn a_program_in_front_of_a_shell_makes_the_close_ask_and_a_shell_at_its_prompt_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, "ask_before_close_running = true\n");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach(ws, 1, "cursio", window, cx);
            attach(ws, 2, "zsh", window, cx);
            let roster = ws.agents(cx);

            let (work, plan) = ws.tab_plan(&roster, 0, cx);
            assert_eq!(work.programs.len(), 1, "the program is named once");
            assert!(matches!(plan, Plan::Ask { .. }), "and closing its tab asks: {plan:?}");
            assert!(ws.cross_tip(&roster, 0, 0, cx).is_some(), "the cross says what it does for that tab");
            assert!(ws.close_note_of_tab(0, cx).is_some(), "and so does the line of the menu");

            let (work, plan) = ws.tab_plan(&roster, 1, cx);
            assert!(!work.any(), "nothing runs in a shell at its prompt");
            assert_eq!(plan, Plan::Plain, "so closing it asks nothing");
            assert_eq!(ws.cross_tip(&roster, 1, 0, cx), None, "and its cross says nothing more than its name");
            assert_eq!(ws.close_note_of_tab(1, cx), None, "nor does the line of the menu");
        })
    });
}

#[gpui_kit::test]
fn where_the_person_said_not_to_ask_the_plan_is_quiet_and_says_what_it_stops(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, "ask_before_close_running = false\nclosed_tab_keep_secs = 0\n");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach(ws, 1, "cursio", window, cx);
            attach(ws, 2, "zsh", window, cx);
            let roster = ws.agents(cx);

            let (_, plan) = ws.tab_plan(&roster, 0, cx);
            assert_eq!(plan, Plan::Quiet(Quiet::Stops), "the program is stopped, as the file says that nothing is kept");
            assert!(ws.cross_tip(&roster, 0, 0, cx).is_some(), "and the cross tells it before it is pressed");
            assert_eq!(ws.tab_plan(&roster, 1, cx).1, Plan::Plain, "a shell at its prompt is closed as before");
        })
    });
}

#[gpui_kit::test]
fn a_pane_that_is_all_its_tab_has_is_closed_as_its_tab_is(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = a_workspace(cx, "ask_before_close_running = true\n");
    let _ = handle.update(cx, |_, window, cx| {
        workspace.update(cx, |ws, cx| {
            attach(ws, 1, "cursio", window, cx);
            let roster = ws.agents(cx);
            let pane = ws.tabs[0].focused;
            assert_eq!(ws.pane_plan(&roster, pane, cx), ws.tab_plan(&roster, 0, cx), "the same work, the same plan");
        })
    });
}
