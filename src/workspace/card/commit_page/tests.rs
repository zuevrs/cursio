//! The plan of the page of a commit: which files it lists and how many it leaves out, what it adds up to, what is said where git has not answered or could not, and that its
//! height is the sum of its parts. Plain values, no window: the sizes are the constants of the module, never numbers of this file.

use super::*;
use crate::gitops::{Changed, Commit, Error};

const NOW: i64 = 1_800_000_000;
const OID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn changed(path: &str, kind: Kind, counts: Option<(usize, usize)>) -> Changed {
    Changed { path: path.to_string(), kind, from: None, count: counts.map(|(added, removed)| Count { added, removed, binary: false }) }
}

fn made(files: Vec<Changed>, more: usize, merge: bool) -> Result<Changes, Error> {
    let commit = Commit { oid: OID.to_string(), short: "aaaaaaa".to_string(), subject: "Rename parse to read".to_string(), author: "Ana".to_string(), time: NOW - 22 * 60 };
    Ok(Changes { commit, merge, files, more })
}

fn page_of(got: Option<&Result<Changes, Error>>, most: Option<usize>) -> Page {
    page(&Asked { oid: OID, short: "aaaaaaa", subject: "Rename parse to read", got }, |error| error.to_string(), NOW, most)
}

fn many(count: usize) -> Vec<Changed> {
    (0..count).map(|n| changed(&format!("src/file{n:02}.rs"), Kind::Modified, Some((n + 1, 1)))).collect()
}

#[test]
fn a_commit_git_has_not_answered_for_is_its_head_and_a_line_that_says_it_is_being_read() {
    let page = page_of(None, None);
    assert_eq!((page.short.as_str(), page.subject.as_str(), page.oid.as_str()), ("aaaaaaa", "Rename parse to read", OID), "the head is what the graph said");
    assert_eq!((page.who.clone(), page.age.clone(), page.foot), (None, None, None));
    assert_eq!(page.body, Body::Reading);
    assert_eq!(height(&page_of(None, None)), HEAD + META + LINE + GAP);
}

#[test]
fn the_files_are_listed_in_the_order_git_gave_with_their_counts_and_the_foot_adds_the_lines_up() {
    let got = made(vec![changed("a.rs", Kind::Modified, Some((3, 1))), changed("b.rs", Kind::Added, Some((10, 0)))], 0, false);
    let page = page_of(Some(&got), None);
    let Body::Files { rows, left } = &page.body else { panic!("{:?}", page.body) };
    assert_eq!(rows.iter().map(|file| (file.path.as_str(), file.kind)).collect::<Vec<_>>(), [("a.rs", Kind::Modified), ("b.rs", Kind::Added)]);
    assert_eq!(*left, 0);
    assert_eq!(page.foot, Some(Foot { files: 2, lines: Some((13, 1)), merge: false }));
    assert_eq!(page.who.as_deref(), Some("Ana"));
    assert_eq!(page.age, Some(crate::elapsed::span(22 * 60)), "the age is told as every length of time of the window is");
    assert_eq!(height(&page), HEAD + META + 2.0 * FILE + LINE + GAP, "the head, who made it, a row for each file, the foot, and the gap below");
}

#[test]
fn a_file_that_is_not_text_or_a_list_that_was_cut_leaves_the_lines_out_of_the_foot_and_says_how_many_are_left() {
    let binary = Changed { path: "logo.png".to_string(), kind: Kind::Added, from: None, count: Some(Count { added: 0, removed: 0, binary: true }) };
    let got = made(vec![changed("a.rs", Kind::Modified, Some((3, 1))), binary], 0, false);
    assert_eq!(page_of(Some(&got), None).foot, Some(Foot { files: 2, lines: None, merge: false }));
    let unread = Changed { path: "b.rs".to_string(), kind: Kind::Modified, from: None, count: None };
    let got = made(vec![changed("a.rs", Kind::Modified, Some((3, 1))), unread], 0, false);
    assert_eq!(page_of(Some(&got), None).foot.map(|foot| foot.lines), Some(None), "a file git did not count is not counted as none");
    // The answer itself was cut: its files are what it lists and the others are only counted.
    let got = made(many(3), 5, false);
    let page = page_of(Some(&got), None);
    assert_eq!(page.foot, Some(Foot { files: 8, lines: None, merge: false }));
    let Body::Files { rows, left } = &page.body else { panic!("{:?}", page.body) };
    assert_eq!((rows.len(), *left), (3, 5));
    assert_eq!(height(&page), HEAD + META + 3.0 * FILE + LINE + LINE + GAP, "the files, the line that says how many are left, and the foot");
}

#[test]
fn the_card_lists_a_few_and_counts_what_it_leaves_out_while_the_panel_lists_them_all() {
    let got = made(many(11), 0, false);
    let panel = page_of(Some(&got), None);
    let Body::Files { rows, left } = &panel.body else { panic!("{:?}", panel.body) };
    assert_eq!((rows.len(), *left), (11, 0));
    let card = page_of(Some(&got), Some(MOST_IN_CARD));
    let Body::Files { rows, left } = &card.body else { panic!("{:?}", card.body) };
    assert_eq!((rows.len(), *left), (MOST_IN_CARD, 11 - MOST_IN_CARD));
    assert_eq!(card.foot, panel.foot, "what the commit came to does not depend on how many files are drawn");
    assert_eq!(card_height(&card), HEAD + META + MOST_IN_CARD as f32 * FILE + LINE + LINE + 2.0 * crate::design::card::PAD);
    // A commit of as many files as the card holds leaves none out.
    let got = made(many(MOST_IN_CARD), 0, false);
    let Body::Files { left, .. } = page_of(Some(&got), Some(MOST_IN_CARD)).body else { panic!("a list") };
    assert_eq!(left, 0);
}

