//! What the picker of branches does with the words of other alphabets. A branch is offered when its name, made small as a whole
//! (`str::to_lowercase`), is what was typed, begins with it, or has it; two names that are one word in two forms (`й` as one character and as `и` and a
//! breve) are two branches, as git keeps them (refs are bytes), and `new_branch_of` offers a name that no branch has byte for byte.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, Outcome, Pair};

fn branch(name: &str) -> gitops::BranchRef {
    gitops::BranchRef { name: name.into(), current: false, remote: false, upstream: None, ahead: 0, behind: 0, oid: "a".into(), subject: String::new(), time: 0 }
}

fn in_branches(pair: &Pair) -> Outcome {
    let list = [branch(pair.text)];
    if branch_choices(&list, pair.query).0.len() == 1 { Outcome::found(Vec::new()) } else { Outcome::not_found() }
}

#[test]
fn the_picker_of_branches_folds_the_whole_name_and_finds_it_as_text() {
    let golden = "Y".repeat(pairs::PAIRS.len());
    let deviations = [];
    pairs::run("branch picker", &golden, &deviations, in_branches);
}

#[test]
fn a_name_in_two_forms_is_two_branches_and_is_offered_as_new_while_no_branch_has_its_bytes() {
    let list = [branch("fix-\u{419}"), branch("fix-\u{418}\u{306}")];
    assert_eq!(branch_choices(&list, "fix").0.len(), 2, "both are listed");
    assert_eq!(branch_choices(&list, "fix-\u{439}").0.len(), 1, "one form finds the one");
    assert_eq!(branch_choices(&list, "fix-\u{438}\u{306}").0.len(), 1);
    assert_eq!(new_branch_of("fix-\u{419}", &list), None, "a name that a branch has is not offered");
    assert_eq!(new_branch_of("fix-\u{439}", &list).as_deref(), Some("fix-\u{439}"), "the same word in small letters is another branch for git");
}

#[test]
fn ten_thousand_branches_are_looked_through_in_a_bounded_time() {
    let list: Vec<gitops::BranchRef> = pairs::entries(10_000).iter().map(|name| branch(name)).collect();
    pairs::within("branch picker", 8, || {
        for query in pairs::QUERIES {
            let (found, more) = branch_choices(&list, query);
            assert!(found.len() + more <= list.len(), "{query:?}");
        }
    });
}
