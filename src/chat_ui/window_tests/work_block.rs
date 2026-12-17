//! What holds the answer, in a window (`work_block.rs`, `work_join.rs`): a quiet line under the last row that says what the turn waits on, and the list a press on it opens, with
//! a row for each thing, joined by identity (an approval and the command it asks about are one row). A row goes to where its thing is and answers nothing; a thing that ended
//! since the row was drawn is not gone to; what went is kept as a line of its own for the turn. No agent runs: the window is told by hand what the engine would tell it.

use super::edit_and_revert::{click_named, drawn_at};
use super::follow_and_line;
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat::{AskKind, How};
use std::time::Duration;

const HEAD: &str = "chat-work-head";

fn tool(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn ended(id: &str, title: &str) -> Event {
    Event::ToolEnded { id: id.into(), title: title.into(), ok: true, details: Vec::new(), stopped: false }
}

fn helper(id: &str, call: &str, description: &str, status: AgentStatus) -> Subagent {
    Subagent { id: id.into(), description: description.into(), status, parent_call: Some(call.into()), ..Subagent::default() }
}

fn task(id: &str, wakes_nobody: bool) -> Subagent {
    Subagent { id: id.into(), description: format!("watch {id}"), status: AgentStatus::Running, detached: true, task_type: Some("shell".into()), wakes_nobody, ..Subagent::default() }
}

fn permission(id: u64, call: Option<&str>) -> Event {
    Event::Ask {
        id,
        what: AskKind::Permission,
        title: "Allow rm -rf build?".into(),
        details: Vec::new(),
        offers: vec!["Allow".into(), "Reject".into()],
        shape: chat::Shape { call: call.map(str::to_string), ..chat::Shape::default() },
    }
}

/// A turn at work: a command that waits to be allowed, and a helper of a `task` call that is reading.
fn holding() -> Vec<Event> {
    vec![
        Event::User { text: "clean it".into(), queued: false, files: Vec::new() },
        Event::Said { text: "I will clean the build, then look into the loaders.".into(), fresh: true },
        tool("c1", "rm -rf build", "execute"),
        tool("t1", "task", "other"),
        Event::Subagents { items: vec![helper("h1", "t1", "Read the loaders", AgentStatus::Running)] },
        Event::Working { doing: Some("Cleaning".into()), secs: 2 },
        permission(7, Some("c1")),
    ]
}

fn hears(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(events, cx);
            cx.notify();
        });
    });
}

fn shown(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<(String, Vec<(String, Option<String>)>)> {
    cx.update(|cx| view.update(cx, |view, cx| view.work_shown(cx).map(|shown| shown.words())))
}

fn short_wait(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    cx.update(|cx| view.update(cx, |view, _| view.work.long = Duration::ZERO));
}

#[gpui_kit::test]
fn an_approval_and_the_command_it_asks_about_are_one_row_and_a_helper_is_another(cx: &mut TestAppContext) {
    let mut said = holding();
    said.push(Event::Running { items: super::tray::programs(1) });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    short_wait(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_at(window, cx, 700.0);
        assert!(shut.contains_key(HEAD), "a turn that waits has a line under its last row: {:?}", names_with(&shut, "chat-work"));
        assert!(names_with(&shut, "chat-work-row-").is_empty(), "and no list until it is pressed: {:?}", names_with(&shut, "chat-work"));
        assert!(!view.read(cx).work_open());
        click_named(window, cx, HEAD);
        assert!(view.read(cx).work_open());
        let open = drawn_at(window, cx, 700.0);
        assert_eq!(names_with(&open, "chat-work-row-").len(), 2, "the approval with its command, and the helper: {:?}", names_with(&open, "chat-work"));
        assert!(open.contains_key("chat-work-alone"), "what only runs is one line: {:?}", names_with(&open, "chat-work"));
    })
    .unwrap();
    let (head, lines) = shown(cx, &view).expect("the block stands");
    assert_eq!(head, "Waiting on 2 items");
    assert_eq!(lines[0], ("rm -rf build".to_string(), Some("Waiting for your approval".to_string())));
    assert_eq!(lines[1].0, "Read the loaders");
    assert_eq!(lines.len(), 3, "the third line counts the program that runs on its own: {lines:?}");
}

