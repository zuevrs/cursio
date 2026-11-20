//! The environment as the doors read it (`environment_in`): the program is the first word of `$VISUAL` or `$EDITOR`, and where that word opens with a
//! quote, what is inside the quotes: a program in a folder with a space in its name (`Program Files`, `Visual Studio Code.app`) is written so.

use super::*;

fn env(visual: Option<&str>, editor: Option<&str>) -> Environment {
    let (visual, editor) = (visual.map(str::to_string), editor.map(str::to_string));
    environment_in(move |name| if name == "VISUAL" { visual.clone() } else { editor.clone() })
}

#[test]
fn a_program_in_a_folder_with_a_space_is_read_by_its_name_when_the_path_is_quoted() {
    let code = "\"/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code\" --wait";
    assert_eq!(env(None, Some(code)), Environment::Is(Editor::VsCode, "EDITOR"), "double quotes");
    assert_eq!(env(Some(code), None), Environment::Is(Editor::VsCode, "VISUAL"), "in the first of the two");
    assert_eq!(env(None, Some("'/opt/My Tools/zed' --wait")), Environment::Is(Editor::Zed, "EDITOR"), "single quotes");
    assert_eq!(env(None, Some("  \"/opt/My Tools/subl\"  -w")), Environment::Is(Editor::SublimeText, "EDITOR"), "blanks before the quote");
    // What is not an editor of the table stays the program of a terminal, quoted or not.
    assert_eq!(env(None, Some("\"/opt/My Tools/nvim\" -u NONE")), Environment::Other);
}

#[test]
fn a_quote_that_is_never_closed_or_holds_nothing_is_no_editor_and_is_no_trouble() {
    for text in ["\"", "'", "\"\"", "''", "\"/opt/My Tools/zed --wait", "\"  \" zed"] {
        assert_eq!(env(None, Some(text)), Environment::Other, "{text:?}");
    }
}

#[cfg(windows)]
#[test]
fn on_windows_a_quoted_program_in_program_files_is_read_by_its_name_without_its_ending() {
    let code = "\"C:\\Program Files\\Microsoft VS Code\\bin\\code.cmd\" --wait";
    assert_eq!(env(None, Some(code)), Environment::Is(Editor::VsCode, "EDITOR"));
    assert_eq!(env(Some("\"C:\\Users\\me\\AppData\\Local\\Programs\\Zed\\bin\\zed.exe\""), None), Environment::Is(Editor::Zed, "VISUAL"));
}
