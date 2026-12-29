//! The look: what says the words, where, and how the rows are told apart.

use super::engine::Limits;
use super::fixtures::*;
use crate::task_find::hit::{Part, Said, Source};
use super::library::Library;
use crate::session_index::Who;
use crate::sessions::Product;

#[test]
fn words_are_found_in_the_title_of_a_task_in_any_language() {
    let mut world = World::new("find-languages");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let russian = world.add(Spec::new(&mira, &app).title("Проверить разбор ошибок в парсере"));
    let french = world.add(Spec::new(&mira, &app).title("Résumé des modifications du café"));
    let chinese = world.add(Spec::new(&mira, &app).title("检查解析器的错误处理"));

    assert_eq!(tasks_of(&world.find("ошибок")), vec![russian.to_string()]);
    // The beginning of a word, in capitals, is the word.
    assert_eq!(tasks_of(&world.find("ОШИБ")), vec![russian.to_string()]);
    assert_eq!(tasks_of(&world.find("парсер")), vec![russian.to_string()]);
    // Accents do not matter and the order of the words does not either.
    assert_eq!(tasks_of(&world.find("cafe resume")), vec![french.to_string()]);
    assert_eq!(tasks_of(&world.find("café résumé")), vec![french.to_string()]);
    // Han is a word a letter, so the two letters of a word are found in it.
    assert_eq!(tasks_of(&world.find("解析")), vec![chinese.to_string()]);
    assert!(world.find("несуществующее").hits.is_empty());

    let hit = &world.find("ошибок").hits[0];
    assert_eq!(hit.part, Part::Assignment);
    assert!(hit.sentence.contains("ошибок"));
    assert!(!hit.marks.is_empty());
}

#[test]
fn what_a_row_says_of_who_and_where_is_what_the_task_has() {
    let mut world = World::new("find-row");
    let app = world.folder("team/app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Check the parser").agent("codex"));
    let found = world.find("parser");
    let hit = hit_of(&found, &task);
    assert_eq!(hit.owner.id, mira.to_string());
    assert_eq!(hit.owner.name, "Mira");
    assert!(hit.owner.personal);
    assert_eq!(hit.project.id, app.project.to_string());
    assert_eq!(hit.project.name, "app");
    assert_eq!(hit.project.parent, "team");
    assert_eq!(hit.executor.agent, "codex");
    assert!(!hit.executor.name.is_empty());
    assert_eq!(hit.at, 1_000);
    assert!(!hit.owner.clash && !hit.project.clash);
}

#[test]
fn a_word_that_only_the_thread_said_is_found_on_the_thread_and_goes_to_that_message() {
    let mut world = World::new("find-child-only");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Review the parser").child("thr-1"));
    let threads = index(vec![thread(
        Product::Claude,
        "thr-1",
        &[(Who::You, "Review the parser errors."), (Who::Agent, "I found a data race in the tokenizer."), (Who::Agent, "Done.")],
    )]);
    let found = world.library_find("tokenizer", Some(&threads));
    let hit = hit_of(&found, &task);
    assert_eq!(hit.part, Part::Reply);
    assert_eq!(hit.who, Some(Who::Agent));
    assert!(hit.sentence.contains("tokenizer"));
    let Source::Message(message) = &hit.source else { panic!("a message of the Thread is what it goes to: {:?}", hit.source) };
    assert_eq!((message.id.as_str(), message.nth, message.who), ("thr-1", 0, Who::Agent));
    assert_eq!(message.words.list(), vec!["tokenizer"]);
    // The record of the task says nothing of it: without the index of the words the task is not a hit, and the look says what it could not read.
    let blind = world.library_find("tokenizer", None);
    assert!(blind.hits.is_empty());
    assert_eq!(blind.skipped.not_read, 1);
}