#[gpui_kit::test]
fn a_question_that_is_all_the_turn_waits_on_is_left_to_its_card_and_the_line_stands_once_something_is_beside_it(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "clean it".into(), queued: false, files: Vec::new() },
        tool("c1", "rm -rf build", "execute"),
        Event::Working { doing: Some("Cleaning".into()), secs: 2 },
        permission(7, Some("c1")),
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    short_wait(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        let alone = drawn_at(window, cx, 700.0);
        assert!(names_with(&alone, "chat-work").is_empty(), "the card over the field asks it: {:?}", names_with(&alone, "chat-work"));
    })
    .unwrap();
    assert_eq!(shown(cx, &view), None, "nothing is told under the last row");
    // A helper begins: the turn waits on two things, and the line stands.
    hears(cx, &terminal, &[tool("t1", "task", "other"), Event::Subagents { items: vec![helper("h1", "t1", "Read the loaders", AgentStatus::Running)] }]);
    cx.update_window(handle, |_, window, cx| {
        let beside = drawn_at(window, cx, 700.0);
        assert!(beside.contains_key(HEAD), "something beside the question: {:?}", names_with(&beside, "chat-work"));
    })
    .unwrap();
    assert_eq!(shown(cx, &view).map(|(head, _)| head), Some("Waiting on 2 items".to_string()));
    // The helper ends again: the question is alone, and the line goes (and says nothing of what went, which keeps no line of its own).
    hears(cx, &terminal, &[ended("t1", "task"), Event::Subagents { items: vec![helper("h1", "t1", "Read the loaders", AgentStatus::Completed)] }]);
    let (head, lines) = shown(cx, &view).expect("what went is kept for the turn");
    assert_eq!(head, "1 finished", "the head does not say that the turn waits: {lines:?}");
    assert!(lines.is_empty(), "and the list is shut");
}

#[gpui_kit::test]
fn a_press_on_the_row_of_a_question_takes_the_keyboard_to_its_card_and_answers_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, holding());
    short_wait(cx, &view);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
        drawn_at(window, cx, 700.0);
        click_named(window, cx, HEAD);
        drawn_at(window, cx, 700.0);
        click_named(window, cx, "chat-work-row-0");
        window.render_frame(cx);
        assert!(view.read(cx).ask.focus.is_focused(window), "the keyboard is in the card that asks");
        assert!(!view.read(cx).ask.draft.keys, "and no key of the card's own has been used in it");
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(said_so().is_empty(), "a Return after going there is not an answer: {:?}", said_so());
        assert!(view.read(cx).ask_now(cx).is_some(), "the question still waits");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_press_on_the_row_of_a_command_goes_to_its_row_far_up_and_back_puts_the_list_and_the_keyboard_where_they_were(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "run it all".into(), queued: false, files: Vec::new() }, tool("c1", "npm test", "execute")];
    for n in 0..100 {
        said.push(Event::Said { text: format!("Paragraph {n}. {}", "It goes on and on about the tests. ".repeat(6)), fresh: true });
    }
    said.push(Event::Working { doing: Some("Reading".into()), secs: 4 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    short_wait(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 700.0);
        view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        drawn_at(window, cx, 700.0);
        let before = view.read(cx).spans.borrow().first_in_sight();
        assert!(before.is_some_and(|first| first > 50), "the list is at its end, far from the command: {before:?}");
        // The press that opens the list and the press on its row are looked at where they are drawn, in the next test; here the list is opened as the press does, and the
        // row is gone to as its press does, so that what this one looks at is the way there and back.
        view.update(cx, |view, cx| view.work_toggle(cx));
        let open = drawn_at(window, cx, 700.0);
        assert!(view.read(cx).work_open(), "the list is open");
        println!("open: {:?}", names_with(&open, "chat-work"));
        view.update(cx, |view, cx| view.work_go(super::super::work_join::Key::Call("c1".into()), "chat-work-item-0".into(), window, cx));
        window.render_frame(cx);
        let there = view.read(cx).spans.borrow().first_in_sight();
        assert!(there.is_some_and(|first| first <= 3), "the list is at the command's row, which was a long way off: {there:?}");
        assert!(view.read(cx).cite_returns(), "and Back has somewhere to put it");
        let back = view.update(cx, |view, cx| view.cite_back(window, cx));
        assert!(back);
        window.render_frame(cx);
        let again = view.read(cx).spans.borrow().first_in_sight();
        assert!(again.is_some_and(|first| first > 50), "the list is at its end again: {again:?}");
        assert!(!view.read(cx).cite_returns(), "once");
    })
    .unwrap();
}

