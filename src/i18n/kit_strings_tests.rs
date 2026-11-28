//! The words that the kit (`gpui-component`) says by itself. Its table (`locales/ui.yml`: an English text for each of 120 keys in 20 groups, and no Russian) is read by the kit alone, through `t!`,
//! and none of it goes through `tr!`, so `i18n/ru.tsv` cannot give a row to any of it. The one door that lets a program add a language to the kit is a `rust_i18n::Backend` that the program hands to
//! `_rust_i18n_extend` of the kit, and that needs the crate `rust-i18n` among the program's own dependencies (the lock has it, through the kit; the program does not name it).
//!
//! Until then a Russian window shows the kit's words in English wherever the kit draws one itself, and this file says where that is. Each group of the kit's table is either one that the program makes a
//! component of, or not (read from the sources: a component is made where a path through `component::` names it), and for each group that is made, what of it a person meets. A group that is not made
//! has no word on the screen; one that the program starts to make fails the test that says so, and then its words are given Russian, or listed here with where they show.

use gpui_kit::component::_rust_i18n_backend;
use std::collections::{BTreeMap, BTreeSet};

/// What a Russian window shows of a group of the kit's table.
enum Shown {
    /// The program makes no component of the group, so no word of it is drawn.
    Never,
    /// A component of the group is made and says the kit's English: where it shows, and whether a person sees it or only a screen reader reads it.
    English(&'static str),
}

/// A group of the kit's table (the part of a key before its first dot): the names in a path through `component::` by which the program would make a component of it (`kit`), the text
/// that would turn on a word that the kit draws only for it (`text`), and what a Russian window shows of the group.
struct Group {
    name: &'static str,
    kit: &'static [&'static str],
    text: &'static [&'static str],
    shown: Shown,
}

const GROUPS: &[Group] = &[
    Group { name: "Attachment", kit: &["attachment"], text: &[], shown: Shown::English("read aloud only: the label of the x on a card of a file; the retry of a failed upload is never drawn") },
    Group { name: "Calendar", kit: &["calendar"], text: &[], shown: Shown::Never },
    Group { name: "DatePicker", kit: &["date_picker", "time_field"], text: &[], shown: Shown::Never },
    Group { name: "Select", kit: &["select"], text: &[], shown: Shown::Never },
    Group { name: "ComboBox", kit: &["combobox"], text: &[], shown: Shown::Never },
    Group { name: "DropdownButton", kit: &["DropdownButton"], text: &[], shown: Shown::Never },
    Group { name: "Dock", kit: &["dock"], text: &[], shown: Shown::Never },
    Group { name: "ColorPicker", kit: &["color_picker"], text: &[], shown: Shown::Never },
    Group { name: "Dialog", kit: &["dialog"], text: &[], shown: Shown::Never },
    Group { name: "Command", kit: &["command"], text: &[], shown: Shown::Never },
    Group { name: "List", kit: &["searchable_list"], text: &[".searchable("], shown: Shown::Never },
    Group {
        name: "Input",
        kit: &["input"],
        text: &[],
        shown: Shown::English("seen: Cut, Copy, Paste and Select All in the right-click menu of a field that has no menu of its own (the Thread's field has one); read aloud only: the buttons that show a masked field, clear a field or step a number"),
    },
    Group { name: "Settings", kit: &["setting"], text: &[], shown: Shown::Never },
    Group { name: "Pagination", kit: &["pagination"], text: &[], shown: Shown::Never },
    Group { name: "Carousel", kit: &["carousel"], text: &[], shown: Shown::Never },
    Group { name: "Table", kit: &["table"], text: &[], shown: Shown::Never },
    Group { name: "Chart", kit: &["chart"], text: &[], shown: Shown::Never },
    Group { name: "Questionnaire", kit: &["questionnaire"], text: &[], shown: Shown::Never },
    Group { name: "Speech", kit: &["speech"], text: &[], shown: Shown::Never },
    Group {
        name: "Diff",
        kit: &["diff"],
        text: &[],
        shown: Shown::English("seen: the states of a file, the lines that the patch does not hold or that are folded, the two sides, the lines of a conflict, in the diff of the Changes peek"),
    },
];

/// How many of the kit's texts a Russian window shows in English: those of the groups that the program makes a component of and that say words (`Shown::English`). It goes to none when the kit
/// has its Russian, and it is never raised to let a component through: a kit that grows a text for such a group is told by this number.
const KIT_TEXTS_IN_ENGLISH: usize = 51;

/// The kit's own English table: each key (`Diff.NoChanges`) and its text.
fn kit_english() -> BTreeMap<String, String> {
    _rust_i18n_backend().messages_for_locale("en").unwrap_or_default().into_iter().map(|(key, text)| (key.into_owned(), text.into_owned())).collect()
}

/// The group of a key of the kit's table: what stands before its first dot.
fn group_of(key: &str) -> &str {
    key.split('.').next().unwrap_or(key)
}

