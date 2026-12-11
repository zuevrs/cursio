//! The budget of a Task, as a Thread keeps it (b1721): when the Task has cost what it may, the agent that is at work is told to stop, ONCE, ONE card over the field says so, and nothing is sent by any road
//! until `Add` gives the Task room again. `budget_guard.rs` is the rule and `task_budget.rs` the numbers and the file. No agent runs: the Thread is told what a program would tell it, the Task is a
//! folder that git would call a linked worktree of Cursio's, and what the window tells the agent is read where `tell` is called.

use super::*;
use crate::chat::{Cost, Event, How, Input};
use std::path::{Path, PathBuf};

type Seen = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;

fn say(words: &str) -> Input {
    Input::Say { text: words.into(), files: Vec::new() }
}

/// A folder that is a linked worktree of Cursio's: `.git` is a file that names git's folder for it, and the branch there is one of Cursio's.
fn task(name: &str) -> PathBuf {
    let base = crate::testkit::scratch::dir(&format!("task-budget-{name}"));
    let (folder, admin) = (base.join("wt"), base.join("admin"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::write(folder.join(".git"), format!("gitdir: {}\n", admin.display())).unwrap();
    std::fs::write(admin.join("HEAD"), format!("ref: refs/heads/{}budget\n", crate::worktree::BRANCH_PREFIX)).unwrap();
    folder
}

/// The agent of a Thread in `folder`, at work, that has said that the session has cost `spent` dollars so far.
fn at_work_in(folder: &Path, spent: Option<f64>) -> Vec<Event> {
    vec![
        Event::Hello { who: "Claude Code".into(), cwd: folder.display().to_string(), ready: true, session: Some("s-budget".into()) },
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Started,
        Event::Usage { used: 12_000, size: 200_000, cost: spent.map(|amount| Cost { amount, currency: "USD".into() }) },
    ]
}

fn budget(cx: &mut TestAppContext, view: &Entity<ChatView>, dollars: Option<u32>) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_task_budget(dollars, cx)));
}

/// The agent says the session has now cost `spent`.
fn costs(cx: &mut TestAppContext, terminal: &Entity<Terminal>, spent: f64) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Usage { used: 13_000, size: 200_000, cost: Some(Cost { amount: spent, currency: "USD".into() }) }], cx);
            // `hears` stands for what the pane read, and the pane tells the window that it changed after it has read: the Thread looks at the news then (`sync`).
            cx.notify();
        })
    });
}

/// The agent ends its turn of itself.
fn ends_the_turn(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Done { how: How::Fine, words: "done".into(), secs: 1 }], cx);
            cx.notify();
        })
    });
}

fn redrawn(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Seen {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        drawn_boxes(window, cx)
    })
    .expect("the window is open")
}

fn card_is_up(boxes: &Seen) -> bool {
    boxes.contains_key("chat-budget") && boxes.contains_key("chat-budget-title") && boxes.contains_key("chat-budget-body") && boxes.contains_key("chat-budget-add")
}

/// How many lines of the Thread say why the agent was stopped: the Thread's own notes that carry the figure of the budget (`$10`). Mended to the new fact: the note was found by its first words
/// ("Stopped: this Task cost"), which the cut of the Thread's words took away ("Over budget: $12.00 of $10"); what it carries, the budget, is what finds it now.
fn lines_that_say_why(cx: &mut TestAppContext, terminal: &Entity<Terminal>, allowed: u32) -> Option<usize> {
    let figure = crate::task_budget::dollars_said(allowed);
    cx.update(|cx| terminal.read(cx).chat().map(|log| log.items.iter().filter(|item| matches!(item, crate::chat::Item::Note { text, .. } if text.contains(&figure))).count()))
}

fn cancels() -> usize {
    said_so().iter().filter(|input| matches!(input, Input::Cancel)).count()
}

fn types_and_sends(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
            view.send(window, cx);
        })
    })
    .unwrap();
}

/// A Task that has cost its budget while the agent works: the agent is told to stop once, however many more news come, a plain line says why in the Thread, and ONE card over the field says what it cost
/// of what it may, with `Add` and the words of what that gives.
#[gpui_kit::test]
fn a_task_that_has_cost_its_budget_stops_its_agent_once_and_asks_over_the_field(cx: &mut TestAppContext) {
    let _usage = crate::testkit::thread_usage::use_test_dir("budget-window-stop");
    let folder = task("stop");
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_in(&folder, Some(12.0)));
    let _link = crate::terminal::pretend_link_up();
    forget_told();
    assert!(!card_is_up(&redrawn(cx, handle, &view)), "no budget is set: the Task may cost what it likes");
    assert_eq!(said_so(), Vec::<Input>::new());

    budget(cx, &view, Some(10));
    assert_eq!(cancels(), 1, "the agent that was at work is told to stop: {:?}", said_so());
    let boxes = redrawn(cx, handle, &view);
    assert!(card_is_up(&boxes), "{:?}", boxes.keys().filter(|name| name.starts_with("chat-budget")).collect::<Vec<_>>());
    let (card, add, field) = (boxes["chat-budget"], boxes["chat-budget-add"], boxes["chat-field"]);
    assert!(add.0 >= card.0 - 0.5 && add.0 + add.2 <= card.0 + card.2 + 0.5, "the button is inside the card: {card:?} {add:?}");
    assert!(card.1 + card.3 <= field.1 + 0.5, "the card is over the field and not on it: {card:?} {field:?}");

    // More news, and the same figure again: nothing stops a second time.
    costs(cx, &terminal, 12.5);
    costs(cx, &terminal, 13.0);
    assert_eq!(cancels(), 1, "the stop is told once: {:?}", said_so());
    assert_eq!(lines_that_say_why(cx, &terminal, 10), Some(1), "and the line that says why is one line");
}

