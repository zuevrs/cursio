//! The Settings in the language of the window (the first slice of the language layer: `settings_ui.rs`, `settings_ui/computers.rs`, `customize.rs` and
//! `terminal_page.rs`): a page, a group, a refusal of the Computers page and a line of the Terminal page are shown in the words of the window and keep the
//! English text of the code as their key; what scripts, the config and the probes know a page or a control by does not follow the language; and no such name is
//! put behind the layer. With Russian forced the tests read the real `i18n/ru.tsv`, so the rows they name are the ones that are in it (`Integrations`,
//! `Usage and limits`, the two refusals of the form that adds a computer, `Already added as {shown}`, the line under `Scroll speed`, `{keys} (not valid)`
//! and `{points} pt`).

use super::*;
use crate::i18n::{self, Lang};
use crate::words_test::{Literal, literals, root, without_test_items};

fn have() -> Vec<MachineConfig> {
    vec![MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false }]
}

/// What a press on Connect says of what is in the two fields of the form that adds a computer, or none where it adds the computer.
fn refusal(name: &str, host: &str) -> Option<String> {
    computers::machine_to_add(name, host, &have()).err().map(|refused| refused.note)
}

/// What scripts, the config and the probes know a page by, one line for each page: its name, the key of its group and whether a name stands over it.
fn by_name() -> Vec<String> {
    Page::ALL.iter().map(|page| format!("{} | {} | {:?}", page.name(), page.group(), page.group_name())).collect()
}

#[test]
fn a_page_and_its_group_are_shown_in_the_window_s_words_and_known_by_the_english_text_in_every_language() {
    let english = by_name();
    assert!(english.contains(&"subscriptions | Agents | Some(\"Agents\")".to_string()), "{english:?}");
    assert_eq!((Page::Subscriptions.title(), Page::Computers.group()), ("Usage and limits", "Integrations"));

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(by_name(), english, "the name of a page and the key of a group are made of the English words");
    assert_eq!(Page::Subscriptions.title(), "Использование и лимиты", "what the list of pages draws is asked for through the layer");
    assert_eq!(Page::Computers.group(), "Integrations", "the key of the group is English still");
    assert_eq!(tr!(Page::Computers.group()), "Интеграции", "and the word that the group's head draws is the table's");
}

#[test]
fn a_refusal_that_a_const_holds_is_shown_in_the_window_s_words_and_what_compares_it_asks_for_the_same_text() {
    assert_eq!(refusal("", "").as_deref(), Some("Say where ssh goes: user@host, or a name from your ssh config"));
    assert_eq!(refusal("devbox", "me@elsewhere").as_deref(), Some("There is one with that name already"));

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(refusal("", "").as_deref(), Some("Скажите, куда идёт ssh: user@host или имя из ssh config"));
    let taken = refusal("devbox", "me@elsewhere").expect("the name is taken");
    assert_eq!(taken, "Такое имя уже есть");
    // The form knows that a refusal is about the name by comparing the note with the const, so the const is asked for there too: a compare with the
    // key itself would never be true in a window that speaks Russian.
    assert_eq!(computers::NAME_TAKEN, "There is one with that name already", "the const is the key, in English");
    assert_ne!(computers::NAME_TAKEN, taken);
    assert_eq!(tr!(computers::NAME_TAKEN), taken);
}

#[test]
fn a_sentence_with_a_name_in_it_is_one_sentence_of_the_table_and_the_name_is_put_in() {
    assert_eq!(computers::address_taken("mini"), "Already added as mini");
    assert_eq!(refusal("", "me@devbox").as_deref(), Some("Already added as devbox"));

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(computers::address_taken("mini"), "Уже добавлен как mini");
    assert_eq!(refusal("", "me@devbox").as_deref(), Some("Уже добавлен как devbox"));
}

#[cfg(target_os = "macos")]
#[test]
fn a_line_that_says_it_as_the_system_does_is_found_in_the_table_by_the_words_of_this_mac_and_the_words_a_search_goes_by_stay_as_they_are() {
    let (about, words) = terminal_page::scroll_speed_words();
    assert_eq!(about, "Multiplies wheel and trackpad; Option on a wheel is five times faster");

    let _speaking = i18n::forced::speak(Lang::Ru);
    let (said, searched) = terminal_page::scroll_speed_words();
    assert_eq!(said, "Умножает колесо и трекпад; Option на колесе — в пять раз быстрее");
    assert_eq!(searched, words, "the words that a search goes by are not said in Russian by this slice: an English one finds the row");
}