#[gpui_kit::test]
fn at_the_end_of_a_long_thread_the_head_and_the_list_stand_over_the_card_and_a_press_on_the_head_opens_it(cx: &mut TestAppContext) {
    // The end of a long Thread is eased into its place, so the window is drawn until it has settled, on the clock of the test.
    let _clock = crate::widgets::step_clock_in_test();
    let mut said = vec![Event::User { text: "run it all".into(), queued: false, files: Vec::new() }, tool("c1", "npm test", "execute")];
    for n in 0..100 {
        said.push(Event::Said { text: format!("Paragraph {n}. {}", "It goes on and on about the tests. ".repeat(6)), fresh: true });
    }
    said.push(Event::Working { doing: Some("Reading".into()), secs: 4 });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    short_wait(cx, &view);
    follow_and_line::drawn(cx, handle, &view);
    follow_and_line::pass(1000);
    let shut = follow_and_line::drawn(cx, handle, &view);
    let field = shut["chat-field"];
    let head = *shut.get(HEAD).unwrap_or_else(|| panic!("the head is drawn: {:?}", names_with(&shut, "chat-")));
    println!("shut: head {head:?}, card {field:?}, line {:?}", names_with(&shut, "chat-live"));
    assert!(head.1 >= 0.0 && head.1 + head.3 <= field.1 + 0.5, "the head is in view, over the card: head {head:?}, card {field:?}");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, HEAD)).unwrap();
    assert!(cx.update(|cx| view.read(cx).work_open()), "a press on the head opens the list: head {head:?}");
    follow_and_line::pass(1000);
    let open = follow_and_line::drawn(cx, handle, &view);
    let row = *open.get("chat-work-row-0").unwrap_or_else(|| panic!("the first row is drawn: {:?}", names_with(&open, "chat-work")));
    println!("open: head {:?}, row {row:?}, card {:?}", open.get(HEAD), open["chat-field"]);
    assert!(row.1 >= 0.0 && row.1 + row.3 <= open["chat-field"].1 + 0.5, "the first row is in view, over the card: {row:?}");
    assert!(!cx.update(|cx| view.read(cx).list.read(cx).is_scrolled_up()), "the list that was at its end is at its end with the list open");
}

#[gpui_kit::test]
fn a_turn_that_is_over_hangs_nothing_under_its_row_whatever_still_runs(cx: &mut TestAppContext) {
    let job = Subagent { id: "j-1".into(), agent: "explore".into(), description: "Watch the build".into(), status: AgentStatus::Running, detached: true, ..Subagent::default() };
    let said = vec![
        Event::User { text: "run the checks".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Both checks are done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 2 },
        Event::Subagents { items: vec![job] },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    short_wait(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 700.0);
        assert!(names_with(&boxes, "chat-work").is_empty(), "the turn is over: what runs on is the strip's to tell: {:?}", names_with(&boxes, "chat-work"));
    })
    .unwrap();
    assert_eq!(shown(cx, &view), None, "and nothing is held");
}

#[gpui_kit::test]
fn a_press_that_comes_after_the_thing_ended_goes_nowhere(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, holding());
    short_wait(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 700.0);
        click_named(window, cx, HEAD);
        drawn_at(window, cx, 700.0);
    })
    .unwrap();
    // The helper and its call end after the row was drawn and before the press.
    hears(
        cx,
        &terminal,
        &[ended("t1", "task"), Event::Subagents { items: vec![helper("h1", "t1", "Read the loaders", AgentStatus::Completed)] }],
    );
    cx.update_window(handle, |_, window, cx| {
        let first = view.read(cx).spans.borrow().first_in_sight();
        view.update(cx, |view, cx| view.work_go(super::super::work_join::Key::Helper("h1".into()), "chat-work-item-1".into(), window, cx));
        assert!(!view.read(cx).cite_returns(), "nothing took the list anywhere");
        assert_eq!(view.read(cx).spans.borrow().first_in_sight(), first);
        assert!(said_so().is_empty());
    })
    .unwrap();
}

