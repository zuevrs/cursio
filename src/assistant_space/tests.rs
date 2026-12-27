//! What the space of an assistant is made of: only its own records, in the order that a person reads them, with the words that the counts give and nothing that nobody did.

use super::*;
use crate::assistant_memory::id::DecisionId;
use crate::assistant_memory::record::{Proposer, Reach};
use crate::assistant_tasks::id::OperationId;
use crate::assistant_tasks::record::{Access, Caller, Delivery, Executor, Kind, Link, Origin, Packet, Report};
use crate::testkit::assistants as made;
use crate::assistants::snapshot::Snapshot;
use serde_json::Map;

mod replaced;

/// A day, in seconds. The tests stand at noon of the tenth day, in a zone with no offset.
const DAY: u64 = 86_400;
const NOW: u64 = 10 * DAY + 12 * 3_600;

struct World {
    people: Snapshot,
    ada: AssistantId,
    other: AssistantId,
    app: ProjectId,
    elsewhere: ProjectId,
}

/// The Project at `root` on this Computer.
fn project(root: &str) -> ProjectId {
    ProjectId::of("", std::path::Path::new(root))
}

fn world() -> World {
    let mut people = made::empty();
    let ada = people.create(made::of_project("Ada", "/work/app"), 10).unwrap();
    let other = people.create(made::of_project("Bo", "/work/other"), 10).unwrap();
    World { people, ada, other, app: project("/work/app"), elsewhere: project("/work/other") }
}

fn task_id(n: u128) -> OperationId {
    OperationId::parse(&format!("task-{n:032x}")).unwrap()
}

/// A task of `owner` in `project`, in `phase`, made at `made` and last changed at `changed`.
fn task(n: u128, owner: &AssistantId, project: &ProjectId, title: &str, phase: Phase, outcome: Option<Outcome>, made: u64, changed: u64) -> Operation {
    Operation {
        id: task_id(n),
        press: format!("press-{n}"),
        origin: Origin::OnDemand,
        owner: owner.clone(),
        caller: Caller { host: String::new(), agent: "claude".into(), thread: "parent".into(), binding: None },
        executor: Executor { agent: "codex".into(), model: None },
        host: String::new(),
        account: "work".into(),
        project: project.clone(),
        folder: "/work/app".into(),
        access: Access::Read,
        title: title.into(),
        packet: Packet { text: None, digest: "0".repeat(64), bytes: 0 },
        digest: "0".repeat(64),
        depth: 0,
        phase,
        outcome,
        reason: None,
        note: None,
        replaced_by: None,
        attempt: 0,
        start: None,
        grant: None,
        place: None,
        child: None,
        linked: false,
        asks: Vec::new(),
        report: None,
        tree: None,
        delivery: Delivery::Owed,
        follows: Vec::new(),
        round: 0,
        stops: 0,
        stopping: None,
        made,
        changed,
        other: Map::new(),
    }
}

fn decision(n: u128, owner: &AssistantId, project: &ProjectId, text: &str, state: Said, made: u64) -> Decision {
    Decision {
        id: DecisionId::parse(&format!("dec-{n:032x}")).unwrap(),
        owner: owner.clone(),
        project: project.clone(),
        reach: Reach::Project,
        text: text.into(),
        state,
        proposer: Proposer::Person,
        required: false,
        source: None,
        made,
        changed: made,
        revision: 0,
        before: Vec::new(),
        other: Map::new(),
    }
}

fn facts<'a>(world: &'a World, zone: &'a Zone, tasks: &'a [Operation], decisions: &'a [Decision]) -> Facts<'a> {
    Facts {
        assistant: world.people.get(&world.ada).unwrap(),
        project: &world.app,
        project_label: "app".into(),
        tasks,
        decisions,
        runs: Vec::new(),
        chats: Vec::new(),
        now: NOW,
        zone,
    }
}

