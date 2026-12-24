//! Specialists, from the day each is set up to the day it comes back after a pause and a restart, on the stand-ins of `fixtures.rs`: the only thing that is ever asked is the stand-in for the agent, and
//! every call of `Rig::run` is one run of the program, so a restart is a plain second call. It is the path that a person walks, in one piece; each part of it is pinned on its own in the files beside
//! this one, and what this adds is that the parts hold together and that no step of the way asks a model that it should not.

use super::driver::Woke;
use super::fixtures::{How, Rig, T0};
use super::history::rows;
use super::limits::Held;
use super::preview::{ByItself, First};
use super::record::{Cause, Pause, Quota, TriggerId};
use crate::assistant_memory::history::{Outcome, Row, Spend, Why};
use crate::assistant_tasks::record::Access;

/// Files under `src` that have to rest for five seconds; the steps of these tests are ten seconds apart, and every one of them is a look.
const FILES: &str = r#"on file_changed "src/**/*.rs" debounce 5s"#;

/// The history of the assistant, from the files as they are now.
fn history(rig: &Rig) -> Vec<Row> {
    let book = rig.book();
    let tasks = rig.world.tasks.read();
    rows(&book, tasks.all(), &rig.world.people.read(), &rig.world.owner)
}

/// What a person is told comes first for the trigger, as the program that is running now reads it.
fn first_of(rig: &Rig, id: &TriggerId, now: i64) -> First {
    rig.run(|process| process.driver.preview(id, now)).unwrap().first
}

