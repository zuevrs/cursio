//! Writing a task down: what is kept, what makes two presses one task, and what the assistant's own rules refuse. Real folders in a scratch place, stand-in facts of the agents, no agent started.

use super::fixtures::{ACCOUNT, Case, case, inside, parent, propose, propose_with, world};
use super::limits::{Limit, Limits};
use super::phase::Phase;
use super::propose::{MOST_PACKET, Proposal};
use super::record::{Access, Origin};
use super::refusal::Refused;
use super::store::Tasks;
use super::{Fault, file};
use crate::assistants::agent::{Facts, Part, Why};
use crate::assistants::binding::Identity;
use crate::assistants::boundary::{self, Denied};
use crate::assistants::id::AssistantId;
use crate::assistants::permit::Refused as Barred;
use crate::assistants::record::{Draft, Scope, Seat};

fn real(path: &std::path::Path) -> std::path::PathBuf {
    crate::os_fs::canonical(path).unwrap()
}

#[test]
fn a_task_is_written_down_with_everything_that_is_shown_for_a_yes_and_is_there_after_a_restart() {
    let world = world("written");
    let one = case(&world, "press-1");
    let made = propose(&world, &one).unwrap();
    assert!(made.fresh);

    // A new handle on the file is what a restart is.
    let book = Tasks::at(world.tasks_file.clone()).read();
    assert_eq!(*book.found(), file::Found::Read);
    assert_eq!(book.revision(), 1);
    let task = book.get(&made.id).unwrap();
    let project = world.read_people().get(&world.owner).unwrap().allowed[0].project.clone();
    assert_eq!((task.phase, task.attempt, task.depth), (Phase::Proposed, 0, 1));
    assert_eq!((&task.owner, &task.project, task.folder.as_str()), (&world.owner, &project, real(&world.root).to_str().unwrap()));
    assert_eq!((task.executor.agent.as_str(), task.executor.model.as_deref()), ("codex", Some("gpt-test")), "the agent that does the work is the assistant's working part, with its model");
    assert_eq!((task.host.as_str(), task.account.as_str(), task.access), ("", ACCOUNT, Access::Read));
    assert_eq!((task.title.as_str(), task.packet.text.as_deref()), ("Check the parser", Some(one.packet.as_str())));
    assert_eq!((task.caller.thread.as_str(), task.caller.agent.as_str(), &task.origin), ("parent-1", "claude", &Origin::OnDemand));
    assert_eq!(task.press, "press-1");
    assert_eq!(task.digest, task.basis().digest());
    assert!(task.start.is_none() && task.child.is_none() && task.grant.is_none(), "nothing was started and nobody said yes");
}

#[test]
fn the_same_press_twice_is_one_task_and_the_second_writes_nothing() {
    let world = world("press");
    let one = case(&world, "press-1");
    let first = propose(&world, &one).unwrap();
    let again = propose(&world, &one).unwrap();
    assert_eq!((again.id.clone(), again.fresh), (first.id.clone(), false));
    let book = world.tasks.read();
    assert_eq!((book.all().len(), book.revision()), (1, 1), "the file was written once");
    let other = propose(&world, &case(&world, "press-2")).unwrap();
    assert!(other.fresh && other.id != first.id);
    assert_eq!(world.tasks.read().all().len(), 2);
}

#[test]
fn eight_presses_at_one_moment_make_one_task() {
    let world = world("race");
    let one = case(&world, "press-1");
    let results: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8).map(|_| scope.spawn(|| propose(&world, &one))).collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    let made: Vec<_> = results.into_iter().map(|one| one.unwrap()).collect();
    assert_eq!(made.iter().filter(|one| one.fresh).count(), 1, "one press made it, the others found it");
    assert!(made.iter().all(|one| one.id == made[0].id));
    assert_eq!(world.tasks.read().all().len(), 1);
}

#[test]
fn a_press_that_comes_with_another_brief_is_refused_and_names_the_task_it_made() {
    let world = world("reused");
    let first = propose(&world, &case(&world, "press-1")).unwrap();
    let other = Case { packet: "Do something else.".into(), ..case(&world, "press-1") };
    assert_eq!(propose(&world, &other), Err(Refused::Fault(Fault::PressReused(first.id))));
    assert_eq!(world.tasks.read().all().len(), 1);
}

