//! Independent work at one time: every task has a Thread, a key and, where it changes files, a Worktree of its own, and what happens to one of them (it ends, is stopped, is refused) is a thing
//! that happens to that one.

use super::Fault;
use super::dispatch::Dispatched;
use super::fakes::{FakeAgents, Rig, Standing, commit_repo, trees_of};
use super::fixtures::{claimed, edits, empty_book};
use super::id::OperationId;
use super::limits::Limit;
use super::phase::Phase;
use super::record::Place;
use super::refusal::Refused;
use super::steer::Actor;
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

#[test]
fn four_tasks_started_at_one_moment_each_get_a_thread_and_a_key_of_their_own() {
    let rig = Rig::with("parallel", FakeAgents::new().slow(Duration::from_millis(25)));
    let ids: Vec<OperationId> = (1..=4).map(|n| rig.waiting(&format!("press-{n}"))).collect();
    let answers: Vec<Dispatched> = std::thread::scope(|scope| {
        let runs: Vec<_> = ids.iter().map(|id| scope.spawn(|| rig.dispatcher("run-a").dispatch(id, &rig.here()).unwrap())).collect();
        runs.into_iter().map(|run| run.join().unwrap()).collect()
    });
    let natives: HashSet<String> = answers
        .iter()
        .map(|answer| match answer {
            Dispatched::Started { native, .. } => native.clone(),
            other => panic!("every task is started now: {other:?}"),
        })
        .collect();
    assert_eq!((natives.len(), rig.agents.sessions()), (4, 4));
    let seen = rig.agents.seen();
    assert_eq!(seen.iter().map(|one| one.key.clone()).collect::<HashSet<_>>().len(), 4);
    for id in &ids {
        let task = rig.op(id);
        assert_eq!((task.phase, task.attempt), (Phase::Running, 1));
        assert!(seen.iter().any(|one| &one.id == id && one.key == id.key(1)), "each start was made under the key of its own task");
        let thread = task.child.as_ref().map(|child| child.native.clone()).unwrap();
        assert_eq!(rig.agents.native_of(&id.key(1)), Some(thread));
    }
}

#[test]
fn a_task_over_the_cap_of_its_thread_is_refused_and_the_four_that_run_are_not_touched() {
    let rig = Rig::new("parallel-cap");
    let four: Vec<(OperationId, String)> = (1..=4).map(|n| rig.running(&format!("press-{n}"))).collect();
    let fifth = rig.waiting("press-5");

    let refused = rig.dispatcher("run-a").dispatch(&fifth, &rig.here()).unwrap_err();
    assert_eq!(refused, Refused::Fault(Fault::Limit(Limit::PerThread { most: 4 })));
    let task = rig.op(&fifth);
    assert_eq!((task.phase, task.attempt, task.start.is_none()), (Phase::Waiting, 0, true), "nothing was claimed for it");
    assert_eq!(rig.agents.sessions(), 4);
    for (id, native) in &four {
        assert_eq!(rig.op(id).phase, Phase::Running);
        assert_eq!(rig.agents.standing(native), Some(Standing::Live));
    }

    // Room is made by stopping one, and only then does the fifth start.
    rig.dispatcher("run-a").stop(&four[0].0, Actor::Person).unwrap();
    assert!(matches!(rig.dispatcher("run-a").dispatch(&fifth, &rig.here()).unwrap(), Dispatched::Started { .. }));
    assert_eq!(rig.agents.sessions(), 5);
    assert_eq!(rig.op(&four[1].0).phase, Phase::Running);
}

#[test]
fn tasks_that_change_files_each_work_in_a_worktree_of_their_own_and_a_stop_leaves_the_other_alone() {
    let rig = Rig::new("parallel-trees");
    if !commit_repo(&rig.world.root) {
        println!("SKIPPED: git is not here");
        return;
    }
    // The same title twice: the Worktrees are told apart by more than what the tasks are called.
    let first = rig.waiting_as(&edits(&rig.world, "press-1"));
    let second = rig.waiting_as(&edits(&rig.world, "press-2"));
    for id in [&first, &second] {
        rig.dispatcher("run-a").dispatch(id, &rig.here()).unwrap();
    }
    let (one, two) = (rig.op(&first).place.expect("a Worktree"), rig.op(&second).place.expect("a Worktree"));
    assert!(one.path != two.path && one.name != two.name && one.branch != two.branch, "{one:?} and {two:?}");
    let seen = rig.agents.seen();
    assert_eq!((seen[0].folder.as_path(), seen[1].folder.as_path()), (Path::new(&one.cwd), Path::new(&two.cwd)));
    assert_eq!(trees_of(&rig.world.root), 3);

    std::fs::write(Path::new(&one.cwd).join("only-in-one.txt"), "one\n").unwrap();
    assert!(!Path::new(&two.cwd).join("only-in-one.txt").exists());

    rig.dispatcher("run-a").stop(&first, Actor::Person).unwrap();
    assert_eq!(rig.op(&second).phase, Phase::Running);
    assert!(Path::new(&one.cwd).join("only-in-one.txt").exists() && Path::new(&two.cwd).is_dir());
    assert_eq!(trees_of(&rig.world.root), 3, "a stop removes no Worktree");
}

#[test]
fn a_worktree_that_a_task_is_working_in_is_not_given_to_another_task() {
    let mut book = empty_book();
    let first = claimed(&mut book, "press-1", "run-a");
    let second = claimed(&mut book, "press-2", "run-a");
    let place = Place {
        name: "check-the-parser".into(),
        branch: "cursio/check-the-parser".into(),
        path: "/trees/check-the-parser".into(),
        cwd: "/trees/check-the-parser".into(),
        from: "main".into(),
        commit: "0123456".into(),
    };
    book.placed(&first, place.clone(), 20).unwrap();
    book.placed(&first, place.clone(), 21).unwrap();
    assert_eq!(book.placed(&second, place.clone(), 22).unwrap_err(), Fault::PlaceTaken);
    assert!(book.get(&second).unwrap().place.is_none());

    // The name of a Worktree that nobody works in any more may be made again: it is a new tree.
    let at = book.slot(&first).unwrap();
    book.go(at, Phase::Ended, "ended", 23).unwrap();
    book.placed(&second, place, 24).unwrap();
}
