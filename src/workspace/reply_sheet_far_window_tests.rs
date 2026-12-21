//! A reply that also goes to the workers that a Manager started on other Computers (`reply_sheet.rs`, `reply_far.rs`, `reply_group.rs`) in a window of GPUI's test platform: who is listed and who is ticked,
//! what the sheet says it will do before anything is sent, which pane of which Computer gets the words, and what becomes of a worker that cannot take them. The Manager's ledger and the Computers are
//! stand-ins that the test gives the window (`Sim`): no Computer is asked, no agent runs and nothing leaves the process.

use super::*;
use crate::dispatch::facts::{Doing, Worker};
use crate::dispatch::relay::Bound;
use crate::dispatch::shown::Helper;
use crate::testkit::dispatch_sim::Sim;
use std::sync::Arc;

/// The Manager of the window: the pane of its tab `lead`.
const MANAGER: PaneId = 710;

fn pid_of(pane: u32) -> u32 {
    1_000 + pane
}

/// A worker that has done what it was asked and waits for the next thing.
fn finished(pane: u32) -> Worker {
    Worker { pane, pid: pid_of(pane), doing: Some(Doing::Finished), serial: 1, said: None, ended: None }
}

/// The Computers `box` (the panes 12 and 13) and `devbox` (the pane 4), each pane with a worker that has finished.
fn computers() -> Arc<Sim> {
    let sim = Sim::new();
    sim.add("box", 3);
    sim.add("devbox", 3);
    for (computer, pane) in [("box", 12), ("box", 13), ("devbox", 4)] {
        sim.with(Some(computer), |host| host.workers.push(finished(pane)));
    }
    Arc::new(sim)
}

/// The worker of the assignment `id` as the Manager's ledger holds it: bound to the process of its pane, and followed.
fn helper(id: &str, computer: &str, pane: u32, name: &str) -> Helper {
    Helper {
        id: id.into(),
        manager: MANAGER,
        server: None,
        name: name.into(),
        agent: "claude".into(),
        project: "app".into(),
        computer: computer.into(),
        pane,
        terminal: false,
        bound: Some(Bound { server: 100, pid: pid_of(pane) }),
        followed: true,
        doing: Some(Doing::Finished),
        ended: false,
    }
}

/// The Manager `lead` with one Thread of its own in this window (`alpha`, the pane 701), and the workers `helpers` that its ledger holds on other Computers, which `sim` stands in for.
fn manager_of(cx: &mut TestAppContext, sim: &Arc<Sim>, helpers: Vec<Helper>) -> Opened {
    let lead = thread("lead", MANAGER, "Claude Code", "lead", "s-lead");
    let opened = open(cx, &[lead, alpha()]);
    let world = sim.clone();
    cx.update(|cx| {
        opened.2.update(cx, |ws, _| {
            ws.session.set_manager_for_test(MANAGER, true);
            ws.session.set_parent_for_test(701, Some(MANAGER));
            ws.dispatch.world = Some(world);
            ws.dispatch.helpers = helpers;
        })
    });
    opened
}

/// What the Manager's ledger says now of its workers: the sheet reads them again.
fn ledger_says(cx: &mut TestAppContext, opened: &Opened, helpers: Vec<Helper>) {
    cx.update(|cx| {
        opened.2.update(cx, |ws, cx| {
            ws.dispatch.helpers = helpers;
            ws.reply_refresh(cx);
        })
    });
    cx.run_until_parked();
}

/// What was typed into panes of `computer`, the pane and the words.
fn typed(sim: &Sim, computer: &str) -> Vec<(u32, String)> {
    sim.of(Some(computer), |host| host.typed.clone())
}

fn ticks(cx: &mut TestAppContext, opened: &Opened) -> Vec<bool> {
    seen(cx, opened).rows.iter().map(|row| row.1).collect()
}

/// Picking a recipient now gives its row the keyboard. Walk back to the editor as a person can, then type with the ordinary focus check.
fn type_after_picking(cx: &mut TestAppContext, opened: &Opened, text: &str) {
    for _ in 0..seen(cx, opened).rows.len() + 4 {
        if cx.update(|cx| opened.2.read(cx).reply_stop_for_test()) == Some(super::super::reply_sheet::Stop::Words) {
            break;
        }
        key(cx, opened, "tab");
    }
    write(cx, opened, text);
}

