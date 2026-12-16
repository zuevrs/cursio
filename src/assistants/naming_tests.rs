//! Names: what makes two names one, whom typed words mean, and what a rename leaves behind.

use super::Fault;
use super::fixtures::{empty, of_project, personal, place, store_at};
use super::id::{AssistantId, ProjectId};
use super::names::{MOST_NAME, NameFault};
use super::naming::{Context, MOST_FORMER_NAMES, Mention};
use super::record::{Assistant, Draft};
use std::path::Path;

fn project(root: &str) -> ProjectId {
    ProjectId::of("", Path::new(root))
}

fn in_project(project: &ProjectId) -> Context<'_> {
    Context { project: Some(project) }
}

fn ids(found: &[&Assistant]) -> Vec<AssistantId> {
    found.iter().map(|one| one.id.clone()).collect()
}

/// What a mention came to, as a word and the ids that are in it, for a test to compare.
fn came_to(mention: &Mention<'_>) -> (&'static str, Vec<AssistantId>) {
    match mention {
        Mention::One(one) => ("one", vec![one.id.clone()]),
        Mention::Several(found) => ("several", ids(found)),
        Mention::Renamed(found) => ("renamed", ids(found)),
        Mention::Nobody => ("nobody", Vec::new()),
    }
}

#[test]
fn two_names_are_one_whatever_their_case_their_accent_form_or_spaces() {
    let mut all = empty();
    let first = all.create(personal("Caf\u{e9} Reviewer"), 1).unwrap();
    for name in ["caf\u{e9} reviewer", "CAF\u{c9}   REVIEWER", " Cafe\u{301} Reviewer ", "Caf\u{e9}\u{a0}Reviewer"] {
        assert_eq!(all.create(personal(name), 2), Err(Fault::NameTaken { by: first.clone() }), "{name:?}");
    }
    // The dotted capital of Turkish, and the plain letter that a keyboard without it types.
    let dotted = all.create(personal("\u{130}stanbul"), 3).unwrap();
    for name in ["istanbul", "ISTANBUL", "\u{130}STANBUL"] {
        assert_eq!(all.create(personal(name), 4), Err(Fault::NameTaken { by: dotted.clone() }), "{name:?}");
    }
    assert_eq!(all.all().len(), 2, "a name that was refused made nothing");
}

#[test]
fn the_same_word_is_one_name_in_a_scope_and_two_names_in_two_scopes() {
    let mut all = empty();
    let mine = all.create(personal("Reviewer"), 1).unwrap();
    let in_a = all.create(of_project("Reviewer", "/work/a"), 1).unwrap();
    all.create(of_project("Reviewer", "/work/b"), 1).unwrap();
    assert_eq!(all.all().len(), 3);
    assert_eq!(all.create(personal("reviewer"), 2), Err(Fault::NameTaken { by: mine }));
    assert_eq!(all.create(of_project("REVIEWER", "/work/a"), 2), Err(Fault::NameTaken { by: in_a }));
}

#[test]
fn a_name_with_something_in_it_that_cannot_be_seen_or_said_is_refused() {
    let mut all = empty();
    let refused = [
        ("", NameFault::Empty),
        ("  \u{a0} ", NameFault::Empty),
        ("two\nlines", NameFault::Control),
        ("a\tb", NameFault::Control),
        ("Rev\u{200b}iewer", NameFault::Hidden),
        ("Reviewer\u{200d}", NameFault::Hidden),
        ("\u{202e}Reviewer", NameFault::Hidden),
        ("Rev\u{e0041}iewer", NameFault::Hidden),
        ("Re\u{ad}viewer", NameFault::Hidden),
        ("Review@r", NameFault::At),
    ];
    for (name, fault) in refused {
        assert_eq!(all.create(personal(name), 1), Err(Fault::Name(fault)), "{name:?}");
    }
    assert!(all.all().is_empty());
}