#[test]
fn every_place_and_ending_of_a_task_stands_as_one_of_six_and_what_asks_the_person_is_said_so() {
    let (project, owner) = (project("/x"), AssistantId::parse(&format!("asst-{:032x}", 1)).unwrap());
    let stand = |phase, outcome| Stand::of(&task(1, &owner, &project, "t", phase, outcome, 1, 1));
    assert_eq!(stand(Phase::Proposed, None), Stand::NeedsYou(Need::Yes));
    assert_eq!(stand(Phase::NeedsAnswer, None), Stand::NeedsYou(Need::Answer));
    assert_eq!(stand(Phase::Uncertain, None), Stand::NeedsYou(Need::Say));
    assert_eq!(stand(Phase::Waiting, None), Stand::Working);
    let mut refused = task(2, &owner, &project, "review", Phase::Waiting, None, 1, 2);
    refused.start = None;
    refused.note = Some("the child exited before taking the task".into());
    assert_eq!(Stand::of(&refused), Stand::NeedsYou(Need::Yes), "a refused launch goes back to the offer, with no worker running");
    refused.note = None;
    assert_eq!(Stand::of(&refused), Stand::Working, "the next claim clears the refusal");
    assert_eq!(stand(Phase::Running, None), Stand::Working);
    assert_eq!(stand(Phase::Interrupted, None), Stand::Stopped);
    assert_eq!(stand(Phase::Ended, Some(Outcome::Done)), Stand::Done);
    assert_eq!(stand(Phase::Ended, Some(Outcome::Blocked)), Stand::Blocked);
    assert_eq!(stand(Phase::Ended, Some(Outcome::Failed)), Stand::Failed);
    for left in [Some(Outcome::Stopped), Some(Outcome::Withdrawn), Some(Outcome::Dropped), None] {
        assert_eq!(stand(Phase::Ended, left), Stand::Stopped, "a task that ended some other way is not shown as done or as waiting");
    }
    for phase in Phase::ALL {
        let asks = Stand::of(&task(1, &owner, &project, "t", phase, None, 1, 1)).asks_you();
        assert_eq!(asks, matches!(phase, Phase::Proposed | Phase::NeedsAnswer | Phase::Uncertain), "{phase:?}");
    }
}

#[test]
fn the_space_holds_only_the_tasks_and_decisions_of_this_assistant_in_this_project() {
    let world = world();
    let tasks = [
        task(1, &world.ada, &world.app, "Mine", Phase::Running, None, NOW - 100, NOW - 50),
        task(2, &world.other, &world.app, "Bo's, in my Project", Phase::Running, None, NOW - 100, NOW - 50),
        task(3, &world.ada, &world.elsewhere, "Mine, in another Project", Phase::Running, None, NOW - 100, NOW - 50),
    ];
    let decisions = [
        decision(1, &world.ada, &world.app, "Use English by default.", Said::Accepted, 50),
        decision(2, &world.other, &world.app, "Bo's rule", Said::Accepted, 50),
        decision(3, &world.ada, &world.elsewhere, "Another Project's rule", Said::Accepted, 50),
    ];
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &tasks, &decisions));
    assert_eq!(space.tasks.iter().map(|item| item.go.clone()).collect::<Vec<_>>(), [Go::Task(tasks[0].id.to_string())]);
    assert!(space.tasks[0].title.contains(tasks[0].title.as_str()));
    assert_eq!(space.notes.iter().map(|note| note.words.as_str()).collect::<Vec<_>>(), ["Use English by default."]);
    assert_eq!(space.task_count(), 1, "the count of the tab is the count of what it shows");
    assert_eq!(space.assistant, world.ada.as_str());
    assert_eq!(space.name, "Ada");
    assert_eq!(space.project, "app");
}

