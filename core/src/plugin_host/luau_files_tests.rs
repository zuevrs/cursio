//! The Luau files of a Luau plugin's folder and the one digest of them (b2707, `luau_files.rs`): every file whose name ends in `.luau` is pinned, at any depth and in any case of
//! letters, and nothing else is; an edit, an addition, a removal and a new name are each a change; the same files in another folder are the same digest; a folder with no entry that can be
//! read, or over a cap, is refused in words that say why; a link is followed and a link that leads back is no loop. Nothing here runs code: files are written, read and hashed.

use super::luau_files::{pin, pin_small};
use super::*;
use crate::plugin_proto::{LUAU_ENTRY, MAX_LUAU_BYTES, MAX_LUAU_FILES};
use crate::testkit::scratch::Scratch;

/// A folder with the files `files` (a path below the folder, and what it holds); folders on the way are made.
fn folder(name: &str, files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::new(name);
    dir.create();
    for (path, body) in files {
        let at = dir.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, body).unwrap();
    }
    dir
}

fn digest(dir: &Path) -> String {
    pin(dir).unwrap_or_else(|why| panic!("{why}"))
}

#[test]
fn every_file_that_ends_in_luau_is_pinned_at_any_depth_and_in_any_case_and_no_other() {
    let dir = folder(
        "luau-files-all",
        &[
            ("init.luau", "return 1"),
            ("lib/util.luau", "return 2"),
            ("a/b/c/deep.luau", "return 3"),
            (".hidden/secret.luau", "return 4"),
            ("Upper.LUAU", "return 5"),
            ("a/.luau", "return 6"),
            ("notes.md", "words"),
            ("data.json", "{}"),
            ("old.lua", "return 7"),
            ("x.luau.txt", "text"),
            ("luau", "a file whose whole name is the word"),
            ("lib/luau.bak", "text"),
        ],
    );
    let first = digest(&dir);
    assert_eq!(digest(&dir), first, "the same files are the same digest");

    for code in ["init.luau", "lib/util.luau", "a/b/c/deep.luau", ".hidden/secret.luau", "Upper.LUAU", "a/.luau"] {
        let before = std::fs::read_to_string(dir.join(code)).unwrap();
        std::fs::write(dir.join(code), "return 'changed'").unwrap();
        assert_ne!(digest(&dir), first, "{code} is code, and an edit of it is a change");
        std::fs::write(dir.join(code), before).unwrap();
        assert_eq!(digest(&dir), first, "{code}: put back as it was, it is the digest it was");
    }
    for other in ["notes.md", "data.json", "old.lua", "x.luau.txt", "luau", "lib/luau.bak"] {
        std::fs::write(dir.join(other), "something else entirely").unwrap();
        assert_eq!(digest(&dir), first, "{other} is not read as code, so it is not pinned");
    }
    std::fs::write(dir.join("fresh.txt"), "new").unwrap();
    std::fs::create_dir_all(dir.join("empty-folder")).unwrap();
    assert_eq!(digest(&dir), first, "a file or a folder of another kind that is added is not a change either");
}

#[test]
fn a_luau_file_that_is_added_taken_away_or_renamed_is_a_change() {
    let dir = folder("luau-files-changes", &[("init.luau", "return 1"), ("lib/util.luau", "return 2")]);
    let first = digest(&dir);

    std::fs::write(dir.join("lib/more.luau"), "return 3").unwrap();
    assert_ne!(digest(&dir), first, "a file that is added");
    std::fs::remove_file(dir.join("lib/more.luau")).unwrap();
    assert_eq!(digest(&dir), first, "and taken away again");

    std::fs::create_dir_all(dir.join("deep/er")).unwrap();
    std::fs::write(dir.join("deep/er/more.luau"), "return 3").unwrap();
    assert_ne!(digest(&dir), first, "a file that is added in a folder that was not there");
    std::fs::remove_dir_all(dir.join("deep")).unwrap();
    assert_eq!(digest(&dir), first);

    std::fs::rename(dir.join("lib/util.luau"), dir.join("lib/tool.luau")).unwrap();
    assert_ne!(digest(&dir), first, "the same code under another name is another plugin: the code loads it by its name");
    std::fs::rename(dir.join("lib/tool.luau"), dir.join("lib/util.luau")).unwrap();
    assert_eq!(digest(&dir), first);

    std::fs::remove_file(dir.join("lib/util.luau")).unwrap();
    assert_ne!(digest(&dir), first, "a file that is taken away");
}

