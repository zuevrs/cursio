//! What a reply does for the workers of a Manager that run on other Computers (`reply_far.rs`): how the ledger's worker stands as a row, how one look at its Computer judges it just before its words go,
//! and what one pass of Send comes to. Every Computer here is `testkit::dispatch_sim`: nothing reaches a network, an account of the person's or an agent, and nothing is typed anywhere that a test does
//! not read back.

use super::*;
use crate::dispatch::facts::Worker;
use crate::reply_group::{Added, Declined, Delivery, Group, Ink, Phase, Trouble};
use crate::testkit::dispatch_sim::{Replying, Sim};

const WORDS: &str = "Use the staging branch, please";

fn pid_of(pane: u32) -> u32 {
    1_000 + pane
}

fn worker(pane: u32, doing: Option<Doing>) -> Worker {
    Worker { pane, pid: pid_of(pane), doing, serial: 1, said: None, ended: None }
}

/// A world with the Computers `box` and `devbox`: on `box` the panes 12 and 13, on `devbox` the pane 4, each with a worker that has done what it was asked.
fn world() -> Sim {
    let sim = Sim::new();
    sim.add("box", 3);
    sim.add("devbox", 3);
    for (computer, pane) in [("box", 12), ("box", 13), ("devbox", 4)] {
        sim.with(Some(computer), |host| host.workers.push(worker(pane, Some(Doing::Finished))));
    }
    sim
}