#[test]
fn what_asks_the_person_comes_first_in_the_list_and_in_today_whatever_day_it_was_asked() {
    let world = world();
    let tasks = [
        task(1, &world.ada, &world.app, "Build the Mac preview", Phase::Ended, Some(Outcome::Done), NOW - 3_000, NOW - 600),
        task(2, &world.ada, &world.app, "Review the Windows installer", Phase::NeedsAnswer, None, NOW - 2 * DAY, NOW - 2 * DAY),
        task(3, &world.ada, &world.app, "Check the parser", Phase::Running, None, NOW - 500, NOW - 400),
    ];
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &tasks, &[]));
    // Titles carry worker context. The operation id continues to identify the destination.
    let ordered = [2, 3, 1].map(|n| Go::Task(task_id(n).as_str().to_string()));
    assert_eq!(space.tasks.iter().map(|item| item.go.clone()).collect::<Vec<_>>(), ordered);
    let today: Vec<_> = space.today.items.iter().map(|item| (item.go.clone(), item.stand)).collect();
    assert_eq!(today, [
        (ordered[0].clone(), Stand::NeedsYou(Need::Answer)),
        (ordered[1].clone(), Stand::Working),
        (ordered[2].clone(), Stand::Done),
    ]);
    for (item, task) in space.tasks.iter().zip([&tasks[1], &tasks[2], &tasks[0]]) {
        assert!(item.title.contains(task.title.as_str()));
        assert!(item.title.contains(item.executor.as_str()));
    }
    assert_eq!(space.today.line, "1 done today, 1 at work, 1 needs you.");
    assert_eq!(space.tasks[0].go, Go::Task(task_id(2).as_str().to_string()), "a press leads to the task, whose record is read again there");
}

#[test]
fn a_task_of_another_day_that_is_over_is_not_in_today_but_is_in_the_list() {
    let world = world();
    let tasks = [task(1, &world.ada, &world.app, "Old", Phase::Ended, Some(Outcome::Done), NOW - 2 * DAY, NOW - 2 * DAY)];
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &tasks, &[]));
    assert!(space.today.items.is_empty());
    assert_eq!(space.today.line, "Nothing has happened today.");
    assert_eq!(space.tasks.len(), 1);
}

#[test]
fn the_line_of_today_says_only_the_counts_that_the_records_give() {
    assert_eq!(today_line(0, 0, 0, 0), "Nothing has happened today.");
    assert_eq!(today_line(1, 0, 0, 1), "1 done today, 1 needs you.");
    assert_eq!(today_line(2, 1, 1, 3), "2 done today, 1 at work, 1 could not go on, 3 need you.");
    assert_eq!(today_line(0, 2, 0, 0), "2 at work.");
}

#[test]
fn today_keeps_to_the_most_that_it_shows_and_still_counts_all_that_waits() {
    let world = world();
    let tasks: Vec<Operation> = (1..=6).map(|n| task(n, &world.ada, &world.app, &format!("Ask {n}"), Phase::NeedsAnswer, None, NOW - 100 * n as u64, NOW - 100 * n as u64)).collect();
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &tasks, &[]));
    assert_eq!(space.today.items.len(), MOST_TODAY);
    assert_eq!(space.today.line, "6 need you.");
    assert_eq!(space.tasks.len(), 6, "the list keeps what Today cut");
}

#[test]
fn a_rule_that_waits_for_a_yes_asks_the_person_in_today_and_is_not_pinned() {
    let world = world();
    let decisions = [
        decision(1, &world.ada, &world.app, "Ask before publishing a release.", Said::Proposed, NOW - 60),
        decision(2, &world.ada, &world.app, "Use English by default.", Said::Accepted, NOW - 5 * DAY),
    ];
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &[], &decisions));
    assert_eq!(space.today.items.len(), 1);
    assert_eq!(space.today.items[0].title, "Ask before publishing a release.");
    assert_eq!(space.today.items[0].go, Go::Decisions);
    assert_eq!(space.today.line, "1 needs you.");
    assert_eq!(space.pinned().map(|note| note.words.as_str()).collect::<Vec<_>>(), ["Use English by default."], "only what was said yes to is pinned");
    assert!(space.notes[0].waits, "in the tab, what waits comes first");
}

#[test]
fn the_pins_of_the_overview_are_the_newest_accepted_and_no_more_than_the_most() {
    let world = world();
    let decisions: Vec<Decision> = (1..=5).map(|n| decision(n, &world.ada, &world.app, &format!("Rule {n}"), Said::Accepted, 100 * n as u64)).collect();
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &[], &decisions));
    assert_eq!(space.pinned().map(|note| note.words.as_str()).collect::<Vec<_>>(), ["Rule 5", "Rule 4", "Rule 3"]);
    assert_eq!(space.notes.len(), 5, "the tab has them all");
}