#[gpui_kit::test]
fn what_went_shuts_the_list_and_stays_as_a_line_that_opens_it_again_until_the_next_message(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "look".into(), queued: false, files: Vec::new() },
        tool("t1", "task", "other"),
        Event::Subagents { items: vec![helper("h1", "t1", "Read the loaders", AgentStatus::Running), helper("h2", "t1", "Read the tests", AgentStatus::Running)] },
        Event::Working { doing: Some("Waiting".into()), secs: 1 },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 700.0);
        click_named(window, cx, HEAD);
        assert!(view.read(cx).work_open());
        assert_eq!(names_with(&drawn_at(window, cx, 700.0), "chat-work-row-").len(), 2);
    })
    .unwrap();
    // A third helper comes while the list is open: it is listed, and the list stays as it was left.
    hears(cx, &terminal, &[Event::Subagents { items: vec![
        helper("h1", "t1", "Read the loaders", AgentStatus::Running),
        helper("h2", "t1", "Read the tests", AgentStatus::Running),
        helper("h3", "t1", "Read the docs", AgentStatus::Running),
    ] }]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(names_with(&drawn_at(window, cx, 700.0), "chat-work-row-").len(), 3);
        assert!(view.read(cx).work_open());
    })
    .unwrap();
    // All three end, and the turn is over.
    let over = |status| vec![
        helper("h1", "t1", "Read the loaders", status),
        helper("h2", "t1", "Read the tests", status),
        helper("h3", "t1", "Read the docs", status),
    ];
    hears(cx, &terminal, &[ended("t1", "task"), Event::Subagents { items: over(AgentStatus::Completed) }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 700.0);
        assert!(!view.read(cx).work_open(), "the list shut by itself when nothing held the answer any more");
        assert!(names_with(&boxes, "chat-work-row-").is_empty());
        assert!(boxes.contains_key(HEAD), "and the line stays: {:?}", names_with(&boxes, "chat-work"));
        click_named(window, cx, HEAD);
        let again = drawn_at(window, cx, 700.0);
        assert_eq!(names_with(&again, "chat-work-ended-label-").len(), 3, "what went can be looked at: {:?}", names_with(&again, "chat-work"));
    })
    .unwrap();
    let (head, lines) = shown(cx, &view).expect("the line stands");
    assert_eq!(head, "3 finished");
    assert!(lines.iter().all(|(_, doing)| doing.as_deref().is_some_and(|words| words.starts_with("Finished after"))), "{lines:?}");
    // The next message of the person begins the record again.
    hears(cx, &terminal, &[Event::User { text: "again".into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("Thinking".into()), secs: 0 }]);
    cx.update_window(handle, |_, window, cx| {
        let fresh = drawn_at(window, cx, 700.0);
        assert!(!fresh.contains_key(HEAD), "a new turn has nothing from the one before: {:?}", names_with(&fresh, "chat-work"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn helpers_and_tasks_that_are_over_and_work_that_wakes_nobody_hang_nothing_under_the_row(cx: &mut TestAppContext) {
    let said = vec![
        Event::User { text: "look".into(), queued: false, files: Vec::new() },
        tool("t1", "task", "other"),
        Event::Subagents {
            items: vec![
                helper("h1", "t1", "done one", AgentStatus::Completed),
                helper("h2", "t1", "failed one", AgentStatus::Failed),
                helper("h3", "t1", "aborted one", AgentStatus::Aborted),
                task("k1", true),
            ],
        },
        Event::Working { doing: Some("Waiting".into()), secs: 1 },
    ];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 700.0);
        assert!(names_with(&boxes, "chat-work").is_empty(), "no line for what is over, or what only runs: {:?}", names_with(&boxes, "chat-work"));
        let _ = view;
    })
    .unwrap();
}

#[gpui_kit::test]
fn many_commands_are_listed_up_to_a_few_and_counted_after_and_the_same_news_again_changes_nothing(cx: &mut TestAppContext) {
    let mut said = vec![Event::User { text: "run them".into(), queued: false, files: Vec::new() }];
    for n in 0..30 {
        said.push(tool(&format!("c{n}"), &format!("sleep {n}"), "execute"));
    }
    said.push(Event::Working { doing: Some("Waiting".into()), secs: 1 });
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    short_wait(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 700.0);
        view.update(cx, |view, cx| view.work_toggle(cx));
        assert!(view.read(cx).work_open());
    })
    .unwrap();
    let repeated = Event::Subagents { items: vec![task("k1", false)] };
    for _ in 0..20 {
        hears(cx, &terminal, std::slice::from_ref(&repeated));
    }
    let (head, lines) = shown(cx, &view).expect("the block stands");
    assert_eq!(head, "Waiting on 31 items", "thirty commands and the task, each once, though the news came twenty times");
    assert_eq!(lines.len(), super::super::work_join::MOST + 1, "a few are listed and the rest are counted in one line: {lines:?}");
    assert_eq!(lines.last().map(|(label, _)| label.as_str()), Some("and 25 more"));
    cx.update_window(handle, |_, window, cx| {
        let boxes = drawn_at(window, cx, 700.0);
        assert_eq!(names_with(&boxes, "chat-work-row-").len(), super::super::work_join::MOST);
        assert!(boxes.contains_key("chat-work-more"));
    })
    .unwrap();
    assert_eq!(cx.update(|cx| view.read(cx).work_kept()), 0, "nothing of it is over: the record of what went is empty");
}

#[gpui_kit::test]
fn the_block_keeps_to_a_narrow_pane(cx: &mut TestAppContext) {
    let mut said = holding();
    said.push(Event::Running { items: super::tray::programs(2) });
    let (_guard, handle, _terminal, view) = chat_window(cx, true, said);
    short_wait(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 320.0);
        click_named(window, cx, HEAD);
        let boxes = drawn_at(window, cx, 320.0);
        let block = boxes["chat-work"];
        assert!(block.0 >= 0.0 && block.0 + block.2 <= 321.0, "the block is inside the pane: {block:?}");
        for name in names_with(&boxes, "chat-work-row-") {
            let row = boxes[&name];
            assert!(row.0 + row.2 <= 321.0, "{name} is inside the pane: {row:?}");
        }
        let _ = view;
    })
    .unwrap();
}