#[test]
fn the_message_is_found_by_how_many_before_it_say_the_words_too() {
    let mut world = World::new("find-nth");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Look at it").child("thr-1"));
    let threads = index(vec![thread(
        Product::Claude,
        "thr-1",
        &[(Who::You, "Look at it."), (Who::Agent, "The cached copy is old."), (Who::Agent, "The cache is cold."), (Who::Agent, "Nothing else.")],
    )]);
    let found = world.library_find("cache", Some(&threads));
    let hit = hit_of(&found, &task);
    let Source::Message(message) = &hit.source else { panic!("{:?}", hit.source) };
    // The word itself beats a word that begins with it, and the message before it that has the word as a beginning is counted.
    assert_eq!(message.nth, 1);
    assert!(hit.sentence.contains("cache is cold"));
}

#[test]
fn the_brief_that_the_thread_began_with_is_the_assignment() {
    let mut world = World::new("find-brief");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Look at it").child("thr-1"));
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Audit the retry logic and the backoff."), (Who::Agent, "Reading the code.")])]);
    let found = world.library_find("retry backoff", Some(&threads));
    let hit = hit_of(&found, &task);
    assert_eq!(hit.part, Part::Assignment);
    assert_eq!(hit.who, None);
    let Source::Message(message) = &hit.source else { panic!("{:?}", hit.source) };
    assert_eq!(message.nth, 0);
}

#[test]
fn a_question_and_an_answer_of_the_record_are_found_as_such() {
    let mut world = World::new("find-record");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let asking = world.add(Spec::new(&mira, &app).title("Pick a licence").ask("Which licence applies to the vendored files?"));
    let answered = world.add(Spec::new(&mira, &app).title("Count the lints").report("All lints are fixed; the parser handles every error."));
    assert_eq!(parts_of(&world.find("vendored")), vec![(asking.to_string(), Part::Question)]);
    assert_eq!(parts_of(&world.find("handles")), vec![(answered.to_string(), Part::Answer)]);
}

#[test]
fn more_that_the_assistant_asked_for_and_the_record_still_keeps_is_found_as_an_assignment() {
    let mut world = World::new("find-follow");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Check the parser").follow("Also look at the lexer for stray tabs."));
    assert_eq!(parts_of(&world.find("lexer")), vec![(task.to_string(), Part::Assignment)]);
}

#[test]
fn a_task_with_no_thread_is_found_by_its_record_and_has_nowhere_to_go() {
    let mut world = World::new("find-nowhere");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Plan the migration"));
    let found = world.find("migration");
    assert_eq!(hit_of(&found, &task).source, Source::Nowhere);
    assert!(found.skipped.is_empty());
}

#[test]
fn a_renamed_helper_is_the_same_one_under_its_new_name_and_its_old_name_is_nobodys() {
    let mut world = World::new("find-renamed");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let task = world.add(Spec::new(&mira, &app).title("Check the parser"));
    let before = world.find("parser");
    assert_eq!(hit_of(&before, &task).owner.name, "Mira");

    let seen = world.assistant(&mira).revision;
    world.people().rename(&mira, "Mara", seen).unwrap();
    let after = world.find("parser");
    let hit = hit_of(&after, &task);
    assert_eq!((hit.owner.id.as_str(), hit.owner.name.as_str()), (mira.as_str(), "Mara"));

    assert_eq!(world.find("@Mara parser").hits.len(), 1);
    let old = world.find("@Mira parser");
    assert!(old.hits.is_empty());
    assert_eq!(old.said, Said::Renamed { was: "Mira".into(), now: vec!["Mara".into()] });
    // The id has not changed, so a filter that was made on it still holds.
    assert_eq!(world.find(&format!("@{mira} parser")).hits.len(), 1);
}