#[test]
fn a_file_that_moved_is_one_row_that_names_both_paths_and_the_lines_of_the_move_are_counted_once() {
    let moved = Changed { path: "src/read.rs".to_string(), kind: Kind::Renamed, from: Some("lib/parse.rs".to_string()), count: Some(Count { added: 2, removed: 1, binary: false }) };
    let got = made(vec![moved, changed("b.rs", Kind::Modified, Some((1, 1)))], 0, false);
    let page = page_of(Some(&got), None);
    let Body::Files { rows, left } = &page.body else { panic!("{:?}", page.body) };
    assert_eq!((rows.len(), *left), (2, 0), "one row for the file that moved, and one for the other");
    let (name, rest) = words_of(&rows[0]);
    let rest = rest.unwrap_or_default();
    assert_eq!(name, "read.rs", "the row is named for where the file is now");
    assert!(rest.contains("src/") && rest.contains("lib/parse.rs"), "both paths are named: {rest:?}");
    assert_eq!(words_of(&rows[1]), ("b.rs".to_string(), None), "a file that did not move says nothing of where it was");
    assert_eq!(page.foot, Some(Foot { files: 2, lines: Some((3, 2)), merge: false }), "the lines of the move are counted once");
}

#[test]
fn a_merge_is_the_files_it_brought_in_and_is_marked_so() {
    let got = made(many(2), 0, true);
    assert_eq!(page_of(Some(&got), None).foot.map(|foot| foot.merge), Some(true));
}

#[test]
fn what_git_could_not_say_and_a_commit_that_changed_no_file_are_each_a_line_and_no_list() {
    let failed: Result<Changes, Error> = Err(Error::NoSuchCommit { name: OID.to_string() });
    let page = page_of(Some(&failed), None);
    assert_eq!(page.body, Body::Said(Error::NoSuchCommit { name: OID.to_string() }.to_string()), "the words are the error's own");
    assert_eq!((page.foot, page.who.clone(), page.age.clone()), (None, None, None));
    assert_eq!(height(&page), HEAD + META + LINE + GAP);
    let empty = made(Vec::new(), 0, false);
    let page = page_of(Some(&empty), None);
    assert!(matches!(page.body, Body::Said(_)), "{:?}", page.body);
    assert_eq!(page.foot, None);
    assert_eq!(page.who.as_deref(), Some("Ana"), "it was made by someone all the same");
}

#[test]
fn a_commit_with_no_time_or_no_name_says_what_it_has_and_a_clock_that_is_behind_says_zero() {
    let mut got = made(many(1), 0, false);
    if let Ok(changes) = got.as_mut() {
        changes.commit.time = 0;
        changes.commit.author = "  ".to_string();
    }
    let page = page_of(Some(&got), None);
    assert_eq!((page.who, page.age), (None, None));
    let mut got = made(many(1), 0, false);
    if let Ok(changes) = got.as_mut() {
        changes.commit.time = NOW + 3600;
    }
    assert_eq!(page_of(Some(&got), None).age, Some(crate::elapsed::span(0)), "a commit that is ahead of the clock is as old as nothing, never a count below zero");
}

#[test]
fn a_file_has_the_mark_the_list_of_the_changes_gives_a_file_changed_that_way() {
    let letters: Vec<&str> = [Kind::Added, Kind::Deleted, Kind::Renamed, Kind::Copied, Kind::Modified, Kind::TypeChanged].into_iter().map(|kind| mark(kind).letter()).collect();
    assert_eq!(letters, [crate::files::Mark::Added.letter(), crate::files::Mark::Deleted.letter(), crate::files::Mark::Renamed.letter(), crate::files::Mark::Renamed.letter(), crate::files::Mark::Modified.letter(), crate::files::Mark::Modified.letter()]);
}

#[test]
fn the_menu_of_the_base_has_the_branches_with_the_one_that_is_read_now_not_to_be_chosen_and_the_way_back_first_where_another_was_picked() {
    let lines = |names: &[&str], used: Option<&str>, picked: Option<&str>| base_lines(names.iter().map(|name| name.to_string()).collect(), used, picked);
    let picks = |lines: &[BaseLine]| lines.iter().map(|line| (line.pick.clone(), line.enabled)).collect::<Vec<_>>();
    let named = |name: &str| Some(name.to_string());
    // Nothing was picked: the branches, and the one that the view is read against now cannot be chosen again.
    assert_eq!(picks(&lines(&["develop", "main"], Some("main"), None)), [(named("develop"), true), (named("main"), false)]);
    // Another was picked: the way back to the usual base is the first line, and what it picks is none.
    assert_eq!(picks(&lines(&["develop", "main"], Some("develop"), Some("develop"))), [(None, true), (named("develop"), false), (named("main"), true)]);
    // Nothing to list: one line, which cannot be chosen.
    assert_eq!(picks(&lines(&[], Some("main"), None)), [(None, false)]);
    // A branch is its own words.
    assert_eq!(lines(&["develop"], None, None)[0].words, "develop");
}
