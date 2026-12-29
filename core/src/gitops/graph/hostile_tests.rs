//! The base branch that the graph of a branch is refused for, named to a person up to where a whole cluster ends and never inside a flag, a family of
//! emoji or a letter with its accent.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_base_that_the_graph_refuses_is_named_up_to_where_a_whole_cluster_ends() {
    // A blank is no part of a branch name, so it is refused before git is asked anything.
    hostile::each_cluster_at_the_cut(200, " tail", |what, line, kept| {
        let refused = graph(Path::new("/no/such/folder"), line).err();
        assert_eq!(refused, Some(Error::BadName { name: kept.to_string() }), "{what}");
    });
}
const US: char = '\u{1f}';
const RS: char = '\u{1e}';

#[test]
fn a_commit_whose_subject_holds_the_record_separator_is_a_row_with_its_subject() {
    let (two, one) = (format!("{:040x}", 2), format!("{:040x}", 1));
    let said = format!(
        ">{US}{two}{US}0000002{US}{one}{US}Sam<200{US}200{US}Fix{RS}up{US}HEAD -> feat{RS}\n-{US}{one}{US}0000001{US}{US}Sam<100{US}100{US}Start{US}main{RS}\n"
    );
    let found = read(&said, "main", false);
    assert_eq!(found.rows.iter().map(|row| (row.commit.oid.as_str(), row.commit.subject.as_str())).collect::<Vec<_>>(), [(two.as_str(), "Fix\u{1e}up"), (one.as_str(), "Start")]);
    assert_eq!(found.branch.as_deref(), Some("feat"));
}

#[test]
fn a_log_that_was_cut_right_after_the_mark_of_its_last_commit_names_that_commit_by_its_names() {
    let one = format!("{:040x}", 1);
    let said = format!(">{US}{one}{US}0000001{US}{US}Sam<100{US}100{US}Start{US}HEAD -> feat, main{RS}");
    let found = read(&said, "main", true);
    assert_eq!(found.rows.iter().map(|row| row.refs.clone()).collect::<Vec<_>>(), [["feat", "main"]]);
}

#[test]
fn a_branch_whose_commit_has_the_record_separator_in_its_subject_shows_that_commit() {
    let Some(place) = crate::gitops::tests::Place::new("graph_record_mark") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    let start = place.save(&repo, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    place.write(&repo, "a.txt", "two\n");
    let marked = place.save(&repo, "Fix\u{1e}the parser");
    let found = graph(&repo, "main").unwrap();
    assert_eq!(found.rows.iter().map(|row| (row.commit.oid.as_str(), row.commit.subject.as_str())).collect::<Vec<_>>(), [(marked.as_str(), "Fix\u{1e}the parser"), (start.as_str(), "Start")]);
}

#[test]
fn a_commit_whose_author_has_the_unit_separator_in_the_name_is_a_row_with_that_name_its_time_and_its_subject() {
    let Some(place) = crate::gitops::tests::Place::new("graph_author_mark") else { return };
    let repo = place.repo("p");
    place.write(&repo, "a.txt", "one\n");
    place.save(&repo, "Start");
    place.git(&repo, &["checkout", "-q", "-b", "feat"]);
    // A name with the mark in it, and one with a time between two marks: what follows the name is not what a stranger's name says.
    let names = ["Ann\u{1f}Lee", "Mo\u{1f}1700000000\u{1f}Kay"];
    for (number, name) in names.iter().enumerate() {
        place.write(&repo, "a.txt", &format!("{number}\n"));
        place.git(&repo, &["add", "-A"]);
        let (who, date) = (format!("{name} <a@example.com>"), format!("@{} +0000", 1_000_000_000 + number));
        place.git(&repo, &["commit", "-q", "--author", &who, "--date", &date, "-m", &format!("Subject {number}")]);
    }
    let found = graph(&repo, "main").unwrap();
    let rows: Vec<(&str, &str, i64)> = found.rows.iter().take(2).map(|row| (row.commit.subject.as_str(), row.commit.author.as_str(), row.commit.time)).collect();
    assert_eq!(rows, [("Subject 1", names[1], 1_000_000_001), ("Subject 0", names[0], 1_000_000_000)]);
}