/// A stop that did not go through (the link to the session server was down as the budget came to be spent) is asked again at the next look, with no word in the Thread, and again at each look until it
/// goes through, and then no more (b4309): the card stood from the first look, and a stop that was asked only at the crossing was lost for good, so an agent that went on at work ran the Task up.
#[gpui_kit::test]
fn a_stop_that_did_not_go_through_is_asked_again_at_the_next_look_until_it_does(cx: &mut TestAppContext) {
    let _usage = crate::testkit::thread_usage::use_test_dir("budget-window-again");
    let folder = task("again");
    let (_guard, handle, terminal, view) = chat_window(cx, false, at_work_in(&folder, Some(12.0)));
    forget_told();
    // The link is down: the stop is asked as the budget is spent, and goes nowhere (the red line that says so wakes the Thread, which looks once more and asks again: what is counted from here is each look).
    budget(cx, &view, Some(10));
    let asked = cancels();
    assert!(asked >= 1, "asked at the crossing: {:?}", said_so());
    assert!(card_is_up(&redrawn(cx, handle, &view)), "the card stands though the stop did not go");
    assert!(!cx.update(|cx| view.read(cx).stopping(cx)), "no stop is on its way");
    let red = cx.update(|cx| notes(&terminal, cx));

    // The agent goes on at work and its news come, each one look: each asks again, and none says a word of it, for a line would wake the Thread to look again, without end.
    costs(cx, &terminal, 12.5);
    assert_eq!(cancels(), asked + 1, "the next look asks again: {:?}", said_so());
    costs(cx, &terminal, 12.6);
    assert_eq!(cancels(), asked + 2, "and so does each look while the stop is owed: {:?}", said_so());
    assert_eq!(cx.update(|cx| notes(&terminal, cx)), red, "the asks that did not go through add no line");

    // The link is back: the next look asks once more, and it goes.
    let _link = crate::terminal::pretend_link_up();
    costs(cx, &terminal, 13.0);
    assert_eq!(cancels(), asked + 3, "{:?}", said_so());
    assert!(cx.update(|cx| view.read(cx).stopping(cx)), "this window now waits for the agent to hear it");

    // It went through: more news ask no more, and the line that says why is still the one.
    costs(cx, &terminal, 13.5);
    costs(cx, &terminal, 14.0);
    assert_eq!(cancels(), asked + 3, "a stop that went through is not asked again: {:?}", said_so());
    assert_eq!(lines_that_say_why(cx, &terminal, 10), Some(1), "the line that says why is one line");
}

/// The agent that was told to stop, and did not hear it (the link was down), ends its turn of itself: nothing is at work to stop any more, so no look asks again, and a link that comes back
/// has no stop to carry out on an agent that waits for its next word.
#[gpui_kit::test]
fn a_stop_that_was_owed_is_let_go_of_once_the_agent_has_ended_its_turn(cx: &mut TestAppContext) {
    let _usage = crate::testkit::thread_usage::use_test_dir("budget-window-ended");
    let folder = task("ended");
    let (_guard, handle, terminal, view) = chat_window(cx, false, at_work_in(&folder, Some(12.0)));
    forget_told();
    budget(cx, &view, Some(10));
    let asked = cancels();
    assert!(asked >= 1, "asked at the crossing: {:?}", said_so());
    assert!(card_is_up(&redrawn(cx, handle, &view)), "the card stands though the stop did not go");

    ends_the_turn(cx, &terminal);
    costs(cx, &terminal, 12.5);
    assert_eq!(cancels(), asked, "an agent that is not at work is not asked to stop: {:?}", said_so());
    let _link = crate::terminal::pretend_link_up();
    costs(cx, &terminal, 13.0);
    assert_eq!(cancels(), asked, "and a link that comes back has no stop to send it: {:?}", said_so());
}