#[test]
fn the_same_files_in_another_folder_are_the_same_digest_whatever_order_they_were_made_in() {
    let files = [("init.luau", "return 1"), ("lib/util.luau", "return 2"), ("lib/b.luau", "return 3"), ("a.luau", "return 4"), ("notes.md", "words")];
    let one = folder("luau-files-one", &files);
    let mut backwards = files;
    backwards.reverse();
    let two = folder("luau-files-two", &backwards);
    assert_eq!(digest(&one), digest(&two), "an installed folder keeps the approval that its files were looked at with");
    std::fs::write(two.join("notes.md"), "other words").unwrap();
    assert_eq!(digest(&one), digest(&two), "and what is not code is not part of it");
}

#[test]
fn a_folder_with_no_entry_that_can_be_read_is_no_luau_plugins_folder() {
    let says_entry = |dir: &Path| {
        let why = pin(dir).expect_err("no entry");
        assert!(why.contains(LUAU_ENTRY) && why.contains("there is none"), "{why}");
    };
    let empty = Scratch::new("luau-files-empty");
    empty.create();
    says_entry(&empty);

    says_entry(&folder("luau-files-no-entry", &[("lib/util.luau", "return 2"), ("notes.md", "words")]));
    says_entry(&folder("luau-files-deep-entry", &[("lib/init.luau", "return 2")]));

    let a_folder = folder("luau-files-entry-folder", &[("lib/util.luau", "return 2")]);
    std::fs::create_dir_all(a_folder.join(LUAU_ENTRY)).unwrap();
    says_entry(&a_folder);

    // A folder that is called what the entry is called holds the file that starts nothing: the entry is a file, by that name.
    says_entry(&folder("luau-files-entry-folder-held", &[("init.luau/start.luau", "return 1")]));
    assert!(pin(&folder("luau-files-with-entry", &[(LUAU_ENTRY, "return 1")])).is_ok(), "and a folder that has the entry is one");

    let missing = Path::new("/nonexistent/cursio-luau-folder-that-is-not-there");
    let why = pin(missing).expect_err("a folder that is not there");
    assert!(why.contains("cannot be read"), "{why}");
}

#[cfg(unix)]
#[test]
fn an_entry_that_is_a_link_to_nowhere_starts_nothing_and_the_day_it_leads_somewhere_is_a_change() {
    let dir = folder("luau-files-dead-entry", &[("lib/util.luau", "return 2")]);
    crate::os_fs::symlink(dir.join("nowhere.luau"), dir.join(LUAU_ENTRY)).unwrap();
    let why = pin(&dir).expect_err("a link that leads nowhere is no file to start from");
    assert!(why.contains(LUAU_ENTRY), "{why}");

    std::fs::write(dir.join("nowhere.luau"), "return 1").unwrap();
    assert!(pin(&dir).is_ok(), "it leads to a file now");

    let other = folder("luau-files-dead-lib", &[(LUAU_ENTRY, "return 1")]);
    crate::os_fs::symlink(other.join("gone.luau"), other.join("lib.luau")).unwrap();
    let held = digest(&other);
    std::fs::write(other.join("gone.luau"), "return 2").unwrap();
    assert_ne!(digest(&other), held, "a link that led nowhere and now leads to code is a change");
}

