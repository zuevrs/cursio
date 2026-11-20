//! The base branch that the probe of a merge is refused for, named to a person up to where a whole cluster ends and never inside a flag, a family of
//! emoji or a letter with its accent.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_base_that_the_probe_refuses_is_named_up_to_where_a_whole_cluster_ends() {
    // A blank is no part of a branch name, so it is refused before any git is run.
    hostile::each_cluster_at_the_cut(200, " tail", |what, line, kept| {
        let refused = probe_with(Path::new("git"), Path::new("/no/such/folder"), line, Duration::from_secs(1)).err();
        assert_eq!(refused, Some(Error::BadName { name: kept.to_string() }), "{what}");
    });
}

#[test]
fn a_line_that_a_side_wrote_is_cut_where_a_whole_cluster_ends() {
    // What a file holds is a stranger's: a card shows no more than `SIDE_CHARS` letters of a line, and never a family of emoji left as its first member.
    hostile::each_cluster_at_the_cut(SIDE_CHARS, " and the rest of the line", |what, line, kept| {
        assert_eq!(side_words(&[line.as_bytes()]), kept, "{what}");
    });
}

#[test]
fn the_count_of_a_cut_line_is_of_what_a_card_shows_and_not_of_the_marks_it_leaves_out() {
    let line = format!("{}\u{1b}[31m{}", "x".repeat(SIDE_CHARS - 4), "y".repeat(50));
    assert_eq!(side_words(&[line.as_bytes()]), format!("{}[31m", "x".repeat(SIDE_CHARS - 4)));
}
#[test]
fn a_commit_whose_subject_holds_the_record_separator_is_the_one_that_touched_the_file() {
    let (new, old) = ("1".repeat(40), "2".repeat(40));
    let said = format!("\x1e{new}\x1f1111111\x1fSam\x1f300\x1fFix\x1ethe parser\0\na.txt\0\x1e{old}\x1f2222222\x1fLena\x1f200\x1fOlder\0\nb.txt\0");
    let wanted = vec!["a.txt".to_string(), "b.txt".to_string()];
    let found = last_touched(said.as_bytes(), &wanted);
    assert_eq!(found.get("a.txt").map(|commit| (commit.oid.as_str(), commit.subject.as_str())), Some((new.as_str(), "Fix\u{1e}the parser")));
    assert_eq!(found.get("b.txt").map(|commit| (commit.oid.as_str(), commit.author.as_str())), Some((old.as_str(), "Lena")));
}