#[gpui_kit::test]
fn workers_on_other_computers_are_listed_unticked_and_only_the_ones_the_person_ticks_are_told_each_in_its_own_pane(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    let opened = manager_of(cx, &sim, vec![helper("a-1", "box", 12, "api"), helper("a-2", "devbox", 4, "docs"), helper("a-3", "box", 13, "web")]);
    assert_eq!(cx.update(|cx| opened.2.read(cx).reply_helper_count(MANAGER, cx)), 4, "the Thread of this window and the three workers on other Computers");
    open_for_helpers(cx, &opened, MANAGER);
    let sheet = seen(cx, &opened);
    assert_eq!(rows_of(&sheet), [("alpha", true, Delivery::Waiting), ("api", false, Delivery::Waiting), ("docs", false, Delivery::Waiting), ("web", false, Delivery::Waiting)]);
    assert_eq!(sheet.panes, [701, 12, 4, 13]);
    assert_eq!(sheet.preview.goes.len(), 1, "only the Thread of this window is ticked: nothing is said to go to a worker that nobody ticked");
    press_row(cx, &opened, 1);
    press_row(cx, &opened, 2);
    let sheet = seen(cx, &opened);
    let goes: Vec<&str> = sheet.preview.goes.iter().map(String::as_str).collect();
    assert_eq!(goes.len(), 3, "{goes:?}");
    assert_eq!((goes[1], goes[2]), ("api (box #12)", "docs (devbox #4)"), "each ticked worker is named by its Computer and its pane before anything is sent");
    assert!(sheet.preview.left_out.is_empty());
    type_after_picking(cx, &opened, WORDS);
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string())], "the Thread of this window was told, once");
    assert_eq!(typed(&sim, "box"), [(12, WORDS.to_string())], "the ticked worker of box, in its own pane, once");
    assert_eq!(typed(&sim, "devbox"), [(4, WORDS.to_string())]);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.phase, Phase::Sent);
    assert_eq!(rows_of(&sheet), [("alpha", true, Delivery::Sending), ("api", true, Delivery::Acknowledged), ("docs", true, Delivery::Acknowledged), ("web", false, Delivery::Waiting)]);
    send(cx, &opened);
    assert_eq!((typed(&sim, "box").len(), typed(&sim, "devbox").len()), (1, 1), "a second press finds the reply sent and tells no one again");
}

#[gpui_kit::test]
fn the_indent_of_the_first_line_stays_for_the_thread_of_this_window_and_a_worker_on_another_computer_is_told_the_words_as_it_always_was(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    let opened = manager_of(cx, &sim, vec![helper("a-1", "box", 12, "api")]);
    open_for_helpers(cx, &opened, MANAGER);
    press_row(cx, &opened, 1);
    type_after_picking(cx, &opened, "\n    status: done\n    > quoted\n\n");
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), "    status: done\n    > quoted".to_string())], "a Thread of this window keeps the indent of the first line, as every other way of saying words does");
    assert_eq!(typed(&sim, "box"), [(12, "status: done\n    > quoted".to_string())], "the worker on another Computer is told the words as before: without the blank lines and the spaces round them");
}

#[gpui_kit::test]
fn a_worker_whose_pane_number_is_that_of_a_thread_of_this_window_is_a_row_of_its_own_and_never_that_thread(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    sim.with(Some("box"), |host| host.workers.push(finished(701)));
    let opened = manager_of(cx, &sim, vec![helper("a-1", "box", 701, "api")]);
    open_for_helpers(cx, &opened, MANAGER);
    let sheet = seen(cx, &opened);
    assert_eq!(sheet.panes, [701, 701], "the Thread and the worker have one number: they are two rows");
    assert_eq!(rows_of(&sheet), [("alpha", true, Delivery::Waiting), ("api", false, Delivery::Waiting)]);
    // The Thread of this window asks a question. The worker on box does not, and is not taken for the Thread that has its number.
    hear(cx, &opened, 701, vec![Event::Started, Event::Ask { id: 5, what: AskKind::Permission, title: "Run cargo test".into(), details: Vec::new(), offers: vec!["Allow".into()], shape: Default::default() }]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[0].2, sheet.rows[1].2), (Stand::Blocked(Block::Asking), Stand::Free));
    press_row(cx, &opened, 1);
    assert!(seen(cx, &opened).rows[1].1, "the worker can be ticked: what the Thread of that number asks is not its question");
    type_after_picking(cx, &opened, WORDS);
    send(cx, &opened);
    assert!(said().is_empty(), "nothing was said in the Thread that asks: {:?}", said());
    assert_eq!(typed(&sim, "box"), [(701, WORDS.to_string())], "the words went to the worker of box and to no pane of this window");
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[0].3.clone(), sheet.rows[1].3.clone()), (Delivery::Refused(Why::Block(Block::Asking)), Delivery::Acknowledged));
    // A press on the worker's row once the reply is sent goes nowhere: the pane of that number here is another Thread.
    press_row(cx, &opened, 1);
    assert!(!is_shut(cx, &opened), "the sheet stays where it is: the worker has no Thread in this window to go to");
}

