//! The word of what is going on while the Changes view works (`Do::doing`) is the window's, in the language it speaks, and what the view does with it (the Commit button says it
//! in its place while a commit goes on, the push row says it under the row for a pull, a push and the making of a branch or a pull request) is asked of it in any language.

use super::*;
use crate::i18n::Lang;
use crate::testkit::i18n::forced;

#[test]
fn the_word_of_a_commit_is_the_commit_buttons_and_the_word_of_the_net_is_the_push_rows_in_any_language() {
    for lang in [Lang::En, Lang::Ru] {
        let _speaking = forced::speak(lang);
        let commit = [Do::Commit { amend: false, message: String::new() }, Do::Commit { amend: true, message: String::new() }];
        let net = [Do::Push { first: false }, Do::Force, Do::Pull, Do::Switch { branch: "x".to_string(), create: true }, Do::PrCreate { title: String::new(), body: String::new(), base: None, draft: false }];
        for what in &commit {
            assert!(is_commit_word(what.doing()) && !is_net_word(what.doing()), "{lang:?}: {}", what.doing());
        }
        for what in &net {
            assert!(is_net_word(what.doing()) && !is_commit_word(what.doing()), "{lang:?}: {}", what.doing());
        }
        // What is neither goes under no row and takes no button's place.
        for what in [Do::Undo, Do::StashSave, Do::Status, Do::Discard(Vec::new()), Do::CiReport, Do::Switch { branch: "x".to_string(), create: false }] {
            assert!(!is_net_word(what.doing()) && !is_commit_word(what.doing()), "{lang:?}: {}", what.doing());
        }
    }
}
