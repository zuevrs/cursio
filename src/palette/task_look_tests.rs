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
    assert!(detail.starts_with("Helper \u{b7} Claude Code \u{b7} api \u{b7} "), "who gave it, to which agent, in which project, and when: {detail}");
    // The part of the task that said the words stands at the right, and a part of another kind says another word.
    assert_eq!(rows[0].entry.show, Show::Value("Assignment".to_string()));
    assert_eq!(rows[1].entry.show, Show::Value("Thread reply".to_string()));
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
    assert!(rows[1].entry.detail.as_deref().is_some_and(|detail| detail.starts_with("Builder \u{b7} ")));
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
    assert_eq!(assistant_said(&owner), "Helper (personal)");
    owner.own_project = Some("api".to_string());
    owner.computer = "Mac mini".to_string();
    assert_eq!(assistant_said(&owner), "Helper (api, Mac mini)");

    let mut place = hit("task-1", "x", Part::Assignment).project;
    assert_eq!(project_said(&place), "api");
    place.clash = true;
    assert_eq!(project_said(&place), "api (work)");
    place.computer = "Mac mini".to_string();
    assert_eq!(project_said(&place), "api (work, Mac mini)");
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
    assert_eq!(titles(&rows)[1..], ["3 more tasks", "Threads on other Computers are not looked through", "2 Threads could not be looked through"]);
    assert_eq!(rows[2].entry.detail.as_deref(), Some("pi, studio"), "which Computers");
    // They are rows of the list that nothing runs, and they are not tasks.
    assert!(rows[1..].iter().all(|row| matches!(row.entry.choice, Choice::More { narrow: Narrow::Tasks, .. })));

    let mut cut = found(vec![hit("task-1", "deploy", Part::Assignment)]);
    cut.stopped = Some(Stopped::Budget);
    let rows = super::rows(Some(&look("deploy", cut)), "deploy", NOW);
    assert_eq!(titles(&rows)[1..], ["The look stopped at its limit"]);
}

#[test]
fn what_the_list_says_while_it_has_no_rows_is_what_the_look_has_to_say() {
    let said = |found: Found| look("zed", found).said();
    assert_eq!(look_with("zed", Outcome::Reading).said().0, "Looking through the tasks\u{2026}");
    assert_eq!(said(Found::default()).0, "No task says these words");
    assert_eq!(said(Found { said: Said::NoAssistants, ..Found::default() }).0, "There are no assistants to look through");
    assert_eq!(said(Found { said: Said::NoSuchAssistant("zed".into()), ..Found::default() }).0, "No assistant is called zed");
    assert_eq!(said(Found { said: Said::NoSuchProject("api".into()), ..Found::default() }).0, "No Project of an assistant is called api");
    assert_eq!(said(Found { said: Said::TooShort, ..Found::default() }).0, "Words of three letters or more");
    assert_eq!(said(Found { said: Said::Unreadable("it is locked".into()), ..Found::default() }).0, "The tasks could not be read: it is locked");
    // An assistant that was renamed is told by what it is called now, and none that has the name is not.
    let renamed = |now: &[&str]| Found { said: Said::Renamed { was: "Old".into(), now: now.iter().map(|name| name.to_string()).collect() }, ..Found::default() };
    assert_eq!(said(renamed(&["New", "Newer"])).0, "Old is called New, Newer now");
    assert_eq!(said(renamed(&[])).0, "No assistant is called Old");
    // A look that was cut says that no task said the words YET, and what to do.
    let cut = Found { stopped: Some(Stopped::Budget), ..Found::default() };
    assert_eq!(said(cut), ("The look stopped at its limit, and no task said these words yet".to_string(), Some("Type more to narrow it".to_string())));
    // Threads of another Computer that were not looked through are said where nothing was found: not finding is not the same as there being nothing.
    let elsewhere = Found { skipped: Skipped { elsewhere: vec!["pi".into()], ..Skipped::default() }, ..Found::default() };
    assert_eq!(said(elsewhere).1.as_deref(), Some("Threads on other Computers are not looked through"));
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
    let words: Vec<&str> = [Part::Assignment, Part::Question, Part::Answer, Part::Reply].into_iter().map(part_said).collect();
    assert_eq!(words, ["Assignment", "Question", "Result", "Thread reply"]);
}