#[gpui_kit::test]
fn a_worker_that_asks_by_the_time_of_the_press_is_refused_alone_with_its_reason_and_is_told_again_only_when_the_person_picks_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    let opened = manager_of(cx, &sim, vec![helper("a-1", "box", 12, "api"), helper("a-2", "devbox", 4, "docs")]);
    open_for_helpers(cx, &opened, MANAGER);
    for at in [0, 1, 2] {
        press_row(cx, &opened, at);
    }
    assert_eq!(ticks(cx, &opened), [false, true, true], "the Thread of this window is left out, and both workers are ticked");
    type_after_picking(cx, &opened, WORDS);
    // The ledger still holds both as done. Between its last look and the press the worker on box began to ask.
    sim.with(Some("box"), |host| host.worker_says(12, Doing::Asking, Some("Which branch?")));
    send(cx, &opened);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[1].3.clone(), sheet.rows[2].3.clone()), (Delivery::Refused(Why::Block(Block::Asking)), Delivery::Acknowledged), "the one that asks is refused alone, with its reason");
    assert!(typed(&sim, "box").is_empty(), "no word went into the pane that asks, or into another pane of box");
    assert_eq!(typed(&sim, "devbox"), [(4, WORDS.to_string())]);
    // Nothing is tried again by itself.
    press_again(cx, &opened);
    assert!(typed(&sim, "box").is_empty());
    assert_eq!(typed(&sim, "devbox").len(), 1);
    // The person picks the refused row while it still asks: it is looked at again, and refused again.
    press_row(cx, &opened, 1);
    press_again(cx, &opened);
    assert_eq!(seen(cx, &opened).rows[1].3, Delivery::Refused(Why::Block(Block::Asking)));
    assert!(typed(&sim, "box").is_empty());
    // The worker has finished by now: picked once more, it is told, once, and the one that had the words is not told again.
    sim.with(Some("box"), |host| host.worker_says(12, Doing::Finished, Some("Done.")));
    press_row(cx, &opened, 1);
    press_again(cx, &opened);
    assert_eq!(seen(cx, &opened).rows[1].3, Delivery::Acknowledged);
    assert_eq!(typed(&sim, "box"), [(12, WORDS.to_string())]);
    assert_eq!(typed(&sim, "devbox").len(), 1);
}

#[gpui_kit::test]
fn a_computer_that_cannot_be_reached_at_the_press_refuses_its_workers_alone_and_the_other_computer_is_told(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    let opened = manager_of(cx, &sim, vec![helper("a-1", "box", 12, "api"), helper("a-2", "devbox", 4, "docs"), helper("a-3", "box", 13, "web")]);
    open_for_helpers(cx, &opened, MANAGER);
    for at in [0, 1, 2, 3] {
        press_row(cx, &opened, at);
    }
    type_after_picking(cx, &opened, WORDS);
    sim.with(Some("box"), |host| {
        host.up = false;
        host.why_down = "no route".into();
    });
    send(cx, &opened);
    let sheet = seen(cx, &opened);
    let offline = Delivery::Refused(Why::Block(Block::Offline));
    assert_eq!((sheet.rows[1].3.clone(), sheet.rows[2].3.clone(), sheet.rows[3].3.clone()), (offline.clone(), Delivery::Acknowledged, offline), "each worker of the Computer that is down is refused, and the other is told");
    assert!(typed(&sim, "box").is_empty());
    assert_eq!(sim.of(Some("box"), |host| host.replies_asked.len()), 0, "a Computer that was not reached is not asked to type");
    assert_eq!(typed(&sim, "devbox"), [(4, WORDS.to_string())]);
}

