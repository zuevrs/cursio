//! Two helpers of one Manager that are chosen for one reply, a Thread of this window and a worker on another Computer, and what becomes of them across a partial retry (`reply_group.rs`, `reply_far.rs`):
//! the one that took the words is not told again, the one whose link was not confirmed is refused alone and told once when the person picks it, a sheet that was left and opened again reads only the answers
//! of its own pass, and a pane that another process has by the time of the retry is never told. The window's two halves of Send are the two functions `hand_over` and `Group::far_answers`: the first is what
//! the press does at once, and what it returns is what the pass says when it is done, which the sheet reads later and may read after another sheet was opened. Every Computer here is
//! `testkit::dispatch_sim`: nothing reaches a network, an account of the person's or an agent, and nothing is typed anywhere that a test does not read back.

use super::*;
use crate::dispatch::facts::Worker;
use crate::reply_group::{Declined, Delivery, Group};
use crate::send_policy::Standing;
use crate::session::Attempt;
use crate::testkit::dispatch_sim::Sim;

const FIRST: &str = "Use the staging branch, please";
const SECOND: &str = "Use the staging branch, and run the tests first";

fn pid_of(pane: u32) -> u32 {
    1_000 + pane
}

fn worker(pane: u32, pid: u32) -> Worker {
    Worker { pane, pid, doing: Some(Doing::Finished), serial: 1, said: None, ended: None }
}

/// The Computers `box` and `devbox`, each with the pane of one helper that has done what it was asked.
fn world() -> Sim {
    let sim = Sim::new();
    sim.add("box", 3);
    sim.add("devbox", 3);
    sim.with(Some("box"), |host| host.workers.push(worker(12, pid_of(12))));
    sim.with(Some("devbox"), |host| host.workers.push(worker(4, pid_of(4))));
    sim
}