#[test]
fn names_of_other_scripts_and_emoji_that_are_joined_are_kept_as_they_are_written() {
    let mut all = empty();
    for name in [
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} Family",
        "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}",
        "\u{4e2d}\u{6587} \u{540d}\u{524d}",
        "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f} England",
        "\u{41a}\u{43e}\u{434} \u{440}\u{435}\u{432}\u{44c}\u{44e}",
    ] {
        let id = all.create(personal(name), 1).unwrap_or_else(|fault| panic!("{name:?}: {fault}"));
        assert_eq!(all.get(&id).unwrap().name, name, "kept as it was written");
    }
}

#[test]
fn a_name_may_have_forty_letters_as_a_person_counts_them_and_no_more() {
    let mut all = empty();
    let letters = |count: usize| "x\u{301}".repeat(count);
    assert!(all.create(personal(&letters(MOST_NAME)), 1).is_ok(), "forty letters with an accent each are forty letters, though they are eighty characters");
    assert_eq!(all.create(personal(&letters(MOST_NAME + 1)), 1), Err(Fault::Name(NameFault::TooLong { most: MOST_NAME })));
}

#[test]
fn words_that_are_longer_than_any_that_is_kept_are_refused_whole() {
    let mut all = empty();
    assert_eq!(all.create(personal(&"n".repeat(10_000)), 1), Err(Fault::Name(NameFault::TooLong { most: MOST_NAME })));
    let long_role = Draft { role: "r".repeat(10_000), ..personal("Reviewer") };
    assert!(matches!(all.create(long_role, 1), Err(Fault::Text(words)) if words.contains("role")));
    assert!(all.all().is_empty());
}

#[test]
fn a_mention_names_an_assistant_by_its_whole_name_and_by_nothing_less() {
    let mut all = empty();
    let code = all.create(personal("Code Reviewer"), 1).unwrap();
    let plain = all.create(personal("Reviewer"), 1).unwrap();
    let none = Context::default();
    assert_eq!(came_to(&all.mention("code reviewer", none)), ("one", vec![code.clone()]));
    assert_eq!(came_to(&all.mention("  CODE\u{a0}REVIEWER ", none)), ("one", vec![code.clone()]));
    assert_eq!(came_to(&all.mention("reviewer", none)), ("one", vec![plain.clone()]));
    for words in ["", "   ", "Review", "Code", "Reviewers", "Rev\u{200b}iewer"] {
        assert_eq!(all.mention(words, none), Mention::Nobody, "{words:?}");
    }
    assert_eq!(ids(&all.suggest("rev", none)), vec![plain.clone()]);
    assert_eq!(ids(&all.suggest("CODE ", none)), vec![code.clone()]);
    assert_eq!(ids(&all.suggest("", none)), vec![code, plain], "no start lists them all, in the order they were made");
}

#[test]
fn a_word_that_two_assistants_have_where_the_person_is_names_both_and_picks_none() {
    let mut all = empty();
    let mine = all.create(personal("Reviewer"), 1).unwrap();
    let in_a = all.create(of_project("Reviewer", "/work/a"), 1).unwrap();
    let in_b = all.create(of_project("reviewer", "/work/b"), 1).unwrap();
    let only_a = all.create(of_project("Planner", "/work/a"), 1).unwrap();
    let (a, b, c) = (project("/work/a"), project("/work/b"), project("/work/c"));
    assert_eq!(came_to(&all.mention("Reviewer", in_project(&a))), ("several", vec![mine.clone(), in_a]));
    assert_eq!(came_to(&all.mention("Reviewer", in_project(&b))), ("several", vec![mine.clone(), in_b]));
    assert_eq!(came_to(&all.mention("Reviewer", in_project(&c))), ("one", vec![mine.clone()]));
    assert_eq!(came_to(&all.mention("Reviewer", Context::default())), ("one", vec![mine]));
    // What a Project made for itself cannot be reached from outside it.
    assert_eq!(came_to(&all.mention("Planner", in_project(&a))), ("one", vec![only_a]));
    assert_eq!(all.mention("Planner", in_project(&b)), Mention::Nobody);
    assert_eq!(all.mention("Planner", Context::default()), Mention::Nobody);
}

