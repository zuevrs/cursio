//! The second slice of the Workspace area in the language of the window (`i18n_workspace_b`, his A1033): a counted noun, a sentence with a hole and a text that a
//! `const` keeps are shown in the words of their row when the window speaks Russian and are what the code wrote when it speaks English, and nothing that a machine
//! reads (a probe's name, a variable of the environment, a key of the keymap's contexts, a word of the command line) is put behind the language in the 50 files of
//! the slice. With Russian forced the tests read the real `i18n/ru.tsv`, so the rows they name are the ones that are in it (`{count} file`,
//! `{agent} has no second screen: {why}`, `Active again` and `Its agent wrote to it after you archived it.`).

use super::{join_words, session_rest, session_rows, ship_view};
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};

/// The files of the slice: the seven of the first group (the browser's three, the card and its branch cleanup, view and block), the thirteen of the second (the
/// rows of the card, its preview), the twenty of the third (the ship view's parts, the turns, the workspace's own parts) and the ten of the fourth (the files'
/// panel and its choices, the first run, the forms, the asks of git, the floating panes). `list_earlier.rs` is not listed any more: the group Earlier went (his A1089a: the
/// past sessions are plain rows of the tab list) and its file with it, so the guard of its words has nothing to read.
const FILES: [&str; 50] = [
    "src/workspace/browser_view/annotating.rs",
    "src/workspace/browser_view/area.rs",
    "src/workspace/browser_view/pane.rs",
    "src/workspace/card.rs",
    "src/workspace/card/branch_block.rs",
    "src/workspace/card/branch_cleanup.rs",
    "src/workspace/card/branch_view.rs",
    "src/workspace/card/feed_rows.rs",
    "src/workspace/card/join_words.rs",
    "src/workspace/card/preview.rs",
    "src/workspace/card/preview/at_line.rs",
    "src/workspace/card/preview/at_revision.rs",
    "src/workspace/card/preview/lines.rs",
    "src/workspace/card/preview/pages.rs",
    "src/workspace/card/preview/table.rs",
    "src/workspace/card/review_ask.rs",
    "src/workspace/card/running_group.rs",
    "src/workspace/card/session_drop.rs",
    "src/workspace/card/session_note_rows.rs",
    "src/workspace/card/session_rows.rs",
    "src/workspace/card/ship_depth.rs",
    "src/workspace/card/ship_history.rs",
    "src/workspace/card/ship_tags.rs",
    "src/workspace/card/ship_view.rs",
    "src/workspace/card/turn_group.rs",
    "src/workspace/card/turn_pick.rs",
    "src/workspace/card/viewed.rs",
    "src/workspace/carry_on.rs",
    "src/workspace/carry_summary.rs",
    "src/workspace/chain_hint.rs",
    "src/workspace/chrome_pill.rs",
    "src/workspace/continue_all.rs",
    "src/workspace/cursor_bridge.rs",
    "src/workspace/customize_view.rs",
    "src/workspace/drop_preview.rs",
    "src/workspace/each_rows.rs",
    "src/workspace/editor_door.rs",
    "src/workspace/elsewhere.rs",
    "src/workspace/empty_window.rs",
    "src/workspace/empty_window_bar.rs",
    "src/workspace/files_choice.rs",
    "src/workspace/files_panel.rs",
    "src/workspace/files_view.rs",
    "src/workspace/firstrun.rs",
    "src/workspace/float/frame.rs",
    "src/workspace/float/minimize.rs",
    "src/workspace/float/mod.rs",
    "src/workspace/float/strip.rs",
    "src/workspace/forms.rs",
    "src/workspace/git_asks.rs",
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

/// A text that a machine reads and no person: the name of a probe or of a key of the keymap (`files-go-to-project`, `cmd-]`), a variable of the environment
/// (`CURSIO_SCRIPT`), a key of the config or a tool of the MCP (`allow_unfenced`), a key of a JSON that an agent reads (`protocolVersion`), a file name
/// (`config.toml`), and a command line (`$CURSIO_BIN ...`, `--acp`). A sentence that names one of them in its middle is for a person and may be behind the language.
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

/// Texts that stay bare on purpose in the files of the slice, and where each stands: a variable of the environment that the window reads, the name of a probe, a key
/// of the keymap's contexts, the shell line that resumes or forks an agent, the marker of a hand-off to an agent, the code that a plugin's failure is known by, and the
/// name that a script finds a part of the window by. A move of the code fails here and does not pass for nothing.
// `SessionsPanel` of `files_view.rs` is not listed any more: the panel at the left went (his A1089a) and its name with it, so the guard of that name has nothing to stand on. Mended to the new fact: the names of the
// chips of the empty places (`sessions-go-to-project`, `changes-go-to-project`, `files-go-to-project`) are rows of the table `empty_steps` now, and no file of the slice holds them.
const BARE: [(&str, &str); 14] = [
    ("src/workspace/card/feed_rows.rs", "sessions feed pane {manager}"),
    ("src/workspace/card/preview.rs", "VISUAL"),
    ("src/workspace/card/preview.rs", "EDITOR"),
    ("src/workspace/card/preview.rs", "timeout: the plugin did not answer in time"),
    ("src/workspace/card/session_rows.rs", "CURSIO_SCRIPT"),
    ("src/workspace/carry_on.rs", "{} --resume {id}{}"),
    ("src/workspace/carry_on.rs", "{} --fork {id}{}"),
    ("src/workspace/files_view.rs", "FilesPanel"),
    ("src/workspace/files_view.rs", "files-update-there"),
    ("src/workspace/float/mod.rs", "default size"),
    ("src/workspace/forms.rs", "pane-term"),
    ("src/workspace/forms.rs", "pane-chat"),
    ("src/workspace/git_asks.rs", "GITHUB {}"),
    ("src/workspace/git_asks.rs", "hand-off-task"),
];

#[test]
fn a_counted_noun_of_the_changes_line_is_what_the_code_wrote_in_english_and_takes_its_form_by_the_number_in_russian() {
    let said = |shown: usize, cut: usize| ship_view::changes_count_words(shown, cut);
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(said(1, 0), "1 file");
    assert_eq!(said(2, 0), "2 files");
    assert_eq!(said(0, 0), "0 files");
    assert_eq!(said(1432, 0), "1,432 files", "the thousands are told apart in the count, and the form is still told by the number");
    assert_eq!(said(200, 1232), "200 of 1,432 files");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (shown, words) in [(1, "1 файл"), (2, "2 файла"), (4, "4 файла"), (5, "5 файлов"), (11, "11 файлов"), (21, "21 файл"), (22, "22 файла"), (112, "112 файлов"), (1432, "1\u{a0}432 файла")] {
        assert_eq!(said(shown, 0), words, "{shown} files");
    }
    // The thousands are told apart in the number that goes in, with the no-break space that Russian writes them with, and the noun takes its form by the whole count.
    assert_eq!(said(200, 1232), "200 из 1\u{a0}432 файлов");
    // After `из` the whole count is in the genitive: the numbers that end in 1 (and not in 11) take one form and every other number takes the other, whatever the first number is.
    for (shown, cut, words) in [
        (1, 1, "1 из 2 файлов"),
        (3, 2, "3 из 5 файлов"),
        (10, 1, "10 из 11 файлов"),
        (20, 1, "20 из 21 файла"),
        (21, 1, "21 из 22 файлов"),
        (100, 1, "100 из 101 файла"),
        (110, 1, "110 из 111 файлов"),
    ] {
        assert_eq!(said(shown, cut), words, "{shown} of {}", shown + cut);
    }
}

/// The files of a list that was cut say how many of how many, and the noun after the total takes the form of the total (`20 of 21 files`), not of the files that are shown.
#[test]
fn the_files_of_a_cut_list_take_their_noun_from_the_total_in_each_language() {
    crate::testkit::small::the_noun_follows_the_count(|total| ship_view::changes_count_words(1, total - 1), &[2, 5, 11, 21, 22, 31]);
}

/// The count at the foot of the list of Sessions is written as the language of the window writes a count, in every line that has one: the thousands set apart with a comma in English and with
/// a no-break space in Russian (`diff::thousands`), and the sessions that a line brings or puts away are the OTHER sessions in both of its words.
#[test]
fn a_count_at_the_foot_of_the_sessions_list_is_written_the_way_the_language_writes_it() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(session_rows::list_more_words(1_200), "More (1,200)");
    assert_eq!(session_rows::more_words(8), "Show 8 more");
    assert_eq!(session_rows::untitled_foot_words(2_048, false), "No title (2,048)");
    assert_eq!(session_rest::bring_words("Claude Code", 5_000, false), "Show other sessions of Claude Code (5,000)");
    assert_eq!(session_rest::bring_words("Claude Code", 4_760, true), "Show more sessions of Claude Code (4,760)");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(session_rows::list_more_words(1_200), "Ещё (1\u{a0}200)");
    assert_eq!(session_rows::untitled_foot_words(2_048, false), "Без названия (2\u{a0}048)");
    assert_eq!(session_rest::bring_words("Claude Code", 5_000, false), "Показать остальные сессии Claude Code (5\u{a0}000)");
    assert_eq!(session_rest::bring_words("Claude Code", 240, false), "Показать остальные сессии Claude Code (240)");
}

