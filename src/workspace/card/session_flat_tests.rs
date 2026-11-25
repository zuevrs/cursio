//! The flat list of the Sessions (build4_left_sidebar, group 3): no word of a group stands over any part of it, the pinned sessions come first and then the others newest first.
//! The pure rules (`running_passes`, `kept_lines`) are tested here beside the window that uses them.

use super::family_rows::{kept_lines, running_passes};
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

#[test]
fn a_row_at_work_passes_when_its_agent_is_chosen_and_every_word_typed_is_in_what_it_says() {
    let filter = |text: &str, agents: &[&str]| Filter { text: text.into(), agents: agents.iter().map(|agent| agent.to_string()).collect(), archived: false, untitled: false, ..Filter::default() };
    let said = ["Fix the loader", "/work/alpha"];
    assert!(running_passes(&filter("", &[]), "Claude Code", &said), "nothing asked for lets every row through");
    assert!(running_passes(&filter("LOADER fix", &[]), "Claude Code", &said), "every word, in any case and in any order");
    assert!(running_passes(&filter("alpha", &[]), "Claude Code", &said), "the folder it works in is a word of the row");
    assert!(running_passes(&filter("claude", &[]), "Claude Code", &said), "so is the agent's name");
    assert!(!running_passes(&filter("loader build", &[]), "Claude Code", &said), "a word that the row has not leaves it out");
    assert!(running_passes(&filter("", &["claude"]), "Claude Code", &said), "an agent chosen in the funnel keeps its rows (by its key, as the chips are)");
    assert!(!running_passes(&filter("", &["codex"]), "Claude Code", &said), "and the rows of the agents that are not chosen go");
    assert!(!running_passes(&filter("loader", &["codex"]), "Claude Code", &said), "the words and the agents are both asked");
}

#[test]
fn the_field_keeps_a_family_whole_a_head_that_a_pane_it_began_matches_and_the_panes_of_a_head_that_matches() {
    // Six lines: a head (1) and two panes it began (2, 3), a pane that is alone (4), another head (5) and the one pane it began (6).
    let shape = [(1, None), (2, Some(1)), (3, Some(1)), (4, None), (5, None), (6, Some(5))];
    let none = [false; 6];
    assert_eq!(kept_lines(&shape, &none), [false; 6], "nothing asked for is nothing kept");
    // A pane that matches keeps its head, and not its sibling.
    assert_eq!(kept_lines(&shape, &[false, false, true, false, false, false]), [true, false, true, false, false, false]);
    // A head that matches keeps the panes it began.
    assert_eq!(kept_lines(&shape, &[true, false, false, false, false, false]), [true, true, true, false, false, false]);
    // A pane that is alone is its own answer, and the second family is torn by neither.
    assert_eq!(kept_lines(&shape, &[false, false, false, true, false, false]), [false, false, false, true, false, false]);
    assert_eq!(kept_lines(&shape, &[false, false, false, false, false, true]), [false, false, false, false, true, true]);
}

// DELETED (his A1089a, rule 8): the tests of rows of the Running group of the old panel at the left (and of the walks and fields that read them): no row of the group is drawn any more, a Thread at work is a row of the list's tabs.
// The walk of the keys across the row at work and the sessions (`the_keys_walk_the_rows_that_the_field_leaves_and_not_the_rows_that_it_takes_away`) and the helpers that typed in the field and
// read the rows at work went with them; the walk of the rows of `Earlier` is `list_earlier` and `panel_keys_tests`.
