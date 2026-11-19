//! The head of a hunk in two pieces (`fix204` t6, b899): `rich::head_parts` gives the folders of the file's path, which a narrow pane may cut, and the name of the
//! file with the words after it (` · Hunk 3`), which it keeps while it can. Put together they are the words `head_words` has always said, so what the head says in
//! a wide pane is not changed (`head_files.rs` pins those words). Pure: no window and no agent.

use crate::chat::folder_forms::Forms;
use crate::chat_ui::rich::{head_parts, head_words};
use std::path::Path;

/// The folder of the scene `allowed_edit_row`, as `head_files.rs` has it.
const REAL: &str = "/private/tmp/cursio-shot-fixed/allowed_edit_row/home/projects/alpha";

fn alpha() -> Forms {
    Forms::build("~/projects/alpha", &[Path::new(REAL)], |_| None)
}

fn pair(front: &str, name: &str) -> (String, String) {
    (front.to_string(), name.to_string())
}

#[test]
fn the_head_is_the_folders_of_the_path_and_then_the_file_with_the_words_after_it() {
    let forms = alpha();
    let path = format!("{REAL}/src/parser/main.rs");
    assert_eq!(head_parts(&forms, Some(path.as_str()), None, 0), pair("src/parser/", "main.rs \u{b7} Hunk 1"));
    assert_eq!(head_parts(&forms, Some("src/main.rs"), Some(1234), 1), pair("src/", "main.rs \u{b7} +1,234 lines"));
    // A file of the folder itself has no folders before it.
    assert_eq!(head_parts(&forms, Some("main.rs"), None, 2), pair("", "main.rs \u{b7} Hunk 3"));
    // A hunk of no known file says what it said before, all of it in the piece that stays.
    assert_eq!(head_parts(&forms, None, None, 2), pair("", "Hunk 3"));
    assert_eq!(head_parts(&forms, None, Some(7), 0), pair("", "Hunk 1 \u{b7} +7 lines"));
}

#[test]
fn a_path_that_is_cut_at_its_front_keeps_the_name_of_the_file_in_the_piece_that_stays() {
    let forms = alpha();
    let name = "binary_operators.rs";
    let path = format!("{REAL}/crates/engine/src/parser/statements/expressions/{name}");
    let (front, stays) = head_parts(&forms, Some(path.as_str()), None, 0);
    assert!(front.starts_with('\u{2026}') && front.ends_with('/'), "the front is what is left of the folders, with the ellipsis the cut left: {front}");
    assert_eq!(stays, format!("{name} \u{b7} Hunk 1"), "the name and the words after it are whole");
    assert!(!front.contains(name), "{front}");
}

#[test]
fn the_two_pieces_are_the_words_the_head_has_always_said() {
    let forms = alpha();
    let long = format!("{REAL}/crates/engine/src/parser/statements/expressions/binary_operators.rs");
    let ninety = "x".repeat(90);
    let dots = "dir \u{b7} one/dir \u{b7} two/name \u{b7} with dots.rs";
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let emoji = format!("{}/{}/file.rs", family.repeat(12), family.repeat(8));
    let accents = format!("{}/{}.rs", "e\u{301}".repeat(30), "u\u{308}".repeat(30));
    let hebrew = "\u{5e9}\u{5dc}\u{5d5}\u{5dd}/\u{5e1}\u{5e4}\u{5e8}\u{5d9}\u{5dd}/\u{5e7}\u{5d5}\u{5d1}\u{5e5}.rs";
    for path in [long.as_str(), "~/projects/alpha/src/main.rs", "/etc/hosts", "src/main.rs", "main.rs", ninety.as_str(), dots, emoji.as_str(), accents.as_str(), hebrew] {
        for (skipped, hunk) in [(None, 0), (Some(12), 3), (Some(1_234_567), 0)] {
            let (front, name) = head_parts(&forms, Some(path), skipped, hunk);
            assert_eq!(format!("{front}{name}"), head_words(&forms, Some(path), skipped, hunk), "{path:?} {skipped:?} {hunk}");
            // The front is the folders and nothing but them: it ends where a folder does, so the name is never torn off a folder's name.
            assert!(front.is_empty() || front.ends_with('/'), "{path:?}: {front:?}");
            assert!(!name.contains('/'), "{path:?}: the name has no folders in it: {name:?}");
        }
    }
}

/// A folder of Windows, told with backslashes as the system spells it: the folders of a file end where the last of them does (with the `\` that the agent wrote), and the name is what stands
/// after it, so that a narrow pane cuts the folders first as it does for a path with slashes. A Unix reads a `\` as a letter of a name, and the test above is what it asks.
#[cfg(windows)]
#[test]
fn a_file_of_a_folder_of_windows_has_its_folders_before_its_name_as_one_with_slashes_has() {
    let forms = Forms::build("", &[Path::new(r"C:\Users\someone\projects\alpha")], |_| None);
    let path = r"C:\Users\someone\projects\alpha\src\parser\main.rs";
    assert_eq!(head_parts(&forms, Some(path), None, 0), pair("src\\parser\\", "main.rs \u{b7} Hunk 1"));
    assert_eq!(head_parts(&forms, Some(r"src\main.rs"), Some(1234), 1), pair("src\\", "main.rs \u{b7} +1,234 lines"));
    assert_eq!(head_parts(&forms, Some("src/main.rs"), None, 0), pair("src/", "main.rs \u{b7} Hunk 1"), "a path with slashes is cut at its slash there too");
    // A file of the folder itself has no folders before it.
    assert_eq!(head_parts(&forms, Some(r"C:\Users\someone\projects\alpha\main.rs"), None, 2), pair("", "main.rs \u{b7} Hunk 3"));
    // A path that is cut at its front keeps the name of the file in the piece that stays.
    let name = "binary_operators.rs";
    let long = format!(r"C:\Users\someone\projects\alpha\crates\engine\src\parser\statements\expressions\{name}");
    let (front, stays) = head_parts(&forms, Some(long.as_str()), None, 0);
    assert!(front.starts_with('\u{2026}') && front.ends_with('\\') && !front.contains(name), "the front is what is left of the folders: {front}");
    assert_eq!(stays, format!("{name} \u{b7} Hunk 1"), "the name and the words after it are whole");
    // The pieces put together are the words, whatever the folders are spelled with.
    for path in [path, long.as_str(), r"D:\elsewhere\deep\file.rs"] {
        let (front, name) = head_parts(&forms, Some(path), None, 0);
        assert_eq!(format!("{front}{name}"), head_words(&forms, Some(path), None, 0), "{path:?}");
        assert!(!name.contains(['/', '\\']), "{path:?}: the name has no folders in it: {name:?}");
    }
}
