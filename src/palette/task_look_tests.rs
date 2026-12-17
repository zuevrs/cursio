use super::*;
use crate::task_find::hit::Skipped;
use crate::task_find::port::Tasks;
use crate::testkit::task_find::stand_in::{StandIn, hit};

const NOW: SystemTime = SystemTime::UNIX_EPOCH;

fn look_with(typed: &str, outcome: Outcome) -> Look {
    let door: Arc<dyn Tasks> = StandIn::new(Vec::new());
    Look { typed: typed.to_string(), door, index: None, outcome, stamp: 1, stop: Arc::new(AtomicBool::new(false)) }
}

fn look(typed: &str, found: Found) -> Look {
    look_with(typed, Outcome::Found(Arc::new(found)))
}

fn found(hits: Vec<Hit>) -> Found {
    Found { hits, ..Found::default() }
}

fn titles(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|row| row.entry.title.as_str()).collect()
}

#[test]
fn a_hit_is_a_row_that_says_the_words_and_who_gave_the_task_to_whom_in_which_project() {
    let mut first = hit("task-1", "deploy the api to staging", Part::Assignment);
    first.marks = vec![0, 1, 2, 3, 4, 5];
    let second = hit("task-1", "the deploy failed on step 3", Part::Reply);
    let rows = rows(Some(&look("deploy", found(vec![first.clone(), second]))), " deploy ", NOW);
    assert_eq!(titles(&rows), ["deploy the api to staging", "the deploy failed on step 3"]);
    assert_eq!(rows[0].entry.choice, Choice::Task(Box::new(first)));
    assert_eq!(rows[0].matched, [0, 1, 2, 3, 4, 5], "the words are lit as the hit says");
    let detail = rows[0].entry.detail.as_deref().expect("a second line");
    for said in ["Helper", "Claude Code", "api"] {
        assert!(detail.contains(said), "who gave it, to which agent and in which project: {said} in {detail}");
    }
    // The part of the task that said the words stands at the right, and a part of another kind says another word.
    assert!(matches!(&rows[0].entry.show, Show::Value(word) if !word.is_empty()));
    assert_ne!(rows[0].entry.show, rows[1].entry.show);
    // What may be shown of a task is judged again each time it is looked for: no row is kept among what was picked lately, found by the lists, or copied.
    assert!(rows.iter().all(|row| row.entry.choice.key().is_none() && row.entry.choice.kind().is_none() && row.entry.copy.is_none() && row.group.is_empty()));
}

#[test]
fn two_tasks_that_say_the_same_words_are_two_rows_and_are_never_one() {
    let one = hit("task-1", "run the migration", Part::Assignment);
    let mut other = hit("task-2", "run the migration", Part::Assignment);
    other.owner.id = "asst-2".to_string();
    other.owner.name = "Builder".to_string();
    let rows = rows(Some(&look("migration", found(vec![one, other]))), "migration", NOW);
    assert_eq!(titles(&rows), ["run the migration", "run the migration"]);
    assert_ne!(rows[0].entry.choice, rows[1].entry.choice);
    assert!(rows[1].entry.detail.as_deref().is_some_and(|detail| detail.contains("Builder") && !detail.contains("Helper")), "each row says its own assistant");
}

#[test]
fn the_rows_of_a_look_for_other_words_than_the_ones_that_stand_are_not_shown() {
    let hits = vec![hit("task-1", "deploy the api", Part::Assignment)];
    assert!(rows(Some(&look("deploy", found(hits.clone()))), "deploy api", NOW).is_empty(), "a look that is behind what is typed has no rows to show");
    assert!(rows(Some(&look("deploy", found(hits.clone()))), "deploy", NOW).len() == 1);
    assert!(rows(None, "deploy", NOW).is_empty());
    let reading = look_with("deploy", Outcome::Reading);
    assert!(rows(Some(&reading), "deploy", NOW).is_empty(), "while the tasks are looked through there are no rows");
}

#[test]
fn assistants_and_projects_of_one_name_are_told_apart_and_the_others_are_not() {
    let mut owner = hit("task-1", "x", Part::Assignment).owner;
    assert_eq!(assistant_said(&owner), "Helper");
    owner.clash = true;
    let personal = assistant_said(&owner);
    assert!(personal.contains("Helper") && personal != "Helper", "a personal assistant of the name of another is told from it: {personal}");
    owner.own_project = Some("api".to_string());
    owner.computer = "Mac mini".to_string();
    let apart = assistant_said(&owner);
    assert!(apart.contains("Helper") && apart.contains("api") && apart.contains("Mac mini"), "by its Project and its Computer: {apart}");

    let mut place = hit("task-1", "x", Part::Assignment).project;
    assert_eq!(project_said(&place), "api");
    place.clash = true;
    let beside = project_said(&place);
    assert!(beside.contains("api") && beside.contains("work"), "by the folder it is in: {beside}");
    place.computer = "Mac mini".to_string();
    let far = project_said(&place);
    assert!(far.contains("api") && far.contains("work") && far.contains("Mac mini"), "and the Computer it is on: {far}");
    place.parent.clear();
    place.computer.clear();
    assert_eq!(project_said(&place), "api", "with nothing to tell it apart by the name stands alone");
}

