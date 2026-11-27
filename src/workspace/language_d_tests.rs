//! The seventh slice of the Workspace area in the language of the window (`i18n_workspace_d`, his A1033): a counted noun, a sentence with a hole and a text that a
//! `const` keeps are shown in the words of their row when the window speaks Russian and are what the code wrote when it speaks English, and nothing that a machine
//! reads (a probe's name, a variable of the environment, a revision of git, a word of the dump that a script reads, a line that is handed to an agent, a word that the
//! code looks for in another text) is put behind the language in the 36 files of the slice. With Russian forced the tests read the real `i18n/ru.tsv`, so the rows they
//! name are the ones that are in it (`End {n} session and quit? Do it again to confirm`, `{shown} file staged`, `The message was not written: {}` and `Not a shell`).

use super::NOT_A_SHELL;
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};
use crate::workspace::ship::staged_said;
use crate::workspace::ship_text::{Aim, failure_words};
use crate::workspace::tab_ops::quit_and_end_asks;

/// The files of the slice: the ten of the first group (the recent paths, the restart, the automations' list, the hand-off to an agent, the commands of the settings, the
/// ship and its words, the vertical tabs), the twenty of the second (the tab's parts, the tasks and their sheet, the export of a Thread, the notice of an update) and the
/// six of the third (the update's window, the copy of the version, the warm adapters, what is new, the zoom, the worktree).
const FILES: [&str; 36] = [
    "src/workspace/recent_path_list.rs",
    "src/workspace/restart.rs",
    "src/workspace/schedules_view.rs",
    "src/workspace/send.rs",
    "src/workspace/setting_commands.rs",
    "src/workspace/settings_path.rs",
    "src/workspace/ship.rs",
    "src/workspace/ship/branch.rs",
    "src/workspace/ship_text.rs",
    "src/workspace/sidebar.rs",
    "src/workspace/sidebar_hide.rs",
    "src/workspace/start_tab.rs",
    "src/workspace/strip_passes.rs",
    "src/workspace/strip_scope.rs",
    "src/workspace/switch_cover.rs",
    "src/workspace/switch_wait.rs",
    "src/workspace/tab_drop.rs",
    "src/workspace/tab_facts.rs",
    "src/workspace/tab_hook.rs",
    "src/workspace/tab_mute.rs",
    "src/workspace/tab_ops.rs",
    "src/workspace/tab_select.rs",
    "src/workspace/tab_stack.rs",
    "src/workspace/tasks.rs",
    "src/workspace/tasks/clear_build.rs",
    "src/workspace/tasks/sheet.rs",
    "src/workspace/tasks/sheet/cleanup.rs",
    "src/workspace/tasks/sheet/merge.rs",
    "src/workspace/thread_export.rs",
    "src/workspace/update_notice.rs",
    "src/workspace/update_window.rs",
    "src/workspace/version_copy.rs",
    "src/workspace/warm_watch.rs",
    "src/workspace/whats_new.rs",
    "src/workspace/zoom.rs",
    "src/worktree.rs",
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

/// A text that a machine reads and no person: the name of a probe, a variable of the environment (`CURSIO_SCRIPT`), a key of a file of settings (`max_depth`), a
/// name of git's (`HEAD`) and a command line or a flag on its own (`--warm-take`). A sentence that names one of them in its middle, or begins with a flag, is for a person
/// and may be behind the language.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let one_word = !text.contains(char::is_whitespace);
    let made_of = |ok: fn(char) -> bool| text.chars().all(ok);
    let camel = text.chars().next().is_some_and(char::is_lowercase) && text.chars().any(char::is_uppercase) && made_of(char::is_alphanumeric);
    text.contains("$CURSIO_BIN")
        || (one_word && text.starts_with("--"))
        || (one_word && text.contains('-') && made_of(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-'))
        || (one_word && text.contains('_') && made_of(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'))
        || (one_word && text.contains('_') && made_of(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'))
        || (one_word && text.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit()) && text.chars().any(|ch| ch.is_ascii_uppercase()))
        || (one_word && camel)
        || (one_word && [".toml", ".json", ".md", ".sh", ".yml"].iter().any(|ending| text.ends_with(ending)))
}

/// Texts that stay bare on purpose in the files of the slice, and where each stands: the variables of the environment that a script sets or that tell Claude Code from
/// another agent, the names that git is asked for, the name that a script finds a part of the window by, the line that tells a script what the sidebar did, the key of the
/// file that a tab's hook reads and the two reasons of a failed update whose English words the code looks for in the text. A move of the code fails here and does not pass
/// for nothing.
const BARE: [(&str, &str); 11] = [
    ("src/workspace/ship/branch.rs", "CURSIO_SCRIPT"),
    ("src/workspace/warm_watch.rs", "CURSIO_SCRIPT"),
    ("src/workspace/tab_drop.rs", "CURSIO_FAKE_STRIP_DRAG"),
    ("src/worktree.rs", "CLAUDECODE"),
    ("src/worktree.rs", "HEAD"),
    ("src/workspace/tab_facts.rs", "HEAD"),
    ("src/workspace/ship.rs", "ready, the first push sets the upstream"),
    ("src/workspace/ship_text.rs", "(a path outside the folder)"),
    ("src/workspace/sidebar_hide.rs", "hides: no room for a list"),
    ("src/workspace/tab_hook.rs", "max_depth = {levels}"),
    ("src/workspace/update_window.rs", "the download did not come, so try again in a minute"),
];

#[test]
fn a_counted_noun_is_what_the_code_wrote_in_english_and_takes_its_form_by_the_number_in_russian() {
    let quit = |n: usize| quit_and_end_asks(n).expect("a window with sessions asks");
    let staged = |n: usize| staged_said(n, false);
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(quit(1), "End 1 session and quit? Do it again to confirm");
    assert_eq!(quit(3), "End 3 sessions and quit? Do it again to confirm");
    assert_eq!(quit_and_end_asks(0), None, "a window with nothing to end has nothing to ask");
    assert_eq!((staged(1), staged(2)), ("1 file staged".to_string(), "2 files staged".to_string()));
    assert_eq!(staged_said(0, false), "nothing staged");
    assert_eq!(staged_said(500, true), "500+ files staged", "a count that git cut is told as a lower bound, in the plural");

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_ne!(quit(1), "End 1 session and quit? Do it again to confirm", "the table has a row for the noun");
    assert_ne!(staged(1), "1 file staged", "the table has a row for the noun of the staged files");
    // The form follows the number as Russian counts: 1, 21 and 101 are one kind, 2 to 4, 22 to 24 and 102 another, and 0, 5 to 20, 25 and 111 to 114 the third. The
    // test does not say which word a row has (a word of the window is no pin), only that each kind of number gets its own form and that the count is in it.
    let kinds: [&[usize]; 3] = [&[1, 21, 101], &[2, 3, 4, 22, 24, 102], &[5, 11, 12, 14, 20, 25, 111, 112, 114]];
    let says: [&dyn Fn(usize) -> String; 2] = [&quit, &staged];
    for said in says {
        let form = |n: usize| said(n).replace(&n.to_string(), "N");
        let forms: Vec<String> = kinds
            .iter()
            .map(|kind| {
                for &n in kind.iter() {
                    assert!(said(n).contains(&n.to_string()), "the count {n} is in the words: {}", said(n));
                    assert_eq!(form(n), form(kind[0]), "{n} is told as {}", kind[0]);
                }
                form(kind[0])
            })
            .collect();
        assert!(forms[0] != forms[1] && forms[1] != forms[2] && forms[0] != forms[2], "each kind of number has its own form: {forms:?}");
    }
    // The count that git cut stands in the hole by its own name and takes the form of a number of the third kind, as 0 does.
    assert!(staged_said(500, true).starts_with("500+"), "{}", staged_said(500, true));
    assert_eq!(staged_said(500, true).replace("500+", "N"), staged(5).replace('5', "N"), "a lower bound is told as the many");
}

#[test]
fn a_sentence_of_the_commit_sheet_with_a_hole_is_made_from_its_row_and_what_is_in_the_hole_is_as_it_was_given() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(failure_words(Aim::Commit, "no answer."), "The message was not written: no answer");
    assert_eq!(failure_words(Aim::PullRequest, "no answer"), "The title and text were not written: no answer");

    let _speaking = i18n::forced::speak(Lang::Ru);
    let said = failure_words(Aim::Commit, "no answer.");
    assert_ne!(said, "The message was not written: no answer", "the table has a row for the sentence");
    assert!(said.contains("no answer") && !said.contains('{'), "the words of the writer stand in the hole of the row: {said}");
    // What the writer said goes in as it was said: a brace or the name of another hole in it is not a hole of the row.
    let odd = failure_words(Aim::Commit, "{n}");
    assert_ne!(odd, "The message was not written: {n}", "{odd}");
    assert_eq!(odd.replace("{n}", "no answer"), said, "the same sentence, with the words that were given");
}

#[test]
fn a_text_that_a_const_keeps_is_the_key_in_every_language_and_is_looked_up_where_it_is_used() {
    assert_eq!(NOT_A_SHELL.title, "Not a shell");
    let asked = NOT_A_SHELL.asked();
    assert_eq!((asked.title, asked.says), ("Not a shell", "An agent runs in this pane, not a shell. Close the pane to end it."));

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(NOT_A_SHELL.title, "Not a shell", "the const stays the key: what a pin or a script compares it with is English in every language");
    // The words are the table's (one row for each English text): the test says that the row is found where the const is used, not which Russian word it has (a word of
    // the window is no pin).
    let row = i18n::text("Not a shell");
    assert_ne!(row, "Not a shell", "the table has a row for the title");
    let asked = NOT_A_SHELL.asked();
    assert_eq!(asked.title, row, "where it is used the row is found");
    assert_ne!(asked.says, NOT_A_SHELL.says, "the table has a row for the sentence under it");
}

#[test]
fn no_probe_name_variable_revision_word_of_a_script_dump_or_line_for_an_agent_of_the_slice_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), 36);
    let mut wrapped = 0;
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            wrapped += 1;
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }
    assert!(wrapped > WRAPPED_AT_LEAST, "the slice's texts that the window says are behind the language: {wrapped}");

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    for (file, name) in BARE {
        let (_, lits) = sources.iter().find(|(source, _)| source == file).expect("a file of the slice");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} of {file} is behind the language");
    }

    // The lint itself: the names that it must know and the sentences that it must let through.
    for name in ["CURSIO_SCRIPT", "CLAUDECODE", "HEAD", "max_depth", "tab-drop", "config.toml", "--warm-take", "$CURSIO_BIN agent list"] {
        assert!(is_a_name_for_a_machine(name), "{name}");
    }
    for sentence in ["Open", "Update there", "Not a shell", "--on takes a branch that is there already", "It needs the program, like my-agent --acp"] {
        assert!(!is_a_name_for_a_machine(sentence), "{sentence}");
    }
}

/// How many of the slice's texts are behind the language at least: a count that falls says that a move of the code took a text out of the layer.
const WRAPPED_AT_LEAST: usize = 550;