/// A Thread whose Task has cost nothing that it knows of (an agent that says nothing of its cost), a Thread that is not in a Task, and a Task that is under its budget are left alone.
#[gpui_kit::test]
fn a_task_under_its_budget_a_thread_outside_a_task_and_an_agent_that_says_no_cost_are_left_alone(cx: &mut TestAppContext) {
    let _usage = crate::testkit::thread_usage::use_test_dir("budget-window-alone");
    let (folder, plain) = (task("alone"), crate::testkit::scratch::dir("task-budget-plain"));
    for (events, why) in [
        (at_work_in(&folder, None), "the agent says nothing of what it costs"),
        (at_work_in(&plain, Some(50.0)), "the folder is no Task of Cursio's"),
        (at_work_in(&folder, Some(9.99)), "a cent under the budget"),
    ] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
        let _link = crate::terminal::pretend_link_up();
        forget_told();
        budget(cx, &view, Some(10));
        let boxes = redrawn(cx, handle, &view);
        assert!(!boxes.keys().any(|name| name.starts_with("chat-budget")), "{why}: {:?}", boxes.keys().filter(|name| name.starts_with("chat-budget")).collect::<Vec<_>>());
        assert_eq!(said_so(), Vec::<Input>::new(), "{why}: nothing was told to the agent");
    }
}

/// The cost that was under the budget and comes to it: the card appears then, and the agent is told to stop then and not before.
#[gpui_kit::test]
fn the_card_comes_when_the_cost_comes_to_the_budget_and_not_before(cx: &mut TestAppContext) {
    let _usage = crate::testkit::thread_usage::use_test_dir("budget-window-cross");
    let folder = task("cross");
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_in(&folder, Some(9.0)));
    let _link = crate::terminal::pretend_link_up();
    forget_told();
    budget(cx, &view, Some(10));
    assert!(!card_is_up(&redrawn(cx, handle, &view)));
    costs(cx, &terminal, 9.99);
    assert!(!card_is_up(&redrawn(cx, handle, &view)), "a cent under");
    assert_eq!(cancels(), 0);
    costs(cx, &terminal, 10.0);
    assert!(card_is_up(&redrawn(cx, handle, &view)), "the budget itself is spent up");
    assert_eq!(cancels(), 1);
    // The person takes the budget off: the card goes with it, and nothing is held.
    budget(cx, &view, None);
    assert!(!card_is_up(&redrawn(cx, handle, &view)));
}

/// While the card stands nothing goes to the agent by any road but a stop and a setting: not the Return of the field, not what is said again, not what an offer says. `Add` gives the Task room, keeps what it
/// gave for the Task's folder (so that a Thread opened later does not ask again), and the same lines go.
#[gpui_kit::test]
fn nothing_is_sent_while_the_card_stands_and_add_gives_room_and_keeps_it_for_the_task(cx: &mut TestAppContext) {
    let _usage = crate::testkit::thread_usage::use_test_dir("budget-window-add");
    let folder = task("add");
    let (_guard, handle, _terminal, view) = chat_window(cx, true, at_work_in(&folder, Some(12.0)));
    let _link = crate::terminal::pretend_link_up();
    budget(cx, &view, Some(10));
    assert!(card_is_up(&redrawn(cx, handle, &view)));

    forget_told();
    types_and_sends(cx, handle, &view, "go on with the tests");
    assert_eq!(said_so(), Vec::<Input>::new(), "Return sent nothing");
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "go on with the tests", "and what was typed is still in the field");
    let sent = cx.update(|cx| view.update(cx, |view, cx| [view.tell(&say("the words of an offer"), cx), view.say_again("said again".into(), Vec::new(), cx), view.tell(&Input::SendNow { at: 0, text: "go now".into() }, cx)]));
    assert_eq!(sent, [false; 3], "no other road got a line through");
    assert_eq!(said_so(), Vec::<Input>::new());
    let sent = cx.update(|cx| view.update(cx, |view, cx| [view.tell(&Input::Set { id: "model".into(), value: "m2".into() }, cx), view.tell(&Input::Cancel, cx)]));
    assert_eq!(sent, [true; 2], "a setting and a stop are not lines");

    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-budget-add")).unwrap();
    assert!(!card_is_up(&redrawn(cx, handle, &view)), "the Task has room again: the card is gone");
    assert_eq!(crate::task_budget::added_for(&folder), 10, "one budget of ten dollars was given, and it is kept for the Task's folder");
    forget_told();
    let sent = cx.update(|cx| view.update(cx, |view, cx| [view.tell(&say("the words of an offer"), cx), view.say_again("said again".into(), Vec::new(), cx)]));
    assert_eq!(sent, [true; 2], "after Add the lines go");
    assert_eq!(said_so(), vec![say("the words of an offer"), say("said again")]);
}

/// A Thread that is opened again in a Task that was given room starts with the room and does not ask.
#[gpui_kit::test]
fn what_was_added_to_a_task_holds_for_a_thread_that_is_opened_later(cx: &mut TestAppContext) {
    let _usage = crate::testkit::thread_usage::use_test_dir("budget-window-later");
    let folder = task("later");
    crate::task_budget::add_for(&folder, 10, 0, std::time::SystemTime::now());
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_work_in(&folder, Some(12.0)));
    let _link = crate::terminal::pretend_link_up();
    forget_told();
    budget(cx, &view, Some(10));
    assert!(!card_is_up(&redrawn(cx, handle, &view)), "twelve of twenty: there is room");
    assert_eq!(cancels(), 0);
    costs(cx, &terminal, 20.0);
    assert!(card_is_up(&redrawn(cx, handle, &view)), "twenty of twenty is spent up");
}