#[test]
fn what_the_look_left_out_ends_the_list_each_reason_on_a_row_of_its_own() {
    let mut left = found(vec![hit("task-1", "deploy", Part::Assignment)]);
    assert_eq!(rows(Some(&look("deploy", left.clone())), "deploy", NOW).len(), 1, "nothing was left out: no row says so");
    left.more = 3;
    left.skipped = Skipped { elsewhere: vec!["pi".to_string(), "studio".to_string()], not_kept: 1, not_read: 1 };
    let rows = rows(Some(&look("deploy", left)), "deploy", NOW);
    assert_eq!(rows.len(), 4, "the task, and one row for each reason");
    // They are rows of the list that nothing runs, they are not tasks, and each says its own number.
    let counts: Vec<usize> = rows[1..].iter().map(|row| if let Choice::More { narrow: Narrow::Tasks, count } = row.entry.choice { count } else { usize::MAX }).collect();
    assert_eq!(counts, [3, 0, 2]);
    assert!(rows[1].entry.title.contains('3') && rows[3].entry.title.contains('2'), "{:?}", titles(&rows));
    assert!(titles(&rows)[1..].iter().all(|title| !title.is_empty()) && titles(&rows)[1] != titles(&rows)[3], "each reason says itself");
    assert_eq!(rows[2].entry.detail.as_deref(), Some("pi, studio"), "which Computers");

    let mut cut = found(vec![hit("task-1", "deploy", Part::Assignment)]);
    cut.stopped = Some(Stopped::Budget);
    let rows = super::rows(Some(&look("deploy", cut)), "deploy", NOW);
    assert_eq!(rows.len(), 2, "a look that was cut says so on a row");
    assert!(matches!(rows[1].entry.choice, Choice::More { narrow: Narrow::Tasks, count: 0 }) && !rows[1].entry.title.is_empty());
}

#[test]
fn what_the_list_says_while_it_has_no_rows_is_what_the_look_has_to_say() {
    let said = |found: Found| look("zed", found).said();
    let renamed = |now: &[&str]| Found { said: Said::Renamed { was: "Old".into(), now: now.iter().map(|name| name.to_string()).collect() }, ..Found::default() };
    let cut = Found { stopped: Some(Stopped::Budget), ..Found::default() };
    // Every state of the look says a line of its own, and the lines that name something say what it is.
    let states: Vec<(String, Vec<&str>)> = vec![
        (look_with("zed", Outcome::Reading).said().0, vec![]),
        (said(Found::default()).0, vec![]),
        (said(Found { said: Said::NoAssistants, ..Found::default() }).0, vec![]),
        (said(Found { said: Said::NoSuchAssistant("zed".into()), ..Found::default() }).0, vec!["zed"]),
        (said(Found { said: Said::NoSuchProject("api".into()), ..Found::default() }).0, vec!["api"]),
        (said(Found { said: Said::TooShort, ..Found::default() }).0, vec![]),
        (said(Found { said: Said::Unreadable("it is locked".into()), ..Found::default() }).0, vec!["it is locked"]),
        (said(renamed(&["New", "Newer"])).0, vec!["Old", "New", "Newer"]),
        (said(renamed(&[])).0, vec!["Old"]),
        (said(cut.clone()).0, vec![]),
    ];
    for (line, names) in &states {
        assert!(!line.is_empty(), "a state that says nothing");
        for name in names {
            assert!(line.contains(name), "{name} in {line}");
        }
    }
    let lines: std::collections::HashSet<&str> = states.iter().map(|(line, _)| line.as_str()).collect();
    assert_eq!(lines.len(), states.len(), "no two states say the same: {states:?}");
    assert_eq!(said(Found { said: Said::NoAssistants, ..Found::default() }).0, crate::task_find::words::no_door(), "no assistant is what no door says");
    // A look that was cut says that no task said the words YET, and says what to do.
    assert!(said(cut).1.is_some_and(|hint| !hint.is_empty()));
    // Threads of another Computer that were not looked through are said where nothing was found: not finding is not the same as there being nothing.
    let elsewhere = Found { skipped: Skipped { elsewhere: vec!["pi".into()], ..Skipped::default() }, ..Found::default() };
    assert!(said(elsewhere).1.is_some_and(|hint| !hint.is_empty()));
    assert_eq!(said(Found::default()).1, None, "and where nothing was left out there is nothing more to say");
}

#[test]
fn a_look_that_is_let_go_of_tells_the_work_that_serves_it_to_stop() {
    let held = look("deploy", Found::default());
    let stop = held.stop.clone();
    assert!(!stop.load(Ordering::Relaxed));
    drop(held);
    assert!(stop.load(Ordering::Relaxed), "the words moved on, or the palette went away");
}

#[test]
fn every_part_of_a_task_has_a_word_of_its_own() {
    let words: std::collections::HashSet<&str> = [Part::Assignment, Part::Question, Part::Answer, Part::Reply].into_iter().map(part_said).collect();
    assert_eq!(words.len(), 4, "a part that says what another says is not told from it: {words:?}");
    assert!(words.iter().all(|word| !word.is_empty()));
}