#[test]
fn a_hole_that_had_a_format_spec_is_made_first_and_the_sentence_has_the_piece_as_its_hole() {
    assert_eq!(shortcut_shown(false, true, "ctrl-nonsense"), "\"ctrl-nonsense\" (not valid)");
    assert_eq!(shortcut_shown(true, true, "ctrl-nonsense"), "Press the keys\u{2026}");
    assert_eq!(shortcut_shown(false, false, "ctrl-nonsense"), "");
    assert_eq!((terminal_page::points_shown(13.0), terminal_page::points_shown(12.4)), ("13 pt".to_string(), "12 pt".to_string()), "whole points, as `{{:.0}}` made them");

    let _speaking = i18n::forced::speak(Lang::Ru);
    assert_eq!(shortcut_shown(false, true, "ctrl-nonsense"), "\"ctrl-nonsense\" (недопустимо)", "the keys are put in as they were typed, quoted");
    assert_eq!(terminal_page::points_shown(13.0), "13 пт", "the number is made before the sentence and is the hole of it");
}

/// A non-test source of this slice, with its name and its literals (the `#[cfg(test)]` items blanked).
fn sources() -> Vec<(String, Vec<Literal>)> {
    ["src/settings_ui.rs", "src/settings_ui/computers.rs", "src/settings_ui/customize.rs", "src/settings_ui/terminal_page.rs"]
        .into_iter()
        .map(|name| {
            let kept = without_test_items(&std::fs::read_to_string(root().join(name)).expect("a source of the slice"));
            (name.to_string(), literals(&kept))
        })
        .collect()
}

/// A text that is a name for a machine and no word for a person: a probe's name, a key that a file or the config keeps, an environment variable, a word of a
/// command line, a path.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == extra);
    text.starts_with("settings-")
        || text.starts_with("customize-")
        || text.starts_with("CURSIO_")
        || text.starts_with("__")
        || text.starts_with("--")
        || text.starts_with("cursio ")
        || text.contains("$CURSIO_BIN")
        || text.starts_with("~/")
        || (one_word && text.contains('-') && made_of('-'))
        || (one_word && text.contains('_') && made_of('_'))
}

#[test]
fn no_probe_name_key_variable_or_path_of_the_settings_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), 4);
    for (file, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing).
    let bare = |file: &str, name: &str| {
        let (_, lits) = sources.iter().find(|(source, _)| source == file).expect("a source of the slice");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} is behind the language in {file}");
    };
    bare("src/settings_ui/computers.rs", "reconnect-machine");
    bare("src/settings_ui/computers.rs", "machine-list");
    bare("src/settings_ui/computers.rs", "__this_mac__");
    bare("src/settings_ui/computers.rs", "CURSIO_METERS_INTERVAL_MS");
    bare("src/settings_ui/customize.rs", "customize-form-close");
    bare("src/settings_ui/terminal_page.rs", "theme-picker");
    bare("src/settings_ui/terminal_page.rs", "import-terminal");
}

#[cfg(feature = "offscreen")]
mod in_russian {
    use super::*;
    use crate::settings_ui::window_tests::{drawn, lock_window, settings_window_held};
    use gpui_kit::TestAppContext;

    /// The names of the controls that a page draws, one for each: what a script presses and what a test reads a box by.
    fn named(cx: &mut TestAppContext, page: Page) -> Vec<String> {
        let _lock = lock_window();
        let (handle, _view) = settings_window_held(cx, page, &Config::default());
        let names = drawn(cx, handle).0.keys().cloned().collect();
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        names
    }

    #[gpui_kit::test]
    fn a_page_drawn_in_russian_has_the_controls_that_scripts_press_under_the_names_they_have_in_english(cx: &mut TestAppContext) {
        for page in [Page::General, Page::Terminal, Page::Computers] {
            let english = named(cx, page);
            assert!(english.contains(&"settings-group-integrations".to_string()), "{page:?}: the group's head is named by its key: {english:?}");
            let _speaking = i18n::forced::speak(Lang::Ru);
            assert_eq!(named(cx, page), english, "{page:?}");
        }
    }
}
