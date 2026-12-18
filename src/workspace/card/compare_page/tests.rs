//! The plan of the page of a comparison of two commits: that the first of the two stays the first whatever git says of their dates, what each row says before git has answered
//! and after, which files it lists and how many it leaves out, how the two stand to each other, and that its height is the sum of its parts. Plain values, no window.

use super::*;
use crate::diff::Count;
use crate::gitops::{Changed, Commit, Error, Kind};

const FIRST: &str = "1111111111111111111111111111111111111111";
const SECOND: &str = "2222222222222222222222222222222222222222";

fn end(oid: &str, subject: &str) -> End {
    End { oid: oid.to_string(), short: oid[..7].to_string(), subject: subject.to_string() }
}

fn commit(oid: &str, subject: &str) -> Commit {
    Commit { oid: oid.to_string(), short: oid[..7].to_string(), subject: subject.to_string(), author: "Ana".to_string(), time: 0 }
}

fn changed(path: &str, kind: Kind, counts: Option<(usize, usize)>) -> Changed {
    Changed { path: path.to_string(), kind, from: None, count: counts.map(|(added, removed)| Count { added, removed, binary: false }) }
}

fn made(files: Vec<Changed>, more: usize, standing: Standing) -> Result<Compare, Error> {
    Ok(Compare { from: commit(FIRST, "Older work"), to: commit(SECOND, "Newer work"), standing, files, more })
}

fn page_of(got: Option<&Result<Compare, Error>>, most: Option<usize>) -> Page {
    page(&Asked { from: end(FIRST, "as the graph said"), to: end(SECOND, "as the graph said"), got }, |error| error.to_string(), most)
}

fn many(count: usize) -> Vec<Changed> {
    (0..count).map(|n| changed(&format!("src/file{n:02}.rs"), Kind::Modified, Some((n + 1, 1)))).collect()
}

#[test]
fn before_git_has_answered_the_page_is_the_two_commits_as_the_graph_said_them_in_the_order_they_were_picked() {
    let page = page_of(None, None);
    assert_eq!((page.from.oid.as_str(), page.to.oid.as_str()), (FIRST, SECOND), "the first picked is where the change is from");
    assert_eq!(page.from.subject, "as the graph said");
    assert_eq!((page.standing.clone(), page.foot), (None, None));
    assert_eq!(page.body, Body::Reading);
    assert_eq!(height(&page), HEAD + 2.0 * META + LINE + LINE + super::super::branch_view::GAP, "the head, the two commits, the line of how they stand, one line of words, and the gap");
}

#[test]
fn the_commits_are_git_s_own_words_once_it_has_answered_and_never_the_other_way_round() {
    let got = made(many(2), 0, Standing::After);
    let page = page_of(Some(&got), None);
    assert_eq!((page.from.oid.as_str(), page.from.subject.as_str()), (FIRST, "Older work"));
    assert_eq!((page.to.oid.as_str(), page.to.subject.as_str()), (SECOND, "Newer work"));
    assert_eq!(page.standing, Some(Standing::After));
    // The same two picked the other way round are another page: git's answer is for the order that was asked, and the page keeps it.
    let back = Ok(Compare { from: commit(SECOND, "Newer work"), to: commit(FIRST, "Older work"), standing: Standing::Before, files: many(2), more: 0 });
    let swapped = super::page(&Asked { from: end(SECOND, "x"), to: end(FIRST, "y"), got: Some(&back) }, |error| error.to_string(), None);
    assert_eq!((swapped.from.oid.as_str(), swapped.to.oid.as_str()), (SECOND, FIRST));
    assert_eq!(swapped.standing, Some(Standing::Before));
}

#[test]
fn the_files_are_listed_in_the_order_git_gave_and_the_foot_adds_the_lines_up_with_no_word_about_a_merge() {
    let got = made(vec![changed("a.rs", Kind::Modified, Some((3, 1))), changed("b.rs", Kind::Added, Some((10, 0)))], 0, Standing::Parted { base: Some(FIRST.to_string()) });
    let page = page_of(Some(&got), None);
    let Body::Files { rows, left } = &page.body else { panic!("{:?}", page.body) };
    assert_eq!(rows.iter().map(|file| (file.path.as_str(), file.kind)).collect::<Vec<_>>(), [("a.rs", Kind::Modified), ("b.rs", Kind::Added)]);
    assert_eq!(*left, 0);
    assert_eq!(page.foot, Some(Foot { files: 2, lines: Some((13, 1)), merge: false }));
    assert_eq!(height(&page), HEAD + 2.0 * META + LINE + 2.0 * FILE + LINE + super::super::branch_view::GAP);
}

#[test]
fn a_file_that_is_not_text_or_a_list_that_was_cut_leaves_the_lines_out_of_the_foot_and_says_how_many_are_left() {
    let binary = Changed { path: "logo.png".to_string(), kind: Kind::Added, from: None, count: Some(Count { added: 0, removed: 0, binary: true }) };
    let got = made(vec![changed("a.rs", Kind::Modified, Some((3, 1))), binary], 0, Standing::After);
    assert_eq!(page_of(Some(&got), None).foot, Some(Foot { files: 2, lines: None, merge: false }));
    let got = made(many(3), 5, Standing::After);
    let page = page_of(Some(&got), None);
    assert_eq!(page.foot, Some(Foot { files: 8, lines: None, merge: false }));
    let Body::Files { rows, left } = &page.body else { panic!("{:?}", page.body) };
    assert_eq!((rows.len(), *left), (3, 5));
    let got = made(many(11), 0, Standing::After);
    let card = page_of(Some(&got), Some(commit_page::MOST_IN_CARD));
    let Body::Files { rows, left } = &card.body else { panic!("{:?}", card.body) };
    assert_eq!((rows.len(), *left), (commit_page::MOST_IN_CARD, 11 - commit_page::MOST_IN_CARD), "the card lists a few and counts the rest");
    assert_eq!(card_height(&card), HEAD + 2.0 * META + LINE + commit_page::MOST_IN_CARD as f32 * FILE + LINE + LINE + 2.0 * crate::design::card::PAD);
}

#[test]
fn two_commits_that_hold_the_same_files_say_so_and_a_failure_says_why_and_keeps_the_two_commits() {
    let same = made(Vec::new(), 0, Standing::Same);
    let page = page_of(Some(&same), None);
    assert_eq!(page.body, Body::Said(tr!("No file differs between them.").to_string()));
    assert_eq!((page.standing, page.foot), (Some(Standing::Same), None));
    let gone: Result<Compare, Error> = Err(Error::NoSuchCommit { name: SECOND.to_string() });
    let page = page_of(Some(&gone), None);
    assert_eq!(page.body, Body::Said(format!("there is no commit {SECOND}")), "the page says what git said and does not fall back on any other commit");
    assert_eq!((page.from.oid.as_str(), page.to.oid.as_str(), page.standing.clone(), page.foot), (FIRST, SECOND, None, None));
}

#[test]
fn every_standing_has_its_own_sentence() {
    let all = [Standing::Same, Standing::After, Standing::Before, Standing::Parted { base: Some(FIRST.to_string()) }, Standing::Parted { base: None }];
    let words: Vec<&str> = all.iter().map(standing_words).collect();
    for (ix, one) in words.iter().enumerate() {
        assert!(!one.is_empty());
        assert!(words.iter().skip(ix + 1).all(|other| other != one), "{one}");
    }
}