/// The names that the paths through `component::` of a text make: after each `component::` its identifiers (`input::Input::new` is `input`, `Input` and `new`), and everything inside a list in braces
/// (`input::{Input, InputState}`).
fn kit_names(text: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = text;
    while let Some(at) = rest.find("component::") {
        rest = &rest[at + "component::".len()..];
        let (mut end, mut depth) = (0, 0_usize);
        while let Some(&byte) = rest.as_bytes().get(end) {
            if byte == b'{' {
                depth += 1;
            } else if byte == b'}' {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end += 1;
                    break;
                }
            } else if depth == 0 && !(byte.is_ascii_alphanumeric() || byte == b'_' || byte == b':') {
                break;
            }
            end += 1;
        }
        names.extend(rest[..end].split(|ch: char| !(ch.is_alphanumeric() || ch == '_')).filter(|word| !word.is_empty()).map(str::to_string));
        rest = &rest[end..];
    }
    names
}

/// Whether a file is a test, which draws nothing that a person sees.
fn is_test(path: &str) -> bool {
    path.contains("_tests") || path.contains("/tests/") || path.ends_with("tests.rs")
}

/// The program's own sources, not its tests and not this file, and the names that they make through `component::`.
fn made() -> (BTreeSet<String>, Vec<&'static str>) {
    let (mut names, mut sources) = (BTreeSet::new(), Vec::new());
    for (path, source) in crate::testkit::sources::rust_files() {
        if is_test(path) || path.ends_with("kit_strings_tests.rs") {
            continue;
        }
        names.extend(kit_names(source));
        sources.push(source.as_str());
    }
    (names, sources)
}

#[test]
fn every_group_of_the_kits_table_is_classified_and_no_group_is_listed_that_the_kit_lacks() {
    let table = kit_english();
    assert!(!table.is_empty(), "the kit's English table was not read");
    let kit: BTreeSet<&str> = table.keys().map(|key| group_of(key)).collect();
    let ours: BTreeSet<&str> = GROUPS.iter().map(|group| group.name).collect();
    assert_eq!(GROUPS.len(), ours.len(), "a group is listed twice");
    assert!(
        kit == ours,
        "the kit's table has groups that GROUPS does not classify, {:?}, or GROUPS has groups that the kit's table lacks, {:?}: a Russian window shows the kit's English where the program makes the component, so say which",
        kit.difference(&ours).collect::<Vec<_>>(),
        ours.difference(&kit).collect::<Vec<_>>()
    );
}

#[test]
fn a_group_that_is_never_drawn_is_made_nowhere_in_the_sources_and_a_group_that_is_drawn_is_made_somewhere() {
    let (names, sources) = made();
    let mut wrong = Vec::new();
    for group in GROUPS {
        let named: Vec<&str> = group.kit.iter().copied().filter(|name| names.contains(*name)).collect();
        let turned_on: Vec<&str> = group.text.iter().copied().filter(|needle| sources.iter().any(|source| source.contains(*needle))).collect();
        match group.shown {
            Shown::Never if !named.is_empty() || !turned_on.is_empty() => wrong.push(format!(
                "{}: the program makes it now ({named:?} {turned_on:?}), so a Russian window shows its words in English: give them Russian, or list where they show (`Shown::English`)",
                group.name
            )),
            Shown::English(_) if named.is_empty() => wrong.push(format!("{}: listed as drawn, and no source makes a component of it: list it as `Shown::Never`", group.name)),
            _ => {}
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_number_of_the_kits_texts_that_a_russian_window_shows_in_english_is_the_number_of_those_of_its_drawn_groups() {
    let table = kit_english();
    let shown = table.keys().filter(|key| GROUPS.iter().any(|group| group.name == group_of(key) && matches!(group.shown, Shown::English(_)))).count();
    assert_eq!(
        shown, KIT_TEXTS_IN_ENGLISH,
        "the kit's table holds this many texts in the groups that the program draws, and the number beside it says another: it goes down when the kit has its Russian, and is not raised to let a component through"
    );
    for group in GROUPS {
        if let Shown::English(how) = group.shown {
            assert!(!how.trim().is_empty(), "{} says where it shows", group.name);
        }
    }
}

#[test]
fn the_names_of_a_path_through_the_kit_are_its_identifiers_and_those_of_a_list_in_braces() {
    let source = "use gpui_kit::component::input::{Input, InputState};\n\
        use gpui_kit::component::{Disableable as _, Sizable as _, switch::Switch};\n\
        use gpui_kit::component::button::{\n    Button,\n    DropdownButton,\n};\n\
        fn f() { gpui_kit::component::Theme::global(cx); let _ = component::tab::Tab::new(); }\n\
        // the word component alone, and a path of the program: crate::diff::thousands\n";
    let names = kit_names(source);
    for name in ["input", "Input", "InputState", "Disableable", "switch", "Switch", "button", "Button", "DropdownButton", "Theme", "global", "tab", "Tab"] {
        assert!(names.contains(name), "{name} is named by a path through the kit: {names:?}");
    }
    for name in ["diff", "thousands", "f", "cx", "fn", "use", "gpui_kit"] {
        assert!(!names.contains(name), "{name} is no name that a path through the kit makes: {names:?}");
    }
}

#[test]
fn a_file_of_tests_is_told_from_one_that_draws() {
    assert!(is_test("src/chat_ui/window_tests/spelling_menu.rs"));
    assert!(is_test("src/chat_ui/tests/first_words.rs"));
    assert!(is_test("src/chat_ui/when/tests.rs"));
    assert!(!is_test("src/workspace/peek/kit.rs"));
}
