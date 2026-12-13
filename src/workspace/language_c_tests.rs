//! The third slice of the Workspace area in the language of the window (`i18n_workspace_c`, his A1033): a counted noun, a sentence with a hole and a text that a
//! `const` keeps are shown in the words of their row when the window speaks Russian and are what the code wrote when it speaks English, and nothing that a machine
//! reads (a probe's name, a variable of the environment, a word of the dump that a script reads, a folder or a revision, the line that is handed to an agent) is put
//! behind the language in the 62 files of the slice. With Russian forced the tests read the real `i18n/ru.tsv`, so the rows they name are the ones that are in it
//! (`Close {n} locked tab? Do it again to confirm`, `Locked {name}: its tabs ask before they close` and `No answer for a few seconds`).

use super::{bulk_asks, said_when};
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};
use crate::workspace::Workspace;
use crate::workspace::pane_view::{NO_ANSWER, link_chip};

/// The files of the slice: the five of the first group (the slash line of the git bar, the one search, the hand-off and its door, the window's own harness), the
/// twenty-four of the second (isolation, the keys, the limits, the looks, the menus, the notices, the overview's parts, the palette), the fourteen of the third (the
/// panes, the park, the paste of a picture, the peek and its kit) and the nineteen of the fourth (the pill, the plan door, the plugins, the pull request loop, the
/// processes, the project's colour, follow and lock, the prompts and the rail's menus).
const FILES: [&str; 62] = [
    "src/workspace/git_bar/slash.rs",
    "src/workspace/goto.rs",
    "src/workspace/handoff.rs",
    "src/workspace/handoff_door.rs",
    "src/workspace/harness.rs",
    "src/workspace/isolation.rs",
    "src/workspace/isolation/doors.rs",
    "src/workspace/key_mode_chip.rs",
    "src/workspace/key_run.rs",
    "src/workspace/keybinding_pick.rs",
    "src/workspace/keys_agent.rs",
    "src/workspace/limit_go_on.rs",
    "src/workspace/limit_mark.rs",
    "src/workspace/limit_resume.rs",
    "src/workspace/look.rs",
    "src/workspace/look_delete.rs",
    "src/workspace/menus.rs",
    "src/workspace/move_pane.rs",
    "src/workspace/nav_history.rs",
    "src/workspace/nest_rows.rs",
    "src/workspace/notice.rs",
    "src/workspace/notices_list.rs",
    "src/workspace/notify_actions.rs",
    "src/workspace/open_from_outside.rs",
    "src/workspace/open_repo.rs",
    "src/workspace/overview.rs",
    "src/workspace/overview/form_over.rs",
    "src/workspace/overview/merge.rs",
    "src/workspace/overview/steps.rs",
    "src/workspace/overview/stop.rs",
    "src/workspace/overview/trays.rs",
    "src/workspace/overview/trays_closed.rs",
    "src/workspace/overview/trays_says.rs",
    "src/workspace/palette.rs",
    "src/workspace/pane_number.rs",
    "src/workspace/pane_view.rs",
    "src/workspace/panes.rs",
    "src/workspace/park/mod.rs",
    "src/workspace/park/pile.rs",
    "src/workspace/park/plan.rs",
    "src/workspace/paste_picture.rs",
    "src/workspace/peek.rs",
    "src/workspace/peek/kit.rs",
    "src/workspace/peek/more.rs",
    "src/workspace/pill.rs",
    "src/workspace/plan_door.rs",
    "src/workspace/plugin_panels.rs",
    "src/workspace/plugins.rs",
    "src/workspace/pr_loop.rs",
    "src/workspace/pr_loop/run.rs",
    "src/workspace/pr_loop/terminal_agent.rs",
    "src/workspace/proc_card.rs",
    "src/workspace/proc_rows.rs",
    "src/workspace/proc_seed.rs",
    "src/workspace/profile_tab.rs",
    "src/workspace/project_colour.rs",
    "src/workspace/project_follow.rs",
    "src/workspace/project_lock.rs",
    "src/workspace/prompt_bar.rs",
    "src/workspace/prompts.rs",
    "src/workspace/rail_agents.rs",
    "src/workspace/rail_menus.rs",
];

