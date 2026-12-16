//! The third group of Settings files in the language of the window (the Automations form and its rhythm, the folders of projects, the rows of the Terminal page that name a
//! scheme, a selection or a command, the pages of the plans and of the tools, what agents are told, the trusted links, the history of visits, and the sheet that makes a
//! scheme with the files of looks behind it): a counted noun is asked for in the form its count takes (and a number that the code said in words is a digit in Russian, which
//! its noun agrees with), a sentence with a name in it is one sentence of the table with the name put in, a text kept in a `const` is found by its English text where it is
//! asked for, and what scripts, the config and the probes know a thing by does not follow the language. With Russian forced the tests read the real `i18n/ru.tsv`, so the rows
//! they name are the ones that are in it (`{words} worker`, `{words} level`, the sentence of the two caps, `The file of the look {name} is already gone.`, the name of the master's row
//! and the card of the font of the Terminal).
//!
//! The two lints at the end are the group's: no name that a machine reads is put behind the language, and every text that a `const` of these files keeps as a key is asked
//! for through `tr!` wherever the files read it.

use super::*;
use crate::i18n::Lang;
use crate::settings_ui::{Page, result_cards};
use crate::theme::custom::delete::Fate;
use crate::words_test::{Literal, literals, root, without_test_items};

#[test]
fn a_counted_noun_is_asked_for_in_the_form_its_count_takes_and_a_number_said_in_words_is_a_digit_in_russian() {
    assert_eq!(caps_words(true, 1, 1), "Each agent can run up to one worker, one level down");
    assert_eq!(caps_words(true, 3, 6), "Each agent can run up to six workers, three levels down");
    assert_eq!(caps_words(true, 3, 40), "Each agent can run up to 40 workers, three levels down", "a large number is a number in English too");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // The count stands after `до` and after `на`, and each noun has the forms of the case it is in: 1 and 21, 2 to 4 and 22, and the rest.
    assert_eq!(caps_words(true, 1, 1), "Каждый агент может запускать до 1 воркера, на 1 уровень вниз");
    assert_eq!(caps_words(true, 2, 6), "Каждый агент может запускать до 6 воркеров, на 2 уровня вниз");
    assert_eq!(caps_words(true, 5, 21), "Каждый агент может запускать до 21 воркера, на 5 уровней вниз");
    assert_eq!(caps_words(true, 4, 22), "Каждый агент может запускать до 22 воркеров, на 4 уровня вниз");
    assert_eq!(number_word(6), "6", "the number is a digit where the window does not say it in words");
}

#[test]
fn a_sentence_with_a_name_in_it_is_one_sentence_of_the_table_and_the_name_is_put_in() {
    let gone = |name: &str| Fate::Gone { file: std::path::PathBuf::from("/tmp/nord.toml") }.question(name);
    assert_eq!(gone("Nord"), "The file of the look Nord is already gone.");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(gone("Nord"), "Файл оформления Nord уже удалён.");
    assert_eq!(gone("Мой Nord"), "Файл оформления Мой Nord уже удалён.", "the name is put in as it was typed");
}

#[test]
fn a_text_kept_in_a_const_is_found_by_its_english_text_where_it_is_asked_for() {
    // Mended to the new fact (rule 8): a row that hangs on a switch is no longer said as `Off while remote control is off`, it is not drawn (`calm::dependents`), so the words of the
    // master's row are what is asked for in the table here.
    assert_eq!(remote_control_words(false), "No agent can start workers, bring a tab forward or use Cursio's tools");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(remote_control_words(false), "Ни один агент не может запускать воркеров, выводить вкладку вперёд или получать инструменты Cursio");
    assert_eq!(REMOTE_CONTROL, "Agents control Cursio", "the const is the key and does not move");
}

#[test]
fn a_row_is_found_in_its_card_by_the_english_title_it_has_in_the_table_whatever_the_window_says() {
    assert_eq!(result_cards::card_of(Page::Terminal, "Line height"), Some("Terminal font"));
    assert_eq!(result_cards::card_of(Page::Terminal, "Nothing of the kind"), None);

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(result_cards::card_of(Page::Terminal, tr!("Line height")), Some("Шрифт терминала"), "a title drawn in Russian is looked up by its English key");
    assert_eq!(result_cards::card_of(Page::Terminal, "Line height"), Some("Шрифт терминала"), "and so is the English one");
}