#[test]
fn a_scheduled_run_is_known_by_its_automation_and_its_run_and_a_run_that_comes_twice_is_one_task() {
    let world = world("scheduled");
    let run = |name: &str| Case { origin: Origin::Scheduled { automation: "nightly".into(), run: name.into() }, press: String::new(), ..case(&world, "unused") };
    let first = propose(&world, &run("2026-12-17")).unwrap();
    let twice = propose(&world, &run("2026-12-17")).unwrap();
    assert_eq!((twice.id.clone(), twice.fresh), (first.id.clone(), false));
    assert!(propose(&world, &run("2026-12-18")).unwrap().fresh);
    let task = world.tasks.read().get(&first.id).unwrap().clone();
    assert_eq!(task.press, "scheduled:nightly:2026-12-17");
    assert_eq!(task.origin, Origin::Scheduled { automation: "nightly".into(), run: "2026-12-17".into() });

    // A press is for what a person asked for on demand; a run says it by its own names, and an on-demand task has to say its press.
    let one = run("2026-12-19");
    let with_press = Proposal { press: Some("press"), ..one.proposal(&world) };
    assert!(matches!(world.tasks.propose(&world.read_people(), &world.facts(), &Limits::default(), &with_press), Err(Refused::Fault(Fault::Text(_)))));
    let on_demand = case(&world, "x");
    let without = Proposal { press: None, ..on_demand.proposal(&world) };
    assert!(matches!(world.tasks.propose(&world.read_people(), &world.facts(), &Limits::default(), &without), Err(Refused::Fault(Fault::Text(_)))));
}

#[test]
fn an_assistant_that_is_not_there_or_is_put_away_is_refused_by_the_assistants_own_rules() {
    let world = world("owner");
    let one = case(&world, "press-1");
    let stranger = AssistantId::fresh(|_| false).unwrap();
    let ask = Proposal { owner: &stranger, ..one.proposal(&world) };
    let refused = world.tasks.propose(&world.read_people(), &world.facts(), &Limits::default(), &ask).unwrap_err();
    assert!(matches!(refused, Refused::Assistant(Barred::Assistant(crate::assistants::Fault::Unknown(_)))), "{refused:?}");

    let seen = world.read_people().get(&world.owner).unwrap().revision;
    world.people.archive(&world.owner, seen).unwrap();
    let refused = propose(&world, &one).unwrap_err();
    assert!(matches!(refused, Refused::Assistant(Barred::Assistant(crate::assistants::Fault::Archived(_)))), "{refused:?}");
    assert!(world.tasks.read().all().is_empty(), "a refused task is not written");
}

#[test]
fn a_folder_that_was_not_allowed_or_is_on_another_computer_is_refused_and_one_inside_the_project_is_not() {
    let world = world("folder");
    let elsewhere = crate::testkit::scratch::fresh("assistant-tasks-elsewhere");
    let refused = propose(&world, &Case { folder: elsewhere, ..case(&world, "a") }).unwrap_err();
    assert_eq!(refused, Refused::Assistant(Barred::Place(Denied::NotAllowed)));

    let one = case(&world, "b");
    let ask = Proposal { host: "box", ..one.proposal(&world) };
    let refused = world.tasks.propose(&world.read_people(), &world.facts(), &Limits::default(), &ask).unwrap_err();
    assert_eq!(refused, Refused::Assistant(Barred::Place(Denied::OtherComputer)));

    let src = inside(&world, "src");
    let made = propose(&world, &Case { folder: src.clone(), ..case(&world, "c") }).unwrap();
    assert_eq!(world.tasks.read().get(&made.id).unwrap().folder, real(&src).to_string_lossy(), "the folder that is kept is where the system says it is");
    assert_eq!(world.tasks.read().all().len(), 1);
}

#[test]
fn the_agent_that_does_the_work_has_to_be_usable_now() {
    let world = world("agent");
    let one = case(&world, "press-1");
    let off = Facts { switched_off: true, ..Facts::default() };
    let refused = world.tasks.propose(&world.read_people(), &off, &Limits::default(), &one.proposal(&world)).unwrap_err();
    assert!(matches!(&refused, Refused::Assistant(Barred::Agent(blocked)) if blocked.why == Why::SwitchedOff), "{refused:?}");
    assert!(world.tasks.read().all().is_empty());
    // What is not known of the agent is no refusal: a start finds out.
    let nothing_known = Facts::default();
    assert!(world.tasks.propose(&world.read_people(), &nothing_known, &Limits::default(), &one.proposal(&world)).is_ok());
}

