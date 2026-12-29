//! What is typed after the prefix: words, `@assistant` and `#project`, by name and by id.

use super::fixtures::*;
use crate::task_find::hit::Said;
use super::query::{Only, Query};
use crate::assistants::id::{AssistantId, ProjectId};
use std::collections::BTreeSet;

fn parse(world: &World, typed: &str) -> Query {
    Query::parse(typed, &world.people().read())
}

fn assistants(ids: &[&AssistantId]) -> Only<AssistantId> {
    Only::Of(ids.iter().map(|id| (*id).clone()).collect::<BTreeSet<_>>())
}

fn projects(ids: &[&ProjectId]) -> Only<ProjectId> {
    Only::Of(ids.iter().map(|id| (*id).clone()).collect::<BTreeSet<_>>())
}

#[test]
fn words_alone_have_no_filter_at_all() {
    let world = World::new("query-plain");
    let query = parse(&world, "refactor the parser");
    assert!(query.words.is_some());
    assert_eq!(query.assistants, Only::Any);
    assert_eq!(query.projects, Only::Any);
    assert_eq!(query.said, Said::Nothing);
    assert!(!query.is_open());
}

#[test]
fn nothing_typed_is_open() {
    let world = World::new("query-open");
    assert!(parse(&world, "").is_open());
    assert!(parse(&world, "   ").is_open());
}

#[test]
fn an_assistant_is_named_by_its_whole_name_before_a_beginning_of_a_name() {
    let world = World::new("query-names");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let miranda = world.personal("Miranda", &[&app]);
    let whole = parse(&world, "@mira parser");
    assert_eq!(whole.assistants, assistants(&[&mira]));
    assert_eq!(whole.words.as_ref().unwrap().list(), vec!["parser"]);
    let begins = parse(&world, "@mir");
    assert_eq!(begins.assistants, assistants(&[&mira, &miranda]));
    assert_eq!(begins.words, None);
    assert_eq!(begins.said, Said::Nothing);
}

#[test]
fn a_name_with_a_space_is_typed_in_quotes_and_letters_do_not_matter() {
    let world = World::new("query-quoted");
    let app = world.folder("app");
    let reviewer = world.personal("Code Reviewer", &[&app]);
    let query = parse(&world, "@\"code reviewer\" parser");
    assert_eq!(query.assistants, assistants(&[&reviewer]));
    assert_eq!(query.words.unwrap().list(), vec!["parser"]);
    // The quote that is never closed takes the rest, and the look is still of that name.
    assert_eq!(parse(&world, "@\"CODE REV").assistants, assistants(&[&reviewer]));
}

#[test]
fn an_id_typed_whole_names_one_assistant_whatever_the_others_are_called() {
    let world = World::new("query-id");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let personal = world.personal("Mira", &[&app]);
    let of_lib = world.of_project("Mira", &lib);
    let by_name = parse(&world, "@Mira");
    assert_eq!(by_name.assistants, assistants(&[&personal, &of_lib]));
    assert_eq!(parse(&world, &format!("@{}", of_lib)).assistants, assistants(&[&of_lib]));
    assert_eq!(parse(&world, &format!("@{}", personal)).assistants, assistants(&[&personal]));
}

#[test]
fn a_name_that_nobody_has_finds_nothing_and_does_not_widen_the_look() {
    let world = World::new("query-unknown");
    let app = world.folder("app");
    world.personal("Mira", &[&app]);
    let query = parse(&world, "@Zed parser");
    assert_eq!(query.assistants, Only::Of(BTreeSet::new()));
    assert_eq!(query.said, Said::NoSuchAssistant("Zed".into()));
    // An id that is shaped right and belongs to no assistant is nobody's either.
    let nobody = format!("@asst-{:032x}", 7);
    assert_eq!(parse(&world, &nobody).assistants, Only::Of(BTreeSet::new()));
}

#[test]
fn an_old_name_of_a_renamed_assistant_goes_to_nobody_and_says_who_has_it_now() {
    let world = World::new("query-renamed");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let seen = world.assistant(&mira).revision;
    world.people().rename(&mira, "Mara", seen).unwrap();
    let new = parse(&world, "@Mara");
    assert_eq!(new.assistants, assistants(&[&mira]));
    let old = parse(&world, "@Mira");
    assert_eq!(old.assistants, Only::Of(BTreeSet::new()));
    assert_eq!(old.said, Said::Renamed { was: "Mira".into(), now: vec!["Mara".into()] });
    // The id is what stays.
    assert_eq!(parse(&world, &format!("@{mira}")).assistants, assistants(&[&mira]));
}

#[test]
fn an_assistant_that_is_put_away_has_no_name_to_be_found_by() {
    let world = World::new("query-archived");
    let app = world.folder("app");
    let mira = world.personal("Mira", &[&app]);
    let seen = world.assistant(&mira).revision;
    world.people().archive(&mira, seen).unwrap();
    let query = parse(&world, "@Mira");
    assert_eq!(query.assistants, Only::Of(BTreeSet::new()));
    assert_eq!(query.said, Said::NoSuchAssistant("Mira".into()));
    assert_eq!(parse(&world, &format!("@{mira}")).assistants, Only::Of(BTreeSet::new()));
}

#[test]
fn projects_are_named_by_the_name_of_their_folder_and_two_of_a_name_are_both_meant() {
    let world = World::new("query-projects");
    let first = world.folder("one/app");
    let second = world.folder("two/app");
    let other = world.folder("three/other");
    world.personal("Mira", &[&first, &second, &other]);
    let both = parse(&world, "#app parser");
    assert_eq!(both.projects, projects(&[&first.project, &second.project]));
    assert_eq!(both.words.unwrap().list(), vec!["parser"]);
    assert_eq!(parse(&world, &format!("#{}", second.project)).projects, projects(&[&second.project]));
    assert_eq!(parse(&world, "#oth").projects, projects(&[&other.project]));
    let none = parse(&world, "#nothing");
    assert_eq!(none.projects, Only::Of(BTreeSet::new()));
    assert_eq!(none.said, Said::NoSuchProject("nothing".into()));
}

#[test]
fn filters_of_one_kind_are_either_and_of_two_kinds_both() {
    let world = World::new("query-both");
    let app = world.folder("app");
    let lib = world.folder("lib");
    let mira = world.personal("Mira", &[&app, &lib]);
    let ann = world.personal("Ann", &[&app]);
    let query = parse(&world, "@mira @ann #lib");
    assert_eq!(query.assistants, assistants(&[&mira, &ann]));
    assert_eq!(query.projects, projects(&[&lib.project]));
    assert!(query.assistants.admits(&ann) && query.assistants.admits(&mira));
    assert!(!query.projects.admits(&app.project));
}

#[test]
fn words_that_are_too_short_to_look_for_are_said_so() {
    let world = World::new("query-short");
    assert_eq!(parse(&world, "a").said, Said::TooShort);
    assert_eq!(parse(&world, "to it").said, Said::TooShort);
    // A filter and no words is a list, not a mistake.
    assert_eq!(parse(&world, "@x").said, Said::NoSuchAssistant("x".into()));
}

#[test]
fn a_lone_sign_is_only_a_character_of_the_words() {
    let world = World::new("query-signs");
    let query = parse(&world, "@ # parser");
    assert_eq!(query.assistants, Only::Any);
    assert_eq!(query.projects, Only::Any);
    assert_eq!(query.words.unwrap().list(), vec!["parser"]);
}