#[test]
fn same_named_runs_lead_to_their_own_trigger_even_when_their_order_changes() {
    use crate::assistant_triggers::record::TriggerId;

    let world = world();
    let zone = Zone::utc();
    let mut with = facts(&world, &zone, &[], &[]);
    let first = TriggerId::parse("trig-00000000000000000000000000000001").unwrap();
    let second = TriggerId::parse("trig-00000000000000000000000000000002").unwrap();
    let run = |key: &str, trigger, at| Ran { key: key.into(), trigger, at, what: "Build".into(), how: String::new(), ink: Ink::Good };
    with.runs = vec![run("a", Some(first.clone()), 1), run("b", Some(second.clone()), 3), run("c", None, 2)];
    // A replay of one receipt and a different trigger with the same local run key.
    with.runs[1].key = "a".into();
    let replay = with.runs[1].clone();
    with.runs.push(replay);
    let space = build(&with);
    let links: Vec<_> = space.events.into_iter().filter(|event| event.key.starts_with("run-")).map(|event| event.go).collect();
    assert_eq!(links, [Go::Background(second), Go::Nowhere, Go::Background(first)]);
}

#[test]
fn the_history_is_more_than_the_runs_of_background_work_and_the_newest_comes_first() {
    let mut world = world();
    let binding = world.people.bind(&world.ada, Part::Talks, &world.app, &crate::assistants::binding::Identity { host: String::new(), agent: "claude".into(), account: "work".into() }, NOW - 4 * DAY).unwrap();
    world.people.attach_conversation(&world.ada, &binding, "session-1").unwrap();
    let mut reported = task(1, &world.ada, &world.app, "Build the Mac preview", Phase::Ended, Some(Outcome::Done), NOW - 3_000, NOW - 600);
    reported.report = Some(Report { kind: Kind::Result, text: "built".into(), at: NOW - 500, link: Link { host: String::new(), agent: "codex".into(), thread: "child".into() }, cut: false });
    let decisions = [decision(1, &world.ada, &world.app, "Use English by default.", Said::Accepted, NOW - 2 * DAY)];
    let zone = Zone::utc();
    let mut with = facts(&world, &zone, std::slice::from_ref(&reported), &decisions);
    with.runs = vec![Ran { trigger: None, key: "t-1".into(), at: i64::try_from(NOW - 90).unwrap(), what: "Check the changes".into(), how: "Finished".into(), ink: Ink::Good }];
    let space = build(&with);
    // A translated conversation label cannot identify the Thread. Check each destination in chronological order.
    let task = Go::Task(reported.id.to_string());
    let targets: Vec<_> = space.events.iter().map(|event| event.go.clone()).collect();
    assert_eq!(targets, [
        Go::Nowhere,
        task.clone(),
        task,
        Go::Decisions,
        Go::Conversation(binding.as_str().to_string()),
        Go::Nowhere,
    ]);
    assert!(space.events.windows(2).all(|pair| pair[0].at >= pair[1].at));
    assert_eq!(space.events[0].at, NOW - 90);
    assert_eq!(space.events[1].at, NOW - 500);
    assert_eq!(space.events[2].at, reported.made);
    assert_eq!(space.events[4].at, NOW - 4 * DAY);
}

#[test]
fn a_conversation_that_ended_is_in_the_history_and_leads_nowhere() {
    let mut world = world();
    let who = crate::assistants::binding::Identity { host: String::new(), agent: "claude".into(), account: "work".into() };
    let first = world.people.bind(&world.ada, Part::Talks, &world.app, &who, 100).unwrap();
    world.people.attach_conversation(&world.ada, &first, "session-1").unwrap();
    world.people.close_binding(&world.ada, &first, 200).unwrap();
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &[], &[]));
    let ended = space.events.iter().find(|event| event.how == "Ended").expect("the end of the conversation is told");
    assert_eq!(ended.go, Go::Nowhere, "a conversation that ended is not gone back to as the assistant's");
    assert!(space.events.iter().any(|event| event.how == "Began" && event.go == Go::Nowhere), "its beginning leads nowhere either, once it is over");
}