#[test]
fn a_renamed_assistant_is_the_same_assistant_under_its_new_name() {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 10).unwrap();
    all.rename(&id, "Auditor", 1, 20).unwrap();
    let one = all.get(&id).unwrap();
    assert_eq!((one.name.as_str(), one.revision, one.made, one.changed), ("Auditor", 2, 10, 20));
    assert_eq!(one.former_names, ["Reviewer"]);
    assert_eq!(came_to(&all.mention("auditor", Context::default())), ("one", vec![id.clone()]));
    // The old name goes to no one: it says who is called what now.
    assert_eq!(came_to(&all.mention("Reviewer", Context::default())), ("renamed", vec![id]));
}

#[test]
fn a_new_assistant_is_not_given_the_name_of_one_that_was_renamed_until_that_one_lets_go_of_it() {
    let mut all = empty();
    let old = all.create(personal("Reviewer"), 1).unwrap();
    all.rename(&old, "Auditor", 1, 2).unwrap();
    assert_eq!(all.create(personal("reviewer"), 3), Err(Fault::NameWasUsed { by: old.clone() }));
    let other = all.create(personal("Planner"), 3).unwrap();
    assert_eq!(all.rename(&other, "Reviewer", 1, 4), Err(Fault::NameWasUsed { by: old.clone() }));
    // A name of another scope is another name.
    assert!(all.create(of_project("Reviewer", "/work/a"), 4).is_ok());

    all.release_former_name(&old, "REVIEWER", 5).unwrap();
    let new = all.create(personal("Reviewer"), 6).unwrap();
    assert_ne!(new, old);
    assert_eq!(came_to(&all.mention("Reviewer", Context::default())), ("one", vec![new]));
    let kept = all.get(&old).unwrap();
    assert_eq!((kept.name.as_str(), kept.former_names.len()), ("Auditor", 0), "what was tied to the id is still tied to the assistant that it was made for");
}

#[test]
fn a_release_of_a_name_that_it_never_had_changes_nothing() {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    all.release_former_name(&id, "Nothing", 2).unwrap();
    all.release_former_name(&id, "Reviewer", 2).unwrap();
    let one = all.get(&id).unwrap();
    assert_eq!((one.name.as_str(), one.revision, one.changed), ("Reviewer", 1, 1), "its own name is not a former one");
}

#[test]
fn a_rename_from_a_view_that_is_out_of_date_is_refused_and_changes_nothing() {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    assert_eq!(all.rename(&id, "Auditor", 0, 2), Err(Fault::Stale { revision: 1 }));
    assert_eq!(all.get(&id).unwrap().name, "Reviewer");
    all.rename(&id, "Auditor", 1, 2).unwrap();
    assert_eq!(all.rename(&id, "Checker", 1, 3), Err(Fault::Stale { revision: 2 }));
    assert_eq!(all.rename(&id, "Checker", 2, 3), Ok(()));
}

#[test]
fn a_rename_to_a_name_that_is_taken_is_refused_and_changes_nothing() {
    let mut all = empty();
    let reviewer = all.create(personal("Reviewer"), 1).unwrap();
    let planner = all.create(personal("Planner"), 1).unwrap();
    assert_eq!(all.rename(&planner, "reviewer", 1, 2), Err(Fault::NameTaken { by: reviewer }));
    assert_eq!(all.rename(&planner, "  ", 1, 2), Err(Fault::Name(NameFault::Empty)));
    assert_eq!(all.rename(&planner, "Plan@ner", 1, 2), Err(Fault::Name(NameFault::At)));
    let one = all.get(&planner).unwrap();
    assert_eq!((one.name.as_str(), one.revision, one.former_names.len()), ("Planner", 1, 0));
}

#[test]
fn a_rename_that_only_changes_how_the_name_is_written_leaves_no_former_name() {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    all.rename(&id, "REVIEWER", 1, 2).unwrap();
    let one = all.get(&id).unwrap();
    assert_eq!((one.name.as_str(), one.revision, one.changed), ("REVIEWER", 2, 2));
    assert!(one.former_names.is_empty(), "it is the same name");
    // The same name again is no change at all.
    all.rename(&id, "  REVIEWER ", 2, 3).unwrap();
    let one = all.get(&id).unwrap();
    assert_eq!((one.revision, one.changed), (2, 2));
}

