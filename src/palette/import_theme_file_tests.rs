//! The row `Import theme file...` that Rex Beta's palette has, which takes ONE theme file (b5145; until then it opened the dialog of a whole other terminal, which is `Import from another terminal...` now): it is in the
//! list once, is found by the words a person would say for a theme file and first for its own, opens no list of its own, has no key, and is no switch of the settings (it asks the system's panel for the file).
use super::*;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn import_theme_file_is_found_by_the_words_for_it_and_first_for_its_own() {
    // Rex Beta's words for the row are `import theme ghostty iterm file colours colors palette`: one of them finds it, and the title's own words find it first. Mended to the new fact (b5145): `wezterm` is no
    // longer one of them, since a WezTerm's config is no theme file and finds the dialog of a whole terminal (`padding_commands_tests`); the words of the two formats and of a look found it instead.
    for query in ["import theme file", "import theme", "import", "ghostty", "iterm", "itermcolors", "file", "colours", "colors", "palette", "scheme"] {
        assert!(place(Command::ImportThemeFile, query).is_some(), "found by {query:?}");
    }
    for query in ["import theme file", "import theme"] {
        assert_eq!(place(Command::ImportThemeFile, query), Some(0), "first for its own words: {query:?}");
    }
    // `import` alone is also the first word of `Import Thread...` and of `Import from another terminal...`, two rows that stand with this one: the shorter titles rank above, so this row is among the first
    // three. Mended to the new fact (b5145): it was among the first two while only `Import Thread...` stood beside it.
    assert!(place(Command::ImportThemeFile, "import").is_some_and(|at| at < 3), "among the first three for `import` alone");
}

#[test]
fn import_theme_file_is_a_command_with_no_key_that_opens_no_list() {
    assert_eq!(Command::ALL.iter().filter(|command| **command == Command::ImportThemeFile).count(), 1);
    assert_eq!(Command::ImportThemeFile.key_id(), None);
    assert_eq!(Command::ImportThemeFile.shortcut(), None);
    assert!(!Command::ImportThemeFile.opens_a_list());
    assert!(!Command::ImportThemeFile.is_setting(), "it is a panel for a file and not a switch of the settings");
    assert_eq!(Choice::Command(Command::ImportThemeFile).key(), Some("cmd:Import theme file\u{2026}".to_string()));
}