#[test]
fn with_no_records_every_part_is_empty_and_says_so_in_its_own_words() {
    let world = world();
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &[], &[]));
    assert!(space.tasks.is_empty() && space.notes.is_empty() && space.chats.is_empty() && space.today.items.is_empty());
    assert_eq!(space.today.line, "Nothing has happened today.");
    assert_eq!(space.events.len(), 1, "only the making of the assistant is a record");
    assert_ne!(empty_words(Tab::Tasks), empty_words(Tab::Memory));
    for tab in Tab::ALL {
        assert!(!empty_words(tab).is_empty());
    }
}

#[test]
fn the_conversations_come_newest_first_and_the_one_of_this_thread_is_marked() {
    let mut world = world();
    let who = crate::assistants::binding::Identity { host: String::new(), agent: "claude".into(), account: "work".into() };
    let mut ids = Vec::new();
    for (n, session) in ["old", "unknown", "new"].into_iter().enumerate() {
        let binding = world.people.bind(&world.ada, Part::Talks, &world.app, &who, 100 + n as u64).unwrap();
        world.people.attach_conversation(&world.ada, &binding, session).unwrap();
        if n < 2 {
            world.people.close_binding(&world.ada, &binding, 101 + n as u64).unwrap();
        }
        ids.push(binding.as_str().to_owned());
    }
    let zone = Zone::utc();
    let mut with = facts(&world, &zone, &[], &[]);
    let chat = |binding: &str, at: Option<u64>, here: bool| Chat { binding: binding.into(), title: binding.into(), project: "app".into(), agent: "Claude Code".into(), at, here, retired: false };
    with.chats = vec![
        chat(&ids[0], Some(NOW - 2 * DAY), false), chat(&ids[1], None, false), chat(&ids[2], Some(NOW - 60), true),
        chat(&ids[2], Some(NOW), false), chat("foreign", Some(NOW), false),
    ];
    let space = build(&with);
    with.chats.reverse();
    assert_eq!(build(&with), space);
    assert!(space.chats.iter().all(|chat| chat.title != chat.binding));
    assert_eq!(space.chats.iter().map(|chat| chat.binding.as_str()).collect::<Vec<_>>(), [ids[2].as_str(), ids[0].as_str(), ids[1].as_str()], "a conversation with no time is last");
    assert!(space.chats[0].here);
}

#[test]
fn the_tabs_keep_their_keys_and_a_key_that_is_not_known_is_no_tab() {
    for tab in Tab::ALL {
        assert_eq!(Tab::parse(tab.key()), Some(tab));
    }
    assert_eq!(Tab::parse(" tasks "), Some(Tab::Tasks));
    assert_eq!(Tab::parse("calendar"), None);
    assert_eq!(Tab::default(), Tab::Overview);
}

#[test]
fn an_assistant_has_the_same_picture_wherever_it_is_drawn_and_it_is_one_of_the_marks() {
    let world = world();
    let first = avatar_of(&world.ada);
    assert_eq!(first, avatar_of(&world.ada));
    assert!(crate::mark::GLYPHS.iter().any(|(_, path)| *path == first), "a picture that the app has");
    let spread: std::collections::HashSet<&str> =
        (0u128..64).map(|n| avatar_of(&AssistantId::parse(&format!("asst-{:032x}", n * 0x9e37_79b9_7f4a_7c15)).unwrap())).collect();
    assert!(spread.len() > 1, "assistants do not all look alike");
}

#[test]
fn a_task_with_no_name_is_not_drawn_as_an_empty_line() {
    let world = world();
    let tasks = [task(1, &world.ada, &world.app, "   ", Phase::Running, None, NOW - 10, NOW - 10)];
    let zone = Zone::utc();
    let space = build(&facts(&world, &zone, &tasks, &[]));
    assert!(!space.tasks[0].title.trim().is_empty());
}

