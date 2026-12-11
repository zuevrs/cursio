//! The kind of a file and the editor that the config names for it (`[editor_kinds]`): which kind a name is, that a folder and a file of no kind are none, and what `choose`, `plan` and
//! `wants_door_for` do with the kind. What the window does with it is in `workspace::editor_kinds_tests`.
use super::*;
use crate::config::{Config, EditorKinds};

/// Editors that are not run, each with a program of its own.
fn has(editors: &[Editor]) -> Vec<Found> {
    editors.iter().map(|&editor| Found { editor, launcher: PathBuf::from(format!("/fake/{}", editor.word())) }).collect()
}

/// What a config says in `[editor_kinds]`.
fn kinds_of(text: &str) -> EditorKinds {
    Config::parse(text).expect("a config").editor_kinds
}

/// The editor that `choose` means for a file of `kind`, under the word `vscode` of the one editor.
fn editor_for(kind: Option<FileKind>, kinds: &EditorKinds, found: &[Found]) -> Editor {
    match choose(Which::Chosen, Ask { word: Some("vscode"), kind, kinds: Some(kinds), ..Ask::default() }, found) {
        Chosen::Is(have) => have.editor,
        _ => panic!("an editor is chosen"),
    }
}

#[test]
fn a_file_is_of_the_kind_its_name_says_and_a_folder_and_a_file_of_no_kind_are_none() {
    for (name, kind) in [
        ("main.rs", Some(FileKind::Rust)),
        ("Cargo.toml", Some(FileKind::Rust)),
        ("app.py", Some(FileKind::Python)),
        ("index.tsx", Some(FileKind::Script)),
        ("main.go", Some(FileKind::Go)),
        ("Main.kt", Some(FileKind::Jvm)),
        ("App.swift", Some(FileKind::Swift)),
        ("lib.cpp", Some(FileKind::C)),
        ("README.md", Some(FileKind::Markdown)),
        ("src/deep/notes.md", Some(FileKind::Markdown)),
        ("notes.txt", None),
        ("data.json", None),
        ("Dockerfile", None),
        ("no_extension", None),
    ] {
        assert_eq!(FileKind::of(Path::new(name)), kind, "{name}");
    }
    let folder = crate::testkit::scratch::fresh("kind-of-a-folder").join("parser.rs");
    std::fs::create_dir_all(&folder).unwrap();
    assert_eq!(FileKind::of(&folder), None, "a folder is no kind of file, whatever its name says");
    for kind in FileKind::ALL {
        assert_eq!(FileKind::from_word(kind.word()), Some(kind), "the key of a kind names it");
    }
    assert_eq!(FileKind::from_word(" Rust "), Some(FileKind::Rust), "the blanks and the case of a key are not part of it");
    assert_eq!(FileKind::from_word("pascal"), None);
}

#[test]
fn the_editor_that_the_config_names_for_the_kind_is_the_one_a_door_means_and_every_other_file_goes_to_the_one_editor() {
    let found = has(&[Editor::Cursor, Editor::VsCode, Editor::Zed]);
    let kinds = kinds_of("[editor_kinds]\nrust = \"zed\"\nmarkdown = \"cursor\"\n");
    assert_eq!(editor_for(Some(FileKind::Rust), &kinds, &found), Editor::Zed);
    assert_eq!(editor_for(Some(FileKind::Markdown), &kinds, &found), Editor::Cursor);
    assert_eq!(editor_for(Some(FileKind::Python), &kinds, &found), Editor::VsCode, "a kind that names none goes to the one editor");
    assert_eq!(editor_for(None, &kinds, &found), Editor::VsCode, "a folder, and a file that is of no kind, go to the one editor");
    assert_eq!(editor_for(Some(FileKind::Rust), &EditorKinds::default(), &found), Editor::VsCode, "no table: every kind goes to the one editor, as it did");
    // An editor that a door names itself is that editor, whatever the kind says.
    let ask = Ask { word: Some("vscode"), kind: Some(FileKind::Rust), kinds: Some(&kinds), ..Ask::default() };
    assert!(matches!(choose(Which::Is(Editor::Cursor), ask, &found), Chosen::Is(have) if have.editor == Editor::Cursor));
    // The one editor is Auto where none is said: what Auto takes still decides every file that no kind names.
    let auto = Ask { word: None, kind: Some(FileKind::Python), kinds: Some(&kinds), ..Ask::default() };
    assert!(matches!(choose(Which::Chosen, auto, &found), Chosen::Is(have) if have.editor == Editor::Cursor), "the first found, as it was");
}

#[test]
fn an_editor_named_for_a_kind_that_is_not_installed_is_passed_over_to_the_one_editor() {
    let found = has(&[Editor::Cursor, Editor::VsCode]);
    let kinds = kinds_of("[editor_kinds]\nrust = \"zed\"\npython = \"nvim\"\n");
    assert_eq!(editor_for(Some(FileKind::Rust), &kinds, &found), Editor::VsCode, "Zed is not installed: the one editor opens the file");
    assert_eq!(editor_for(Some(FileKind::Python), &kinds, &found), Editor::VsCode, "a word that is no editor of the table is the one editor's");
}

#[test]
fn a_plan_for_a_file_starts_the_editor_named_for_its_kind() {
    let found = has(&[Editor::Cursor, Editor::Zed]);
    let kinds = kinds_of("[editor_kinds]\nrust = \"zed\"\n");
    let folder = crate::testkit::scratch::fresh("plan-by-kind");
    let (code, notes) = (folder.join("main.rs"), folder.join("notes.txt"));
    std::fs::write(&code, "fn main() {}\n").unwrap();
    std::fs::write(&notes, "notes\n").unwrap();
    let plan_of = |path: &Path| {
        let ask = Ask { word: Some("cursor"), kind: FileKind::of(path), kinds: Some(&kinds), ..Ask::default() };
        plan(Which::Chosen, ask, &found, &Place { path: path.to_path_buf(), line: Some(3), there: None, project: None }).expect("a plan").editor
    };
    assert_eq!(plan_of(&code), Editor::Zed, "a Rust file is opened by the editor named for Rust");
    assert_eq!(plan_of(&notes), Editor::Cursor, "a file of no kind is opened by the one editor");
}

#[test]
fn the_preview_goes_through_the_doors_for_a_kind_that_names_an_editor_of_the_table() {
    let found = has(&[Editor::Zed]);
    let kinds = kinds_of("[editor_kinds]\nrust = \"zed\"\n");
    // The one editor is an app of the Mac, which the head of a file keeps opening by itself; a Rust file has an editor of its own and goes through the doors.
    let ask = |kind| Ask { word: Some("CotEditor"), kind, kinds: Some(&kinds), ..Ask::default() };
    assert!(!wants_door_for(&ask(Some(FileKind::Python)), false, &found), "a kind that names none keeps what the word did");
    assert!(!wants_door_for(&ask(None), false, &found), "and so does a file of no kind");
    assert!(wants_door_for(&ask(Some(FileKind::Rust)), false, &found), "a kind that names an installed editor goes through the doors");
    assert!(!wants_door_for(&ask(Some(FileKind::Rust)), false, &[]), "an editor that is not installed is not a door");
}
