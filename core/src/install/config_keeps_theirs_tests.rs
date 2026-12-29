//! The `config.toml` that a person edits by hand and Cursio edits too (the settings window, `cursio setting`): what the person typed is theirs, and a save changes the one key that it was asked to change. These are on
//! disk and whole: a file in a folder whose name is in letters that are not ASCII, with comments, a key and a table that this build does not know (a newer Cursio wrote them), a project whose folder is such a name, and
//! line ends of either kind. And a file that a crash or a hand left broken is never taken for an empty one: it is refused in words and left as it is, and reading it writes nothing.

use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Setting, save_in};
use crate::testkit::scratch::names_in;

/// What a person puts in a config, and what a newer Cursio may: comments (in Russian too), a key and a table that this build does not know, a project of a folder in letters that are not ASCII, and a comment after
/// the key that is changed, with `eol` for every line end.
fn mine(eol: &str) -> String {
    [
        "# Мои настройки",
        "theme = \"dark\"",
        "future_top_key = \"keep me\"",
        "glass_amount = 1 # my glass",
        "",
        "[projects.\"C:\\\\Users\\\\Иван\\\\код\\\\мой проект\"]",
        "name = \"Мой проект\"",
        "",
        "[future_table]",
        "anything = [1, 2, 3]",
        "",
    ]
    .join(eol)
}

fn glass(amount: i64) -> [Change; 1] {
    [Change::Set { table: "", key: "glass_amount", value: Setting::Int(amount) }]
}

#[test]
fn a_save_changes_the_one_key_and_keeps_every_other_byte_of_a_file_in_a_folder_of_letters_that_are_not_ascii_and_what_a_hand_adds_after_it() {
    for (name, eol) in [("lf", "\n"), ("crlf", "\r\n")] {
        let top = kit::folder(&format!("keeps-{name}"));
        let dir = top.join("Иван Петров").join("настройки cursio");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        let before = mine(eol);
        std::fs::write(&path, &before).unwrap();

        let wrote = save_in(&path, &glass(2)).unwrap();
        let Wrote::Changed { backup: Some(copy) } = wrote else { panic!("{name}: not changed with a copy: {wrote:?}") };
        assert_eq!(copy, backup_path(&path), "{name}");
        assert_eq!(std::fs::read(&path).unwrap(), before.replace("glass_amount = 1", "glass_amount = 2").into_bytes(), "{name}: a byte other than the key's value was changed");
        assert_eq!(std::fs::read(&copy).unwrap(), before.as_bytes(), "{name}: the copy is the file as it was");

        // Asked for what the file says already: nothing is written, and nothing is made beside the file.
        let again = save_in(&path, &glass(2)).unwrap();
        assert!(matches!(again, Wrote::Nothing), "{name}: {again:?}");

        // The person edits by hand between two saves: the next save is made on what is in the file now, and the first copy stays the one that it was.
        let mut edited = std::fs::read_to_string(&path).unwrap();
        edited.push_str(&format!("# added by hand{eol}"));
        std::fs::write(&path, &edited).unwrap();
        save_in(&path, &glass(3)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), edited.replace("glass_amount = 2", "glass_amount = 3").into_bytes(), "{name}: what the hand added, or anything else, was changed");
        assert_eq!(std::fs::read(&copy).unwrap(), before.as_bytes(), "{name}: the first copy is the one of the first change");
        assert_eq!(names_in(&dir), ["config.toml", "config.toml.cursio-backup"], "{name}");
        let _ = std::fs::remove_dir_all(&top);
    }
}

#[test]
fn a_config_that_a_crash_or_a_hand_left_broken_is_refused_and_left_as_it_is_and_reading_it_writes_nothing() {
    let dir = kit::folder("keeps-broken");
    let path = dir.join("config.toml");
    let broken: [(&str, Vec<u8>); 3] = [
        ("cut in a string", b"theme = \"dark\"\nglass_amount = 1\nname = \"half of a li".to_vec()),
        ("cut in a table's name", b"theme = \"dark\"\n[proj".to_vec()),
        ("zero bytes, as a disk that lost a write may give", vec![0u8; 256]),
    ];
    for (name, bytes) in broken {
        std::fs::write(&path, &bytes).unwrap();
        // The window reads it as the defaults and says why; it does not write them.
        let (_, said) = crate::config::Config::load_from(&path);
        assert!(said.is_some(), "{name}: a file that is not TOML was read as a good one");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name}: reading the file changed it");
        assert_eq!(names_in(&dir), ["config.toml"], "{name}: reading the file made something beside it");
        // A change is refused, and the file is as it was, with no copy and no new file.
        let refused = save_in(&path, &glass(2)).expect_err("a file that is broken was written over");
        assert!(refused.contains("config.toml"), "{name}: {refused}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{name}: the refused save changed the file");
        assert_eq!(names_in(&dir), ["config.toml"], "{name}: the refused save made something beside it");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