#[test]
fn an_assistant_that_is_called_by_a_name_of_its_own_again_has_it_no_more_as_a_former_name() {
    let mut all = empty();
    let id = all.create(personal("Reviewer"), 1).unwrap();
    all.rename(&id, "Auditor", 1, 2).unwrap();
    all.rename(&id, "reviewer", 2, 3).unwrap();
    let one = all.get(&id).unwrap();
    assert_eq!((one.name.as_str(), one.revision), ("reviewer", 3));
    assert_eq!(one.former_names, ["Auditor"]);
}

#[test]
fn only_the_last_former_names_are_kept_and_an_older_one_is_free_again() {
    let mut all = empty();
    let id = all.create(personal("N0"), 1).unwrap();
    for n in 1..=12 {
        let seen = all.get(&id).unwrap().revision;
        all.rename(&id, &format!("N{n}"), seen, 2).unwrap();
    }
    let one = all.get(&id).unwrap();
    assert_eq!(one.former_names.len(), MOST_FORMER_NAMES);
    assert_eq!((one.former_names.first().map(String::as_str), one.former_names.last().map(String::as_str)), (Some("N11"), Some("N4")), "the newest first");
    assert!(all.create(personal("N3"), 3).is_ok(), "a name that fell off the end is free");
    assert_eq!(all.create(personal("N4"), 3), Err(Fault::NameWasUsed { by: id.clone() }));
    assert_eq!(all.create(personal("N12"), 3), Err(Fault::NameTaken { by: id }));
}

#[test]
fn an_archived_assistant_keeps_its_name_for_no_one_and_is_still_reached_by_its_id() {
    let mut all = empty();
    let old = all.create(personal("Reviewer"), 1).unwrap();
    all.assistants[0].archived = Some(5);
    let new = all.create(personal("Reviewer"), 6).unwrap();
    assert_ne!(old, new);
    assert_eq!(came_to(&all.mention("Reviewer", Context::default())), ("one", vec![new]));
    let kept = all.get(&old).unwrap();
    assert_eq!((kept.name.as_str(), kept.archived), ("Reviewer", Some(5)), "what points at the id reaches the assistant that it was made for");
    assert_eq!(all.rename(&old, "Auditor", 1, 7), Err(Fault::Archived(old.clone())));
}

#[test]
fn an_id_that_nothing_has_is_unknown_and_a_change_to_it_changes_nothing() {
    let mut all = empty();
    all.create(personal("Reviewer"), 1).unwrap();
    let ghost = AssistantId::fresh(|_| false).unwrap();
    assert_eq!(all.rename(&ghost, "Auditor", 1, 2), Err(Fault::Unknown(ghost.clone())));
    assert_eq!(all.release_former_name(&ghost, "Reviewer", 2), Err(Fault::Unknown(ghost)));
    assert_eq!(all.all()[0].revision, 1);
}

#[test]
fn a_rename_is_kept_through_a_restart_and_two_renames_from_one_view_do_not_both_win() {
    let path = place("rename");
    let first = store_at(&path);
    let id = first.create(personal("Reviewer")).unwrap();
    first.rename(&id, "Auditor", 1).unwrap();
    assert_eq!(first.rename(&id, "Checker", 1), Err(Fault::Stale { revision: 2 }), "a form that was opened at revision 1 is out of date");
    // A new handle on the same file, as a window that is opened again has.
    let second = store_at(&path);
    let read = second.read();
    let one = read.get(&id).unwrap();
    assert_eq!((one.name.as_str(), one.revision), ("Auditor", 2));
    assert_eq!(second.create(personal("reviewer")), Err(Fault::NameWasUsed { by: id.clone() }));
    assert_eq!(came_to(&read.mention("Reviewer", Context::default())), ("renamed", vec![id.clone()]));
    second.release_former_name(&id, "Reviewer").unwrap();
    assert!(second.create(personal("Reviewer")).is_ok());
}