#[test]
fn simultaneous_workers_reopen_by_task_even_after_an_interruption_and_a_refused_start() {
    let world = world();
    let zone = Zone::utc();
    let mut tasks = [
        task(1, &world.ada, &world.app, "Package", Phase::Waiting, None, NOW - DAY, NOW),
        task(2, &world.ada, &world.app, "Package", Phase::Running, None, NOW - DAY, NOW - DAY),
        task(3, &world.ada, &world.app, "Package", Phase::Interrupted, None, NOW - DAY, NOW),
        task(4, &world.other, &world.app, "Another owner", Phase::Running, None, NOW, NOW),
    ];
    tasks[0].note = Some("refused".into());
    tasks[1].origin = Origin::Scheduled { automation: "private-automation".into(), run: "private-run".into() };
    tasks[2].executor.agent = "claude".into();
    tasks[2].report = Some(Report {
        kind: Kind::Result, text: "previous".into(), at: NOW - DAY,
        link: Link { host: String::new(), agent: "claude".into(), thread: "child".into() }, cut: false,
    });
    let page = |rows: &[Operation]| build(&facts(&world, &zone, rows, &[]));
    let before = page(&tasks);
    assert_eq!(before.tasks.len(), 3);
    assert_eq!(before.tasks[0].stand, Stand::NeedsYou(Need::Yes));
    assert_ne!(before.tasks[1].title, before.tasks[2].title);
    assert!(before.tasks.iter().all(|row| !row.title.contains("private-")));
    assert!(before.today.items.iter().any(|row| row.go == Go::Task(task_id(2).to_string())));
    let interrupted = before.events.iter().find(|row| row.key == format!("stood-{}", task_id(3))).unwrap();
    assert_eq!(interrupted.at, NOW);
    tasks.reverse();
    assert_eq!(before, page(&tasks));
    tasks[1].phase = Phase::Running;
    tasks[3].phase = Phase::Running;
    tasks[3].note = None;
    let after = page(&tasks);
    assert_eq!(after.tasks.iter().filter(|row| row.stand == Stand::Working).count(), 3);
    assert!(after.events.iter().any(|row| row.key == interrupted.key && row.go == interrupted.go));
}

#[test]
fn the_tab_limit_cannot_hide_work_from_the_counts_or_recent_results_from_history() {
    let world = world();
    let zone = Zone::utc();
    let mut tasks: Vec<_> = (1..=MOST).map(|n| task(n as u128, &world.ada, &world.app, "Review", Phase::Proposed, None, 2, 2)).collect();
    tasks.push(task(1001, &world.ada, &world.app, "Ship", Phase::Ended, Some(Outcome::Done), NOW - 1, NOW));
    let page = build(&facts(&world, &zone, &tasks, &[]));
    assert_eq!(page.tasks.len(), MOST);
    assert_eq!(page.today.line, today_line(1, 0, 0, MOST));
    assert_eq!(page.events[0].go, Go::Task(task_id(1001).to_string()));
}

#[test]
fn home_rebuilds_only_from_still_readable_work_in_the_current_project() {
    let world = world();
    let zone = Zone::utc();
    let tasks = [
        task(21, &world.ada, &world.app, "One", Phase::Waiting, None, 1, 2),
        task(22, &world.other, &world.app, "Two", Phase::Ended, Some(Outcome::Failed), 1, 3),
        task(23, &world.ada, &world.elsewhere, "Three", Phase::Proposed, None, 1, 4),
        task(24, &world.ada, &world.app, "Four", Phase::Ended, Some(Outcome::Failed), 1, 5),
    ];
    let input = facts(&world, &zone, &tasks, &[]);
    for readable in [true, false, true] {
        let space = build_visible(&input, |op| readable || op.id != tasks[3].id);
        let rows = look_around::suggestions(vec![], space.tasks.iter().chain(&space.older_tasks), &space.quiet_tasks, MOST_TODAY);
        let mut expected = vec![Go::Task(tasks[0].id.to_string())];
        if readable {
            expected.insert(0, Go::Task(tasks[3].id.to_string()));
        }
        assert_eq!(rows.iter().map(|item| item.go.clone()).collect::<Vec<_>>(), expected);
    }
}
