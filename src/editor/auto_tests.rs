//! Auto: which editor "the chosen one" is when the config says nothing, says `auto`, or names an editor that is gone; what it says about
//! itself; and how the environment is read. No editor is started.

use super::*;

fn have(editors: &[Editor]) -> Vec<Found> {
    editors.iter().map(|&editor| Found { editor, launcher: PathBuf::from(format!("/bin/{}", editor.word())) }).collect()
}

fn picked(ask: Ask, found: &[Found]) -> Option<Editor> {
    match choose(Which::Chosen, ask, found) {
        Chosen::Is(have) => Some(have.editor),
        Chosen::Absent(_) | Chosen::Nobody => None,
    }
}

#[test]
fn the_key_left_out_blank_or_auto_is_auto_and_a_known_word_names_its_editor_and_any_other_is_none_of_them() {
    for word in [None, Some(""), Some("   "), Some("auto"), Some("AUTO"), Some(" Auto ")] {
        assert_eq!(word_of(word), Word::Auto, "{word:?}");
    }
    assert_eq!(word_of(Some("zed")), Word::Named(Editor::Zed));
    assert_eq!(word_of(Some(" VSCode ")), Word::Named(Editor::VsCode));
    assert_eq!(word_of(Some("vs code")), Word::Named(Editor::VsCode), "the words that were read before are read still");
    assert_eq!(word_of(Some("sublime")), Word::Named(Editor::SublimeText));
    for other in ["nvim", "CotEditor", "TextEdit", "Some App"] {
        assert_eq!(word_of(Some(other)), Word::Other, "{other}");
    }
}

#[test]
fn auto_takes_the_one_last_opened_then_the_one_the_environment_names_then_the_first_found() {
    let found = have(&[Editor::Cursor, Editor::VsCode, Editor::Zed]);
    let first = Ask::default();
    assert_eq!(auto(&first, &found).map(|(have, why)| (have.editor, why)), Some((Editor::Cursor, Why::First)));
    let by_env = Ask { env: Some((Editor::Zed, "EDITOR")), ..Ask::default() };
    assert_eq!(auto(&by_env, &found).map(|(have, why)| (have.editor, why)), Some((Editor::Zed, Why::Env("EDITOR"))));
    let last = Ask { last: Some(Editor::VsCode), env: Some((Editor::Zed, "EDITOR")), ..Ask::default() };
    assert_eq!(auto(&last, &found).map(|(have, why)| (have.editor, why)), Some((Editor::VsCode, Why::Last)), "the last one opened is before the environment");
    assert_eq!(auto(&first, &[]), None);
}

#[test]
fn a_last_or_an_environment_editor_that_is_not_installed_is_passed_over_and_never_started() {
    let found = have(&[Editor::Cursor, Editor::Zed]);
    let gone_last = Ask { last: Some(Editor::Xcode), env: Some((Editor::Zed, "VISUAL")), ..Ask::default() };
    assert_eq!(auto(&gone_last, &found).map(|(have, why)| (have.editor, why)), Some((Editor::Zed, Why::Env("VISUAL"))));
    let gone_both = Ask { last: Some(Editor::Xcode), env: Some((Editor::Nova, "VISUAL")), ..Ask::default() };
    assert_eq!(auto(&gone_both, &found).map(|(have, why)| (have.editor, why)), Some((Editor::Cursor, Why::First)));
}

#[test]
fn the_doors_follow_the_config_and_with_none_named_follow_auto() {
    let found = have(&[Editor::Cursor, Editor::VsCode, Editor::Zed]);
    assert_eq!(picked(Ask::default(), &found), Some(Editor::Cursor));
    assert_eq!(picked(Ask { word: Some("auto"), last: Some(Editor::Zed), ..Ask::default() }, &found), Some(Editor::Zed), "`auto` is the key left out");
    assert_eq!(picked(Ask { word: Some("vscode"), last: Some(Editor::Zed), ..Ask::default() }, &found), Some(Editor::VsCode), "a named editor is before the last one");
    assert_eq!(picked(Ask { word: Some("nvim"), ..Ask::default() }, &found), Some(Editor::Cursor), "a word that is no editor's is Auto's here");
    assert_eq!(picked(Ask::default(), &[]), None);
    assert_eq!(choose(Which::Chosen, Ask::default(), &[]), Chosen::Nobody);
}

#[test]
fn a_config_that_names_an_editor_that_is_gone_is_auto_and_says_nothing_else() {
    let found = have(&[Editor::Cursor, Editor::VsCode]);
    assert_eq!(picked(Ask { word: Some("zed"), ..Ask::default() }, &found), Some(Editor::Cursor), "it is not Zed, and it is not an error");
    assert_eq!(picked(Ask { word: Some("zed"), last: Some(Editor::VsCode), ..Ask::default() }, &found), Some(Editor::VsCode));
    assert!(listed(Which::Chosen, Ask { word: Some("zed"), ..Ask::default() }, &found), "the palette has the door");
    assert!(!listed(Which::Chosen, Ask { word: Some("zed"), ..Ask::default() }, &[]), "and with nothing installed it has none");
    // A door that has an editor of its own is that editor's, and says when it is not here.
    assert_eq!(choose(Which::Is(Editor::Zed), Ask::default(), &found), Chosen::Absent(Editor::Zed));
    assert!(!listed(Which::Is(Editor::Zed), Ask::default(), &found));
}