/// A name of one of the slice's files and the strings of its source that are no test's: what the lint reads.
fn sources() -> Vec<(String, Vec<Literal>)> {
    FILES
        .iter()
        .map(|name| {
            assert!(!is_test_file(name), "{name} is a test file");
            let kept = without_test_items(&std::fs::read_to_string(root().join(name)).expect("a source of the slice"));
            (name.to_string(), literals(&kept))
        })
        .collect()
}

/// A text that a machine reads and no person: the name of a probe (`pane-zoom`, `overview-lane`), a variable of the environment (`CURSIO_SCRIPT`), a code that a
/// plugin's failure is known by (`unknown_method`), a key of a JSON or a name of a folder (`node_modules`), a file name (`config.toml`), and a command line
/// (`$CURSIO_BIN ...`, `--acp`). A sentence that names one of them in its middle is for a person and may be behind the language.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let one_word = !text.contains(char::is_whitespace);
    let made_of = |ok: fn(char) -> bool| text.chars().all(ok);
    let camel = text.chars().next().is_some_and(char::is_lowercase) && text.chars().any(char::is_uppercase) && made_of(char::is_alphanumeric);
    text.contains("$CURSIO_BIN")
        || text.starts_with("--")
        || (one_word && text.contains('-') && made_of(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-'))
        || (one_word && text.contains('_') && made_of(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'))
        || (one_word && text.contains('_') && made_of(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'))
        || (one_word && camel)
        || (one_word && [".toml", ".json", ".md", ".sh", ".yml"].iter().any(|ending| text.ends_with(ending)))
}

/// Texts that stay bare on purpose in the files of the slice, and where each stands: the variables of the environment that a pane's shell is given and that a script
/// sets, the names that a script finds a part of the window by, the codes of a plugin's failure, the folder that the walk of a prompt line leaves out, the git
/// revision that a menu asks for, the words that are handed to an agent as its prompt, and the name of a terminal's power that the pull request loop saves and
/// compares. A move of the code fails here and does not pass for nothing.
const BARE: [(&str, &str); 15] = [
    ("src/workspace/key_run.rs", "CURSIO_PANE"),
    ("src/workspace/key_run.rs", "CURSIO_FOLDER"),
    ("src/workspace/key_run.rs", "CURSIO_PROJECT"),
    ("src/workspace/project_follow.rs", "CURSIO_SCRIPT"),
    ("src/workspace/pane_view.rs", "pane-zoom"),
    ("src/workspace/move_pane.rs", "zoom-pane"),
    ("src/workspace/handoff_door.rs", "handoff-door"),
    ("src/workspace/overview/trays.rs", "overview-lane"),
    ("src/workspace/plugins.rs", "busy_typing"),
    ("src/workspace/plugins.rs", "unknown_method"),
    ("src/workspace/plugins.rs", "Write me a plugin that "),
    ("src/workspace/prompt_bar.rs", "node_modules"),
    ("src/workspace/menus.rs", "HEAD"),
    ("src/workspace/pr_loop.rs", "Do not push."),
    ("src/workspace/pr_loop/terminal_agent.rs", "Terminal"),
];

#[test]
fn a_counted_noun_of_the_lock_ask_is_what_the_code_wrote_in_english_and_takes_its_form_by_the_number_in_russian() {
    let said = |locked: usize, total: usize| bulk_asks(locked, total).expect("a close of tabs of which one is locked asks");
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(said(1, 1), "Close 1 locked tab? Do it again to confirm");
    assert_eq!(said(3, 3), "Close 3 locked tabs? Do it again to confirm");
    assert_eq!(said(2, 5), "Close 5 tabs, 2 of them locked? Do it again to confirm");
    assert_eq!(bulk_asks(0, 4), None, "a close of tabs that none is locked in has nothing to ask");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_ne!(said(1, 1), "Close 1 locked tab? Do it again to confirm", "the table has a row for the noun");
    // The form follows the number as Russian counts: 1, 21 and 101 are one kind, 2 to 4, 22 to 24 and 102 another, and 0, 5 to 20, 25 and 111 to 114 the third. The
    // test does not say which word a row has (a word of the window is no pin), only that each kind of number gets its own form and that the count is in it.
    let kinds: [&[usize]; 3] = [&[1, 21, 101], &[2, 3, 4, 22, 24, 102], &[5, 11, 12, 14, 20, 25, 111, 112, 114]];
    let form = |n: usize| said(n, n).replace(&n.to_string(), "N");
    let forms: Vec<String> = kinds
        .iter()
        .map(|kind| {
            for &n in kind.iter() {
                assert!(said(n, n).contains(&n.to_string()), "the count {n} is in the words: {}", said(n, n));
                assert_eq!(form(n), form(kind[0]), "{n} is told as {}", kind[0]);
            }
            form(kind[0])
        })
        .collect();
    assert!(forms[0] != forms[1] && forms[1] != forms[2] && forms[0] != forms[2], "each kind of number has its own form: {forms:?}");
}

#[test]
fn a_sentence_of_the_lock_with_a_hole_is_made_from_its_row_and_the_name_in_the_hole_is_the_persons_own() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(said_when("cursio", true), "Locked cursio: its tabs ask before they close");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let said = said_when("cursio", true);
    assert_ne!(said, "Locked cursio: its tabs ask before they close", "the table has a row for the sentence");
    assert!(said.contains("cursio") && !said.contains('{'), "the name stands in the hole of the row: {said}");
    // What was typed goes in as it was typed: a brace or the name of another hole in it is not a hole of the row.
    let odd = said_when("{name}", true);
    assert_ne!(odd, "Locked {name}: its tabs ask before they close", "{odd}");
    assert_eq!(odd.replace("{name}", "cursio"), said, "the same sentence, with the name that was given");
}

#[test]
fn a_text_that_a_const_keeps_is_the_key_in_every_language_and_is_looked_up_where_it_is_used() {
    let chip = |quiet: bool, dead: bool| link_chip(quiet, dead).and_then(|chip| chip.text);
    assert_eq!(NO_ANSWER, "No answer for a few seconds");
    assert_eq!(chip(true, false).as_deref(), Some("No answer for a few seconds"));
    assert_eq!(chip(false, false), None, "a computer that answers has no chip");
    assert_eq!(chip(true, true), None, "a computer that is gone has its own words and no chip of this one");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(NO_ANSWER, "No answer for a few seconds", "the const stays the key: what a pin or a script compares it with is English in every language");
    // The words are the table's (one row for each English text): the test says that the row is found where the const is used, not which Russian word it has (a word of
    // the window is no pin).
    let row = i18n::text("No answer for a few seconds");
    assert_ne!(row, "No answer for a few seconds", "the table has a row for the words");
    assert_eq!(chip(true, false).as_deref(), Some(row), "where it is used the row is found");
    assert_eq!(chip(false, false), None);
}

/// The one name of the act that puts words on a prompt (`card::ADD_TO_PROMPT`) stood in English in the menu of a file, among entries that spoke Russian: the first line of that menu
/// handed the key to the screen as it was.
#[test]
fn the_first_line_of_the_menu_of_a_file_names_the_act_of_adding_to_a_prompt_with_the_row_of_the_table() {
    let key = crate::workspace::card::ADD_TO_PROMPT;
    let first = || Workspace::files_menu_items(false, false, false, &crate::workspace::Who::Nobody, None).remove(0).0;
    assert_eq!(first(), key);
    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    let row = i18n::text(key);
    assert_ne!(row, key, "the table has a row for the name of the act");
    assert_eq!(first(), row, "where it is used the row is found");
}

#[test]
fn no_probe_name_variable_word_of_a_script_dump_or_line_for_an_agent_of_the_slice_is_put_behind_the_language() {
    let sources = sources();
    // MENDED to the new fact: `overview/fit.rs`, which fitted the sentence over the Board's lanes, went with that sentence, so the slice is 62 files.
    assert_eq!(sources.len(), 62);
    let mut wrapped = 0;
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            wrapped += 1;
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }
    assert!(wrapped > 500, "the slice's texts that the window says are behind the language: {wrapped}");

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    for (file, name) in BARE {
        let (_, lits) = sources.iter().find(|(source, _)| source == file).expect("a file of the slice");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} of {file} is behind the language");
    }

    // The lint itself: the names that it must know and the sentences that it must let through.
    for name in ["pane-zoom", "CURSIO_SCRIPT", "unknown_method", "node_modules", "config.toml", "--acp", "$CURSIO_BIN agent list"] {
        assert!(is_a_name_for_a_machine(name), "{name}");
    }
    for sentence in ["Open", "Update there", "No answer for a few seconds", "config.toml taken up", "It needs the program, like my-agent --acp"] {
        assert!(!is_a_name_for_a_machine(sentence), "{sentence}");
    }
}