#[test]
fn two_projects_of_one_name_are_two_and_a_row_says_which() {
    let mut world = World::new("find-projects");
    let first = world.folder("one/app");
    let second = world.folder("two/app");
    let mira = world.personal("Mira", &[&first, &second]);
    let in_first = world.add(Spec::new(&mira, &first).title("Check the parser"));
    let in_second = world.add(Spec::new(&mira, &second).title("Check the parser").made(1_100));

    let both = world.find("#app parser");
    assert_eq!(both.hits.len(), 2);
    assert!(both.hits.iter().all(|hit| hit.project.clash && hit.project.name == "app"));
    assert_eq!(hit_of(&both, &in_first).project.parent, "one");
    assert_eq!(hit_of(&both, &in_second).project.parent, "two");

    // By id, one of them, and then nothing is left to tell apart.
    let one = world.find(&format!("#{} parser", second.project));
    assert_eq!(tasks_of(&one), vec![in_second.to_string()]);
    assert!(!one.hits[0].project.clash);
    // Without a filter both are looked at, as they always were.
    assert_eq!(world.find("parser").hits.len(), 2);
}

#[test]
fn two_assistants_of_one_name_are_two_and_a_row_says_which() {
    let mut world = World::new("find-assistants");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let personal = world.personal("Mira", &[&app]);
    let of_lib = world.of_project("Mira", &lib);
    let first = world.add(Spec::new(&personal, &app).title("Check the parser"));
    let second = world.add(Spec::new(&of_lib, &lib).title("Check the parser too").made(1_100));

    let both = world.find("@Mira parser");
    assert_eq!(both.hits.len(), 2);
    assert!(both.hits.iter().all(|hit| hit.owner.clash));
    assert!(hit_of(&both, &first).owner.personal);
    assert_eq!(hit_of(&both, &second).owner.own_project.as_deref(), Some("lib"));

    let one = world.find(&format!("@{of_lib} parser"));
    assert_eq!(tasks_of(&one), vec![second.to_string()]);
    assert!(!one.hits[0].owner.clash);
    assert_eq!(world.find(&format!("@{personal} @{of_lib} parser")).hits.len(), 2);
    // Both required: the assistant of `lib` has nothing in `app`.
    assert!(world.find(&format!("@{of_lib} #app parser")).hits.is_empty());
}

#[test]
fn filters_alone_list_the_tasks_they_let_through_newest_first() {
    let mut world = World::new("find-list");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let mira = world.personal("Mira", &[&app, &lib]);
    let old = world.add(Spec::new(&mira, &app).title("Old work").made(1_000));
    let new = world.add(Spec::new(&mira, &app).title("New work").made(1_200));
    let elsewhere = world.add(Spec::new(&mira, &lib).title("Library work").made(1_100));
    let found = world.find("#app");
    assert_eq!(tasks_of(&found), vec![new.to_string(), old.to_string()]);
    assert!(found.hits.iter().all(|hit| hit.words.is_none() && hit.part == Part::Assignment && hit.marks.is_empty()));
    assert_eq!(found.hits[0].sentence, "New work");
    assert_eq!(world.find("@mira").hits.len(), 3);
    assert!(!tasks_of(&found).contains(&elsewhere.to_string()));
    // Nothing typed at all lists them all.
    assert_eq!(world.find("").hits.len(), 3);
}

#[test]
fn more_of_the_words_themselves_comes_first_and_of_as_many_the_newest() {
    let mut world = World::new("find-rank");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let begins = world.add(Spec::new(&mira, &app).title("Refactoring the parser").made(1_300));
    let itself = world.add(Spec::new(&mira, &app).title("Refactor the parser").made(1_100));
    let older = world.add(Spec::new(&mira, &app).title("Refactor the parser again").made(1_000));
    let found = world.find("refactor parser");
    assert_eq!(tasks_of(&found), vec![itself.to_string(), older.to_string(), begins.to_string()]);
}