#[test]
fn for_a_folder_of_another_computer_auto_goes_by_the_editors_that_can_open_one_and_a_word_of_the_config_stands() {
    let machine = MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false };
    let place = Place { path: PathBuf::from("/srv/app"), line: None, there: Some(There { machine, up: true }), project: None };
    // Sublime Text was opened last and cannot open it: Auto takes the first that can.
    let found = have(&[Editor::VsCode, Editor::Zed, Editor::SublimeText]);
    let last = Ask { last: Some(Editor::SublimeText), ..Ask::default() };
    assert_eq!(plan(Which::Chosen, last, &found, &place).map(|launch| launch.editor), Ok(Editor::VsCode));
    // What the config names is the person's word: it stands, and is told no.
    let named = Ask { word: Some("sublime"), ..Ask::default() };
    assert_eq!(plan(Which::Chosen, named, &found, &place).map(|launch| launch.editor), Err(not_remote(Editor::SublimeText)));
    // Only editors that cannot: the line says which one and which can.
    assert_eq!(plan(Which::Chosen, Ask::default(), &have(&[Editor::SublimeText]), &place).map(|launch| launch.editor), Err(not_remote(Editor::SublimeText)));
}

#[test]
fn a_word_that_is_passed_as_the_config_alone_is_an_ask_with_neither_a_last_editor_nor_an_environment() {
    let ask: Ask = Some("zed").into();
    assert_eq!(ask, Ask { word: Some("zed"), last: None, env: None, kind: None, kinds: None });
    let none: Ask = None.into();
    assert_eq!(none, Ask::default());
}

#[test]
fn the_row_says_what_auto_took_and_why_in_one_line() {
    assert_eq!(auto_line(Editor::Cursor, Why::Last), "Auto: Cursor, the one you opened last");
    assert_eq!(auto_line(Editor::Cursor, Why::First), "Auto: Cursor, the first found");
    assert_eq!(auto_line(Editor::VsCode, Why::Env("EDITOR")), "Auto: VS Code, the one $EDITOR names");
    for editor in Editor::ALL {
        for why in [Why::Last, Why::First, Why::Env("VISUAL")] {
            let line = auto_line(editor, why);
            assert!(line.starts_with("Auto: ") && line.contains(editor.name()) && !line.contains('\n'), "{line}");
        }
    }
}

#[test]
fn the_environment_is_read_as_a_program_the_first_of_visual_and_editor_that_is_not_blank() {
    let env = |visual: Option<&str>, editor: Option<&str>| {
        let (visual, editor) = (visual.map(str::to_string), editor.map(str::to_string));
        environment_in(move |name| if name == "VISUAL" { visual.clone() } else { editor.clone() })
    };
    assert_eq!(env(None, None), Environment::Unset);
    assert_eq!(env(Some(""), Some("  ")), Environment::Unset, "blank is not said");
    assert_eq!(env(Some("code --wait"), None), Environment::Is(Editor::VsCode, "VISUAL"), "the program is the first word");
    assert_eq!(env(None, Some("/usr/local/bin/zed")), Environment::Is(Editor::Zed, "EDITOR"), "a path is read by its last part");
    assert_eq!(env(Some("  "), Some("subl -w")), Environment::Is(Editor::SublimeText, "EDITOR"), "a blank VISUAL is passed over");
    assert_eq!(env(Some("nvim"), Some("code")), Environment::Other, "VISUAL says, and it is a program that is none of the table's");
    assert_eq!(env(None, Some("nano")), Environment::Other);
    assert_eq!(env(None, Some("code.cmd")), Environment::Is(Editor::VsCode, "EDITOR"), "the ending Windows runs programs by is not part of the name");
    assert_eq!(env(None, Some("Cursor")), Environment::Is(Editor::Cursor, "EDITOR"));
}

#[test]
fn the_preview_goes_through_the_doors_for_an_editor_of_the_table_and_for_auto_and_not_for_another_word() {
    let found = have(&[Editor::Zed]);
    assert!(wants_door(Some("zed"), true, &found), "a named editor is a door, whatever the environment says");
    assert!(wants_door(Some("vscode"), false, &[]), "and even when it is not installed: the door says so");
    assert!(wants_door(None, false, &found) && wants_door(Some("auto"), false, &found) && wants_door(Some(" "), false, &found));
    assert!(!wants_door(Some("auto"), true, &found), "Auto leaves it to what the environment names when that is a program of the terminal");
    assert!(!wants_door(None, false, &[]), "nothing installed, no door");
    assert!(!wants_door(Some("nvim"), false, &found) && !wants_door(Some("Nova Beta"), false, &found), "another word is what it was before the doors");
}