#[gpui_kit::test]
fn the_list_is_read_again_as_the_ledger_changes_and_what_the_person_ticked_stays_as_it_was(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    let opened = manager_of(cx, &sim, vec![helper("a-1", "box", 12, "api"), helper("a-2", "devbox", 4, "docs")]);
    open_for_helpers(cx, &opened, MANAGER);
    press_row(cx, &opened, 0);
    press_row(cx, &opened, 1);
    assert_eq!(ticks(cx, &opened), [false, true, false], "the Thread of this window is left out, the worker on box is ticked");
    // The ledger: the worker on box asks a question now, and the one on devbox is not held any more.
    let mut asking = helper("a-1", "box", 12, "api");
    asking.doing = Some(Doing::Asking);
    ledger_says(cx, &opened, vec![asking]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[1].2, sheet.rows[2].2), (Stand::Blocked(Block::Asking), Stand::Blocked(Block::Gone)));
    assert_eq!(ticks(cx, &opened), [false, true, false], "the sheet says what it found and moves no tick");
    assert!(sheet.preview.goes.is_empty());
    assert_eq!(sheet.preview.left_out, [("api (box #12)".to_string(), Block::Asking.words().to_string())], "a ticked worker that cannot take it now is named with its reason");
    // The worker on box has answered its own question, and the ledger holds both again.
    ledger_says(cx, &opened, vec![helper("a-1", "box", 12, "api"), helper("a-2", "devbox", 4, "docs")]);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[1].2, sheet.rows[2].2), (Stand::Free, Stand::Free));
    assert_eq!(ticks(cx, &opened), [false, true, false]);
    // The person ticks the worker on devbox too, and then the ledger lets it go, while a pane of that number still stands there.
    press_row(cx, &opened, 2);
    ledger_says(cx, &opened, vec![helper("a-1", "box", 12, "api")]);
    type_after_picking(cx, &opened, WORDS);
    send(cx, &opened);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[1].3.clone(), sheet.rows[2].3.clone()), (Delivery::Acknowledged, Delivery::Refused(Why::Block(Block::Gone))));
    assert_eq!(typed(&sim, "box"), [(12, WORDS.to_string())]);
    assert!(typed(&sim, "devbox").is_empty(), "a worker that nothing holds is not told, though a pane of its number stands there");
    assert!(said().is_empty(), "and the Thread that was left out was not told");
}

#[gpui_kit::test]
fn a_worker_that_no_look_has_bound_yet_cannot_be_ticked_and_says_so_and_can_be_once_a_look_has(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    let mut unbound = helper("a-1", "box", 12, "api");
    unbound.bound = None;
    let opened = manager_of(cx, &sim, vec![unbound]);
    open_for_helpers(cx, &opened, MANAGER);
    assert_eq!(seen(cx, &opened).rows[1].2, Stand::Blocked(Block::Starting));
    press_row(cx, &opened, 1);
    let sheet = seen(cx, &opened);
    assert!(!sheet.rows[1].1, "nothing says that the number is the worker's: it is not ticked");
    assert_eq!(sheet.note.as_deref(), Some(Block::Starting.words()), "and the sheet says why");
    ledger_says(cx, &opened, vec![helper("a-1", "box", 12, "api")]);
    press_row(cx, &opened, 1);
    let sheet = seen(cx, &opened);
    assert_eq!((sheet.rows[1].1, sheet.rows[1].2, sheet.note), (true, Stand::Free, None));
}

#[gpui_kit::test]
fn a_window_whose_world_cannot_type_into_a_pane_of_another_computer_lists_no_such_worker(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let sim = computers();
    let opened = manager_of(cx, &sim, vec![helper("a-1", "box", 12, "api")]);
    cx.update(|cx| opened.2.update(cx, |ws, _| ws.dispatch.world = None));
    assert_eq!(cx.update(|cx| opened.2.read(cx).reply_helper_count(MANAGER, cx)), 1, "only the Thread of this window: a row that nothing could tell would promise what the sheet cannot do");
    open_for_helpers(cx, &opened, MANAGER);
    assert_eq!(rows_of(&seen(cx, &opened)), [("alpha", true, Delivery::Waiting)]);
    type_after_picking(cx, &opened, WORDS);
    send(cx, &opened);
    assert_eq!(said(), [("s-alpha".to_string(), WORDS.to_string())]);
    assert!(typed(&sim, "box").is_empty() && typed(&sim, "devbox").is_empty());
}
