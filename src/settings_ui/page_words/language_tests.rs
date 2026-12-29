//! The second group of Settings files in the language of the window (the pages of the agents, the catalogue, the library, the notifications, the panes, the plugins
//! and the rail, the About page, the rows beside them, and the sheet and the config editor that they read): a sentence with a name in it is the one sentence of the
//! table with the name put in, a text kept in a `const` is found by its English text where it is asked for, a line that says it as the system does is found by the
//! words of this Mac, and what scripts, the config, the environment and the registry know a thing by does not follow the language. With Russian forced the tests read
//! the real `i18n/ru.tsv`, so the rows they name are the ones that are in it (`This project: {shown}{ellipsis}`, `Sends dictated words at once; a voice call sends by itself`, the two lines of `Fill the
//! strip` and `Empty: it is called This Mac.`). The line of the Mac's sleep is told with a row for a LINE and none for a TITLE: a control's probe name is made of the
//! title that a row shows, so a page drawn in Russian with a row for a title of the General page changes the names that a script presses (the test of
//! `settings_ui::language_tests` that draws it says so).
//!
//! The two lints at the end are the group's: no name that a machine reads is put behind the language, and every text that a `const` of these files keeps as a key is
//! asked for through `tr!` wherever the files read it.

use super::*;
use crate::i18n::Lang;
use crate::settings_ui::{SettingsView, project_scope, rail_page};
use crate::words_test::{Literal, literals, root, without_test_items};

#[test]
fn a_label_with_the_name_of_a_project_is_one_sentence_of_the_table_with_the_name_put_in() {
    let long = "a-project-with-a-very-long-folder-name";
    assert_eq!(project_scope::this_label("cursio"), "This project: cursio");
    let cut = project_scope::this_label(long);
    assert!(cut.starts_with("This project: a-project-with-a-very-") && cut.ends_with('\u{2026}'), "{cut}");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(project_scope::this_label("cursio"), "Этот проект: cursio");
    let cut = project_scope::this_label(long);
    assert!(cut.starts_with("Этот проект: a-project-with-a-very-") && cut.ends_with('\u{2026}'), "the name is cut as it was and the ellipsis stands after it: {cut}");
}

#[test]
fn a_text_kept_in_a_const_is_found_by_its_english_text_where_it_is_asked_for_and_the_search_says_a_row_in_the_same_words() {
    assert_eq!(SENDS_DICTATED, "Sends dictated words at once; a voice call sends by itself");
    assert_eq!(tr!(SENDS_DICTATED), "Sends dictated words at once; a voice call sends by itself", "English asks no table");
    let english = SettingsView::pack_searchable(&[rail_page::FILL_ROW]);
    assert_eq!((english[0].0, english[0].1.as_str()), ("Stretch tabs", "Tabs along the top share its room"));

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    assert_eq!(tr!(SENDS_DICTATED), "Надиктованное уходит сразу; голосовой звонок отправляет сам");
    assert_eq!(SENDS_DICTATED, "Sends dictated words at once; a voice call sends by itself", "the const is the key and does not move");
    let russian = SettingsView::pack_searchable(&[rail_page::FILL_ROW]);
    assert_eq!((russian[0].0, russian[0].1.as_str()), ("Растянуть вкладки", "Вкладки вдоль верхнего края делят его место"));
    assert_eq!(russian[0].2, english[0].2, "the words that a search goes by are not said in Russian by this group: an English one finds the row");
    assert_eq!(rail_page::FILL_ROW.0, "Stretch tabs", "the title in the const is the key, and what the search is matched against in English");
}

#[cfg(not(windows))]
#[test]
fn a_line_that_says_it_as_the_system_does_is_found_in_the_table_by_the_words_of_this_mac() {
    assert_eq!(keep_awake(), "Keep awake");
    assert_eq!(this_computer_has_no_name(), "Empty: it is called This Mac.");

    let _speaking = crate::testkit::i18n::forced::speak(Lang::Ru);
    // Mended to the new fact: the Russian hint says the name of this computer as the list of computers does, with the Russian word for `This`, and not in English words.
    assert_eq!(this_computer_has_no_name(), "Пусто: он называется «Этот Mac».");
    // The title has its row now, as the line above it has: it is told in Russian, and the name of its control stays the English one (`source` finds the English by the one row that has the Russian).
    assert_ne!(keep_awake(), "Keep awake", "a title is found in the table by its English words, and it is told in Russian");
}