/// A non-test source of the group, with its name, its text and its literals (the `#[cfg(test)]` items blanked).
fn sources() -> Vec<(String, String, Vec<Literal>)> {
    [
        "src/settings_ui/result_cards.rs",
        "src/settings_ui/rhythm.rs",
        "src/settings_ui/roots.rs",
        "src/settings_ui/schedule_form.rs",
        "src/settings_ui/schedule_form/view.rs",
        "src/settings_ui/schedule_when.rs",
        "src/settings_ui/schedules.rs",
        "src/settings_ui/scheme_editor_row.rs",
        "src/settings_ui/selection_rows.rs",
        "src/settings_ui/small_job_model.rs",
        "src/settings_ui/style_cards.rs",
        "src/settings_ui/subscriptions_page.rs",
        "src/settings_ui/subscriptions_page/models.rs",
        "src/settings_ui/subscriptions_page/used.rs",
        "src/settings_ui/switches.rs",
        "src/settings_ui/teach_page.rs",
        "src/settings_ui/terminal_command_row.rs",
        "src/settings_ui/theme_pair.rs",
        "src/settings_ui/this_mac_name_row.rs",
        "src/settings_ui/tools_page.rs",
        "src/settings_ui/tools_page/access.rs",
        "src/settings_ui/tools_page/tabs.rs",
        "src/settings_ui/trusted_links.rs",
        "src/settings_ui/visits.rs",
        "src/theme/custom.rs",
        "src/theme/custom/by_hand.rs",
        "src/theme/custom/delete.rs",
        "src/theme/custom/edit.rs",
        "src/theme/custom/edit/worry.rs",
        "src/theme/custom/save.rs",
        "src/theme_editor_ui.rs",
    ]
    .into_iter()
    .map(|name| {
        let kept = without_test_items(&std::fs::read_to_string(root().join(name)).expect("a source of the group"));
        let lits = literals(&kept);
        (name.to_string(), kept, lits)
    })
    .collect()
}

/// A text that is a name for a machine and no word for a person: a probe's name, a key that a file or the config keeps, an environment variable, a word of a command line, a
/// path, a word of the language of schedules.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == extra);
    text.starts_with("settings-")
        || text.starts_with("schedule-form-")
        || text.starts_with("theme-editor-")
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
fn no_probe_name_key_variable_or_word_of_a_file_of_the_group_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), 31);
    for (file, _, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing). The words of the language of
    // schedules (`every 1h`) are a person's to type and `schedule.rs` reads them; the id that the sheet's colours carry while they are tried is no look's name.
    let bare = |file: &str, name: &str| {
        let (_, _, lits) = sources.iter().find(|(source, _, _)| source == file).expect("a source of the group");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} is behind the language in {file}");
    };
    bare("src/settings_ui/schedule_when.rs", "every 1h");
    bare("src/settings_ui/schedule_form/view.rs", "schedule-form-day");
    bare("src/settings_ui/roots.rs", "forget-root");
    bare("src/settings_ui/selection_rows.rs", "selection-colours-use");
    bare("src/settings_ui/teach_page.rs", "agents-name-tabs");
    bare("src/settings_ui/this_mac_name_row.rs", "this-mac-name-use");
    // Mended to the new fact (the Tools page names one agent): the steps of an agent's line are drawn in `tools_page/access.rs` now, under names that are made of its slug, so the guard stands on
    // the name of the menu of its level, which is a bare literal there; and the files of the page's tabs and of the agent are in the group.
    bare("src/settings_ui/tools_page/access.rs", "tools-agent-level");
    bare("src/settings_ui/trusted_links.rs", "trusted-link-remove");
    bare("src/theme_editor_ui.rs", "theme-editor-save");
    bare("src/theme/custom/edit.rs", "(editing)");
}

