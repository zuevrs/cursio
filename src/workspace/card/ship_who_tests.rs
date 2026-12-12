//! Who a commit is by (`ship_who`): what is typed is judged before anything is written to the config, and the card of the identity is calm until a commit was tried and stopped
//! for it. The write itself is `gitops::set_author`'s, tried in a home of its own (`gitops/author_tests.rs`); nothing here touches the git config of whoever runs the tests.

use super::*;
use crate::workspace::ship::{Problem, Where, explain};

fn typed(name: &str, email: &str) -> Result<(String, String), Which> {
    who_typed(name, email).map_err(|(which, _)| which)
}

#[test]
fn a_name_and_an_email_that_git_can_be_given_are_taken_trimmed_and_the_wrong_one_is_named() {
    assert_eq!(typed("  Ada Lovelace ", " ada@example.com "), Ok(("Ada Lovelace".to_string(), "ada@example.com".to_string())));
    // A name in another script is a name, and an address of a machine that has no dot in it is one git takes.
    assert_eq!(typed("\u{410}\u{434}\u{430}", "ada@localhost"), Ok(("\u{410}\u{434}\u{430}".to_string(), "ada@localhost".to_string())));

    for name in ["", "   ", "-x", "Ada\nLovelace", "Ada\u{0}"] {
        assert_eq!(typed(name, "ada@example.com"), Err(Which::Name), "{name:?}");
    }
    for email in ["", "ada", "ada@", "@example.com", "a b@example.com", "ada@@example.com", "ada@exa@mple.com", "-a@example.com", "ada@exa\nmple.com"] {
        assert_eq!(typed("Ada", email), Err(Which::Email), "{email:?}");
    }
    // Both wrong: the name is the first thing to put right.
    assert_eq!(typed("", ""), Err(Which::Name));
}

/// What the failed commit of the box says, as `ship` makes it of an error, shown at `at`.
fn said_at(error: &gitops::Error, at: Where) -> Problem {
    let (words, command) = explain(error);
    Problem { at, words, command, output: None, open: false }
}

#[test]
fn the_card_of_the_identity_is_calm_until_a_commit_was_tried_and_stopped_for_it() {
    let missing = gitops::Error::NoIdentity;
    assert!(!card_is_red(&missing, None), "before any commit: a calm line");
    assert!(card_is_red(&missing, Some(&said_at(&missing, Where::Commit))), "a commit that stopped for it: the one red card");
    // Another failed commit has its own card, and another place that said the same words is no commit.
    let lint = Problem { at: Where::Commit, words: "The lint is red".to_string(), command: None, output: None, open: false };
    assert!(!card_is_red(&missing, Some(&lint)));
    assert!(!card_is_red(&missing, Some(&said_at(&missing, Where::Push))));
    // The identity that could not be read for a reason of another kind is a fault, not a thing that is yet to be set.
    assert!(card_is_red(&gitops::Error::NotARepo, None));
}
