//! The words of the rail, the families, the Board and the managers are asked of the language (`i18n_rail_a`), and what a script, the config, a file, an
//! environment variable or the command line knows them by is not: the lint below reads the nineteen files of the row `Rail, Manager, Board` of
//! `words_test.rs` and fails when a text of that kind has been put behind `tr!`, and when one that must stay English has moved or has been wrapped.

use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};

/// The files of the row, as `words_test.rs` counts them. MENDED to the new fact (the crate cut, item 2): `src/refusal_words.rs` is of the row, since the
/// words of a parent's row went there from `family.rs`.
const FILES: [&str; 19] = [
    "src/chat_ui/family_bar.rs",
    "src/family.rs",
    "core/src/helper_worktree.rs",
    "src/rail.rs",
    "src/rail/peek.rs",
    "src/rail_ui.rs",
    "src/rail_ui/chips.rs",
    "src/rail_ui/keycaps.rs",
    "src/rail_ui/runs.rs",
    "src/railplan.rs",
    "src/railstatus.rs",
    "core/src/refusal_words.rs",
    "src/settings_ui/keyboard_page.rs",
    "src/shell/board_answer.rs",
    "core/src/waiting.rs",
    "src/workspace/card/family_rows.rs",
    "src/workspace/helper_doors.rs",
    "src/workspace/managers.rs",
    "src/workspace/overview/board.rs",
];

/// The files whose sentences are the command line's own answers (`cursio rail plan`, `cursio rail status`, `cursio agent start`): an agent or a script reads them, the first
/// word of a refusal is what ends a command with the code of a refusal, and they are written in English whatever language the window speaks.
const COMMAND_LINE: [&str; 3] = ["core/src/helper_worktree.rs", "src/railplan.rs", "src/railstatus.rs"];

/// The calls whose argument is a name that a script, a file or a program reads: a probe's name, the name of an environment variable, a word of a command line.
const READ_BY_A_MACHINE: [&str; 8] = ["named", "slug", "var", "var_os", "env", "arg", "args", "stop"];

/// Texts that must be found where they are, with no `tr!` around them: the names of the probes that the scripts click, an environment variable, the words that
/// `refusal_hint` reads a refusal back by, and the lines that a script's dump is made of.
const STAYS_BARE: [(&str, &str); 22] = [
    ("src/workspace/card/family_rows.rs", "wake-end"),
    ("src/workspace/card/family_rows.rs", "wake-stuck"),
    ("src/workspace/card/family_rows.rs", "wake-off"),
    ("src/workspace/card/family_rows.rs", "open"),
    ("src/workspace/card/family_rows.rs", "parent"),
    ("src/workspace/managers.rs", "manager-adopt"),
    ("src/workspace/managers.rs", "manager-brief"),
    ("src/workspace/managers.rs", "manager-unmark"),
    ("src/rail_ui.rs", "CURSIO_RAIL_PANELS"),
    ("src/rail_ui.rs", "CURSIO_RAIL_PEEKS"),
    ("src/settings_ui/keyboard_page.rs", "key-restore-all"),
    ("src/settings_ui/keyboard_page.rs", "key-preset-apply"),
    ("src/settings_ui/keyboard_page.rs", "key-preset-cancel"),
    ("src/settings_ui/keyboard_page.rs", "key-preset-summary"),
    ("core/src/refusal_words.rs", "refused: one level only; Settings, Agents"),
    ("core/src/refusal_words.rs", "agents may not start agents"),
    ("core/src/refusal_words.rs", "too many agents"),
    ("src/chat_ui/family_bar.rs", "family bar: put away while the thread asks"),
    ("core/src/waiting.rs", "{} of {total}: {} | pane {machine}{} | {} | {} | {} | {}{kept}"),
    ("src/workspace/overview/board.rs", "no PR"),
    ("src/workspace/overview/board.rs", "no buttons"),
    ("src/settings_ui/keyboard_page.rs", "replacing {at}"),
];

/// The literals of a source of the row without its `#[cfg(test)]` items.
fn sources() -> Vec<(&'static str, Vec<Literal>)> {
    FILES
        .iter()
        .map(|&file| {
            assert!(!is_test_file(file), "{file} is a test file");
            let source = std::fs::read_to_string(root().join(file)).unwrap_or_else(|error| panic!("{file}: {error}"));
            (file, literals(&without_test_items(&source)))
        })
        .collect()
}

/// A text that is a name for a machine and no word for a person: a probe's name (`key-remove-{id}`), a key that a file keeps (`max_depth`), an environment variable, a
/// word of a command line.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '{' | '}') || ch == extra);
    text.starts_with("--")
        || text.contains(" --")
        || text.contains("$CURSIO_BIN")
        || text.starts_with("CURSIO_")
        || (one_word && text.contains('-') && made_of('-'))
        || (one_word && text.contains('_') && made_of('_'))
}

#[test]
fn no_probe_name_key_variable_or_word_of_a_command_line_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), 19);
    let mut wrapped = 0;
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            wrapped += 1;
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
            // The innermost call it is an argument of (`probe::named` is `named`): a call that a text for a machine is given to.
            let called = lit.chain.first().map(|call| call.rsplit("::").next().unwrap_or(call));
            assert!(!called.is_some_and(|call| READ_BY_A_MACHINE.contains(&call)), "{file}:{}: {:?} is an argument of `{called:?}`, which a machine reads, and stands behind the language", lit.line, lit.text);
        }
    }
    assert!(wrapped > 200, "the row's files have their texts behind the language: {wrapped}");

    // The command line's own answers are English whatever the window speaks: not one of their texts is behind the language.
    for (file, lits) in sources.iter().filter(|(file, _)| COMMAND_LINE.contains(file)) {
        let behind: Vec<&str> = lits.iter().filter(|lit| lit.wrapped.is_some()).map(|lit| lit.text.as_str()).collect();
        assert!(behind.is_empty(), "{file} answers the command line and has texts behind the language: {behind:?}");
        assert!(lits.len() > 5, "{file} has its sentences where the lint looks for them");
    }

    // What this guards is where the lint looks for it (a move of the code fails here and does not pass for nothing).
    for (file, text) in STAYS_BARE {
        let (_, lits) = sources.iter().find(|(name, _)| *name == file).expect("a file of the row");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == text).collect();
        assert!(!places.is_empty(), "{text:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{text:?} of {file} is behind the language");
    }
}
