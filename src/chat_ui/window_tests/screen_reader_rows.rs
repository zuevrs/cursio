//! What a screen reader finds in the Thread's window (`screen_reader`): a role and a name on each row that says something, the line of a run that says whether it is open, the line of
//! the work as a status that keeps its name while its steps change, and every box of the Thread where it was before a reader came. The test platform has no reader, so the window is told
//! that one is reading (`screen_reader::hear`), and what the window offers it is read from the nodes that the test seam keeps. No agent runs: the Thread is told by hand.

use super::live_line::{began, hear, pass};
use super::*;
use crate::chat::How;
use crate::chat_ui::screen_reader;
use gpui_kit::{ElementId, Role};

/// A turn that is over: what the person said, one call that nothing the agent said goes with, and what it said at the end. A call that stands alone is a row of its own.
fn a_turn() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        began("t1", "Read src/main.rs", "read"),
        Event::ToolEnded { id: "t1".into(), title: "Read src/main.rs".into(), ok: true, details: Vec::new(), stopped: false },
        Event::Said { text: "Fixed it.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// The same turn with a word of the agent before its call: once the turn is over, the word and the call are taken into one closed line.
fn a_turn_with_a_word_on_the_way() -> Vec<Event> {
    let mut told = a_turn();
    told.insert(1, Event::Said { text: "I will read the parser first.".into(), fresh: true });
    told
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap()
}

/// What the window offers a reader under `id`, by the place of the row: the kind of each node and what it is called.
fn nodes_named(cx: &mut TestAppContext, handle: AnyWindowHandle, id: &'static str) -> Vec<(usize, Role, String)> {
    cx.update_window(handle, |_, window, _| {
        let mut nodes: Vec<(usize, Role, String)> = gpui_kit::base::test_support::snapshots(window)
            .iter()
            .filter_map(|node| match node.path().last() {
                Some(ElementId::NamedInteger(name, at)) if name.as_ref() == id => Some((*at as usize, node.role()?, node.label()?.to_string())),
                _ => None,
            })
            .collect();
        nodes.sort_by_key(|node| node.0);
        nodes
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn a_reader_finds_a_role_and_a_name_on_each_row_that_says_something(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _heard = screen_reader::hear();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn());
    drawn(cx, handle);
    // The end of a turn that went well (row 3) has no node: what it draws is the buttons of the answer.
    assert_eq!(
        nodes_named(cx, handle, "thread-row"),
        vec![
            (0, Role::Article, "You: fix the build".to_string()),
            (1, Role::Group, "Read src/main.rs".to_string()),
            (2, Role::Article, "Claude: Fixed it.".to_string()),
        ]
    );
}

#[gpui_kit::test]
fn the_rows_that_a_closed_line_took_in_leave_no_node_and_the_line_is_a_button_of_its_own(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _heard = screen_reader::hear();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn_with_a_word_on_the_way());
    drawn(cx, handle);
    // Rows 1 and 2, the word on the way and the call, are inside the closed line at row 1: they are not drawn, so a reader is not told of them.
    assert_eq!(
        nodes_named(cx, handle, "thread-row"),
        vec![(0, Role::Article, "You: fix the build".to_string()), (3, Role::Article, "Claude: Fixed it.".to_string())]
    );
    let lines = nodes_named(cx, handle, "fold");
    assert_eq!(lines.iter().map(|line| (line.0, line.1)).collect::<Vec<_>>(), vec![(1, Role::Button)], "one closed line, where the first of its rows stood: {lines:?}");
}

#[gpui_kit::test]
fn nothing_is_made_for_a_reader_where_none_is_reading(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn());
    drawn(cx, handle);
    let found = nodes_named(cx, handle, "thread-row");
    assert!(found.is_empty(), "a name is a pass over the words of every row in sight at every frame: it is made for a reader only: {found:?}");
}

#[gpui_kit::test]
fn the_names_move_no_box_of_the_thread(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let plain = {
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn());
        drawn(cx, handle)
    };
    let read = {
        let _heard = screen_reader::hear();
        let (_guard, handle, _terminal, _view) = chat_window(cx, true, a_turn());
        drawn(cx, handle)
    };
    assert!(plain.contains_key("msg-box-0"), "the Thread is drawn: {:?}", plain.keys().collect::<Vec<_>>());
    assert_eq!(plain.keys().collect::<Vec<_>>(), read.keys().collect::<Vec<_>>(), "the same things are drawn");
    for (name, was) in &plain {
        let now = read[name];
        let same = (was.0 - now.0).abs() < 0.01 && (was.1 - now.1).abs() < 0.01 && (was.2 - now.2).abs() < 0.01 && (was.3 - now.3).abs() < 0.01;
        assert!(same, "{name} stood at {was:?} and stands at {now:?} for a reader");
    }
}

