//! The fourth pass of the audit `night_hostile_sessions`: the cell of the list that says one session twice, which a paging agent or two folders of a project do (an answer that
//! lists the same id twice is one row, with the words and the time of the later of the two, and a copy that has a time is later than one that has none), for the list that the
//! chat shows (`shown`), the one that is made for the Earlier list (`earlier`), the lookup of a session (`has_content`) and the listing for one product (`sessions_in`).

use super::*;
use crate::testkit::scratch::Scratch;
use std::collections::HashSet;

fn said_in(root: &Path, id: &str, title: &str, at: Option<u64>) -> Said {
    Said { agent: String::new(), id: id.into(), cwd: root.to_string_lossy().into_owned(), title: Some(title.into()), at }
}

fn cache_of(agent: &str, root: &Path, sessions: Vec<Said>) -> Cache {
    Cache { agent: agent.into(), root: root.to_string_lossy().into_owned(), machine: None, when: 1_700_000_000, sessions }
}

fn ids(rows: &[Said]) -> Vec<&str> {
    rows.iter().map(|said| said.id.as_str()).collect()
}

#[test]
fn a_session_that_an_agent_lists_twice_is_one_row_and_the_newer_of_the_two_says_what_it_is_called() {
    let scratch = Scratch::new("asked-twice");
    let root = scratch.create().to_path_buf();
    let old = said_in(&root, "s-1", "old words", Some(1_700_000_100));
    let new = said_in(&root, "s-1", "new words", Some(1_700_000_900));
    for order in [vec![old.clone(), new.clone()], vec![new.clone(), old.clone()]] {
        let caches = [cache_of("Droid", &root, order)];
        let rows = shown(&caches, std::slice::from_ref(&root), &HashSet::new(), 100).rows;
        assert_eq!(ids(&rows), ["s-1"], "one session is one row");
        assert_eq!(rows[0].title.as_deref(), Some("new words"), "the row is the copy that has the later time");
        assert_eq!(rows[0].at, Some(1_700_000_900));
    }
}

#[test]
fn a_session_that_two_answers_list_is_one_row_and_the_copy_with_a_time_is_the_one_that_shows() {
    let scratch = Scratch::new("asked-twice-two-answers");
    let root = scratch.create().to_path_buf();
    let inner = root.join("app");
    std::fs::create_dir_all(&inner).unwrap();
    let without = said_in(&root, "s-1", "a title", None);
    let with = said_in(&root, "s-1", "a title", Some(1_700_000_900));
    let caches = [cache_of("Grok", &root, vec![without]), cache_of("Grok", &inner, vec![with])];
    let rows = shown(&caches, std::slice::from_ref(&root), &HashSet::new(), 100).rows;
    assert_eq!(ids(&rows), ["s-1"]);
    assert_eq!(rows[0].at, Some(1_700_000_900), "the row that has a time is not hidden by the one that has none");
}

#[test]
fn one_id_that_two_agents_say_is_two_rows_and_not_one() {
    let scratch = Scratch::new("asked-twice-two-agents");
    let root = scratch.create().to_path_buf();
    let caches = [
        cache_of("Droid", &root, vec![said_in(&root, "s-1", "one", Some(1_700_000_100))]),
        cache_of("Devin", &root, vec![said_in(&root, "s-1", "two", Some(1_700_000_200))]),
    ];
    let rows = shown(&caches, std::slice::from_ref(&root), &HashSet::new(), 100).rows;
    assert_eq!(rows.len(), 2, "two agents have two sessions even where they number them alike: {rows:?}");
}

#[test]
fn a_session_that_the_earlier_list_gets_twice_from_one_agent_is_one_row_with_the_later_time() {
    let scratch = Scratch::new("asked-twice-earlier");
    let dir = scratch.create().to_path_buf().join("kept");
    let root = scratch.create().to_path_buf().join("work");
    std::fs::create_dir_all(&root).unwrap();
    let cache = cache_of(
        "Cursor Agent",
        &root,
        vec![said_in(&root, "s-1", "old words", Some(1_700_000_100)), said_in(&root, "s-1", "new words", Some(1_700_000_900))],
    );
    save(&dir, &cache).unwrap();
    let rows = earlier(&dir, &root, &HashSet::new(), 100);
    assert_eq!(rows.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["s-1"]);
    assert_eq!(rows[0].title, "new words");
}

#[test]
fn a_session_that_a_cache_lists_twice_is_found_by_the_lookup_and_by_the_listing_for_a_product_as_one() {
    let scratch = Scratch::new("asked-twice-in");
    let dir = scratch.create().to_path_buf().join("kept");
    let root = scratch.create().to_path_buf().join("work");
    std::fs::create_dir_all(&root).unwrap();
    let cache = cache_of(
        "Cursor Agent",
        &root,
        vec![said_in(&root, "s-1", "old words", Some(1_700_000_100)), said_in(&root, "s-1", "new words", Some(1_700_000_900))],
    );
    save(&dir, &cache).unwrap();
    assert!(has_content(&dir, "Cursor Agent", &root, "s-1"));
    let product = Product::named("Cursor Agent").expect("Cursor Agent is a product");
    let found = sessions_in(product, &dir, std::slice::from_ref(&root), crate::sessions::Reach::ALL);
    assert_eq!(found.iter().map(|past| past.id.as_str()).collect::<Vec<_>>(), ["s-1"]);
    assert_eq!(found[0].title, "new words");
}