/// The name of the text that a line of source declares as a key, `const NAME: &str = tr_const!(`, with the line after it for a declaration that is cut.
fn key_declared(line: &str, next: &str) -> Option<String> {
    let mut rest = line.trim_start();
    if let Some(after) = rest.strip_prefix("pub") {
        rest = after;
        if rest.starts_with('(') {
            rest = &rest[rest.find(')')? + 1..];
        }
        rest = rest.trim_start();
    }
    let rest = rest.strip_prefix("const ").or_else(|| rest.strip_prefix("static "))?.trim_start();
    let (name, after) = rest.split_once(':')?;
    let after = after.trim_start();
    let after = after.strip_prefix("&'static str").or_else(|| after.strip_prefix("&str"))?.trim_start();
    let value = after.strip_prefix('=')?.trim_start();
    let value = if value.is_empty() { next.trim_start() } else { value };
    value.starts_with("tr_const!(").then(|| name.trim().to_string())
}

#[test]
fn every_text_that_a_const_of_the_group_keeps_as_a_key_is_asked_for_through_tr_where_the_group_reads_it() {
    let sources = sources();
    // The keys: a const of one text, with the file that declares it. A list or a tuple of texts is asked for entry by entry where it is read, and is not looked at here.
    let mut keys: Vec<(String, String)> = Vec::new();
    for (file, kept, _) in &sources {
        let lines: Vec<&str> = kept.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            if let Some(name) = key_declared(line, lines.get(at + 1).copied().unwrap_or("")) {
                keys.push((file.clone(), name));
            }
        }
    }
    assert!(keys.len() > 50, "the group keeps more than fifty texts in consts: {}", keys.len());

    // The lines of a dump that a script reads keep the key as it is: the words of a dump are the English ones in every language.
    let dumps = [("src/settings_ui/schedule_form.rs", "overlap asks: {OVERLAP_ASK}"), ("src/settings_ui/schedules.rs", "nothing: {NOTHING_RUNS}")];
    for (file, snippet) in dumps {
        let (_, kept, _) = sources.iter().find(|(source, _, _)| source == file).expect("a source of the group");
        assert!(kept.contains(snippet), "{snippet:?} is no longer in {file}: take the line out of the dumps that this lint leaves alone");
    }

    let stem = |file: &str| file.rsplit('/').next().unwrap_or(file).trim_end_matches(".rs").to_string();
    let is_word_byte = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut unasked = Vec::new();
    let mut read = 0;
    for (file, kept, _) in &sources {
        let lines: Vec<&str> = kept.lines().collect();
        for (home, name) in &keys {
            // A const is read by its name in its own file, and by `module::NAME` in another.
            let qualified = format!("{}::{name}", stem(home));
            for (at, line) in lines.iter().enumerate() {
                if line.trim_start().starts_with("//") || key_declared(line, lines.get(at + 1).copied().unwrap_or("")).as_deref() == Some(name.as_str()) {
                    continue;
                }
                for (found, _) in line.match_indices(name.as_str()) {
                    let bytes = line.as_bytes();
                    let alone = (found == 0 || !is_word_byte(bytes[found - 1])) && bytes.get(found + name.len()).is_none_or(|next| !is_word_byte(*next) && *next != b'!');
                    if !alone {
                        continue;
                    }
                    // The path before the name: `schedules::`, `super::tools_page::`.
                    let mut start = found;
                    while start > 0 && (is_word_byte(bytes[start - 1]) || bytes[start - 1] == b':') {
                        start -= 1;
                    }
                    let path = &line[start..found];
                    let read_here = if home == file { true } else { path.ends_with(&qualified[..qualified.len() - name.len()]) };
                    if !read_here {
                        continue;
                    }
                    read += 1;
                    let dump = dumps.iter().any(|(source, snippet)| *source == file.as_str() && line.contains(*snippet));
                    if !dump && !line[..start].ends_with("tr!(") {
                        unasked.push(format!("{file}:{}: {name} (kept in {home}) is read as it is, and not through `tr!`", at + 1));
                    }
                }
            }
        }
    }
    assert!(read > 50, "the lint looked at the places where the keys are read: {read}");
    assert!(unasked.is_empty(), "{}", unasked.join("\n"));
}
