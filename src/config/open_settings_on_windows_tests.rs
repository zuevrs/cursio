//! The file of the settings, opened on Windows: the program that shows it is there, and a name that holds spaces, an ampersand and letters that are not ASCII reaches it as ONE argument
//! (what is started is a program that is given the name, and no line of a shell that could cut it).

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows;
use std::time::{Duration, Instant};

/// A stand-in for an editor: it writes the arguments that it was given, one to a line, into a file beside it, and ends.
const EDITOR: &str = r##"
fn main() {
    let program = std::env::current_exe().unwrap();
    let mut text = String::new();
    for argument in std::env::args_os().skip(1) {
        text.push_str(&argument.to_string_lossy());
        text.push('\n');
    }
    let part = program.with_file_name("opened.part");
    std::fs::write(&part, text).unwrap();
    std::fs::rename(&part, program.with_file_name("opened.txt")).unwrap();
}
"##;

#[test]
fn the_program_that_shows_the_settings_on_windows_is_one_that_the_system_has() {
    let editor = crate::os_exec::text_editor();
    let name = editor.to_str().expect("the name of the editor is text");
    let there = stage_windows::system_program(name);
    assert!(there.is_file(), "`{name}` is the program that shows the settings, and the folder of the system's programs has no such file: {}", there.display());
}

#[test]
fn a_name_with_spaces_an_ampersand_and_letters_that_are_not_ascii_reaches_the_editor_as_one_argument_and_the_editor_is_not_given_a_line_of_a_shell() {
    let folder = Scratch::new("open-settings");
    let Some(editor) = stage_windows::built(folder.path(), "editor.rs", "settings-editor", EDITOR) else { return };
    let named = folder.path().join("my notes & more (1) %TEMP% ^x").join("настройки é.toml");
    std::fs::create_dir_all(named.parent().unwrap()).unwrap();
    std::fs::write(&named, "").unwrap();
    open_with(&editor, &named).expect("the editor is started");
    let told = editor.with_file_name("opened.txt");
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    while !told.is_file() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    let seen = std::fs::read_to_string(&told).expect("the editor wrote down what it was given");
    assert_eq!(seen.lines().collect::<Vec<_>>(), [named.to_str().unwrap()], "one argument, the name as it is: {seen:?}");
}
