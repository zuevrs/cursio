//! Which files the readings of the look rules go through (`look_rules::counted`): the program's, and not the tests'. A test is told by the name of its file or of a folder on the way, never by
//! letters in the middle of a name, or a file called `latest.rs` would be one that no look rule reads.

use super::*;

#[test]
fn a_file_is_a_tests_by_its_whole_name_or_that_of_a_folder_on_its_way() {
    for path in [
        "src/tests.rs",
        "src/words_test.rs",
        "src/workspace/glide_tests.rs",
        "src/settings_ui/tests/rex_words.rs",
        "src/settings_ui/window_tests/russian_names.rs",
        "src/testkit.rs",
        "src/testkit/slack.rs",
        "core/src/vendors/hermes_tests/card.rs",
        "src/words_test/translations/ru_ban_tests.rs",
        "core/src/agent_sheet/test_home.rs",
        "src/cli_contract_tests/shapes/run.json",
    ] {
        assert!(!counted(path), "{path} is a test's, and no look rule reads it");
    }
}

#[test]
fn a_program_file_that_has_the_letters_of_test_inside_a_word_is_read_like_any_other() {
    for path in ["src/chat_ui/latest.rs", "src/contest.rs", "src/workspace/greatest_hits/fastest.rs", "src/protest_card.rs", "src/attestation/attest.rs", "src/workspace/card/preview.rs"] {
        assert!(counted(path), "{path} is the program's, and the look rules read it");
    }
}

#[test]
fn the_rules_own_files_are_not_read() {
    for path in ["src/look_rules.rs", "src/accent_rules.rs", "src/dead_rules.rs"] {
        assert!(!counted(path), "{path}");
    }
}