#[test]
fn the_rows_are_cut_to_a_limit_and_the_rest_is_counted() {
    let mut world = World::new("find-limit");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    for n in 0..5 {
        world.add(Spec::new(&mira, &app).title(&format!("Check the parser {n}")).made(1_000 + n));
    }
    let library = Library::at(world.people(), world.tasks(), world.ground.clone()).limited(Limits { rows: 2, ..Limits::default() });
    let found = crate::task_find::port::Tasks::find(&library, "parser", None, &std::sync::atomic::AtomicBool::new(false));
    assert_eq!(found.hits.len(), 2);
    assert_eq!(found.more, 3);
    // The newest are the ones that are given.
    assert_eq!(found.hits[0].sentence, "Check the parser 4");
}

#[test]
fn with_no_assistant_nothing_is_looked_through_and_nothing_is_made_up() {
    let world = World::new("find-none");
    let found = world.find("parser");
    assert!(found.hits.is_empty());
    assert_eq!(found.said, Said::NoAssistants);
}

#[test]
fn a_look_that_finds_nothing_says_what_was_typed_wrong_and_otherwise_nothing() {
    let mut world = World::new("find-said");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Check the parser"));
    assert_eq!(world.find("gearbox").said, Said::Nothing);
    assert_eq!(world.find("@zed parser").said, Said::NoSuchAssistant("zed".into()));
    assert_eq!(world.find("#none parser").said, Said::NoSuchProject("none".into()));
    assert_eq!(world.find("ab").said, Said::TooShort);
}

#[test]
fn a_task_that_may_not_be_looked_at_is_not_matched_counted_or_read() {
    let mut world = World::new("find-hidden");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    world.add(Spec::new(&mira, &app).title("Check the zebra parser").child("thr-1"));
    let threads = index(vec![thread(Product::Claude, "thr-1", &[(Who::You, "Check the zebra."), (Who::Agent, "The zebra is fine.")])]);
    assert_eq!(world.library_find("zebra", Some(&threads)).hits.len(), 1);

    let seen = world.assistant(&mira).revision;
    world.people().archive(&mira, seen).unwrap();
    let found = world.library_find("zebra", Some(&threads));
    assert!(found.hits.is_empty());
    assert_eq!(found.more, 0);
    assert_eq!(found.looked, 0);
    assert!(found.skipped.is_empty());
    // And nothing says that there is something: the same as if there never was.
    assert_eq!(found.said, Said::NoAssistants);
}

#[test]
fn unsearchable_input_does_not_list_assignments_and_can_be_corrected() {
    let mut world = World::new("find-symbols");
    let folder = world.folder("module");
    let owner = world.personal("Rowan", &[&folder]);
    let task = world.add(Spec::new(&owner, &folder).title("Measure latency"));
    for typed in ["...", "＠", "#module **", "@Rowan /"] {
        let found = world.find(typed);
        assert!(found.hits.is_empty());
        assert_eq!(found.said, Said::TooShort);
    }
    assert_eq!(tasks_of(&world.find("#module")), vec![task.to_string()]);
    assert_eq!(tasks_of(&world.find("@Rowan latency")), vec![task.to_string()]);
}

#[test]
fn a_withheld_answer_cannot_resurface_through_the_index_or_displace_a_public_reply() {
    let mut world = World::new("find-private-answer");
    let folder = world.folder("build");
    let owner = world.personal("Rowan", &[&folder]);
    let hidden = "Verification code for the amber checkpoint";
    let task = world.add(Spec::new(&owner, &folder).title("Run checks").child("local-review").report(hidden));
    let threads = index(vec![thread(Product::Claude, "local-review", &[
        (Who::You, "Run checks"), (Who::Agent, hidden), (Who::Agent, "Checkpoint completed"),
    ])]);
    for source in [None, Some(&threads)] {
        assert!(world.library_find("amber", source).hits.is_empty());
    }
    let found = world.library_find("checkpoint", Some(&threads));
    let hit = hit_of(&found, &task);
    let Source::Message(message) = &hit.source else { panic!() };
    assert_eq!(message.nth, 1);
    assert!(!hit.sentence.contains("amber"));
}
