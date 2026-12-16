//! A folder that the person gave with the system's dialog, on the page of folders: it is ticked at the top where the newest is, a second one given by hand takes the place of the first, one that
//! the history has already is ticked where it stands, and none is on the page twice.
use super::*;
use crate::testkit::whole;

/// A row of the history: the agent that worked in the folder is its mark.
fn from_history(name: &str) -> Folder {
    let path = PathBuf::from(whole(&format!("/work/{name}")));
    Folder { shown: path.to_string_lossy().into_owned(), path, name: name.to_string(), agent: Some(Product::Claude), ago: "1h ago".to_string() }
}

fn by_hand(name: &str) -> Folder {
    Folder::by_hand(&PathBuf::from(whole(&format!("/other/{name}"))), None)
}

fn names(page: &Pick) -> Vec<&str> {
    page.rows().iter().map(|row| row.name.as_str()).collect()
}

#[test]
fn a_folder_given_by_hand_is_ticked_at_the_top_and_the_history_stays_below_it() {
    let page = Pick::new(vec![from_history("alpha"), from_history("beta")]);
    let chosen = by_hand("gamma");
    let page = Pick::with_chosen(page, chosen.clone());
    assert_eq!(names(&page), ["gamma", "alpha", "beta"]);
    assert_eq!(page.ticked(), 0);
    assert_eq!(page.folder().path, chosen.path);
    assert_eq!(page.rows()[0].agent, None, "no agent worked there: the row has no mark");
}

#[test]
fn a_second_folder_given_by_hand_takes_the_place_of_the_first_and_the_history_is_kept() {
    let page = Pick::with_chosen(Pick::new(vec![from_history("alpha")]), by_hand("one"));
    let page = Pick::with_chosen(Some(page), by_hand("two"));
    assert_eq!(names(&page), ["two", "alpha"]);
    assert_eq!(page.ticked(), 0);
}

#[test]
fn a_folder_that_the_history_has_is_ticked_where_it_stands_and_is_not_added() {
    let page = Pick::new(vec![from_history("alpha"), from_history("beta"), from_history("gamma")]);
    let again = Folder::by_hand(&PathBuf::from(whole("/work/beta")), None);
    let page = Pick::with_chosen(page, again);
    assert_eq!(names(&page), ["alpha", "beta", "gamma"]);
    assert_eq!(page.ticked(), 1);
    assert!(page.rows()[1].agent.is_some(), "the row keeps what the history says of it");
}

#[test]
fn with_no_history_the_folder_given_by_hand_is_the_page() {
    let page = Pick::with_chosen(None, by_hand("only"));
    assert_eq!(names(&page), ["only"]);
    assert_eq!(page.ticked(), 0);
}

#[test]
fn the_same_folder_given_twice_by_hand_is_one_row() {
    let page = Pick::with_chosen(None, by_hand("only"));
    let page = Pick::with_chosen(Some(page), by_hand("only"));
    assert_eq!(names(&page), ["only"]);
}

#[test]
fn what_a_screen_reader_says_of_a_folder_given_by_hand_has_no_agent_and_no_age() {
    let said = by_hand("gamma").spoken();
    assert!(said.starts_with("gamma, "), "{said}");
    assert!(!said.contains("ago") && !said.ends_with(", "), "{said}");
}
