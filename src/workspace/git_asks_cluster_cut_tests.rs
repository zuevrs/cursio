//! The title, a label and the body of an issue or a pull request of GitHub are cut between whole clusters (b156: `clip` cut at the `char`,
//! so a flag, a family of emoji or a letter with its accent that the count fell inside was typed as the first message of a new Thread
//! with half of it).

use super::*;
use crate::testkit::hostile;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
const FLAG: &str = "\u{1F1F7}\u{1F1FA}";

#[test]
fn a_text_that_is_longer_than_the_count_is_cut_between_whole_clusters_and_says_it_was_cut() {
    for most in [10, MOST_LABEL, MOST_TITLE, MOST_BODY] {
        hostile::each_cluster_at_the_cut(most, "tail", |what, line, kept| {
            assert_eq!(clip(line, most), (kept.to_string(), true), "{what} at the cut of {most}");
        });
    }
}

/// The flag of "was cut" is whether anything of the text is left out, not whether the count was reached: a cluster that does not fit
/// leaves the count short, and a text that ends in a cluster at exactly the count is whole.
#[test]
fn a_text_of_exactly_the_count_is_whole_and_a_cluster_that_does_not_fit_leaves_nothing_and_is_said_cut() {
    let ends_in_a_flag = format!("ab{FLAG}");
    assert_eq!(clip(&ends_in_a_flag, 4), (ends_in_a_flag.clone(), false));
    assert_eq!(clip(&ends_in_a_flag, 3), ("ab".to_string(), true), "one letter of a flag is not a flag");
    assert_eq!(clip(FAMILY, 7), (FAMILY.to_string(), false));
    assert_eq!(clip(FAMILY, 6), (String::new(), true), "half a family is not shown");
    assert_eq!(clip(&format!("{FAMILY} home"), 6), (String::new(), true));
    assert_eq!(clip("e\u{301}e\u{301}", 3), ("e\u{301}".to_string(), true), "a letter keeps its accent or is not there");
    assert_eq!(clip("e\u{301}  x", 3), ("e\u{301}".to_string(), true), "the blanks at the cut are not kept");
    assert_eq!(clip("", 0), (String::new(), false));
}

fn issue(title: &str, body: &str, labels: &[&str]) -> gitops::Item {
    gitops::Item {
        kind: gitops::ItemKind::Issue,
        number: 7,
        title: title.into(),
        body: body.into(),
        url: "https://github.com/o/r/issues/7".into(),
        labels: labels.iter().map(|label| label.to_string()).collect(),
        state: "open".into(),
    }
}

/// What the request shows of a field is the start of the field as `clean_line` leaves it (it takes the joiners out of a family and the
/// selector out of a key cap, so what is kept of those is read off the cleaned text), no longer than the count and ending where a cluster
/// does. Where `clean_line` changes nothing, it is also exactly what a cut between whole clusters keeps.
fn check(what: &str, most: usize, line: &str, kept: &str, shown: &str) {
    let cleaned = clean_line(line);
    hostile::assert_cut_whole(&cleaned, most, shown);
    if cleaned == line {
        assert_eq!(shown, kept, "{what} at the cut of {most}");
    }
}

#[test]
fn the_title_a_label_and_the_body_of_a_request_are_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(MOST_TITLE, "tail", |what, line, kept| {
        let text = hand_off_request(&issue(line, "", &[]), "ab12cd34");
        let title = text.lines().find_map(|row| row.strip_prefix("Title: ")).expect("a request has a title line");
        let shown = title.strip_suffix(" (cut)").unwrap_or_else(|| panic!("{what}: the title was cut and does not say so: {title:?}"));
        check(what, MOST_TITLE, line, kept, shown);
    });
    hostile::each_cluster_at_the_cut(MOST_LABEL, "tail", |what, line, kept| {
        let text = hand_off_request(&issue("t", "", &[line]), "ab12cd34");
        let shown = text.lines().find_map(|row| row.strip_prefix("Labels: ")).expect("a label is on the labels line");
        check(what, MOST_LABEL, line, kept, shown);
    });
    hostile::each_cluster_at_the_cut(MOST_BODY, "tail", |what, line, kept| {
        let text = hand_off_request(&issue("t", line, &[]), "ab12cd34");
        let rows: Vec<&str> = text.lines().collect();
        let at = rows.iter().position(|row| *row == "(cut)").unwrap_or_else(|| panic!("{what}: the body was cut and does not say so"));
        check(what, MOST_BODY, line, kept, rows[at - 1]);
    });
}
