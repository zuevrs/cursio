//! The flat list of the Sessions (build4_left_sidebar, group 3): no word of a group stands over any part of it, the pinned sessions come first and then the others newest first.

use super::session_archive_tests::{described, key, past, settle, ROOT};
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{spots, window};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A window whose Sessions (the card of the strip, which the helper asks for) list `list`, with one Thread at work for each of `at_work` (the name of its tab, and which agent it is),
/// each in a tab of its own, as the scripts of the Sessions have them.
pub(super) fn panel_at_work(cx: &mut TestAppContext, at_work: &[(&'static str, &'static str)], list: Vec<sessions::Past>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let tabs = at_work.to_vec();
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        for (ix, (name, _)) in tabs.iter().enumerate() {
            tab_of(&mut ws, &[ix as PaneId + 1], name, window, cx);
        }
        ws.files.following = ws.current_directory(cx);
        let root = PathBuf::from(ROOT);
        ws.files.tree = Some(files::Tree::far(root.clone()));
        ws.ask_for_the_sessions();
        ws.files.card.set_test_earlier(root, list);
        ws
    });
    cx.update(|cx| {
        for (ix, (_, agent)) in at_work.iter().enumerate() {
            let pane = ix as PaneId + 1;
            let terminal = view.read(cx).panes[&pane].terminal.clone();
            terminal.update(cx, |terminal, _| {
                terminal.cwd = Some(PathBuf::from(ROOT));
                terminal.status = Some(crate::wire::PaneStatus {
                    state: crate::wire::AgentState::Working,
                    message: Some("Writing src/lib.rs".into()),
                    serial: 1,
                    task: Some(format!("Task {pane}")),
                    activity: None,
                    agent: Some(agent.to_string()),
                    subagents: Vec::new(),
                    session: Some(format!("flat-running-{pane}")),
                    doing: None,
                });
            });
        }
        view.update(cx, |_, cx| cx.notify());
    });
    (guard, handle, view)
}

// ---- no word over the list ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn no_word_stands_over_any_part_of_the_list_which_is_one_run_of_rows_pinned_first_then_the_newest(cx: &mut TestAppContext) {
    // Four ages that the list used to tell by Today, Yesterday, Earlier this week and Older, and one Thread at work (a tab, and no row of these).
    let list = vec![
        past("flat-1", "Fix the loader", 30),
        past("flat-2", "Write the changelog", 60 * 26),
        past("flat-3", "Tune the build", 60 * 24 * 3),
        past("flat-4", "Rename the parser", 60 * 24 * 30),
    ];
    let (_guard, handle, view) = panel_at_work(cx, &[("Review the plan", "Claude")], list.clone());
    // The oldest is pinned: it goes to the top of the sessions that are over, whatever its age.
    cx.update(|cx| view.update(cx, |ws, cx| ws.mark_session(&key(&list[3]), session_marks::Edit::Pin(true), cx)));
    settle(cx, handle);
    let boxes = spots(cx, handle, "session");
    let words: Vec<&String> = boxes.keys().filter(|name| name.starts_with("sessions-heading-")).collect();
    assert!(words.is_empty(), "no word stands over a part of the list (Running, Pinned, a day): {words:?}");

    // The order, in the harness's words: the pinned one, then the others newest first.
    let said = described(cx, &view);
    let order: Vec<String> = said.lines().filter(|line| line.starts_with("session ")).map(str::to_string).collect();
    let titles = ["Rename the parser", "Fix the loader", "Write the changelog", "Tune the build"];
    assert_eq!(order.len(), titles.len(), "{said}");
    for (line, title) in order.iter().zip(titles) {
        assert!(line.contains(title), "{title} is where the pinned come first and the others follow newest first: {order:?}");
    }
    assert!(order[0].contains("pinned"), "the first row is the pinned one: {}", order[0]);

    // The look of it: the four rows one under the other, with nothing between them (a day's word was 34 points).
    let row_h = calm::session_row_height();
    let rows: Vec<[f32; 4]> = (0..4).map(|n| *boxes.get(&format!("session-earlier-{n}")).unwrap_or_else(|| panic!("row {n} is drawn: {:?}", boxes.keys()))).collect();
    for pair in rows.windows(2) {
        assert!((pair[1][1] - pair[0][1] - row_h).abs() < 0.5, "the rows stand one row apart, no word between them: {pair:?} (a row is {row_h})");
    }
}

// ---- the rows at work and the field ---------------------------------------------------------------------------------------------

// DELETED (his A1089a, rule 8): the tests of rows of the Running group of the old panel at the left (and of the walks and fields that read them): no row of the group is drawn any more, a Thread at work is a row of the list's tabs.
// The two pure rules their tests held (`running_passes`: which rows at work a filter lets through; `kept_lines`: a family is never torn by the field) are gone with the code that was their only caller, the rows of the group `Running`
// that `Card::in_list` (always true now, and removed) shut out of the list.
// The walk of the keys across the row at work and the sessions (`the_keys_walk_the_rows_that_the_field_leaves_and_not_the_rows_that_it_takes_away`) and the helpers that typed in the field and
// read the rows at work went with them; the walk of the past rows is `past_rows_tests` and `panel_keys_tests`.