#[test]
fn one_specialist_is_tried_once_turned_on_for_changes_leaves_a_change_without_a_charge_and_comes_back_after_a_pause_and_restarts() {
    let rig = Rig::new("specialist");
    let id = rig.trigger_with(FILES, Access::Read, Quota { per_day: 12, at_once: 1, minutes: 30 });

    // Set up: it is shown, and nothing is asked and nothing is looked at however long it waits, for it is off.
    let seen = rig.run(|process| process.driver.preview(&id, T0)).unwrap();
    assert_eq!((seen.first, seen.charge.by_itself), (First::Trial, ByItself::Never("switched off")));
    rig.run(|process| {
        for k in 1..=6 {
            assert!(process.driver.step(T0 + 10 * k).woke.is_empty());
        }
    });
    assert_eq!((rig.agents.asked(), rig.sight.looks()), (0, 0), "no model and no look at the files while it is off");
    assert!(history(&rig).is_empty(), "and nothing is in the history");

    // Run it once by hand and look at what it did. Turning it on is a yes of its own.
    let tried = T0 + 100;
    assert_eq!(rig.run(|process| process.driver.run_now(&id, Cause::Trial, tried)).unwrap(), Woke::Started { n: 1 });
    assert_eq!(rig.agents.asked(), 1, "one model was asked, by hand");
    rig.end(&rig.task_of(&id, 1), How::Done("looked at the project"));
    rig.run(|process| process.driver.settle(tried + 1));
    assert_eq!(first_of(&rig, &id, tried + 2), First::SwitchOn, "tried as it is, and not on yet");
    rig.run(|process| process.driver.enable(&id, tried + 3)).unwrap();
    assert_eq!(first_of(&rig, &id, tried + 4), First::Running);

    rig.run(|process| {
        // Turned on for a change: the first look only notes the files, and one change that has rested is one run.
        assert!(process.driver.step(T0 + 110).woke.is_empty());
        rig.sight.files("files-1");
        assert!(process.driver.step(T0 + 120).woke.is_empty(), "seen for the first time: the rest starts now");
        assert_eq!(process.driver.step(T0 + 130).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
        assert_eq!(rig.agents.asked(), 2);

        // Changes that come while that run is going are left, without asking a model, and the hold is one line.
        rig.sight.files("files-2");
        process.driver.step(T0 + 140);
        rig.sight.files("files-3");
        process.driver.step(T0 + 150);
        assert_eq!(process.driver.step(T0 + 160).woke, vec![(id.clone(), Woke::Held(Held::AtOnce { most: 1 }))]);
        assert_eq!(rig.agents.asked(), 2, "left without a charge");
        let left: Vec<Row> = history(&rig).into_iter().filter(|row| matches!(row.outcome, Outcome::Left(_))).collect();
        assert_eq!(left.len(), 1, "one line, however many looks it covered");
        assert!(left[0].outcome == Outcome::Left(Why::Busy) && left[0].spend == Spend::NoRequest, "told as left because of a run that was not over, and as costing nothing");

        // The run ends, and what came meanwhile is one run.
        rig.end(&rig.task_of(&id, 2), How::Done("looked at the changes"));
        assert_eq!(process.driver.step(T0 + 230).woke, vec![(id.clone(), Woke::Started { n: 4 })]);
        assert_eq!(rig.agents.asked(), 3);
        rig.end(&rig.task_of(&id, 4), How::Done("looked at the changes"));
    });
    rig.run(|process| process.driver.settle(T0 + 240));

    // A pause by a person. The program restarts and it is still paused: nothing is looked at and nothing wakes.
    rig.run(|process| process.driver.pause(&id, T0 + 250)).unwrap();
    assert_eq!(first_of(&rig, &id, T0 + 260), First::Paused(Pause::Manual));
    let looks = rig.sight.looks();
    let step = rig.run(|process| process.driver.step(T0 + 300));
    assert!(step.woke.is_empty() && step.looks == 0, "{step:?}");
    assert_eq!((rig.sight.looks(), rig.agents.asked()), (looks, 3), "a pause looks at nothing and asks nothing");

    // It comes back: resumed, the program restarts. What came while it was paused is left, so the first look only notes the files; the next change that has rested is a run again.
    rig.run(|process| process.driver.resume(&id, T0 + 400)).unwrap();
    assert_eq!(first_of(&rig, &id, T0 + 410), First::Running);
    rig.sight.files("files-4");
    let woke = rig.run(|process| {
        assert!(process.driver.step(T0 + 420).woke.is_empty(), "what came while it was paused is left: this look only notes the files");
        rig.sight.files("files-5");
        assert!(process.driver.step(T0 + 430).woke.is_empty(), "seen for the first time: the rest starts now");
        process.driver.step(T0 + 440).woke
    });
    assert!(matches!(woke.as_slice(), [(who, Woke::Started { .. })] if who == &id), "{woke:?}");
    assert_eq!(rig.agents.asked(), 4, "four runs in all: the trial and three changes, and not one more");
    assert_eq!(rig.last(&id).cause, Cause::Files);
}

/// A scheduled edit starts in the Worktree that the dispatcher actually gave the agent. The result
/// is owed while the parent is closed and must survive a restart without another edit or notification.
#[test]
fn a_scheduled_edit_changes_only_its_worktree_and_delivers_the_saved_result_once_after_restart() {
    use super::door::TaskDoor;
    use super::driver::Driver;
    use super::fixtures::{Agents, parent};
    use super::limits::Caps;
    use super::make::Make;
    use crate::assistant_tasks::deliver::Ending;
    use crate::assistant_tasks::dispatch::{Dispatcher, Here};
    use crate::assistant_tasks::ports::{Failed, Notice, Parent, StartRequest, Started, Starter};
    use crate::assistant_tasks::record::Link;
    use crate::assistant_tasks::report::{End, Told};
    use crate::atomic_file::{Mode, write};
    use crate::assistants::record::{Draft, Scope, Seat};
    use std::path::Path;
    use std::sync::Mutex;

    struct Editor<'a> {
        agents: &'a Agents,
        project: &'a Path,
        color: &'static str,
    }

    impl Starter for Editor<'_> {
        fn computer(&self) -> &str {
            ""
        }

        fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
            assert_eq!(request.access, Access::Edit);
            assert!(request.first_message.contains(&format!("Set marker.txt to {}", self.color)));
            let folder = crate::os_fs::canonical(request.folder).unwrap();
            assert!(!folder.starts_with(crate::os_fs::canonical(self.project).unwrap()));
            let file = folder.join("marker.txt");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "violet");
            let started = self.agents.start(request)?;
            write(&file, self.color.as_bytes(), Mode::Usual).unwrap();
            Ok(started)
        }
    }

    struct Pair<'a>(Editor<'a>, Editor<'a>);

    impl Starter for Pair<'_> {
        fn computer(&self) -> &str {
            ""
        }

        fn start(&self, request: &StartRequest<'_>) -> Result<Started, Failed> {
            if request.first_message.contains(self.0.color) {
                self.0.start(request)
            } else {
                self.1.start(request)
            }
        }
    }

    #[derive(Default)]
    struct Inbox(Mutex<Vec<(String, Link, String)>>);

    impl Parent for Inbox {
        fn tell(&self, notice: &Notice<'_>) -> Result<String, Failed> {
            assert_eq!(notice.to, &parent(&notice.to.thread));
            self.0.lock().unwrap().push((notice.to.thread.clone(), notice.link.clone(), notice.text.to_owned()));
            Ok(notice.key.to_owned())
        }
    }

    let rig = Rig::new("scheduled-edit");
    let world = &rig.world;
    let Some(git) = crate::disk::git() else {
        println!("SKIPPED: git is not here");
        return;
    };
    let run = |args: &[&str]| {
        let mut command = std::process::Command::new(&git);
        command.current_dir(&world.root).args(args);
        let output = crate::testkit::git::hermetic(&mut command).output().unwrap();
        assert!(output.status.success(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    let original = world.root.join("marker.txt");
    write(&original, b"violet", Mode::Usual).unwrap();
    run(&["init", "-q", "-b", "main"]);
    run(&["add", "marker.txt"]);
    run(&["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit", "-q", "-m", "Seed the project"]);

    let other = world.people.create(Draft {
        name: "Painter".into(),
        role: "updates samples".into(),
        scope: Scope::Personal,
        host: String::new(),
        talks: Seat { agent: "claude".into(), model: None },
        works: Some(Seat { agent: "codex".into(), model: Some("gpt-test".into()) }),
        allowed: vec![crate::assistants::boundary::grant("", &world.root, 1).unwrap()],
    }).unwrap();
    let cases = [(&world.owner, "parent-1", "indigo"), (&other, "parent-2", "teal")];
    let inbox = Inbox::default();
    let dispatcher = |run| Dispatcher::new(&world.tasks, &world.people, &rig.agents, &rig.agents, run).reporting_to(&inbox);
    let ids = cases.map(|(owner, thread, color)| {
        let ask = Make {
            assistant: owner.clone(),
            folder: world.root.clone(),
            name: "Change the marker".into(),
            when: "every 1h".into(),
            tz: Some("+03:00".into()),
            brief: format!("Set marker.txt to {color}"),
            access: Access::Edit,
            source: parent(thread),
            quota: Quota::default(),
        };
        let id = world.triggers.make(&world.people, &world.tasks, ask, T0).unwrap();
        rig.run(|process| rig.arm(process, &id, T0));
        assert_eq!(dispatcher("trial").deliver_owed().unwrap().delivered, [rig.task_of(&id, 1)]);
        assert_eq!(inbox.0.lock().unwrap().last().unwrap().0, thread);
        id
    });
    let due = T0 + 3600;
    let results = {
        let editor = |color: &'static str| Editor { agents: &rig.agents, project: &world.root, color };
        let pair = Pair(editor("indigo"), editor("teal"));
        let dispatch = Dispatcher::new(&world.tasks, &world.people, &pair, &rig.agents, "timer").granting(&rig.grants).metered(&rig.budget);
        let here = Here { facts: world.facts(), account: &rig.account, config: &rig.config };
        let door = TaskDoor { dispatcher: &dispatch, here };
        let driver = Driver::new(&world.triggers, &world.tasks, &door, &rig.sight, &rig.costs, Caps::default());
        assert!(driver.step(due - 1).woke.is_empty());
        let woke = driver.step(due).woke;
        assert_eq!(woke.len(), 2);
        // Finish the second assistant first. Both work from the same commit, in different folders.
        [1, 0].map(|i| {
            let id = &ids[i];
            assert!(woke.contains(&(id.clone(), Woke::Started { n: 2 })));
            assert_eq!(rig.receipt(id, 2).cause, Cause::Time { due });
            let task = rig.task_of(id, 2);
            let op = rig.task(&task);
            assert_eq!(&op.owner, cases[i].0);
            let file = Path::new(&op.place.unwrap().cwd).join("marker.txt");
            let text = std::fs::read_to_string(&file).unwrap();
            assert_eq!(text, cases[i].2);
            assert_eq!(std::fs::read_to_string(&original).unwrap(), "violet");
            let trial = rig.task(&rig.task_of(id, 1));
            assert_eq!(std::fs::read_to_string(Path::new(&trial.place.unwrap().cwd).join("marker.txt")).unwrap(), "violet");
            let result = format!("marker.txt contains {text}");
            let link = Link { host: op.host, agent: op.executor.agent, thread: op.child.unwrap().native };
            let done = dispatch.finished(&link, &End { how: Ending::Done, words: &result }).unwrap();
            assert!(done.fresh && matches!(done.told, Told::Waiting { .. }));
            (i, task, link, file, result)
        })
    };
    assert_ne!(results[0].3, results[1].3);
    let again = dispatcher("reopened");
    again.restore().unwrap();
    let delivered = again.deliver_owed().unwrap().delivered;
    assert_eq!(delivered.len(), 2);
    for (_, task, link, _, _) in &results {
        assert!(delivered.contains(task));
        let duplicate = again.finished(link, &End { how: Ending::Done, words: "late duplicate" }).unwrap();
        assert!(!duplicate.fresh && matches!(duplicate.told, Told::Already { .. }));
    }
    assert!(dispatcher("reopened-again").deliver_owed().unwrap().delivered.is_empty());
    for now in [due, due + 1] {
        assert!(rig.run(|process| process.driver.step(now)).woke.is_empty());
    }
    assert_eq!(rig.agents.asked(), 4);
    assert_eq!(world.tasks.read().all().len(), 4);
    let received = inbox.0.lock().unwrap();
    assert_eq!(received.len(), 4, "one trial and one scheduled result per assistant");
    for (i, _, link, file, result) in results {
        let (owner, thread, color) = cases[i];
        assert!(received[2..].contains(&(thread.to_string(), link.clone(), result.clone())));
        let rows = rows(&rig.book(), world.tasks.read().all(), &world.people.read(), owner);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].outcome, Outcome::Finished);
        assert_eq!(rows[0].because, result);
        assert_eq!(rows[0].source.as_ref().unwrap().thread, link.thread);
        assert_eq!(std::fs::read_to_string(file).unwrap(), color);
    }
    assert_eq!(std::fs::read_to_string(original).unwrap(), "violet");
}