#[gpui_kit::test]
fn the_line_of_a_run_is_a_button_that_says_its_words_and_whether_the_run_is_open(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let _heard = screen_reader::hear();
    let mut told = vec![Event::User { text: "look around".into(), queued: false, files: Vec::new() }];
    for (id, path) in [("t1", "src/main.rs"), ("t2", "src/lib.rs")] {
        told.push(began(id, &format!("Read {path}"), "read"));
        told.push(Event::ToolEnded { id: id.into(), title: format!("Read {path}"), ok: true, details: Vec::new(), stopped: false });
    }
    told.push(Event::Said { text: "Two files.".into(), fresh: true });
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 3 });
    let (_guard, handle, _terminal, _view) = grouped_window(cx, true, told);
    drawn(cx, handle);
    let folds = |cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, _| {
            gpui_kit::base::test_support::snapshots(window)
                .iter()
                .filter(|node| matches!(node.path().last(), Some(ElementId::NamedInteger(name, _)) if name.as_ref() == "fold"))
                .map(|node| (node.role(), node.label().map(str::to_string), node.expanded()))
                .collect::<Vec<_>>()
        })
        .expect("the window is open")
    };
    let shut = folds(cx);
    assert_eq!(shut.len(), 1, "one line for the run: {shut:?}");
    let (role, label, expanded) = shut[0].clone();
    assert_eq!(role, Some(Role::Button));
    assert!(label.as_deref().is_some_and(|words| words.starts_with("Explored 2 files")), "it says what the sighted line says: {label:?}");
    assert_eq!(expanded, Some(false), "a run that is shut says so");
    cx.update_window(handle, |_, window, cx| click_on(window, cx, "chat-fold-1")).unwrap();
    drawn(cx, handle);
    assert_eq!(folds(cx).first().map(|fold| fold.2), Some(Some(true)), "and once it is pressed, that it is open");
}

/// What a reader is given of the status node: its role, its name, its value and its description.
type Told = (Option<Role>, Option<String>, Option<String>, Option<String>);

fn status(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<Told> {
    cx.update_window(handle, |_, window, _| {
        gpui_kit::base::test_support::snapshots(window)
            .iter()
            .filter(|node| node.path().last() == Some(&ElementId::from("chat-live-status")))
            .map(|node| (node.role(), node.label().map(str::to_string), node.value().map(str::to_string), node.description().map(str::to_string)))
            .collect()
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_line_of_the_work_is_a_status_that_keeps_its_name_while_its_steps_change(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let told = vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Working { doing: None, secs: 0 },
        began("t0", "Read src/lib.rs", "read"),
        Event::ToolEnded { id: "t0".into(), title: "Read src/lib.rs".into(), ok: true, details: Vec::new(), stopped: false },
    ];
    // Nobody reads here, and the status is there all the same: a reader that comes later finds it where it stood, and it costs nothing (it is one node on the line).
    let (_guard, handle, terminal, view) = grouped_window(cx, true, told);
    drawn(cx, handle);
    assert!(status(cx, handle).is_empty(), "the line is not there at Send");
    pass(300);
    drawn(cx, handle);
    let working = Some("Agent is working".to_string());
    assert_eq!(status(cx, handle), vec![(Some(Role::Status), working.clone(), working.clone(), Some("Planning next moves".to_string()))], "the name is the state, the step is what is described");
    // A call begins and its words take the line after they have stood for 1200 ms: the step changes, and the name that is announced does not.
    hear(cx, handle, &terminal, &view, vec![began("t1", "Read src/main.rs", "read")]);
    pass(1200);
    drawn(cx, handle);
    assert_eq!(status(cx, handle), vec![(Some(Role::Status), working.clone(), working.clone(), Some("Reading src/main.rs".to_string()))]);
    // And a second more of the clock changes nothing that a reader is told.
    pass(1000);
    drawn(cx, handle);
    assert_eq!(status(cx, handle), vec![(Some(Role::Status), working.clone(), working, Some("Reading src/main.rs".to_string()))]);
}