#[test]
fn a_task_is_handed_out_from_the_conversation_of_the_assistant_that_is_answerable_for_it() {
    let world = world("thread");
    let project = world.read_people().get(&world.owner).unwrap().allowed[0].project.clone();
    let who = Identity { host: String::new(), agent: "claude".into(), account: ACCOUNT.into() };
    let other = world
        .people
        .create(Draft {
            name: "Other".into(),
            role: "does other things".into(),
            scope: Scope::Personal,
            host: String::new(),
            talks: Seat { agent: "claude".into(), model: None },
            works: None,
            allowed: vec![boundary::grant("", &world.root, 1).unwrap()],
        })
        .unwrap();
    let theirs = world.people.bind(&other, Part::Talks, &project, &who).unwrap();
    world.people.attach_conversation(&other, &theirs, "their-thread").unwrap();
    let mine = world.people.bind(&world.owner, Part::Talks, &project, &who).unwrap();
    world.people.attach_conversation(&world.owner, &mine, "my-thread").unwrap();

    let from = |thread: &str, press: &str| Case { caller: parent(thread), ..case(&world, press) };
    assert_eq!(propose(&world, &from("their-thread", "a")), Err(Refused::ForeignThread));
    assert!(propose(&world, &from("my-thread", "b")).is_ok());
    assert!(propose(&world, &from("a-thread-of-nobody", "c")).is_ok(), "a Thread that no assistant has is the person's own to hand work out from");
    assert_eq!(world.tasks.read().all().len(), 2);
}

#[test]
fn a_brief_that_is_empty_too_long_or_made_of_commands_is_refused_and_a_cut_one_never_kept() {
    let world = world("text");
    let bad = |what: &str, changed: Case| {
        let refused = propose(&world, &changed).unwrap_err();
        assert!(matches!(refused, Refused::Fault(Fault::Text(_))), "{what}: {refused:?}");
    };
    let base = case(&world, "x");
    bad("an empty brief", Case { packet: "  \n ".into(), ..base.clone() });
    bad("a long brief", Case { packet: "x".repeat(MOST_PACKET + 1), ..base.clone() });
    bad("a control character", Case { packet: "look\u{1b}[2Jat it".into(), ..base.clone() });
    bad("a null", Case { packet: "look\0at it".into(), ..base.clone() });
    bad("no title", Case { title: " ".into(), ..base.clone() });
    bad("a title of two lines", Case { title: "one\ntwo".into(), ..base.clone() });
    bad("a title that is a page", Case { title: "word ".repeat(100), ..base.clone() });
    bad("no Thread", Case { caller: parent(" "), ..base.clone() });
    bad("no key of a press", Case { press: String::new(), ..base.clone() });
    assert!(world.tasks.read().all().is_empty());

    let fine = Case { packet: format!("{}\n\tindented, with a line break and a tab\r\n", "x".repeat(MOST_PACKET - 60)), ..base };
    let made = propose(&world, &fine).unwrap();
    assert_eq!(world.tasks.read().get(&made.id).unwrap().packet.text.as_deref(), Some(fine.packet.as_str()), "what is kept is exactly what was previewed, down to the line breaks");
}

#[test]
fn what_waits_for_a_yes_is_capped_for_each_assistant_and_a_press_that_made_one_still_finds_it() {
    let world = world("waiting");
    let two = Limits { proposed: 2, ..Limits::default() };
    let first = propose_with(&world, &case(&world, "a"), &two).unwrap();
    propose_with(&world, &case(&world, "b"), &two).unwrap();
    let refused = propose_with(&world, &case(&world, "c"), &two).unwrap_err();
    assert_eq!(refused, Refused::Fault(Fault::Limit(Limit::Proposed { most: 2 })));
    assert_eq!(propose_with(&world, &case(&world, "a"), &two).unwrap().id, first.id);
    assert_eq!(world.tasks.read().all().len(), 2);
}

#[test]
fn a_task_handed_out_from_the_thread_of_a_task_is_refused_whatever_the_press() {
    let world = world("nested");
    let first = propose(&world, &case(&world, "a")).unwrap();
    world
        .tasks
        .change(|book, now| {
            book.approve(&first.id, "grant-1", now)?;
            book.claim(&first.id, "run-a", &Limits::default(), now)?;
            book.started(&first.id, super::record::Child { native: "child-1".into(), started: now }, now)
        })
        .unwrap();
    let nested = Case { caller: super::record::Caller { agent: "codex".into(), ..parent("child-1") }, ..case(&world, "b") };
    assert_eq!(propose(&world, &nested), Err(Refused::Fault(Fault::Limit(Limit::Recursion))));
    assert_eq!(world.tasks.read().all().len(), 1);
}

#[test]
fn the_file_holds_nothing_that_is_an_agents_own_and_no_word_of_a_secret() {
    let world = world("plain");
    propose(&world, &case(&world, "a")).unwrap();
    let text = std::fs::read_to_string(&world.tasks_file).unwrap().to_lowercase();
    for word in ["token", "password", "secret", "credential", "api_key", "cookie"] {
        assert!(!text.contains(word), "{word}");
    }
}
