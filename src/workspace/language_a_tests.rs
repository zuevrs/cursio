//! The first slice of the Workspace area in the language of the window (`i18n_workspace_a`, his A1033): a counted noun, a sentence with a hole and a text that a
//! `const` keeps are shown in the words of their row when the window speaks Russian and are what the code wrote when it speaks English, and nothing that a machine
//! reads (a probe's name, a variable of the environment, a key of the keymap, a word of the command line, a key of the config, a tool of the MCP) is put behind the
//! language in the 39 files of the slice. With Russian forced the tests read the real `i18n/ru.tsv`, so the rows they name are the ones that are in it
//! (`{n} tabs`, `{name} is not the name of a variable: ...` and `Empty: automatic name`).

use crate::i18n::{self, Lang};
use crate::words_test::{Literal, is_test_file, literals, root, without_test_items};
use crate::{catalogue, tabs};

use super::nest_rows::helpers_words;

/// The files of the slice: the two of the first group (the app and the catalogue of agents), the thirteen of the second (files, import, projects, quick entry, the
/// shell's frame) and the twenty-three of the third (the shell's parts, the strips, the view, the workspace's own parts).
// MENDED to the new fact (the crate cut, item 2): `src/tab_names.rs` is of the slice, since what a tab is called went there from `tabs.rs`.
const FILES: [&str; 39] = [
    "src/app.rs",
    "core/src/catalogue.rs",
    "src/files.rs",
    "src/files_list.rs",
    "src/findbar.rs",
    "src/hud.rs",
    "src/import_ui.rs",
    "src/import_ui/keys_part.rs",
    "src/proc_list.rs",
    "core/src/project.rs",
    "core/src/projects.rs",
    "src/quick_entry.rs",
    "src/quick_entry_ui.rs",
    "src/region_ui.rs",
    "src/shell.rs",
    "src/shell/asking.rs",
    "src/shell/place.rs",
    "src/shell/point_words.rs",
    "src/shell/quick.rs",
    "src/shell/schedules.rs",
    "src/shell/schemes_heard.rs",
    "src/shell/system_display.rs",
    "src/shell/watching.rs",
    "src/sidebar.rs",
    "src/statusbar.rs",
    "core/src/tab_names.rs",
    "src/tabs.rs",
    "src/view.rs",
    "src/view/app_link.rs",
    "src/workspace.rs",
    "src/workspace/actions.rs",
    "src/workspace/agent_switch.rs",
    "src/workspace/attention.rs",
    "src/workspace/auto_clean.rs",
    "src/workspace/awake.rs",
    "src/workspace/bar.rs",
    "src/workspace/bar_menu.rs",
    "src/workspace/block_nothing.rs",
    "src/workspace/browser_view.rs",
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

/// A text that a machine reads and no person: the name of a probe or of a key of the keymap (`import-undo`, `cmd-]`), a variable of the environment
/// (`CURSIO_FONT`), a key of the config or a tool of the MCP (`allow_unfenced`), a key of a JSON that an agent reads (`protocolVersion`), a file name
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

/// Texts that stay bare on purpose in the files of the slice, and where each stands: the name of a variable that the window reads, the name of a probe, a key of the
/// keymap's contexts, a key of a protocol's JSON, the reply of a command that an agent runs, and the words that a notice is known by. A move of the code fails here
/// and does not pass for nothing.
const BARE: [(&str, &str); 16] = [
    ("src/app.rs", "CURSIO_FONT"),
    ("src/app.rs", "cmd-]"),
    ("core/src/catalogue.rs", "CURSIO_PANE"),
    ("core/src/catalogue.rs", "protocolVersion"),
    ("src/files.rs", "SystemRoot"),
    ("src/findbar.rs", "CURSIO_MOTION"),
    ("src/import_ui.rs", "import-undo"),
    ("src/import_ui/keys_part.rs", "import-keys-add"),
    ("core/src/project.rs", "{path} is not in the project"),
    ("src/region_ui.rs", "region-allow"),
    ("src/shell.rs", "CURSIO_RESIDENT"),
    ("src/view.rs", "Terminal Raw"),
    ("src/view.rs", "CURSIO_OPTION_AS_META"),
    ("src/workspace.rs", "CURSIO_LIGHT_AFTER_MS"),
    ("src/workspace/awake.rs", "CURSIO_SCRIPT"),
    ("src/workspace/browser_view.rs", "browser-passkey-open"),
];

#[test]
fn a_counted_noun_of_the_tab_strip_is_what_the_code_wrote_in_english_and_takes_its_form_by_the_number_in_russian() {
    let names = |count: usize| -> Vec<String> { (0..count).map(|n| format!("tab {n}")).collect() };
    let tip = |count: usize, asking: usize| tabs::fold_tip(&names(count), asking, 0, 0);
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(tip(5, 2), "5 tabs, 2 ask something of you");
    // Mended to the new fact: the English of the code never varied these two words (`1 tabs`, `1 ask`), and a person reads `1 tab, 1 asks`.
    assert_eq!(tip(1, 1), "1 tab, 1 asks something of you");
    assert_eq!(tabs::fold_tip(&names(2), 0, 0, 0), "tab 0, tab 1", "nothing asks: the names are the tip, in any language");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // `{n} tab` and `{n} asks something of you` each have a row of three forms. The second had none when this was written and stayed the English of the code with its number in it:
    // mended to the new fact, which is the row that the Russian words of the window brought.
    for (count, said) in [(1, "1 вкладка"), (2, "2 вкладки"), (4, "4 вкладки"), (5, "5 вкладок"), (11, "11 вкладок"), (21, "21 вкладка"), (22, "22 вкладки"), (112, "112 вкладок")] {
        assert_eq!(tip(count, 3), format!("{said}, 3 спрашивают вас"), "{count} tabs");
    }
    for (asking, said) in [(1, "1 спрашивает вас"), (2, "2 спрашивают вас"), (5, "5 спрашивают вас"), (11, "11 спрашивают вас"), (21, "21 спрашивает вас")] {
        assert_eq!(tip(2, asking), format!("2 вкладки, {said}"), "{asking} ask something of you");
    }
    assert_eq!(tabs::fold_tip(&names(2), 0, 0, 0), "tab 0, tab 1", "the names of the tabs are the person's own");
}

#[test]
fn the_helpers_of_a_manager_are_counted_as_the_code_wrote_them_in_english_and_take_their_form_by_the_number_in_russian() {
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(helpers_words(1), "1 worker");
    assert_eq!(helpers_words(3), "3 workers");
    assert_eq!(helpers_words(0), "0 workers");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // One form for 1, 21 and 101, a second for 2 to 4 and 22 to 24, and a third for the rest, with 0 and the teens among it.
    let said = [
        (0, "0 воркеров"),
        (1, "1 воркер"),
        (2, "2 воркера"),
        (4, "4 воркера"),
        (5, "5 воркеров"),
        (11, "11 воркеров"),
        (12, "12 воркеров"),
        (14, "14 воркеров"),
        (21, "21 воркер"),
        (22, "22 воркера"),
        (25, "25 воркеров"),
        (101, "101 воркер"),
        (111, "111 воркеров"),
    ];
    for (count, words) in said {
        assert_eq!(helpers_words(count), words, "{count} workers");
    }
}

#[test]
fn a_sentence_of_the_catalogue_with_a_hole_is_made_from_its_row_and_the_name_in_the_hole_is_the_persons_own() {
    let said = |name: &str| catalogue::check_env_name(name).expect_err("not the name of a variable");
    assert_eq!(i18n::lang(), Lang::En);
    assert_eq!(said("lower"), "lower is not the name of a variable: capital letters, digits and _, like MY_AGENT_API_KEY");
    assert_eq!(catalogue::check_env_name("MY_AGENT_API_KEY"), Ok(()), "a name that is one is no sentence in any language");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(said("lower"), "lower — не имя переменной: заглавные буквы, цифры и _, например MY_AGENT_API_KEY");
    // What was typed goes in as it was typed: a `{name}` or a brace in it is not a hole of the row.
    assert_eq!(said("{name}"), "{name} — не имя переменной: заглавные буквы, цифры и _, например MY_AGENT_API_KEY");
    assert_eq!(catalogue::check_env_name("MY_AGENT_API_KEY"), Ok(()));
    // A sentence whose hole is filled by a number of the code is made from its row too. It had none when this was written and was the English of the code with its hole
    // filled: mended to the new fact, which is the row that the Russian words of the window brought.
    let too_many = catalogue::env_names(&(0..99).map(|n| format!("KEY_{n}")).collect::<Vec<_>>().join(" ")).expect_err("more than the most");
    assert_eq!(too_many, "Не больше 16 переменных");
}

#[test]
fn a_text_that_a_const_keeps_is_the_key_in_every_language_and_is_looked_up_where_it_is_used() {
    assert_eq!(tabs::TAB_NAME_CLEARED, "Empty: automatic name");
    assert_eq!(tabs::tab_name_hint(true), "Empty: automatic name");
    assert_eq!(tabs::tab_name_hint(false), "Name this tab");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(tabs::TAB_NAME_CLEARED, "Empty: automatic name", "the const stays the key: what a pin or a script compares it with is English in every language");
    assert_eq!(tabs::tab_name_hint(true), "Пусто: автоматическое имя", "where it is used the row is found");
    // This one had no row when the test was written and was the English of the code: mended to the new fact, which is the row that the Russian words of the window brought.
    assert_eq!(tabs::tab_name_hint(false), "Назовите эту вкладку");
}

#[test]
fn no_probe_name_variable_key_or_word_of_a_command_line_of_the_slice_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), 39);
    let mut wrapped = 0;
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            wrapped += 1;
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }
    assert!(wrapped > 400, "the slice's texts that the window says are behind the language: {wrapped}");

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    for (file, name) in BARE {
        let (_, lits) = sources.iter().find(|(source, _)| source == file).expect("a file of the slice");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} of {file} is behind the language");
    }

    // The lint itself: the names that it must know and the sentences that it must let through.
    for name in ["import-undo", "CURSIO_FONT", "allow_unfenced", "protocolVersion", "config.toml", "--acp", "$CURSIO_BIN agent list"] {
        assert!(is_a_name_for_a_machine(name), "{name}");
    }
    for sentence in ["Open", "sign in with devin auth login --force-manual", "Needs sign-in", "config.toml taken up", "It needs the program, like my-agent --acp"] {
        assert!(!is_a_name_for_a_machine(sentence), "{sentence}");
    }
}
