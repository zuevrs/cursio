//! The Thread in the language of the window (the first slice of the Thread, 48 files put behind `tr!`, `tr_f!`, `tr_n!` and `tr_const!`): one test for each
//! kind of text that had to be put there by hand (a counted noun, a sentence with a hole, the text of a `tr_const!`), each read with English and then with Russian
//! forced from the real `i18n/ru.tsv`, and one lint that no probe name, config key, word of a command line or name of a tool of these files is behind the language.

use crate::chat_ui::agent_list;
use crate::i18n::Lang;
use crate::words_test::{Literal, literals, root, without_test_items};

#[test]
fn a_counted_noun_of_the_thread_has_the_three_forms_of_russian_and_the_two_that_english_always_had() {
    for (count, words) in [(0, "0 calls"), (1, "1 call"), (2, "2 calls"), (14, "14 calls"), (21, "21 calls")] {
        assert_eq!(crate::chat_tools::calls_words(count), words);
    }
    assert_eq!(crate::chat_tools::running_words(1).as_deref(), Some("1 subagent running"));
    assert_eq!(crate::chat_tools::running_words(3).as_deref(), Some("3 subagents running"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for (count, words) in [
        (1, "1 вызов"),
        (2, "2 вызова"),
        (4, "4 вызова"),
        (5, "5 вызовов"),
        (0, "0 вызовов"),
        (11, "11 вызовов"),
        (14, "14 вызовов"),
        (21, "21 вызов"),
        (22, "22 вызова"),
        (25, "25 вызовов"),
        (101, "101 вызов"),
    ] {
        assert_eq!(crate::chat_tools::calls_words(count), words);
    }
    // Mended to the new fact: `{n} subagent running` has its counted row now, with the three forms of Russian.
    for (count, said) in [(1, "Работает 1 субагент"), (3, "Работают 3 субагента"), (5, "Работают 5 субагентов"), (21, "Работает 21 субагент")] {
        assert_eq!(crate::chat_tools::running_words(count).as_deref(), Some(said));
    }
}

#[test]
fn a_sentence_of_the_thread_with_a_hole_is_put_together_by_the_sentence_of_the_table_and_the_name_in_it_is_not_translated() {
    use crate::chat_offer::away_words;
    assert_eq!(away_words("", "compact", false), "/compact is not available in a Thread.");
    assert_eq!(away_words("omp", "compact", false), "/compact is not available in a Thread with omp.");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // Mended to the new fact: the glossary of the Russian window says Тред for Thread, here in its prepositional case.
    assert_eq!(away_words("", "compact", false), "Команда /compact недоступна в Треде.", "the hole is the name of the command, as the command line knows it");
    // Mended to the new fact: the sentence that names the agent has its row too, and the name of the agent is put in as it is.
    assert_eq!(away_words("omp", "compact", false), "Команда /compact недоступна в Треде с omp.");
}

#[test]
fn the_text_of_a_const_is_asked_for_where_it_is_shown_and_stays_the_english_key_of_its_row() {
    // Mended to the new fact: the list's own words for no agent (`NONE_HERE`) are gone, the list says it with `controls::no_agent_found` like every place does, so this rule is pinned by the
    // note of the row `Terminal`, which is a const of the same kind.
    const ENGLISH: &str = "a plain shell, no agent";
    assert_eq!(agent_list::TERMINAL_NOTE, ENGLISH);
    assert_eq!(tr!(agent_list::TERMINAL_NOTE), ENGLISH);

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(agent_list::TERMINAL_NOTE, ENGLISH, "the const is the key itself: what compares or looks up by it does not move with the language");
    assert_eq!(tr!(agent_list::TERMINAL_NOTE), "обычная оболочка, без агента");
}

/// What a new tab's choices say of the Terminal and of the Browser is asked for through the language where it is shown: the tip of each tile of the first screen and the Terminal's row in the `+` tab
/// said the English key of the note in every language, as the row of the list never did. The words are compared with what the layer gives for the key, never written here.
#[test]
fn the_notes_of_the_terminal_and_the_browser_are_asked_for_where_a_new_tab_is_chosen() {
    use crate::chat_ui::agent_list::{AgentList, AgentRow};
    use crate::chat_ui::start_page::{self, Tile};
    let list = AgentList {
        rows: vec![AgentRow { id: "codex".into(), name: "Codex".into(), word: String::new(), command: "codex".into(), note: String::new(), lacks: String::new(), in_use: true, open: 0 }],
        current: "Codex".into(),
        terminal: true,
        browser: true,
        ..AgentList::default()
    };
    // The tip's first row is the note as a sentence, so it differs from the note by its first letter only.
    let tip_of = |pick: fn(&Tile) -> bool| start_page::tiles(&list).into_iter().find(pick).expect("the page has the tile").says[0].to_lowercase();
    assert_eq!(tip_of(|tile| tile.shell), tr!(agent_list::TERMINAL_NOTE));
    assert_eq!(tip_of(|tile| tile.browser), tr!(agent_list::BROWSER_NOTE));
    assert_eq!(agent_list::terminal_note(), tr!(agent_list::TERMINAL_NOTE));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    for key in [agent_list::TERMINAL_NOTE, agent_list::BROWSER_NOTE] {
        assert_ne!(tr!(key), key, "{key:?} has a row of Russian: a text that is equal to its key was not asked for");
    }
    assert_eq!(tip_of(|tile| tile.shell), tr!(agent_list::TERMINAL_NOTE), "the tile of the Terminal");
    assert_eq!(tip_of(|tile| tile.browser), tr!(agent_list::BROWSER_NOTE), "the tile of the Browser");
    assert_eq!(agent_list::terminal_note(), tr!(agent_list::TERMINAL_NOTE), "the Terminal's row of the `+` tab");
}

/// The files of the Thread that were put behind the language by this slice.
const FILES: [&str; 48] = [
    "src/chat_checkpoint.rs",
    "src/chat_msgs.rs",
    "core/src/chat_offer.rs",
    "core/src/chat_tools.rs",
    "src/chat_ui.rs",
    "src/chat_ui/access.rs",
    "src/chat_ui/agent_list.rs",
    "src/chat_ui/agent_tabs.rs",
    "src/chat_ui/annotation_chip.rs",
    "src/chat_ui/ask_card.rs",
    "src/chat_ui/ask_card/always_words.rs",
    "src/chat_ui/ask_card/key_hints.rs",
    "src/chat_ui/ask_card/plan_body.rs",
    "src/chat_ui/ask_dock.rs",
    "src/chat_ui/ask_files.rs",
    "src/chat_ui/assign_card.rs",
    "src/chat_ui/branch_chip.rs",
    "src/chat_ui/branch_notice.rs",
    "src/chat_ui/calm.rs",
    "src/chat_ui/cards.rs",
    "src/chat_ui/carried.rs",
    "src/chat_ui/carry_summary.rs",
    "src/chat_ui/code_blocks.rs",
    "src/chat_ui/context.rs",
    "src/chat_ui/continue_where.rs",
    "src/chat_ui/cursor.rs",
    "src/chat_ui/cursor/tray.rs",
    "src/chat_ui/effort_card/card.rs",
    "src/chat_ui/element_chip.rs",
    "src/chat_ui/find.rs",
    "src/chat_ui/folds.rs",
    "src/chat_ui/foot_row.rs",
    "src/chat_ui/git_bar.rs",
    "src/chat_ui/give_up.rs",
    "src/chat_ui/glyph_field/engine.rs",
    "src/chat_ui/govern.rs",
    "src/chat_ui/held.rs",
    "src/chat_ui/history_rail.rs",
    "src/chat_ui/isolation.rs",
    "src/chat_ui/issue_chip.rs",
    "src/chat_ui/limits_strip.rs",
    "src/chat_ui/link_menu.rs",
    "src/chat_ui/list_slots.rs",
    "src/chat_ui/live_line.rs",
    "src/chat_ui/math_draw.rs",
    "src/chat_ui/math_symbols.rs",
    "src/chat_ui/math_tex.rs",
    "src/chat_ui/mermaid.rs",
];

/// The literals of a file of `FILES`, with the `#[cfg(test)]` items blanked.
fn literals_of(file: &str) -> Vec<Literal> {
    let text = std::fs::read_to_string(root().join(file)).unwrap_or_else(|error| panic!("{file} is no longer where the slice read it: {error}"));
    literals(&without_test_items(&text))
}

/// A text that is a name for a machine and no word for a person: a probe's name, a key that a file keeps, the name of an environment variable
/// or of a tool, a word of a command line.
fn is_a_name_for_a_machine(text: &str) -> bool {
    const KEYS: [&str; 4] = ["chat-", "ask-", "agent-", "history-"];
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == extra);
    KEYS.iter().any(|key| text.starts_with(key))
        || text.contains("$CURSIO_BIN")
        || text.starts_with("--")
        || text.contains(" --")
        || (one_word && text.contains('-') && made_of('-'))
        || (one_word && text.contains('_') && made_of('_'))
        || (one_word && text.starts_with("CURSIO_") && text.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_'))
}

#[test]
fn no_probe_name_key_or_word_of_a_command_line_in_the_thread_is_put_behind_the_language() {
    let mut wrapped = 0;
    for file in FILES {
        for lit in literals_of(file).iter().filter(|lit| lit.wrapped.is_some()) {
            wrapped += 1;
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }
    assert!(wrapped > 250, "the lint reads the words that are behind the language of these files: {wrapped}");

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    for (file, name) in [
        // Mended to the new fact (the owner's A1399): the rows of the mode's list moved into the model's menu, and the one name that `access.rs` still draws is the mark of the mode.
        ("src/chat_ui/access.rs", "chat-opt-mode-mark"),
        ("src/chat_ui/agent_list.rs", "agent-list-none"),
        ("src/chat_ui/branch_notice.rs", "chat-where-notice"),
        ("src/chat_ui/continue_where.rs", "chat-continue"),
        // Mended to the new fact: the context ring, its tip and its tray moved out of `cursor.rs` into `cursor/tray.rs`, and the row named `chat-usage-window` went with the menu's old words; the header of
        // the tray, which `chat-usage-title` is the title of, is drawn in `cursor/tray/legend.rs` since the tray was rebuilt with its legend.
        ("src/chat_ui/cursor/tray/legend.rs", "chat-usage-title"),
        ("src/chat_ui/history_rail.rs", "history-rail"),
        ("src/chat_ui/limits_strip.rs", "chat-limits-pill"),
        ("src/chat_ui/live_line.rs", "chat-live-verb"),
        ("src/chat_ui/ask_card/plan_body.rs", "ask-plan-words"),
    ] {
        let lits = literals_of(file);
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} is behind the language in {file}");
    }
}