/// The worker of the assignment `id` as the Manager's ledger holds it: bound to the process of its pane, and followed.
fn helper(id: &str, computer: &str, pane: u32, name: &str) -> Helper {
    Helper {
        id: id.into(),
        manager: 7,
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

/// A Thread of this window that is free: the helper that is not on another Computer.
fn here(pane: u32, name: &str) -> Candidate {
    Candidate {
        pane,
        who: Who { host: String::new(), project: "/w/app".into(), agent: "claude".into(), account: String::new(), session: Some(format!("s{pane}")) },
        tab: name.into(),
        folder: "app".into(),
        computer: "This Mac".into(),
        agent: "Claude Code".into(),
        how: String::new(),
        stand: Stand::Free,
        takes: Takes { here: true, pictures: true },
        far: None,
    }
}

/// The sheet as the window opens it for the helpers of the Manager: the Thread `ui` of this window (row 0), and the workers `api` on `box` (row 1) and `docs` on `devbox` (row 2) from its ledger.
fn opened() -> Group {
    Group::gather(vec![here(7, "ui"), candidate_of(&helper("a-1", "box", 12, "api")), candidate_of(&helper("a-2", "devbox", 4, "docs"))])
}

fn refused(block: Block) -> FarEnd {
    FarEnd::Refused(Why::Block(block))
}

fn typed(sim: &Sim, computer: &str) -> Vec<(u32, String)> {
    sim.of(Some(computer), |host| host.typed.clone())
}

fn delivery(group: &Group, at: usize) -> Delivery {
    group.row(at).unwrap().delivery.clone()
}

fn ticks(group: &Group) -> Vec<bool> {
    group.rows().iter().map(|row| row.ticked).collect()
}

/// What a press of Send, or of Send again, does for `rows` of `group`: a Thread of this window is handed the words and its book says that the server read them, and a worker on another Computer is
/// `Sending` and is told by one pass. What the pass says is returned and is not read by the list: the window reads it when the pass is done, which is when the test says (`Group::far_answers`).
fn hand_over(group: &mut Group, rows: &[usize], sim: &Sim, words: &str) -> Vec<(usize, FarEnd)> {
    let mut jobs = Vec::new();
    for &at in rows {
        if group.row(at).unwrap().cand.far.is_none() {
            group.handed(at, Attempt::next(), Way::Turn);
            group.observe(at, Some(Standing::Accepted), None);
            continue;
        }
        jobs.push(Job::of(at, group.row(at).unwrap()).expect("a worker that is held"));
        group.far_sending(at);
    }
    pass(sim, &jobs, words)
}

/// The assignment that the row of the list stands for.
fn assignment(group: &Group, at: usize) -> Option<&str> {
    group.row(at).and_then(|row| row.cand.far.as_ref()).map(|far| far.id.as_str())
}

#[test]
fn one_helper_takes_the_words_and_the_other_is_refused_on_a_link_that_is_not_confirmed_and_only_that_one_is_told_again() {
    let sim = world();
    sim.with(Some("devbox"), |host| host.confirmed = false);
    let mut sheet = opened();
    assert_eq!(ticks(&sheet), [true, false, false], "the Thread of this window is ticked, and a worker on another Computer only where the person ticks it");
    assert!(sheet.toggle(1) && sheet.toggle(2));
    assert_eq!(sheet.preview().goes, ["ui (This Mac #7)", "api (box #12)", "docs (devbox #4)"], "before anything is sent the sheet names each by its Computer and its pane");

    let rows = sheet.begin().unwrap();
    assert_eq!(rows, [0, 1, 2]);
    let ended = hand_over(&mut sheet, &rows, &sim, FIRST);
    assert_eq!(ended, vec![(1, FarEnd::Taken(Way::Turn)), (2, refused(Block::Unconfirmed))]);
    assert!(sheet.far_answers(sheet.number(), ended));
    assert_eq!((assignment(&sheet, 1), assignment(&sheet, 2)), (Some("a-1"), Some("a-2")));
    assert_eq!(
        (delivery(&sheet, 0), delivery(&sheet, 1), delivery(&sheet, 2)),
        (Delivery::Acknowledged, Delivery::Acknowledged, Delivery::Refused(Why::Block(Block::Unconfirmed))),
        "each row says what came of its own words"
    );
    assert_eq!(typed(&sim, "box"), [(12, FIRST.to_string())], "the words as written, into the one pane that took them");
    assert!(typed(&sim, "devbox").is_empty(), "nothing is typed over a link that does not say which run of the session server answered");

    // Only a row that is known not to have arrived can be picked again.
    assert!(!sheet.pick_again(0, true) && !sheet.pick_again(1, true), "what was taken is not offered the same words again");
    assert_eq!(sheet.again(), Err(Declined::Nobody), "and nothing is tried unless the person picked it");
    assert!(sheet.pick_again(2, true));
    assert_eq!(sheet.again(), Ok(vec![2]));

    // The link is confirmed again: the same words go to that one worker and to nobody else.
    sim.with(Some("devbox"), |host| host.confirmed = true);
    let ended = hand_over(&mut sheet, &[2], &sim, FIRST);
    assert!(sheet.far_answers(sheet.number(), ended));
    assert_eq!(delivery(&sheet, 2), Delivery::Acknowledged);
    assert_eq!(sheet.rows().iter().map(|row| row.tries).collect::<Vec<_>>(), [1, 1, 2], "only the refused row was tried twice");
    assert_eq!(typed(&sim, "box"), [(12, FIRST.to_string())], "the helper that had the words is not told again");
    assert_eq!(typed(&sim, "devbox"), [(4, FIRST.to_string())]);
    assert_eq!(sheet.again(), Err(Declined::Nobody));
}

#[test]
fn a_sheet_opened_again_for_the_refused_helper_alone_never_reads_the_late_answer_of_the_pass_of_the_sheet_before_it() {
    let sim = world();
    sim.with(Some("devbox"), |host| host.confirmed = false);
    let mut first = opened();
    assert!(first.toggle(1) && first.toggle(2));
    let rows = first.begin().unwrap();
    // The first pass has done its work, and what it says is not read yet: the person leaves the sheet and opens it again.
    let late = hand_over(&mut first, &rows, &sim, FIRST);
    assert_eq!(late, vec![(1, FarEnd::Taken(Way::Turn)), (2, refused(Block::Unconfirmed))]);
    assert_eq!(typed(&sim, "box"), [(12, FIRST.to_string())]);

    // The link is confirmed, and the person picks `docs` alone, with other words: the Thread of this window is left out, and so is `api`, which has the first words.
    sim.with(Some("devbox"), |host| host.confirmed = true);
    let mut second = opened();
    assert_ne!(first.number(), second.number(), "a sheet that is opened again is another list, with the same places");
    assert!(second.toggle(0) && second.toggle(2));
    assert_eq!(ticks(&second), [false, false, true]);
    assert_eq!(second.preview().goes, ["docs (devbox #4)"]);
    let rows = second.begin().unwrap();
    assert_eq!(rows, [2]);
    let own = hand_over(&mut second, &rows, &sim, SECOND);
    assert_eq!(own, vec![(2, FarEnd::Taken(Way::Turn))]);
    assert_eq!(delivery(&second, 2), Delivery::Sending, "its own pass has not been read yet");

    // The answers of the first pass come now. They say that `docs` was refused, which is true of the words of the sheet before and of none of these.
    assert!(!second.far_answers(first.number(), late), "the answers of another list are not read here");
    assert_eq!(delivery(&second, 2), Delivery::Sending, "and the row that is waiting for its own answer is not moved by them");
    assert!(second.far_answers(second.number(), own));
    assert_eq!(delivery(&second, 2), Delivery::Acknowledged);
    assert_eq!(assignment(&second, 2), Some("a-2"));
    assert!(!second.has_refused(), "nothing is offered for another try: the second words arrived");
    assert_eq!(second.row(2).unwrap().tries, 1);
    assert_eq!((delivery(&second, 0), delivery(&second, 1)), (Delivery::Waiting, Delivery::Waiting), "the rows that were not told say nothing");
    assert_eq!(typed(&sim, "box"), [(12, FIRST.to_string())], "the first helper was told once, and not again by the second sheet");
    assert_eq!(typed(&sim, "devbox"), [(4, SECOND.to_string())], "the other one was told the words of the sheet that told it, once");
}

#[test]
fn a_late_answer_that_the_first_words_arrived_is_not_the_answer_for_second_words_that_were_refused() {
    let sim = world();
    let mut first = opened();
    assert!(first.toggle(0) && first.toggle(2));
    let rows = first.begin().unwrap();
    assert_eq!(rows, [2]);
    let late = hand_over(&mut first, &rows, &sim, FIRST);
    assert_eq!(late, vec![(2, FarEnd::Taken(Way::Turn))]);

    // The link of `devbox` is not confirmed by the time the sheet is opened again: the second words are refused there and nothing is typed.
    sim.with(Some("devbox"), |host| host.confirmed = false);
    let mut second = opened();
    assert!(second.toggle(0) && second.toggle(2));
    let rows = second.begin().unwrap();
    let own = hand_over(&mut second, &rows, &sim, SECOND);
    assert_eq!(own, vec![(2, refused(Block::Unconfirmed))]);
    assert!(!second.far_answers(first.number(), late), "the word that the first words arrived is for the first sheet");
    assert_eq!(delivery(&second, 2), Delivery::Sending);
    assert!(second.far_answers(second.number(), own));
    assert_eq!(delivery(&second, 2), Delivery::Refused(Why::Block(Block::Unconfirmed)), "the second words are said not to have arrived, because they did not");
    assert_eq!(typed(&sim, "devbox"), [(4, FIRST.to_string())], "and they are not in the pane");
    assert!(second.has_refused(), "so the person is offered another try, for that row alone");

    // The link is confirmed again and the person picks that row: the second words go there once.
    sim.with(Some("devbox"), |host| host.confirmed = true);
    assert!(second.pick_again(2, true));
    assert_eq!(second.again(), Ok(vec![2]));
    let again = hand_over(&mut second, &[2], &sim, SECOND);
    assert!(second.far_answers(second.number(), again));
    assert_eq!(delivery(&second, 2), Delivery::Acknowledged);
    assert_eq!(typed(&sim, "devbox"), [(4, FIRST.to_string()), (4, SECOND.to_string())], "each words once, in the order that they were sent");
}

#[test]
fn a_pane_that_another_process_has_by_the_time_of_the_retry_is_refused_and_is_never_picked_for_another_try() {
    let sim = world();
    sim.with(Some("devbox"), |host| host.confirmed = false);
    let mut sheet = opened();
    assert!(sheet.toggle(1) && sheet.toggle(2));
    let rows = sheet.begin().unwrap();
    let ended = hand_over(&mut sheet, &rows, &sim, FIRST);
    assert!(sheet.far_answers(sheet.number(), ended));
    assert_eq!(delivery(&sheet, 2), Delivery::Refused(Why::Block(Block::Unconfirmed)));

    // Before the person picks it, the session server of `devbox` is started again and another program has the number 4. The sheet still names the old worker.
    sim.with(Some("devbox"), |host| {
        host.confirmed = true;
        host.restart_server();
        host.workers.push(worker(4, 5_555));
    });
    assert!(sheet.pick_again(2, true), "the sheet cannot know yet: the refusal that it has is one that it may try again");
    assert_eq!(sheet.again(), Ok(vec![2]));
    let ended = hand_over(&mut sheet, &[2], &sim, FIRST);
    assert_eq!(ended, vec![(2, FarEnd::Refused(Why::Moved(Moved::Conversation)))], "the look at the Computer just before the words says that this is not the worker that was listed");
    assert!(sheet.far_answers(sheet.number(), ended));
    assert!(typed(&sim, "devbox").is_empty(), "nothing was typed into the pane that has the number now");
    assert!(!sheet.pick_again(2, true), "a worker that is another one now is not offered the same words again from a list that named the old one");
    assert_eq!(sheet.again(), Err(Declined::Nobody));
    assert_eq!(typed(&sim, "box"), [(12, FIRST.to_string())], "and the helper that had them is still told once");
}

#[test]
fn a_helper_of_this_window_that_must_take_its_own_brief_first_is_the_only_one_told_again_when_the_other_has_the_words() {
    let sim = world();
    let mut sheet = opened();
    assert!(sheet.toggle(1));
    let rows = sheet.begin().unwrap();
    assert_eq!(rows, [0, 1]);
    // The Thread of this window was begun again by a switch of agents and has its brief to take before any other words: the Thread refuses the reply, as it does before any message, and the worker
    // on `box` is told as it is.
    sheet.refused(0, Why::Block(Block::Brief));
    let ended = hand_over(&mut sheet, &[1], &sim, FIRST);
    assert!(sheet.far_answers(sheet.number(), ended));
    assert_eq!((delivery(&sheet, 0), delivery(&sheet, 1)), (Delivery::Refused(Why::Block(Block::Brief)), Delivery::Acknowledged));
    assert_eq!(typed(&sim, "box"), [(12, FIRST.to_string())]);
    assert!(!sheet.pick_again(1, true), "the worker that has the words is not offered them again");
    assert!(sheet.pick_again(0, true));
    assert_eq!(sheet.again(), Ok(vec![0]));

    // The brief has gone: the same words go to that Thread alone, and the worker on `box` is not told a second time.
    let ended = hand_over(&mut sheet, &[0], &sim, FIRST);
    assert!(ended.is_empty(), "no worker on another Computer is looked at for it");
    assert_eq!((delivery(&sheet, 0), delivery(&sheet, 1)), (Delivery::Acknowledged, Delivery::Acknowledged));
    assert_eq!(sheet.rows().iter().map(|row| row.tries).collect::<Vec<_>>(), [1, 1, 0], "a try that the Thread refused was never handed over, so only the one that was is counted");
    assert_eq!(typed(&sim, "box"), [(12, FIRST.to_string())]);
    assert!(typed(&sim, "devbox").is_empty(), "the worker that was not picked is told nothing");
    assert_eq!(sheet.again(), Err(Declined::Nobody));
}