/// A non-test source of the group, with its name, its text and its literals (the `#[cfg(test)]` items blanked).
fn sources() -> Vec<(String, String, Vec<Literal>)> {
    [
        "core/src/agent_sheet.rs",
        "core/src/agent_sheet/write.rs",
        "core/src/config_edit.rs",
        "src/settings_ui/about_page.rs",
        "src/settings_ui/agents_page.rs",
        "src/settings_ui/browser_card.rs",
        "src/settings_ui/catalogue_page.rs",
        "src/settings_ui/catalogue_page/account_row.rs",
        "src/settings_ui/catalogue_page/find.rs",
        "src/settings_ui/catalogue_page/health.rs",
        "src/settings_ui/catalogue_page/more.rs",
        "src/settings_ui/catalogue_page/profiles_card.rs",
        "src/settings_ui/catalogue_page/rows.rs",
        "src/settings_ui/checkpoints_page.rs",
        "src/settings_ui/clean_rows.rs",
        "src/settings_ui/command_row.rs",
        "src/settings_ui/customize/empty.rs",
        "src/settings_ui/editor_row.rs",
        "src/settings_ui/general_page.rs",
        "src/settings_ui/keys.rs",
        "src/settings_ui/library_page.rs",
        "src/settings_ui/login_item.rs",
        "src/settings_ui/login_item/run.rs",
        "src/settings_ui/mac_only.rs",
        "src/settings_ui/new_tab_row.rs",
        "src/settings_ui/notify_grid.rs",
        "src/settings_ui/page_leads.rs",
        "src/settings_ui/page_words.rs",
        "src/settings_ui/pane_rows.rs",
        "src/settings_ui/plugins_get.rs",
        "src/settings_ui/plugins_page.rs",
        "src/settings_ui/presets.rs",
        "src/settings_ui/project_scope.rs",
        "src/settings_ui/rail_page.rs",
    ]
    .into_iter()
    .map(|name| {
        let kept = without_test_items(&std::fs::read_to_string(root().join(name)).expect("a source of the group"));
        let lits = literals(&kept);
        (name.to_string(), kept, lits)
    })
    .collect()
}

/// A text that is a name for a machine and no word for a person: a probe's name, a key that a file or the config keeps, an environment variable, a word of a command
/// line, a path, a key of the registry.
fn is_a_name_for_a_machine(text: &str) -> bool {
    let one_word = !text.contains(' ');
    let made_of = |extra: char| text.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == extra);
    text.starts_with("settings-")
        || text.starts_with("customize-")
        || text.starts_with("CURSIO_")
        || text.starts_with("__")
        || text.starts_with("--")
        || text.starts_with("cursio ")
        || text.starts_with("claude plugin ")
        || text.starts_with("Software\\")
        || text.starts_with("https://")
        || text.contains("$CURSIO_BIN")
        || text.starts_with("~/")
        || (one_word && text.starts_with('.') && text.contains('/'))
        || (one_word && text.contains('-') && made_of('-'))
        || (one_word && text.contains('_') && made_of('_'))
}

