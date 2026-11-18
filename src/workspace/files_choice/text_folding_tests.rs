//! A name that is typed for a new file or folder is stored as given. Windows keeps another name for some: it drops the dots and the blanks at the end of a name, and a colon in the name of a file
//! makes a stream of another file, so the file that was asked for is not there and a file that was not asked for is. A name like that is refused as a name with a character in it that a name has not.
//! A Unix keeps every one of them as it is, and there they are names as any other.

use super::*;

fn root() -> &'static Path {
    if cfg!(windows) { Path::new(r"C:\cursio-no-such-project\app") } else { Path::new("/cursio-no-such-project/app") }
}

/// What `new_path` makes of `typed` for a file, as the one line that it says or the place it makes it at (the folders under the root, `/` for each).
fn file(typed: &str) -> Result<String, String> {
    new_path(root(), typed, Make::File).map(|path| path.strip_prefix(root()).expect("it is in the project").components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"))
}

#[test]
fn a_name_that_windows_would_keep_as_another_name_is_refused_there_and_is_a_name_anywhere_else() {
    for typed in ["notes: v2.md", "docs/a:b", "report.", "docs./a.md", "docs /a.md", "..."] {
        if cfg!(windows) {
            let said = file(typed).expect_err(typed);
            assert!(said.starts_with("A name has no ") || said.starts_with("A name does not end"), "{typed:?}: {said}");
        } else {
            assert!(file(typed).is_ok(), "{typed:?} is a name of a file here");
        }
    }
}

#[test]
fn a_folder_that_has_a_dot_or_a_blank_at_the_end_of_its_name_is_refused_on_windows_as_a_file_is() {
    for typed in ["docs.", "src/docs ./x"] {
        let made = new_path(root(), typed, Make::Folder);
        assert_eq!(made.is_err(), cfg!(windows), "{typed:?}: {made:?}");
    }
}

#[test]
fn the_names_that_were_made_before_are_made_still() {
    assert_eq!(file("notes.md"), Ok("notes.md".to_string()));
    assert_eq!(file("src/notes.md"), Ok("src/notes.md".to_string()));
    assert_eq!(file(".gitignore"), Ok(".gitignore".to_string()));
    assert_eq!(file("  spaced name.md  "), Ok("spaced name.md".to_string()), "the blanks round the whole name are not part of it");
    assert_eq!(file("\u{41e}\u{442}\u{447}\u{435}\u{442} \u{2116}1.md"), Ok("\u{41e}\u{442}\u{447}\u{435}\u{442} \u{2116}1.md".to_string()));
    assert_eq!(file("a.b.c"), Ok("a.b.c".to_string()));
    assert!(file("../out.md").is_err() && file("").is_err() && file("a\u{7}b").is_err());
    assert_eq!(new_path(root(), "docs/", Make::Folder).map(|path| path.ends_with("docs")), Ok(true), "a slash at the end of a folder is how a folder is told");
}
