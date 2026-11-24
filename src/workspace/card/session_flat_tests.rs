//! The flat list of the Sessions panel (build4_left_sidebar, group 3): no word of a group stands over any part of it, the rows of the
//! agents at work come first, then the pinned sessions, then the others newest first, and the rows at work obey the field as the rows of
//! the sessions that are over do. The pure rules (`running_passes`, `kept_lines`) are tested here beside the window that uses them.

use super::family_rows::{kept_lines, running_passes};
use super::session_archive_tests::{described, key, past, settle, ROOT};
use super::*;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::{drawn, spots, window};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

/// A window whose panel at the left lists `list` under one Thread at work for each of `at_work` (the name of its tab, and which agent it is),
/// each in a tab of its own, as the scripts of the Sessions panel have them.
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
        ws.files.sessions.open = true;
        ws.files.sessions.width = Some(244.0);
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

/// The panes whose rows the list has at its top, in the order of the rows: what the window walks and counts (`running_shown`).
fn at_work(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<PaneId> {
    cx.update(|cx| {
        let ws = view.read(cx);
        let root = ws.sessions_root().expect("the panel is of a folder");
        ws.running_shown(&root, cx).into_iter().map(|line| line.agent.key.1).collect()
    })
}

/// How many rows at work the frame drew (the place for the name of each is no row).
fn rows_at_work(cx: &mut TestAppContext, handle: AnyWindowHandle) -> usize {
    spots(cx, handle, "session-running-").keys().filter(|name| !name.contains("rename")).count()
}

/// Words typed in the field of the head, as the person's own: the list is asked again by the frame that follows.
fn type_in_the_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, words: &str) {
    // The field is made with the first frame of the panel.
    spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| {
        let field = view.read(cx).files.card.filter_field().cloned().expect("the panel has its filter");
        field.update(cx, |field, cx| field.preset(words, window, cx));
        view.update(cx, |_, cx| cx.notify());
    })
    .expect("the window is open");
    settle(cx, handle);
}

// ---- no word over the list ----------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn no_word_stands_over_any_part_of_the_list_which_is_one_run_of_rows_pinned_first_then_the_newest(cx: &mut TestAppContext) {
    // Four ages that the list used to tell by Today, Yesterday, Earlier this week and Older, and one Thread at work (Running).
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

    // The look of it: the row at work, then the four rows one under the other, with nothing between them (a day's word was 34 points).
    let row_h = calm::session_row_height();
    let rows: Vec<[f32; 4]> = (0..4).map(|n| *boxes.get(&format!("session-earlier-{n}")).unwrap_or_else(|| panic!("row {n} is drawn: {:?}", boxes.keys()))).collect();
    for pair in rows.windows(2) {
        assert!((pair[1][1] - pair[0][1] - row_h).abs() < 0.5, "the rows stand one row apart, no word between them: {pair:?} (a row is {row_h})");
    }
    let running = boxes["session-running-0"];
    assert!(
        (rows[0][1] - (running[1] + running[3])).abs() < 4.0 * row_h.max(1.0) && rows[0][1] >= running[1] + running[3] - 0.5,
        "the sessions that are over follow the row at work with no word between: {running:?} then {:?}",
        rows[0]
    );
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

#[gpui_kit::test]
fn the_rows_at_work_obey_the_field_a_word_typed_and_an_agent_chosen_in_the_funnel(cx: &mut TestAppContext) {
    let list = vec![past("obey-1", "Fix the loader", 30), past("obey-2", "Write the changelog", 90)];
    let at = [("Review the plan", "Claude"), ("Fix the loader", "Codex"), ("Tune the build", "Claude")];
    let (_guard, handle, view) = panel_at_work(cx, &at, list);
    settle(cx, handle);
    assert_eq!(at_work(cx, &view), [1, 2, 3], "nothing typed: every agent at work has its row");
    assert_eq!(rows_at_work(cx, handle), 3, "and the frame draws the three");

    // A word typed: the rows that have it stay. Without the words of the field, three rows at work would stand over a list of one
    // session and read as if they matched, now that no heading says that they are a block of their own.
    type_in_the_field(cx, handle, &view, "loader");
    // Mended to the new fact of b3723: the agent whose tab is in front (the first, `Review the plan`) keeps its row whatever is typed, so it stands beside the row that says
    // `loader`; these lines said `[2]` and one row.
    assert_eq!(at_work(cx, &view), [1, 2], "the row that says `loader` stays, and the one in front");
    assert_eq!(rows_at_work(cx, handle), 2, "and the frame draws those two");
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "beside the session that has the word");

    // A word that no row at work has: only the one in front stands (b3723; it was none), and the sessions that are over answer alone.
    type_in_the_field(cx, handle, &view, "changelog");
    assert_eq!(at_work(cx, &view), [1]);
    assert_eq!(rows_at_work(cx, handle), 1);
    assert_eq!(drawn(cx, handle, "session-earlier-"), ["session-earlier-0"], "the session of the changelog is the list");

    // The field emptied, and an agent chosen in the funnel: the rows of the other agent go.
    type_in_the_field(cx, handle, &view, "");
    assert_eq!(rows_at_work(cx, handle), 3, "an empty field lets them all through again");
    cx.update(|cx| view.update(cx, |ws, cx| ws.choose_session_agent(Some("codex"), cx)));
    settle(cx, handle);
    // Mended to the new fact of b3723: the Claude whose tab is in front keeps its row beside the Codex that was chosen; these lines said `[2]` and one row.
    assert_eq!(at_work(cx, &view), [1, 2], "the Codex at work stays, and the Claude in front");
    assert_eq!(rows_at_work(cx, handle), 2);
}

/// A key pressed where the keyboard is, and the frames after it.
fn press_key(cx: &mut TestAppContext, handle: AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_keys_walk_the_rows_that_the_field_leaves_and_not_the_rows_that_it_takes_away(cx: &mut TestAppContext) {
    let list = vec![past("walk-1", "Fix the loader", 30), past("walk-2", "Write the changelog", 90)];
    let at = [("Review the plan", "Claude"), ("Fix the loader", "Codex"), ("Tune the build", "Claude")];
    let (_guard, handle, view) = panel_at_work(cx, &at, list);
    settle(cx, handle);
    // Mended to the new fact of b3723: the agent whose tab is in front keeps its row whatever is typed, so the tab of the row that says `loader` is brought to the front, and the
    // two rows that the field takes away are the others, as this test has always said.
    cx.update(|cx| view.update(cx, |ws, cx| {
        ws.active = ws.tabs.iter().position(|tab| tab.focused == 2).expect("the pane has a tab");
        cx.notify();
    }));
    type_in_the_field(cx, handle, &view, "loader");
    assert_eq!((at_work(cx, &view).len(), drawn(cx, handle, "session-earlier-").len()), (1, 1));
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_sessions_panel(window, cx))).expect("the window is open");
    cx.run_until_parked();
    // The walk is the row at work, then the session: the second stop is the session. When the keys counted the three rows at work that the
    // field takes away, the second stop would be another row at work, and the ring would not be on the session.
    press_key(cx, handle, "home");
    let boxes = spots(cx, handle, "session-");
    assert_eq!(boxes["session-ringed"][1], boxes["session-running-0"][1], "the first stop is the row at work that stays: {boxes:?}");
    press_key(cx, handle, "down");
    let boxes = spots(cx, handle, "session-");
    assert_eq!(cx.update(|cx| view.read(cx).files.card.session_pick), 1, "the second stop");
    assert_eq!(boxes["session-ringed"][1], boxes["session-earlier-0"][1], "is the session, with nothing between: {boxes:?}");
}