#[test]
fn no_probe_name_key_variable_or_path_of_the_group_is_put_behind_the_language() {
    let sources = sources();
    assert_eq!(sources.len(), 34);
    for (file, _, lits) in &sources {
        for lit in lits.iter().filter(|lit| lit.wrapped.is_some()) {
            assert!(!is_a_name_for_a_machine(&lit.text), "{file}:{}: {:?} is a name for a machine and stands behind the language", lit.line, lit.text);
        }
    }

    // What this guards is where the lint looks for it, and none of it is wrapped (a move of the code fails here and does not pass for nothing). The words that
    // a script reads from a dump (`no button`, `requires approval`, `no file`) are of the same kind: a script runs in English and finds the line by them.
    let bare = |file: &str, name: &str| {
        let (_, _, lits) = sources.iter().find(|(source, _, _)| source == file).expect("a source of the group");
        let places: Vec<&Literal> = lits.iter().filter(|lit| lit.text == name).collect();
        assert!(!places.is_empty(), "{name:?} is no longer in {file}");
        assert!(places.iter().all(|lit| lit.wrapped.is_none()), "{name:?} is behind the language in {file}");
    };
    bare("src/settings_ui/catalogue_page.rs", "CURSIO_PATH_ONLY");
    bare("src/settings_ui/login_item.rs", "CURSIO_FAKE_LOGIN_ITEM");
    bare("src/settings_ui/login_item.rs", "CURSIO_SCRIPT");
    bare("src/settings_ui/login_item/run.rs", "Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    bare("core/src/agent_sheet.rs", "serverUrl");
    bare("core/src/agent_sheet.rs", "httpUrl");
    bare("src/settings_ui/customize/empty.rs", "claude plugin install NAME");
    bare("src/settings_ui/customize/empty.rs", ".claude/agents/reviewer.md");
    bare("src/settings_ui/catalogue_page/rows.rs", "no button");
    bare("src/settings_ui/catalogue_page/find.rs", "no file");
    bare("src/settings_ui/login_item.rs", "requires approval");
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
    assert!(keys.len() > 100, "the group keeps more than a hundred texts in consts: {}", keys.len());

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
                    // The path before the name: `page_words::`, `super::rail_page::`.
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
                    if !line[..start].ends_with("tr!(") {
                        unasked.push(format!("{file}:{}: {name} (kept in {home}) is read as it is, and not through `tr!`", at + 1));
                    }
                }
            }
        }
    }
    assert!(read > 100, "the lint looked at the places where the keys are read: {read}");
    assert!(unasked.is_empty(), "{}", unasked.join("\n"));
}

/// A text that a const keeps as a key, handed straight to the screen: `.child(NAME)`, the grey words of a field (`Field::new(NAME, ...)`), the heading of a card (`Item::Heading(NAME)`) or
/// the words of a tip (`widgets::tip(NAME, ...)`). A row or a button asks the table for the text that it is given, inside its builder; these four doors never ask, so the text stood in
/// English in a window that speaks another language (the note under the list of tools, the grey words of the field that takes a computer's address, the two headings of the Keyboard page
/// and the tip of the row of the Threads were so). The name may stand in the file that keeps the text, or follow the name of that file (`page_words::NAME`).
#[test]
fn a_text_kept_as_a_key_is_never_handed_straight_to_a_child_or_to_a_field_of_the_window() {
    let tree: Vec<(String, String)> = crate::testkit::sources::by_path()
        .iter()
        .filter(|(path, _)| !crate::testkit::test_files::is_test_file(path))
        .map(|(path, text)| (path.to_string(), without_test_items(text)))
        .collect();
    let mut keys: Vec<(String, String)> = Vec::new();
    for (file, kept) in &tree {
        let lines: Vec<&str> = kept.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            if let Some(name) = key_declared(line, lines.get(at + 1).copied().unwrap_or("")) {
                keys.push((file.clone(), name));
            }
        }
    }
    assert!(keys.len() > 500, "the window keeps hundreds of texts in consts: {}", keys.len());

    let stem = |file: &str| file.rsplit('/').next().unwrap_or(file).trim_end_matches(".rs").to_string();
    let (mut doors, mut raw) = (0, Vec::new());
    for (file, kept) in &tree {
        for (at, line) in kept.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for door in [".child(", "Field::new(", "Item::Heading(", "widgets::tip("] {
                for (found, _) in line.match_indices(door) {
                    doors += 1;
                    let rest = &line[found + door.len()..];
                    let end = rest.find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == ':')).unwrap_or(rest.len());
                    // What is handed over is a bare name, or the path to one, that the call goes on after: `tr!(NAME)` and a call of a function are something else.
                    if !matches!(rest[end..].chars().next(), Some(')' | ',')) {
                        continue;
                    }
                    let (path, name) = rest[..end].rsplit_once("::").unwrap_or(("", &rest[..end]));
                    if name.is_empty() || !name.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_') {
                        continue;
                    }
                    let last = path.rsplit("::").next().unwrap_or(path);
                    if let Some((home, _)) = keys.iter().find(|(home, key)| key == name && if path.is_empty() { home == file } else { stem(home) == last }) {
                        raw.push(format!("{file}:{}: {name} (kept in {home}) is handed to `{door}` as it is, and not through `tr!`", at + 1));
                    }
                }
            }
        }
    }
    assert!(doors > 500, "the lint looked at the doors of the window: {doors}");
    assert!(raw.is_empty(), "{}", raw.join("\n"));
}
