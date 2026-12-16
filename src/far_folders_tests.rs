//! What a window gets from a Computer whose folders answer slowly or not at all (`testkit::far_computer`). Asked all at once (`Far::ask_all`) nothing comes back before the last folder has
//! answered, or before the patience is out for the one that never does; asked one by one (`Far::send`) each answer comes as it is made. The window of a Computer asks about the folders of
//! its panes the second way (`workspace::project_follow`): this is what the two ways give, as facts and as the time to the first branch.

use super::*;
use crate::testkit::far_computer::{FolderComputer, HOME, Say, When};
use crate::testkit::slack_for;
use std::sync::mpsc;

const FAST: &str = "/srv/fast";
const SLOW: &str = "/srv/slow";

fn project_of(dir: &str) -> Question {
    Question::Project { dir: dir.to_string() }
}

/// A fast folder and a slow one, each in a project of its own.
fn two_folders(slow: When) -> FolderComputer {
    FolderComputer::new()
        .folder(FAST, Say::project("/srv/fast", "main"), When::AtOnce)
        .folder(SLOW, Say::project("/srv/slow", "dev"), slow)
}

#[test]
fn a_folder_of_the_stand_in_computer_says_what_it_was_given_when_it_was_given_to_say_it() {
    let computer = FolderComputer::new()
        .folder(FAST, Say::project("/srv/fast", "main"), When::AtOnce)
        .folder("/srv/broken", Say::fails("the disk does not answer"), When::AtOnce)
        .folder(SLOW, Say::project("/srv/slow", "dev"), When::Held);
    let far = computer.far();
    let told = far.ask(project_of(FAST)).expect("a folder that says it answers");
    assert_eq!((told.root.as_deref(), told.branch.as_deref(), told.home.as_deref()), (Some("/srv/fast"), Some("main"), Some(HOME)));
    assert_eq!(far.ask(project_of("/srv/broken")).unwrap_err(), "the disk does not answer");
    let nowhere = far.ask(project_of("/srv/elsewhere")).expect("a folder in no project answers too");
    assert_eq!((nowhere.root, nowhere.branch), (None, None));
    // A held folder says nothing until it is let go of, and then says it.
    let (tell, told) = mpsc::channel();
    far.send(project_of(SLOW), move |answer| {
        let _ = tell.send(answer);
    });
    assert!(told.recv_timeout(Duration::from_millis(150)).is_err(), "a held folder answered");
    computer.release(SLOW);
    let answer = told.recv_timeout(slack_for(Duration::from_secs(10))).expect("a folder that is let go of answers");
    assert_eq!(answer.unwrap().branch.as_deref(), Some("dev"));
    assert_eq!(computer.asked(), [FAST, "/srv/broken", "/srv/elsewhere", SLOW]);
}

#[test]
fn asked_all_at_once_nothing_comes_back_while_one_folder_is_still_out() {
    let computer = two_folders(When::Held);
    let far = computer.far();
    let (done, back) = mpsc::channel();
    let asking = far.clone();
    std::thread::spawn(move || {
        let _ = done.send(asking.ask_all(vec![project_of(FAST), project_of(SLOW)]));
    });
    // The fast folder's answer is in the window's hands, and the call has nothing to give: the slow folder is out.
    computer.wait_answered(FAST);
    assert!(back.recv_timeout(Duration::from_millis(200)).is_err(), "ask_all gave its answers while a folder was out");
    computer.release(SLOW);
    let answers = back.recv_timeout(slack_for(Duration::from_secs(10))).expect("ask_all gives its answers when the last folder has answered");
    let branches: Vec<_> = answers.iter().map(|answer| answer.as_ref().ok().and_then(|told| told.branch.clone())).collect();
    assert_eq!(branches, [Some("main".to_string()), Some("dev".to_string())], "in the order of the questions");
}

#[test]
fn asked_one_by_one_the_fast_folder_is_told_while_the_slow_one_is_still_out() {
    let computer = two_folders(When::Held);
    let far = computer.far();
    let (tell, told) = mpsc::channel();
    for dir in [FAST, SLOW] {
        let tell = tell.clone();
        far.send(project_of(dir), move |answer| {
            let _ = tell.send((dir, answer));
        });
    }
    let (first, answer) = told.recv_timeout(slack_for(Duration::from_secs(10))).expect("the fast folder answers");
    assert_eq!(first, FAST);
    assert_eq!(answer.unwrap().branch.as_deref(), Some("main"));
    // The slow folder is held, so it cannot have answered: nothing else waits for it.
    assert!(told.try_recv().is_err(), "the held folder answered");
    computer.release(SLOW);
    let (second, answer) = told.recv_timeout(slack_for(Duration::from_secs(10))).expect("then the slow folder");
    assert_eq!(second, SLOW);
    assert_eq!(answer.unwrap().branch.as_deref(), Some("dev"));
}

/// How long the window waits for its first branch of two folders, the slow one among them: asked all at once (until `ask_all` gives its answers) and one by
/// one (until the first answer comes, which must be the fast folder's).
fn time_to_the_first_branch(far: &Arc<Far>) -> (Duration, Duration) {
    // The connection is made before anything is timed, so that making it is not what is measured.
    far.ask(project_of(FAST)).expect("the fast folder answers");
    let began = Instant::now();
    let _ = far.ask_all(vec![project_of(FAST), project_of(SLOW)]);
    let all_at_once = began.elapsed();
    let began = Instant::now();
    let (tell, told) = mpsc::channel();
    for dir in [FAST, SLOW] {
        let tell = tell.clone();
        far.send(project_of(dir), move |answer| {
            let _ = tell.send((dir, answer.is_ok()));
        });
    }
    let first = told.recv_timeout(slack_for(Duration::from_secs(10))).expect("an answer comes");
    let one_by_one = began.elapsed();
    assert_eq!(first, (FAST, true), "the first answer is the fast folder's");
    (all_at_once, one_by_one)
}

#[test]
fn the_first_branch_takes_the_time_of_its_own_folder_asked_one_by_one_and_that_of_the_slowest_asked_all_at_once() {
    let pause = slack_for(Duration::from_millis(600));
    let computer = two_folders(When::After(pause));
    let (all_at_once, one_by_one) = time_to_the_first_branch(&computer.far());
    eprintln!("first branch, one folder takes {pause:?}: all at once {all_at_once:?}, one by one {one_by_one:?}");
    assert!(all_at_once >= pause, "ask_all cannot give anything before the slow folder has answered: {all_at_once:?}");
    assert!(one_by_one < pause, "the fast folder's answer waited for the slow one: {one_by_one:?}");
}

#[test]
fn a_folder_that_never_answers_holds_back_every_branch_for_the_whole_patience_when_asked_all_at_once() {
    let patience = slack_for(Duration::from_millis(900));
    let computer = two_folders(When::Held);
    let (all_at_once, one_by_one) = time_to_the_first_branch(&computer.far_within(patience));
    eprintln!("first branch, one folder never answers (patience {patience:?}): all at once {all_at_once:?}, one by one {one_by_one:?}");
    assert!(all_at_once >= patience, "ask_all gave up on the folder before its patience was out: {all_at_once:?}");
    assert!(one_by_one < patience, "the fast folder's answer waited for the one that never answers: {one_by_one:?}");
}
