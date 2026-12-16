//! The questions that the window of a Computer keeps out about the folders of its panes: what is asked and what waits, what an answer counts for, and what a Computer that is slow,
//! failing or not there does to the rest. The first tests hold the ledger alone; the others run it against a Computer in this process (`testkit::far_computer`) as `far_arrived` does,
//! without a window.

use super::*;
use crate::projects::Found;
use crate::testkit::far_computer::{FolderComputer, Say, When};
use crate::testkit::slack_for;
use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const FAST: &str = "/srv/fast";
const SLOW: &str = "/srv/slow";

fn strings<const N: usize>(items: [&str; N]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

fn arrived(dir: &str, request: u64) -> Arrived<()> {
    Arrived { dir: dir.to_string(), request, answer: Ok(()) }
}

fn dirs_of(ask: &[(String, u64)]) -> Vec<&str> {
    ask.iter().map(|(dir, _)| dir.as_str()).collect()
}

fn number_of(ask: &[(String, u64)], dir: &str) -> u64 {
    ask.iter().find(|(asked, _)| asked == dir).map(|(_, number)| *number).unwrap_or_else(|| panic!("{dir} was not asked: {ask:?}"))
}

fn branch_of(taken: &Taken<Told>) -> Option<&str> {
    match taken {
        Taken::Said(told) => told.branch.as_deref(),
        _ => None,
    }
}

#[test]
fn each_folder_is_asked_once_however_many_panes_are_in_it() {
    let wanted = distinct(["/a", "/b", "/a", "/c", "/b"].map(String::from));
    assert_eq!(wanted, ["/a", "/b", "/c"], "in the order of the first pane of each");
    let mut asks = FarAsks::default();
    let plan = asks.look(None, &wanted, MOST_OUT);
    assert_eq!(dirs_of(&plan.ask), ["/a", "/b", "/c"]);
    assert!(!plan.busy);
}

#[test]
fn the_folder_in_front_is_asked_first_and_a_folder_with_a_question_out_is_not_asked_again() {
    let wanted = strings(["/a", "/b", "/c"]);
    let mut asks = FarAsks::default();
    let first = asks.look(Some("/c"), &wanted, MOST_OUT);
    assert_eq!(dirs_of(&first.ask), ["/c", "/a", "/b"]);
    // A look that comes while every question is out asks nothing, and says that it left folders alone.
    let again = asks.look(Some("/c"), &wanted, MOST_OUT);
    assert!(again.ask.is_empty() && again.busy, "{again:?}");
    // One of them answers: the next look asks that folder, and only that one.
    assert_eq!(asks.take_in(arrived("/b", number_of(&first.ask, "/b"))), Taken::Said(()));
    let next = asks.look(None, &wanted, MOST_OUT);
    assert_eq!(dirs_of(&next.ask), ["/b"]);
    assert!(next.busy);
}

#[test]
fn no_more_questions_are_out_than_the_most_and_the_rest_are_asked_as_answers_make_room() {
    let wanted: Vec<String> = (0..5).map(|n| format!("/f{n}")).collect();
    let mut asks = FarAsks::default();
    let first = asks.look(None, &wanted, 2);
    assert_eq!(dirs_of(&first.ask), ["/f0", "/f1"]);
    assert!(asks.waiting());
    assert!(asks.top_up(2).is_empty(), "there is no room until an answer is in");
    let mut asked = vec!["/f0".to_string(), "/f1".to_string()];
    let mut out = first.ask;
    while !out.is_empty() {
        let (dir, request) = out.remove(0);
        assert_eq!(asks.take_in(arrived(&dir, request)), Taken::Said(()));
        let more = asks.top_up(2);
        assert!(more.len() <= 1, "an answer makes room for one question: {more:?}");
        asked.extend(more.iter().map(|(dir, _)| dir.clone()));
        out.extend(more);
    }
    assert_eq!(asked, wanted, "every folder was asked once, in order");
    assert!(!asks.waiting());
}

#[test]
fn a_folder_that_has_not_been_asked_is_asked_before_one_that_was_asked_a_moment_ago() {
    let wanted = strings(["/a", "/b", "/c", "/d"]);
    let mut asks = FarAsks::default();
    let first = asks.look(None, &wanted, 2);
    assert_eq!(dirs_of(&first.ask), ["/a", "/b"]);
    assert_eq!(asks.take_in(arrived("/a", number_of(&first.ask, "/a"))), Taken::Said(()));
    assert_eq!(dirs_of(&asks.top_up(2)), ["/c"], "/d still waits for room");
    // A new look comes before /d was asked: /a answered, /b and /c are out.
    let look = asks.look(None, &wanted, 2);
    assert!(look.ask.is_empty() && look.busy, "{look:?}");
    assert_eq!(asks.take_in(arrived("/b", number_of(&first.ask, "/b"))), Taken::Said(()));
    assert_eq!(dirs_of(&asks.top_up(2)), ["/d"], "/d has waited longest: /a was asked a moment ago");
}

#[test]
fn an_answer_counts_once_and_only_for_the_question_that_is_waited_for() {
    let mut asks = FarAsks::default();
    let plan = asks.look(None, &strings(["/a"]), MOST_OUT);
    let request = number_of(&plan.ask, "/a");
    assert_eq!(asks.take_in(arrived("/z", 1)), Taken::Late, "a folder that was not asked");
    assert_eq!(asks.take_in(arrived("/a", request + 1)), Taken::Late, "another question's number");
    assert!(asks.waiting(), "an answer that is late ends nothing");
    assert_eq!(asks.take_in(arrived("/a", request)), Taken::Said(()));
    assert_eq!(asks.take_in(arrived("/a", request)), Taken::Late, "not a second time");
    assert!(!asks.waiting());
}

#[test]
fn what_was_let_go_of_says_nothing_even_when_the_folder_is_asked_again() {
    let mut asks = FarAsks::default();
    let first = number_of(&asks.look(None, &strings(["/a"]), MOST_OUT).ask, "/a");
    asks.forget_all();
    assert!(!asks.waiting());
    let second = number_of(&asks.look(None, &strings(["/a"]), MOST_OUT).ask, "/a");
    assert!(second > first, "a number is never used twice: {first} then {second}");
    assert_eq!(asks.take_in(arrived("/a", first)), Taken::Late);
    assert!(asks.waiting(), "the question of the second look is still out");
    assert_eq!(asks.take_in(arrived("/a", second)), Taken::Said(()));
}

#[test]
fn a_question_that_ended_with_no_answer_is_over_and_its_folder_is_asked_again_at_the_next_look() {
    let wanted = strings(["/a"]);
    let mut asks = FarAsks::default();
    let request = number_of(&asks.look(None, &wanted, MOST_OUT).ask, "/a");
    let none = Arrived { dir: "/a".to_string(), request, answer: Err::<(), _>("devbox did not answer".to_string()) };
    assert_eq!(asks.take_in(none), Taken::Failed);
    assert!(!asks.waiting());
    assert_eq!(dirs_of(&asks.look(None, &wanted, MOST_OUT).ask), ["/a"]);
}

#[test]
fn an_answer_is_for_the_panes_that_are_in_the_folder_now() {
    let panes = vec![
        (1, false, Some("/a".to_string())),
        // Moved on since the question was asked: it is in another project than the one that was asked about.
        (2, false, Some("/b".to_string())),
        // Ended: it keeps what it had.
        (3, true, Some("/a".to_string())),
        (4, false, None),
        (5, false, Some("/a".to_string())),
    ];
    assert_eq!(panes_in("/a", panes), [1, 5]);
}

#[test]
fn an_answer_is_read_as_the_project_it_names_with_its_home_and_none_when_it_names_none() {
    let told = Told { root: Some("/srv/app".into()), branch: Some("main".into()), home: Some("/home/dev".into()), ..Told::default() };
    let said = super::super::settled(told);
    assert_eq!(said.project, Some(Found::new(PathBuf::from("/srv/app"), Some("main".to_string()))));
    assert_eq!(said.home.as_deref(), Some("/home/dev"));
    let copy = Told { root: Some("/srv/app".into()), branch: Some("dev".into()), project_copy: Some("/srv/app-worktrees/dev".into()), ..Told::default() };
    let said = super::super::settled(copy);
    assert_eq!(said.project, Some(Found::with_copy(PathBuf::from("/srv/app"), Some("dev".to_string()), Some(PathBuf::from("/srv/app-worktrees/dev")))));
    let nowhere = Told { home: Some("/home/dev".into()), ..Told::default() };
    assert_eq!(super::super::settled(nowhere).project, None, "a folder in no project");
}

/// The window's side of a look, without a window: the ledger, the connection to a Computer, and the channel that the answers come into, taken in as `far_arrived` takes them.
struct Pass {
    far: Arc<Far>,
    asks: FarAsks,
    tell: mpsc::Sender<Arrived<Told>>,
    told: mpsc::Receiver<Arrived<Told>>,
}

impl Pass {
    fn new(far: Arc<Far>) -> Pass {
        let (tell, told) = mpsc::channel();
        Pass { far, asks: FarAsks::default(), tell, told }
    }

    fn send(&self, ask: Vec<(String, u64)>) {
        let tell = self.tell.clone();
        ask_folders(&self.far, ask, move |arrived| {
            let _ = tell.send(arrived);
        });
    }

    /// A look at these folders, and the questions of it sent.
    fn look(&mut self, front: Option<&str>, wanted: &[&str]) -> Plan {
        let wanted: Vec<String> = wanted.iter().map(|dir| dir.to_string()).collect();
        let plan = self.asks.look(front, &wanted, MOST_OUT);
        self.send(plan.ask.clone());
        plan
    }

    /// The next answer that comes, taken in; then what waited for room is asked.
    fn next(&mut self) -> (String, Taken<Told>) {
        let arrived = self.told.recv_timeout(slack_for(Duration::from_secs(10))).expect("an answer comes");
        let dir = arrived.dir.clone();
        let taken = self.asks.take_in(arrived);
        let more = self.asks.top_up(MOST_OUT);
        self.send(more);
        (dir, taken)
    }
}

#[test]
fn the_fast_folder_is_ready_while_the_slow_folder_is_still_out_and_the_window_is_waiting_for_it() {
    let computer = FolderComputer::new()
        .folder(FAST, Say::project(FAST, "main"), When::AtOnce)
        .folder(SLOW, Say::project(SLOW, "dev"), When::Held);
    let mut pass = Pass::new(computer.far());
    // The slow folder is asked first: its place in the order does not help the fast one.
    pass.look(None, &[SLOW, FAST]);
    let (dir, taken) = pass.next();
    assert_eq!((dir.as_str(), branch_of(&taken)), (FAST, Some("main")));
    assert!(pass.asks.waiting(), "the window is still waiting for a folder: the panes in the slow one keep what they had");
    // A look that comes now asks the fast folder again and leaves the slow one, which has its question out.
    let plan = pass.look(None, &[SLOW, FAST]);
    assert_eq!(dirs_of(&plan.ask), [FAST]);
    assert!(plan.busy);
    assert_eq!(pass.next().0, FAST);
    computer.release(SLOW);
    let (dir, taken) = pass.next();
    assert_eq!((dir.as_str(), branch_of(&taken)), (SLOW, Some("dev")));
    assert!(!pass.asks.waiting(), "every question is over");
    assert_eq!(computer.times_asked(SLOW), 1, "the slow folder was asked once, however many looks there were");
}

#[test]
fn the_first_branch_is_ready_when_its_own_folder_has_answered_and_the_slow_one_is_not_waited_for() {
    let pause = slack_for(Duration::from_millis(600));
    let computer = FolderComputer::new()
        .folder(FAST, Say::project(FAST, "main"), When::AtOnce)
        .folder(SLOW, Say::project(SLOW, "dev"), When::After(pause));
    let far = computer.far();
    // The connection is made before anything is timed.
    far.ask(Question::Project { dir: FAST.to_string() }).expect("the fast folder answers");
    let mut pass = Pass::new(far);
    let began = Instant::now();
    pass.look(None, &[SLOW, FAST]);
    let (first, _) = pass.next();
    let first_at = began.elapsed();
    let (last, _) = pass.next();
    let last_at = began.elapsed();
    eprintln!("first branch, one folder takes {pause:?}: one by one {first_at:?}; the last branch {last_at:?} (all at once gave the first at that time)");
    assert_eq!((first.as_str(), last.as_str()), (FAST, SLOW));
    assert!(first_at < pause, "the fast folder's branch waited for the slow one: {first_at:?}");
    assert!(last_at >= pause, "the slow folder answered before its pause was out: {last_at:?}");
}

#[test]
fn a_folder_that_fails_does_not_spoil_the_others_and_is_asked_again_alone_while_a_held_one_is_not() {
    const A: &str = "/srv/a";
    const B: &str = "/srv/b";
    const C: &str = "/srv/c";
    let computer = FolderComputer::new()
        .folder(A, Say::fails("the disk does not answer"), When::AtOnce)
        .folder(B, Say::project(B, "main"), When::AtOnce)
        .folder(C, Say::project(C, "dev"), When::Held);
    let mut pass = Pass::new(computer.far());
    pass.look(None, &[A, B, C]);
    let mut taken = vec![pass.next(), pass.next()];
    taken.sort_by(|one, other| one.0.cmp(&other.0));
    assert_eq!(taken[0], (A.to_string(), Taken::Failed), "the folder that failed ended with no answer");
    assert_eq!((taken[1].0.as_str(), branch_of(&taken[1].1)), (B, Some("main")), "and the one beside it was told");
    assert!(pass.asks.waiting(), "the held folder is still out");
    // The disk is mended. The next look asks A again, and B (a look asks every folder), and not C, which has its question out.
    computer.answer_with(A, Say::project(A, "fixed"));
    let plan = pass.look(None, &[A, B, C]);
    assert_eq!(dirs_of(&plan.ask), [A, B]);
    assert!(plan.busy);
    let mut taken = vec![pass.next(), pass.next()];
    taken.sort_by(|one, other| one.0.cmp(&other.0));
    assert_eq!((taken[0].0.as_str(), branch_of(&taken[0].1)), (A, Some("fixed")));
    assert_eq!((taken[1].0.as_str(), branch_of(&taken[1].1)), (B, Some("main")));
    assert_eq!((computer.times_asked(A), computer.times_asked(B), computer.times_asked(C)), (2, 2, 1));
    assert!(pass.asks.waiting());
    computer.release(C);
    let (dir, taken) = pass.next();
    assert_eq!((dir.as_str(), branch_of(&taken)), (C, Some("dev")));
    assert!(!pass.asks.waiting());
}

#[test]
fn an_answer_that_comes_after_the_questions_were_let_go_of_is_nobodys() {
    let computer = FolderComputer::new().folder(SLOW, Say::project(SLOW, "dev"), When::Held);
    let mut pass = Pass::new(computer.far());
    pass.look(None, &[SLOW]);
    // The Computer was changed in Settings, or nothing listens any more: what is out is let go of, and the folder is asked again.
    pass.asks.forget_all();
    pass.look(None, &[SLOW]);
    computer.wait_asked(2);
    computer.release(SLOW);
    let mut taken = vec![pass.next().1, pass.next().1];
    taken.sort_by_key(|taken| matches!(taken, Taken::Said(_)));
    assert_eq!(taken[0], Taken::Late, "the answer of the question that was let go of");
    assert_eq!(branch_of(&taken[1]), Some("dev"), "the answer of the question that is waited for");
    assert!(!pass.asks.waiting());
}

#[test]
fn a_computer_that_cannot_be_reached_ends_every_question_and_the_window_stops_waiting() {
    let far = Far::over("devbox".to_string(), Duration::from_millis(50), Arc::new(|| Err(std::io::Error::other("no route to devbox"))));
    let mut pass = Pass::new(far);
    pass.look(None, &["/srv/a", "/srv/b", "/srv/c"]);
    for _ in 0..3 {
        assert_eq!(pass.next().1, Taken::Failed);
    }
    assert!(!pass.asks.waiting(), "no folder is left waiting for a Computer that is not there");
}

#[test]
fn a_look_of_many_folders_never_has_more_than_the_most_out_and_every_folder_is_asked_once() {
    let dirs: Vec<String> = (0..MOST_OUT * 2 + 3).map(|n| format!("/srv/f{n}")).collect();
    let mut computer = FolderComputer::new();
    for dir in &dirs {
        computer = computer.folder(dir, Say::project(dir, "main"), When::Held);
    }
    let mut pass = Pass::new(computer.far());
    let wanted: Vec<&str> = dirs.iter().map(String::as_str).collect();
    let plan = pass.look(None, &wanted);
    assert_eq!(plan.ask.len(), MOST_OUT, "only so many are asked at once");
    computer.wait_asked(MOST_OUT);
    assert_eq!(computer.most_out(), MOST_OUT);
    for dir in &dirs {
        computer.release(dir);
    }
    for _ in &dirs {
        assert!(matches!(pass.next().1, Taken::Said(_)));
    }
    assert!(!pass.asks.waiting(), "every question is over");
    assert_eq!(computer.most_out(), MOST_OUT, "never more than the most were out at one moment");
    assert!(dirs.iter().all(|dir| computer.times_asked(dir) == 1), "each folder was asked once: {:?}", computer.asked());
}