/// The worker of the assignment `id` as the Manager's ledger holds it: bound to the process of its pane, and followed.
fn helper(id: &str, computer: &str, pane: u32) -> Helper {
    Helper {
        id: id.into(),
        manager: 7,
        server: None,
        name: id.into(),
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

fn job(at: usize, computer: &str, pane: u32) -> Job {
    Job { at, computer: computer.into(), pane, bound: Some(Bound { server: 100, pid: pid_of(pane) }) }
}

fn typed(sim: &Sim, computer: &str) -> Vec<(u32, String)> {
    sim.of(Some(computer), |host| host.typed.clone())
}

/// How many times the Computer was asked to type, whatever came of it.
fn asked(sim: &Sim, computer: &str) -> usize {
    sim.of(Some(computer), |host| host.replies_asked.len())
}

fn refused(block: Block) -> FarEnd {
    FarEnd::Refused(Why::Block(block))
}

fn stands(change: impl FnOnce(&mut Helper)) -> Stand {
    let mut worker = helper("a-1", "box", 12);
    change(&mut worker);
    stand_of(&worker)
}

#[test]
fn a_worker_stands_as_its_ledger_and_its_agent_say_and_a_pane_that_nothing_confirmed_is_not_one_to_write_to() {
    assert_eq!(stands(|_| {}), Stand::Free);
    assert_eq!(stands(|worker| worker.doing = Some(Doing::Failed)), Stand::Free, "an agent that stopped on a fault can be told what to do");
    assert_eq!(stands(|worker| worker.doing = None), Stand::Free, "an agent that has said nothing yet is not at work");
    assert_eq!(stands(|worker| worker.doing = Some(Doing::Working)), Stand::AtWork(Way::Queue), "a reply is not put into the turn that is at work: it waits behind it");
    assert_eq!(stands(|worker| worker.doing = Some(Doing::Asking)), Stand::Blocked(Block::Asking), "a message is no answer to a question");
    assert_eq!(stands(|worker| worker.terminal = true), Stand::Blocked(Block::NotThread));
    assert_eq!(stands(|worker| worker.ended = true), Stand::Blocked(Block::Ended));
    assert_eq!(stands(|worker| worker.bound = None), Stand::Blocked(Block::Starting), "followed, and no look has found its process yet");
    assert_eq!(
        stands(|worker| {
            worker.bound = None;
            worker.followed = false;
        }),
        Stand::Blocked(Block::Unconfirmed),
        "not followed any more, and never bound: nothing says that the number is the worker's"
    );
    assert_eq!(
        stands(|worker| {
            worker.terminal = true;
            worker.ended = true;
        }),
        Stand::Blocked(Block::NotThread),
        "a worker in the screen of its agent is no Thread, whatever else is said of it"
    );
}

#[test]
fn a_worker_is_a_row_by_its_assignment_with_its_computer_and_no_file_goes_to_it() {
    let cand = candidate_of(&helper("a-1", "box", 12));
    assert_eq!(cand.far, Some(Far { id: "a-1".into(), bound: Some(Bound { server: 100, pid: pid_of(12) }) }));
    assert_eq!((cand.pane, cand.who.host.as_str(), cand.computer.as_str(), cand.tab.as_str()), (12, "box", "box", "a-1"));
    assert_eq!(cand.takes, Takes { here: false, pictures: false }, "the disk that holds the file is not the one that the worker has");
    let group = Group::gather(vec![cand]);
    assert!(!group.row(0).unwrap().ticked, "listed, and left for the person to tick");
    let files = [Added { name: "plan.png".into(), picture: true }];
    let says = group.row(0).unwrap().says(Phase::Writing, &files);
    assert_eq!(says.detail, Some((Trouble::OtherComputer.words(), Ink::Warn)), "a file is said to be unable to go to another Computer");
}

#[test]
fn a_row_that_the_sheet_knows_to_be_closed_is_no_job_and_says_why() {
    let open = Group::gather(vec![candidate_of(&helper("a-1", "box", 12))]);
    assert_eq!(Job::of(3, open.row(0).unwrap()), Ok(job(3, "box", 12)));
    let mut gone = Group::gather(vec![candidate_of(&helper("a-1", "box", 12))]);
    gone.far_refresh(&[]);
    assert_eq!(Job::of(0, gone.row(0).unwrap()), Err(Why::Block(Block::Gone)));
    let mut terminal = helper("a-2", "box", 13);
    terminal.terminal = true;
    let in_a_screen = Group::gather(vec![candidate_of(&terminal)]);
    assert_eq!(Job::of(0, in_a_screen.row(0).unwrap()), Err(Why::Block(Block::NotThread)));
    let thread = Group::gather(vec![Candidate { far: None, ..candidate_of(&helper("a-3", "box", 14)) }]);
    assert_eq!(Job::of(0, thread.row(0).unwrap()), Err(Why::Block(Block::NotThread)), "a Thread of this window is never a job of this file");
    let mut unbound = helper("a-4", "box", 15);
    unbound.bound = None;
    let waiting = Group::gather(vec![candidate_of(&unbound)]);
    assert_eq!(Job::of(0, waiting.row(0).unwrap()).map(|job| job.bound), Ok(None), "a worker that no look has bound is a job, and the look at its Computer refuses it");
}

fn seen(server: Option<u64>, workers: Option<Vec<Worker>>) -> Facts {
    Facts { server, workers, ..Facts::default() }
}

fn aim(pane: u32) -> Aim {
    Aim { computer: "box".into(), pane, server: 100, pid: pid_of(pane) }
}

#[test]
fn a_worker_is_told_only_when_one_look_at_its_computer_confirms_the_pane_to_be_the_one_that_was_listed() {
    let live = |doing: Option<Doing>| seen(Some(100), Some(vec![worker(12, doing)]));
    assert_eq!(judge(&job(0, "box", 12), &live(Some(Doing::Finished))), Ok((Way::Turn, aim(12))));
    assert_eq!(judge(&job(0, "box", 12), &live(None)), Ok((Way::Turn, aim(12))));
    assert_eq!(judge(&job(0, "box", 12), &live(Some(Doing::Working))), Ok((Way::Queue, aim(12))), "behind the turn that is at work");
    assert_eq!(judge(&job(0, "box", 12), &live(Some(Doing::Asking))), Err(Why::Block(Block::Asking)));
    assert_eq!(judge(&job(0, "box", 12), &Facts::down("no route", 0)), Err(Why::Block(Block::Offline)));
    assert_eq!(judge(&job(0, "box", 12), &seen(None, Some(vec![worker(12, None)]))), Err(Why::Block(Block::Unconfirmed)), "a link that does not say which run answered");
    assert_eq!(judge(&job(0, "box", 12), &seen(Some(100), None)), Err(Why::Block(Block::Unconfirmed)), "or does not say how its panes stand");
    assert_eq!(judge(&job(0, "box", 12), &seen(Some(101), Some(vec![worker(12, None)]))), Err(Why::Moved(Moved::Conversation)), "the session server was started again, and 12 is another pane");
    let mut other = worker(12, None);
    other.pid = 77;
    assert_eq!(judge(&job(0, "box", 12), &seen(Some(100), Some(vec![other]))), Err(Why::Moved(Moved::Conversation)), "another program runs in that pane now");
    assert_eq!(judge(&job(0, "box", 12), &seen(Some(100), Some(vec![worker(13, None)]))), Err(Why::Block(Block::Gone)), "no such pane there: the pane that has another number is not it");
    let mut over = worker(12, Some(Doing::Finished));
    over.ended = Some(0);
    assert_eq!(judge(&job(0, "box", 12), &seen(Some(100), Some(vec![over]))), Err(Why::Block(Block::Ended)));
    let unbound = Job { bound: None, ..job(0, "box", 12) };
    assert_eq!(judge(&unbound, &live(Some(Doing::Finished))), Err(Why::Block(Block::Unconfirmed)), "a number alone is nobody's");
}

#[test]
fn each_ticked_worker_gets_the_words_once_in_its_own_pane_and_nothing_else_goes_with_them() {
    let sim = world();
    let ended = pass(&sim, &[job(1, "box", 12), job(2, "devbox", 4)], WORDS);
    assert_eq!(ended, vec![(1, FarEnd::Taken(Way::Turn)), (2, FarEnd::Taken(Way::Turn))]);
    assert_eq!(typed(&sim, "box"), [(12, WORDS.to_string())], "the words as written, into the pane that was listed, once: no model, effort or permission goes with them");
    assert_eq!(typed(&sim, "devbox"), [(4, WORDS.to_string())]);
    assert_eq!((sim.of(Some("box"), |host| host.looked), sim.of(Some("devbox"), |host| host.looked)), (1, 1), "each Computer was looked at once, just before its words");
    assert!(typed(&sim, "box").iter().all(|(pane, _)| *pane != 13), "the other pane of that Computer was not told");
}

#[test]
fn a_computer_that_is_down_refuses_its_workers_alone_and_the_others_are_told_all_the_same() {
    let sim = world();
    sim.with(Some("box"), |host| {
        host.up = false;
        host.why_down = "no route".into();
    });
    let ended = pass(&sim, &[job(0, "box", 12), job(1, "box", 13), job(2, "devbox", 4)], WORDS);
    assert_eq!(ended, vec![(0, refused(Block::Offline)), (1, refused(Block::Offline)), (2, FarEnd::Taken(Way::Turn))]);
    assert!(typed(&sim, "box").is_empty());
    assert_eq!(asked(&sim, "box"), 0, "a Computer that was not reached is not asked to type");
    assert_eq!(typed(&sim, "devbox"), [(4, WORDS.to_string())]);
}

#[test]
fn a_worker_that_was_listed_free_and_asks_now_is_refused_and_one_that_works_takes_the_words_behind_its_turn() {
    let sim = world();
    sim.with(Some("box"), |host| host.worker_says(12, Doing::Asking, Some("Which branch?")));
    sim.with(Some("box"), |host| host.worker_says(13, Doing::Working, None));
    let ended = pass(&sim, &[job(0, "box", 12), job(1, "box", 13)], WORDS);
    assert_eq!(ended, vec![(0, refused(Block::Asking)), (1, FarEnd::Taken(Way::Queue))]);
    assert_eq!(typed(&sim, "box"), [(13, WORDS.to_string())]);
    assert_eq!(asked(&sim, "box"), 1, "the one that asks was not even tried");
}

#[test]
fn a_pane_number_that_another_run_or_another_process_has_now_is_never_told_and_no_other_pane_is_told_in_its_place() {
    let nothing_typed = |sim: &Sim| {
        assert!(typed(sim, "box").is_empty() && typed(sim, "devbox").is_empty(), "no pane of any Computer was told");
        assert_eq!(asked(sim, "box") + asked(sim, "devbox"), 0, "and no Computer was asked to type");
    };
    // The session server of box was started again, and a worker of that run has the number 12; devbox has a pane 12 of its own, too.
    let sim = world();
    sim.with(Some("devbox"), |host| host.workers.push(worker(12, Some(Doing::Finished))));
    sim.with(Some("box"), |host| {
        host.restart_server();
        host.workers.push(Worker { pane: 12, pid: 5_555, doing: Some(Doing::Finished), serial: 1, said: None, ended: None });
    });
    assert_eq!(pass(&sim, &[job(0, "box", 12)], WORDS), vec![(0, FarEnd::Refused(Why::Moved(Moved::Conversation)))]);
    nothing_typed(&sim);
    // The same run, and another program in the pane.
    let sim = world();
    sim.with(Some("box"), |host| host.workers.iter_mut().find(|worker| worker.pane == 12).unwrap().pid = 4_242);
    assert_eq!(pass(&sim, &[job(0, "box", 12)], WORDS), vec![(0, FarEnd::Refused(Why::Moved(Moved::Conversation)))]);
    nothing_typed(&sim);
    // The pane is closed there, and another Computer has a pane with that number.
    let sim = world();
    sim.with(Some("devbox"), |host| host.workers.push(worker(12, Some(Doing::Finished))));
    sim.with(Some("box"), |host| host.worker_goes(12));
    assert_eq!(pass(&sim, &[job(0, "box", 12)], WORDS), vec![(0, refused(Block::Gone))]);
    nothing_typed(&sim);
}

#[test]
fn a_link_that_does_not_confirm_its_server_is_refused_and_nothing_is_typed_over_it() {
    let sim = world();
    sim.with(Some("box"), |host| host.confirmed = false);
    assert_eq!(pass(&sim, &[job(0, "box", 12)], WORDS), vec![(0, refused(Block::Unconfirmed))]);
    let unbound = Job { bound: None, ..job(0, "devbox", 4) };
    assert_eq!(pass(&sim, &[unbound], WORDS), vec![(0, refused(Block::Unconfirmed))], "and so is a worker that no look ever bound");
    assert!(typed(&sim, "box").is_empty() && typed(&sim, "devbox").is_empty());
    assert_eq!(asked(&sim, "box") + asked(&sim, "devbox"), 0);
}

#[test]
fn two_jobs_for_one_pane_tell_the_one_that_is_still_the_worker_and_refuse_the_other() {
    let sim = world();
    let stale = Job { bound: Some(Bound { server: 100, pid: 77 }), ..job(1, "box", 12) };
    let ended = pass(&sim, &[job(0, "box", 12), stale], WORDS);
    assert_eq!(ended, vec![(0, FarEnd::Taken(Way::Turn)), (1, FarEnd::Refused(Why::Moved(Moved::Conversation)))]);
    assert_eq!(typed(&sim, "box"), [(12, WORDS.to_string())], "one destination, once");
}

/// The rows of one sheet for the workers `helpers`, all ticked, and its jobs after Send was pressed.
fn sent(helpers: &[Helper]) -> (Group, Vec<Job>) {
    let mut group = Group::gather(helpers.iter().map(candidate_of).collect());
    for at in 0..helpers.len() {
        assert!(group.toggle(at));
    }
    let rows = group.begin().unwrap();
    let mut jobs = Vec::new();
    for at in rows {
        jobs.push(Job::of(at, group.row(at).unwrap()).expect("a worker that is held"));
        group.far_sending(at);
    }
    (group, jobs)
}

#[test]
fn what_each_try_came_to_is_what_the_sheet_says_of_its_row_and_nothing_is_ever_told_a_second_time_by_itself() {
    let sim = world();
    sim.with(Some("box"), |host| host.replying = Replying::Refuses("It is busy".into()));
    sim.with(Some("devbox"), |host| host.replying = Replying::LosesAnswer);
    let (mut group, jobs) = sent(&[helper("a-1", "box", 12), helper("a-2", "devbox", 4), helper("a-3", "box", 13)]);
    for (at, end) in pass(&sim, &jobs, WORDS) {
        assert!(group.far_ended(at, end));
    }
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Refused(Why::Said("It is busy".into())), "the Computer said no, in its words: nothing was typed");
    assert_eq!(group.row(1).unwrap().delivery, Delivery::Unknown, "the words were typed and the answer did not come: they may have arrived");
    assert_eq!(group.row(2).unwrap().delivery, Delivery::Refused(Why::Said("It is busy".into())));
    assert_eq!((typed(&sim, "box").len(), typed(&sim, "devbox").len()), (0, 1));
    assert_eq!(group.again(), Err(Declined::Nobody), "nothing is tried again unless the person picks it");
    assert!(!group.pick_again(1, true), "and what may have arrived is never offered the same words again");
    assert_eq!(typed(&sim, "devbox").len(), 1, "so it was told once");
    // The person picks the first refused one, and the Computer takes it now: it alone is told, and looked at again first.
    sim.with(Some("box"), |host| host.replying = Replying::Takes);
    assert!(group.pick_again(0, true));
    let again = group.again().unwrap();
    assert_eq!(again, [0]);
    let jobs: Vec<Job> = again.iter().map(|at| Job::of(*at, group.row(*at).unwrap()).unwrap()).collect();
    for at in &again {
        group.far_sending(*at);
    }
    for (at, end) in pass(&sim, &jobs, WORDS) {
        assert!(group.far_ended(at, end));
    }
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Acknowledged);
    assert_eq!(typed(&sim, "box"), [(12, WORDS.to_string())], "once, and only the pane that was picked");
    assert_eq!(group.row(2).unwrap().delivery, Delivery::Refused(Why::Said("It is busy".into())), "the one that was not picked stays refused");
}

#[test]
fn words_that_never_reached_the_computer_are_not_known_to_have_arrived_either() {
    let sim = world();
    sim.with(Some("box"), |host| host.replying = Replying::NeverArrives);
    let (mut group, jobs) = sent(&[helper("a-1", "box", 12)]);
    for (at, end) in pass(&sim, &jobs, WORDS) {
        assert!(group.far_ended(at, end));
    }
    assert_eq!(group.row(0).unwrap().delivery, Delivery::Unknown);
    assert!(typed(&sim, "box").is_empty());
    assert!(!group.pick_again(0, true));
}
