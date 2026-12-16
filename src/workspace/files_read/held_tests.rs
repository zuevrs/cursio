//! What the one search is told of the files of a project by the readers that have them (`held`), without a window: a list that was read whole is the answer, a list that is not whole is only what is
//! known, a failure stays in sight until a list comes, and a read is begun when none is on its way and the failure is old enough to ask again. The words are not here: which state it is is what is asked.

use super::*;

fn list(files: &[&str], partial: bool) -> FilesIndex {
    FilesIndex { root: PathBuf::from("/project"), files: Arc::new(files.iter().map(|name| name.to_string()).collect()), at: Instant::now(), partial }
}

/// A read that failed `ago` before now.
fn failed(why: &str, ago: Duration) -> IndexFailure {
    IndexFailure { root: PathBuf::from("/project"), why: why.to_string(), at: widgets::now().checked_sub(ago).unwrap_or_else(widgets::now) }
}

fn nothing<'a>() -> Facts<'a> {
    Facts { card: None, own: None, own_old: false, failed: None, reading: false }
}

#[test]
fn a_list_that_the_panel_read_whole_is_the_answer_whatever_else_is_known() {
    let (card, old) = (list(&["early.rs", "sub/later.rs"], false), failed("no route", RETRY_AFTER * 4));
    let held = held(&Facts { card: Some(&card), failed: Some(&old), reading: true, ..nothing() });
    assert_eq!(held.read, FilesRead::Whole);
    assert_eq!(held.files.len(), 2);
    assert!(!held.ask, "nothing is read for a list that is there");
}

#[test]
fn a_list_that_the_search_read_is_whole_and_is_read_again_only_when_it_is_old_and_nothing_is_on_its_way() {
    let own = list(&["early.rs"], false);
    let fresh = held(&Facts { own: Some(&own), ..nothing() });
    assert_eq!((fresh.read, fresh.ask), (FilesRead::Whole, false));
    let old = held(&Facts { own: Some(&own), own_old: true, ..nothing() });
    assert_eq!((old.read, old.ask), (FilesRead::Whole, true));
    let busy = held(&Facts { own: Some(&own), own_old: true, reading: true, ..nothing() });
    assert!(!busy.ask, "one read at a time");
    // A refresh that failed lost nothing: the list that was read stays the answer, and it is not asked again at every look.
    let lost = failed("no route", Duration::ZERO);
    let kept = held(&Facts { own: Some(&own), own_old: true, failed: Some(&lost), ..nothing() });
    assert_eq!((kept.read, kept.ask, kept.files.len()), (FilesRead::Whole, false, 1));
}

#[test]
fn what_the_tree_has_read_is_only_what_is_known_while_the_rest_is_on_its_way() {
    let card = list(&["early.rs"], true);
    let held = held(&Facts { card: Some(&card), reading: true, ..nothing() });
    assert_eq!(held.read, FilesRead::Reading);
    assert_eq!(*held.files, ["early.rs".to_string()], "the files that are known stay listed, so that a match among them can be picked");
    assert!(!held.ask);
}

#[test]
fn with_nothing_read_and_nothing_on_its_way_a_read_begins_and_what_is_said_is_that_it_is_read() {
    let held = held(&nothing());
    assert_eq!(held.read, FilesRead::Reading);
    assert!(held.files.is_empty());
    assert!(held.ask);
}

#[test]
fn a_failure_is_told_and_is_neither_a_list_nor_an_empty_one() {
    let card = list(&["early.rs"], true);
    let fresh = failed("no route to the computer", Duration::ZERO);
    let held = held(&Facts { card: Some(&card), failed: Some(&fresh), ..nothing() });
    assert_eq!(held.read, FilesRead::Failed("no route to the computer".to_string()));
    assert_eq!(held.files.len(), 1, "what was known stays listed");
    assert!(!held.ask, "a read that has just failed is not asked again at once");
}

#[test]
fn a_failure_is_asked_again_when_it_is_old_and_stays_in_sight_while_that_goes_on() {
    let old = failed("no route", RETRY_AFTER + Duration::from_secs(1));
    let again = held(&Facts { failed: Some(&old), ..nothing() });
    assert_eq!(again.read, FilesRead::Failed("no route".to_string()));
    assert!(again.ask);
    let on_its_way = held(&Facts { failed: Some(&old), reading: true, ..nothing() });
    assert_eq!(on_its_way.read, FilesRead::Failed("no route".to_string()), "the retry is not told as a read until it has come back");
    assert!(!on_its_way.ask);
}

#[test]
fn a_failure_before_a_list_is_mended_by_the_list() {
    let (own, old) = (list(&["early.rs"], false), failed("no route", RETRY_AFTER * 2));
    let held = held(&Facts { own: Some(&own), failed: Some(&old), ..nothing() });
    assert_eq!(held.read, FilesRead::Whole);
}

#[test]
fn the_keys_stay_on_the_file_they_were_moved_to_when_the_list_is_found_again() {
    let mut panel = FilesPanel::default();
    panel.index = Some(list(&["early.rs", "zeta.rs", "sub/early.rs"], false));
    panel.found = vec![0, 1];
    panel.pick = 1;
    let kept = panel.picked_name();
    assert_eq!(kept.as_deref(), Some("zeta.rs"));
    // The longer list ranks another file between them: the keys follow the file, not the place.
    panel.found = vec![0, 2, 1];
    panel.pick_name(kept);
    assert_eq!(panel.pick, 2);
    // A file that is no longer found leaves the keys where they were.
    panel.found = vec![0];
    panel.pick_name(Some("zeta.rs".to_string()));
    assert_eq!(panel.pick, 2);
}

#[test]
fn the_best_match_is_not_held_on_to_so_a_better_one_that_comes_takes_the_place() {
    let mut panel = FilesPanel::default();
    panel.index = Some(list(&["early.rs", "sub/early.rs"], false));
    panel.found = vec![1, 0];
    panel.pick = 0;
    assert_eq!(panel.picked_name(), None, "the keys that were never moved follow the best match");
}
