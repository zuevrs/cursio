//! The table of editors (`table.rs`): what each row must hold, and how each editor is asked. No editor is started: only arguments are looked at.

use super::*;

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

fn here(path: &str, line: Option<u32>) -> Target {
    Target::Local { path: PathBuf::from(path), line }
}

#[test]
fn the_rows_stand_in_the_order_of_all_and_each_editor_reads_its_own() {
    assert_eq!(TABLE.len(), Editor::ALL.len());
    for (at, editor) in Editor::ALL.into_iter().enumerate() {
        assert_eq!(editor as usize, at, "{editor:?} is not where `ALL` has it");
        assert_eq!(TABLE[at].editor, editor, "row {at} is another editor's");
        assert_eq!(editor.word(), TABLE[at].word);
        assert_eq!(editor.name(), TABLE[at].name);
    }
}

#[test]
fn every_word_and_name_belongs_to_one_editor_and_names_it_back() {
    let mut owners: Vec<(String, Editor)> = Vec::new();
    for editor in Editor::ALL {
        let spec = editor.spec();
        let words = [spec.word.to_string(), spec.name.to_ascii_lowercase()].into_iter().chain(spec.also.iter().map(|word| word.to_string()));
        for word in words {
            assert_eq!(word, word.trim(), "{word:?} has spaces round it");
            assert_eq!(word, word.to_ascii_lowercase(), "{word:?} of {editor:?} is not in lower case: a word is compared in lower case");
            match owners.iter().find(|(known, _)| *known == word) {
                Some((_, other)) => assert_eq!(*other, editor, "{word:?} names two editors"),
                None => owners.push((word.clone(), editor)),
            }
            assert_eq!(Editor::from_word(&word), Some(editor), "{word:?} should name {editor:?}");
        }
        assert_eq!(Editor::from_word(&spec.name.to_ascii_uppercase()), Some(editor), "a name is read in any case");
    }
}

#[test]
fn a_word_that_is_no_editors_names_none() {
    for word in ["", "  ", "auto", "nvim", "vim", "TextEdit", "CotEditor", "studio", "agy", "code-oss", "nano", "emacs"] {
        assert_eq!(Editor::from_word(word), None, "{word:?}");
    }
}

#[test]
fn each_row_has_a_way_to_be_found_a_page_and_a_launcher_that_is_the_shape_its_kind_needs() {
    for editor in Editor::ALL {
        let spec = editor.spec();
        assert!(!spec.mac.is_empty() || !spec.windows.is_empty() || !spec.commands.is_empty(), "{} cannot be found anywhere", spec.name);
        assert!(spec.url.starts_with("https://") && !spec.url.contains(' '), "{}: {}", spec.name, spec.url);
        for pattern in spec.mac.iter().chain(spec.windows) {
            assert!(!pattern.starts_with('/') && !pattern.contains('\\') && !pattern.contains("//"), "{}: {pattern} is a path below a folder, with `/` between names", spec.name);
            assert!(pattern.split('/').all(|part| part.matches('*').count() <= 1), "{}: a name has one `*` at most: {pattern}", spec.name);
        }
        for pattern in spec.mac {
            let app = pattern.split('/').next().unwrap();
            assert!(app.ends_with(".app"), "{}: a launcher on a Mac is in an app: {pattern}", spec.name);
            assert_eq!(spec.app, *pattern == app, "{}: a row that names the app alone is started by `open -a`, and no other is: {pattern}", spec.name);
        }
        for command in spec.commands {
            assert!(!command.contains('/') && !command.contains(' ') && !command.contains('*'), "{}: a command of the PATH is a name: {command}", spec.name);
        }
    }
}

#[test]
fn the_order_is_cursor_and_the_vs_code_family_before_zed_and_zed_before_the_rest_and_xcode_is_last() {
    let at = |editor: Editor| Editor::ALL.iter().position(|one| *one == editor).unwrap();
    assert_eq!(at(Editor::Cursor), 0, "Cursor is the first that Auto takes, as it was");
    assert!(at(Editor::VsCode) < at(Editor::Zed) && at(Editor::Cursor) < at(Editor::Zed));
    for family in [Editor::VsCodeInsiders, Editor::Windsurf] {
        assert!(at(family) < at(Editor::Zed), "{family:?}");
    }
    for later in [Editor::SublimeText, Editor::IntelliJIdea, Editor::AndroidStudio, Editor::Nova] {
        assert!(at(Editor::Zed) < at(later), "{later:?}");
    }
    assert_eq!(at(Editor::Xcode), Editor::ALL.len() - 1, "Xcode opens a folder only where there is a project, so it is the last resort");
}