#[test]
fn a_folder_over_a_cap_is_refused_in_words_that_name_the_cap() {
    let files = [("init.luau", "return 0"), ("a.luau", "return 1"), ("b.luau", "return 2"), ("c.luau", "return 3")];
    let dir = folder("luau-files-caps", &files);
    let weight: u64 = files.iter().map(|(_, body)| body.len() as u64).sum();

    assert!(pin_small(&dir, 4, weight, 4).is_ok(), "the caps themselves are not over");
    let why = pin_small(&dir, 3, weight, 4).expect_err("more files than the cap");
    assert!(why.contains("at most 3 Luau files"), "{why}");
    let why = pin_small(&dir, 4, weight - 1, 4).expect_err("more bytes than the cap");
    assert!(why.contains("weigh at most"), "{why}");
    let why = pin_small(&dir, 4, weight, 3).expect_err("more entries than the cap");
    assert!(why.contains("more than 3 files and folders"), "{why}");

    // Folders and files of other kinds are entries that are looked at: a folder cannot be made to cost without bound.
    for n in 0..4 {
        std::fs::write(dir.join(format!("other{n}.txt")), "x").unwrap();
    }
    assert!(pin_small(&dir, 4, weight, 8).is_ok());
    assert!(pin_small(&dir, 4, weight, 7).is_err(), "the files of other kinds are counted too");
}

#[test]
fn a_folder_with_more_files_or_more_bytes_than_a_plugin_may_hold_is_refused() {
    let many = Scratch::new("luau-files-many");
    many.create();
    std::fs::write(many.join(LUAU_ENTRY), "return 0").unwrap();
    for n in 1..MAX_LUAU_FILES {
        std::fs::write(many.join(format!("m{n}.luau")), "return 1").unwrap();
    }
    assert!(pin(&many).is_ok(), "{MAX_LUAU_FILES} files are as many as a plugin may hold");
    std::fs::write(many.join("one-more.luau"), "return 2").unwrap();
    let why = pin(&many).expect_err("one file over");
    assert!(why.contains(&format!("at most {MAX_LUAU_FILES} Luau files")), "{why}");

    let heavy = Scratch::new("luau-files-heavy");
    heavy.create();
    std::fs::write(heavy.join(LUAU_ENTRY), vec![b'a'; MAX_LUAU_BYTES as usize + 1]).unwrap();
    let why = pin(&heavy).expect_err("one byte over");
    assert!(why.contains("weigh at most") && why.contains("MiB"), "{why}");
}

#[cfg(unix)]
#[test]
fn a_link_is_followed_to_what_would_be_read_and_a_link_that_leads_back_is_no_loop() {
    let outside = folder("luau-files-outside", &[("shared.luau", "return 1"), ("tree/leaf.luau", "return 2")]);
    let dir = folder("luau-files-links", &[(LUAU_ENTRY, "return 0")]);
    crate::os_fs::symlink(outside.join("shared.luau"), dir.join("shared.luau")).unwrap();
    crate::os_fs::symlink(outside.join("tree"), dir.join("libs")).unwrap();
    crate::os_fs::symlink(".", dir.join("again")).unwrap();
    let first = digest(&dir);
    assert_eq!(digest(&dir), first, "a link that leads back terminates, and always in the same way");

    std::fs::write(outside.join("shared.luau"), "return 'edited'").unwrap();
    let second = digest(&dir);
    assert_ne!(second, first, "a file that a link leads to is pinned by what it holds");
    std::fs::write(outside.join("tree/leaf.luau"), "return 'edited'").unwrap();
    assert_ne!(digest(&dir), second, "and so is a file in a folder that a link leads into");

    // A folder that two links lead into is looked into once for each name a loader may use for it, and a loop through it ends.
    let tangled = folder("luau-files-tangled", &[(LUAU_ENTRY, "return 0"), ("one/a.luau", "return 1")]);
    crate::os_fs::symlink(tangled.join("one"), tangled.join("two")).unwrap();
    crate::os_fs::symlink(tangled.join("two"), tangled.join("one/back")).unwrap();
    let before = digest(&tangled);
    assert_eq!(digest(&tangled), before);
}