#[test]
fn a_sentence_of_the_join_words_with_a_hole_is_made_from_its_row_and_the_name_in_the_hole_is_the_persons_own() {
    let said = |agent: &str, why: &str| join_words::no_door(agent, why);
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(said("my-agent", "it has no screen of its own"), "my-agent has no second screen: it has no screen of its own");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(said("my-agent", "it has no screen of its own"), "У my-agent нет второго экрана: it has no screen of its own");
    // What was typed goes in as it was typed: a `{why}` or a brace in it is not a hole of the row.
    assert_eq!(said("{why}", "{agent}"), "У {why} нет второго экрана: {agent}");
    // Mended to the new fact: the sentence has its row now, and the name of the computer is put in as it was typed.
    assert_eq!(join_words::far("work"), "Это окно открыто на компьютере work: сессии, которые идут там, подключаются из Cursio на нём");
}

#[test]
fn a_text_that_a_const_keeps_is_the_key_in_every_language_and_is_looked_up_where_it_is_used() {
    let tip = |back: bool, more: &str| session_rows::row_tip(back, "A title".to_string(), more).1;
    assert_eq!(session_rows::BACK_WORD, "Active again");
    assert_eq!(tip(true, ""), "Active again: Its agent wrote to it after you archived it.");
    assert_eq!(tip(false, "3 turns"), "3 turns");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(session_rows::BACK_WORD, "Active again", "the const stays the key: what a pin or a script compares it with is English in every language");
    // The words are the table's (one row for each English text): the test says that the rows are found where the const is used, not which Russian word a row has (a word of the window is no pin).
    let (back, why) = (i18n::text("Active again"), i18n::text("Its agent wrote to it after you archived it."));
    assert_ne!(back, "Active again", "the table has a row for the word");
    assert_ne!(why, "Its agent wrote to it after you archived it.", "the table has a row for the reason");
    assert_eq!(tip(true, ""), format!("{back}: {why}"), "where it is used the rows are found");
    assert_eq!(tip(false, "3 turns"), "3 turns", "what the caller says is not looked up");
}

#[test]
fn no_probe_name_variable_key_or_word_of_a_command_line_of_the_slice_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), 50);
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
    for name in ["files-go-to-project", "CURSIO_SCRIPT", "allow_unfenced", "protocolVersion", "config.toml", "--acp", "$CURSIO_BIN agent list"] {
        assert!(is_a_name_for_a_machine(name), "{name}");
    }
    for sentence in ["Open", "Update there", "Needs sign-in", "config.toml taken up", "It needs the program, like my-agent --acp"] {
        assert!(!is_a_name_for_a_machine(sentence), "{sentence}");
    }
}