#[test]
fn a_folder_or_a_file_is_asked_in_the_way_of_the_editors_own_command() {
    // A whole path on every system: `/work/app` is none on Windows, where `guarded` would put `./` before it, so a drive stands in front of it there.
    let app = if cfg!(windows) { "C:/work/app" } else { "/work/app" };
    let main = format!("{app}/src/main.rs");
    let folder = here(app, None);
    let file = here(&main, Some(42));
    for editor in Editor::ALL {
        assert_eq!(launch_args(editor, &folder), args(&[app]), "{}: a folder is its path and nothing else", editor.name());
    }
    for editor in [Editor::Cursor, Editor::VsCode, Editor::VsCodeInsiders, Editor::Windsurf, Editor::Kiro, Editor::Antigravity] {
        assert_eq!(launch_args(editor, &file), args(&["--goto", &format!("{main}:42")]), "{}", editor.name());
    }
    for editor in [Editor::Zed, Editor::ZedPreview, Editor::SublimeText] {
        assert_eq!(launch_args(editor, &file), args(&[&format!("{main}:42")]), "{}", editor.name());
    }
    for editor in [Editor::IntelliJIdea, Editor::WebStorm, Editor::PyCharm, Editor::GoLand, Editor::RustRover, Editor::CLion, Editor::AndroidStudio, Editor::Xcode] {
        assert_eq!(launch_args(editor, &file), args(&["--line", "42", &main]), "{}: the line is a flag, before the path", editor.name());
    }
    assert_eq!(launch_args(Editor::Nova, &file), args(&[&main]), "Nova is not told a line: it cannot take one");
}

#[test]
fn a_path_that_could_be_a_flag_is_made_a_path_for_every_editor() {
    for editor in Editor::ALL {
        assert_eq!(launch_args(editor, &here("-n", None)), args(&["./-n"]), "{}", editor.name());
    }
}

#[test]
fn only_the_editors_that_take_an_address_open_a_folder_of_another_computer_and_the_others_are_told_no_arguments() {
    let there = Target::Remote { host: "devbox".into(), port: None, user: None, path: PathBuf::from("/srv/app"), line: None };
    let can: Vec<Editor> = Editor::ALL.into_iter().filter(|editor| editor.opens_remote()).collect();
    assert_eq!(can, [Editor::Cursor, Editor::VsCode, Editor::VsCodeInsiders, Editor::Windsurf, Editor::Zed, Editor::ZedPreview]);
    for editor in Editor::ALL {
        assert_eq!(!launch_args(editor, &there).is_empty(), editor.opens_remote(), "{}: arguments for another computer only where it can", editor.name());
    }
    assert_eq!(launch_args(Editor::Windsurf, &there), args(&["--folder-uri", "vscode-remote://ssh-remote+devbox/srv/app"]));
    assert_eq!(launch_args(Editor::ZedPreview, &there), args(&["ssh://devbox/srv/app"]));
}

#[test]
fn the_popular_editors_that_came_after_the_first_are_rows_with_a_word_a_way_to_ask_for_a_line_and_a_place_in_the_order() {
    let app = if cfg!(windows) { "C:/work/app" } else { "/work/app" };
    let main = format!("{app}/src/main.rs");
    let file = here(&main, Some(42));
    let goto = args(&["--goto", &format!("{main}:42")]);
    let path_only = args(&[&main]);
    // The word that a config would hold (or the command of the editor), the editor it names, and what that editor is told for a file at a line: the forks of VS Code take `--goto`, the others of the
    // group are told the path and no line (their own words for a line were not read).
    let rows = [
        ("vscodium", Editor::VsCodium, &goto),
        ("codium", Editor::VsCodium, &goto),
        ("trae", Editor::Trae, &goto),
        ("positron", Editor::Positron, &goto),
        ("void", Editor::Void, &goto),
        ("bbedit", Editor::BbEdit, &path_only),
        ("textmate", Editor::TextMate, &path_only),
        ("mate", Editor::TextMate, &path_only),
        ("lapce", Editor::Lapce, &path_only),
    ];
    for (word, editor, at_line) in rows {
        assert_eq!(Editor::from_word(word), Some(editor), "{word:?} names {editor:?}");
        assert_eq!(launch_args(editor, &file), *at_line, "{editor:?}: a file at a line");
        assert_eq!(launch_args(editor, &here(app, None)), args(&[app]), "{editor:?}: a folder is its path");
        assert!(!editor.opens_remote(), "{editor:?} is not said to open a folder of another computer");
    }
    // Where they stand: the forks of VS Code after Antigravity (which has no remote either) and before Sublime Text, the apps that are not VS Code's after Nova and before Xcode, which is last.
    let at = |wanted: Editor| Editor::ALL.iter().position(|editor| *editor == wanted).expect("a row");
    for fork in [Editor::VsCodium, Editor::Trae, Editor::Positron, Editor::Void] {
        assert!(at(Editor::Antigravity) < at(fork) && at(fork) < at(Editor::SublimeText), "{fork:?}");
    }
    for other in [Editor::Lapce, Editor::BbEdit, Editor::TextMate] {
        assert!(at(Editor::Nova) < at(other) && at(other) < at(Editor::Xcode), "{other:?}");
    }
    assert_eq!(Editor::ALL.last(), Some(&Editor::Xcode), "Xcode stays last: it opens a folder only where there is a project");
}

/// What a person writes in the config (`editor = "vscodium"`) or types as the command of an editor names a row of the table: the words of the editors that were added after the first eighteen.
#[test]
fn the_words_of_the_editors_that_were_added_name_rows() {
    for word in ["vscodium", "codium", "trae", "positron", "void", "lapce", "bbedit", "textmate", "mate"] {
        assert!(Editor::from_word(word).is_some(), "{word:?} names no row of the table");
    }
}
