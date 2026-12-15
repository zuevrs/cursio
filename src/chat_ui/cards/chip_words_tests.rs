//! What a chip says under its name (fix33_element_chip_once): its kind once, then what is known of its weight, and nothing where nothing
//! is known; and what the chip of a message that was sent weighs, which is read from its file once.

use super::*;

fn pill(kind: context::Kind, label: &str) -> context::Pill {
    context::Pill { kind, label: label.to_string(), tip: None }
}

/// A file with a name of this test's own in the folder that the window keeps what it made for messages in (a name that begins with the word
/// of a kind is how `kind_of_file` knows it), private to the user as `keep_file` makes the folder.
#[cfg(unix)]
fn kept(name: &str, bytes: &[u8]) -> String {
    use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
    let dir = context_dir();
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_chip_called_by_its_kind_names_no_kind_under_its_name_and_one_with_a_label_of_its_own_does() {
    for kind in context::Kind::ALL {
        // A chip that was sent has the kind for its name (its label was not kept), so the kind is not said again under it.
        assert_eq!(kind_under(&pill(kind, kind.title())), "", "{kind:?}");
        // In the field it has the label that was made for it, and the kind is the small print.
        assert_eq!(kind_under(&pill(kind, "textarea#text - ya.ru")), kind.title(), "{kind:?}");
    }
}

#[test]
fn the_tooltip_of_a_chip_is_what_it_was_the_first_lines_of_an_element_or_its_kind_and_where_its_file_is() {
    let path = "/tmp/cursio-context/element-3fa2b1c4d5e6.md";
    // A chip that was sent has no tip of its own: it says its kind and where its file is kept, whatever it weighs.
    for kind in context::Kind::ALL {
        assert_eq!(context_tip(&pill(kind, kind.title()), path), format!("{} \u{b7} {path}", kind.title()), "{kind:?}");
    }
    assert_eq!(context_tip(&pill(context::Kind::Element, "Element"), path), format!("Element \u{b7} {path}"));
    // The chip of the field that a pick made says the first lines of its words.
    let picked = context::Pill { kind: context::Kind::Element, label: "textarea#text - ya.ru".to_string(), tip: Some("Selector: textarea#text".to_string()) };
    assert_eq!(context_tip(&picked, path), "Selector: textarea#text");
}

#[test]
fn the_small_print_says_the_kind_once_then_the_size_that_the_badge_does_not_and_is_empty_where_nothing_is_known() {
    let table = [
        // The field, with its own label over it: the kind, and the size where the badge beside the name says the lines.
        ("Element", Some(2048), Some(7), "Element \u{b7} 2.0 KB"),
        ("Element", Some(2048), None, "Element"),
        ("Element", None, None, "Element"),
        // A file of the project, as it was.
        ("RS", Some(12 * 1024), Some(400), "RS \u{b7} 12 KB"),
        ("File", None, None, "File"),
        ("PNG", Some(77), None, "PNG"),
        // Called by its kind: no kind. The size where the badge says the lines; where it says the size, or nothing is known, nothing.
        ("", Some(2048), Some(7), "2.0 KB"),
        ("", Some(77), Some(1), "77 B"),
        ("", Some(3 * 1_048_576), Some(900), "3.0 MB"),
        ("", Some(2048), None, ""),
        ("", None, Some(7), ""),
        ("", None, None, ""),
    ];
    for (kind, size, lines, want) in table {
        assert_eq!(about_words(kind, size, lines), want, "kind {kind:?}, size {size:?}, lines {lines:?}");
    }
}

#[test]
fn a_chip_that_was_sent_says_its_kind_once_whatever_is_known_of_its_weight() {
    for kind in context::Kind::ALL {
        let sent = pill(kind, kind.title());
        for size in [None, Some(0), Some(77), Some(4096)] {
            for lines in [None, Some(0), Some(1), Some(7)] {
                let (name, badge, print) = (sent.label.clone(), weight_words(size, lines), about_words(&kind_under(&sent), size, lines));
                let said = [Some(name), badge, Some(print)].into_iter().flatten().filter(|words| words.contains(kind.title())).count();
                assert_eq!(said, 1, "{kind:?}, size {size:?}, lines {lines:?}: the name says it and nothing else does");
            }
        }
    }
}

#[test]
fn the_badge_says_the_lines_when_they_were_counted_else_the_size_and_nothing_when_neither_is_known() {
    assert_eq!(weight_words(Some(2048), Some(1)).as_deref(), Some("1 line"));
    assert_eq!(weight_words(Some(2048), Some(140)).as_deref(), Some("140 lines"));
    assert_eq!(weight_words(Some(2048), None).as_deref(), Some("2.0 KB"));
    assert_eq!(weight_words(None, Some(3)).as_deref(), Some("3 lines"));
    assert_eq!(weight_words(None, None), None);
}

#[cfg(unix)]
#[test]
fn what_a_kept_file_weighs_is_read_once_and_a_file_of_the_project_or_one_that_is_gone_says_nothing() {
    let pid = std::process::id();
    // The size and the lines of the file, as the field says them.
    let element = kept(&format!("element-weigh-{pid}-a.md"), b"one\ntwo\nthree\n");
    assert_eq!(kept_weight(&element), (Some(14), Some(3)));
    // Read once: the file goes, and what it weighed stays, so nothing reads it again at the next frame.
    std::fs::remove_file(&element).unwrap();
    assert_eq!(kept_weight(&element), (Some(14), Some(3)));
    // A last line with no end is counted; a file that is no text has its size and no lines.
    let bare = kept(&format!("terminal-weigh-{pid}-b.txt"), b"no end");
    let binary = kept(&format!("url-weigh-{pid}-c.md"), b"\0\0\0");
    assert_eq!((kept_weight(&bare), kept_weight(&binary)), ((Some(6), Some(1)), (Some(3), None)));
    // One that is gone before it was read says nothing, and so does a folder of that name.
    let gone = context_dir().join(format!("diff-weigh-{pid}-d.diff")).to_string_lossy().into_owned();
    assert_eq!(kept_weight(&gone), (None, None));
    let folder = context_dir().join(format!("folder-weigh-{pid}-e.txt"));
    std::fs::create_dir_all(&folder).unwrap();
    assert_eq!(kept_weight(&folder.to_string_lossy()), (None, None));
    // A file of the project is not looked at, whatever it holds: its chip says what it said.
    let project = std::env::temp_dir().join(format!("cursio-weigh-{pid}.rs"));
    std::fs::write(&project, "fn a() {}\n").unwrap();
    assert_eq!(kept_weight(&project.to_string_lossy()), (None, None));
    for path in [&bare, &binary] {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::remove_file(&project);
}
