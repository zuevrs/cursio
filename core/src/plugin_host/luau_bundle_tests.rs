//! A bundle, the Luau files of a plugin's folder read once (b2711, `luau_files::Bundle`): its digest is `pin`'s for a folder that is left alone, the bytes that it serves are the bytes that it
//! hashed whatever happens to the folder after, a file that leads out of the folder is pinned and never served, and a folder that is over a cap or has no entry is no bundle, in the words of `pin`.
//! Files are written, read and hashed; nothing runs.

use super::luau_files::{Bundle, pin, pin_small};
use super::*;
use crate::plugin_proto::LUAU_ENTRY;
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

fn bundle(dir: &Path) -> Bundle {
    Bundle::read(dir).unwrap_or_else(|why| panic!("{why}"))
}

#[test]
fn the_digest_of_a_bundle_is_the_digest_that_pin_gives_the_same_folder() {
    let plain = folder("bundle-plain", &[(LUAU_ENTRY, "return 1"), ("lib/util.luau", "return 2")]);
    assert_eq!(bundle(&plain).digest(), pin(&plain).unwrap(), "two files, one of them below a folder");

    let mixed = folder(
        "bundle-mixed",
        &[
            (LUAU_ENTRY, "return 1"),
            ("a/b/c/deep.luau", "return 3"),
            (".hidden/secret.luau", "return 4"),
            ("Upper.LUAU", "return 5"),
            ("empty.luau", ""),
            ("notes.md", "words"),
            ("x.luau.txt", "text"),
        ],
    );
    assert_eq!(bundle(&mixed).digest(), pin(&mixed).unwrap(), "depth, a hidden folder, a name in capitals, an empty file, and files that are not code");

    // A file of more than one chunk of the hash (a megabyte), and one that is exactly one: the digest says the same of the bytes in memory as of the file.
    let big = Scratch::new("bundle-big");
    big.create();
    std::fs::write(big.join(LUAU_ENTRY), "return 0").unwrap();
    std::fs::write(big.join("one-chunk.luau"), "-".repeat(1 << 20)).unwrap();
    std::fs::write(big.join("chunks.luau"), format!("--{}", "x".repeat((1 << 20) + (1 << 19)))).unwrap();
    assert_eq!(bundle(&big).digest(), pin(&big).unwrap(), "files of one chunk and of two");
}

#[test]
fn a_bundle_serves_the_bytes_that_it_read_and_a_folder_that_changes_after_is_another_digest() {
    let dir = folder("bundle-read-once", &[(LUAU_ENTRY, "return require('lib/util')"), ("lib/util.luau", "return 'approved'")]);
    let read = bundle(&dir);
    let approved = read.digest().to_string();

    std::fs::write(dir.join("lib/util.luau"), "return 'edited after the approval'").unwrap();
    std::fs::write(dir.join("added.luau"), "return 'new'").unwrap();
    std::fs::remove_file(dir.join(LUAU_ENTRY)).unwrap();

    assert_eq!(read.file("lib/util.luau"), Some("return 'approved'".as_bytes()), "what is served is what was read, not what the folder holds now");
    assert_eq!(read.file(LUAU_ENTRY), Some("return require('lib/util')".as_bytes()), "also a file that was taken away");
    assert_eq!(read.file("added.luau"), None, "a file that came after is not part of the code that was read");
    assert_eq!(read.digest(), approved, "and the digest is of what was read");

    std::fs::write(dir.join(LUAU_ENTRY), "return 1").unwrap();
    assert_ne!(pin(&dir).unwrap(), approved, "the folder is another digest, so an approval of the first one does not cover it");
}

#[test]
fn a_bundle_serves_the_files_that_end_in_luau_by_their_names_below_the_folder_and_no_others() {
    let dir = folder(
        "bundle-names",
        &[(LUAU_ENTRY, "return 1"), ("lib/util.luau", "return 2"), ("Upper.LUAU", "return 3"), ("notes.md", "words"), ("old.lua", "return 4"), ("data/table.json", "{}")],
    );
    let read = bundle(&dir);
    assert_eq!(read.names().collect::<Vec<_>>(), ["Upper.LUAU", "init.luau", "lib/util.luau"], "in the order of the names");
    assert_eq!(read.file("notes.md"), None);
    assert_eq!(read.file("old.lua"), None);
    assert_eq!(read.file("lib/util"), None, "a name is asked for with its ending: the loader adds it");
    assert_eq!(read.file("../init.luau"), None);
}

#[cfg(unix)]
#[test]
fn a_link_out_of_the_folder_is_pinned_by_what_it_leads_to_and_is_never_served() {
    let outside = folder("bundle-outside", &[("shared.luau", "return 'outside'")]);
    let dir = folder("bundle-links", &[(LUAU_ENTRY, "return 0"), ("inside/real.luau", "return 'inside'")]);
    crate::os_fs::symlink(outside.join("shared.luau"), dir.join("shared.luau")).unwrap();
    crate::os_fs::symlink(dir.join("inside/real.luau"), dir.join("alias.luau")).unwrap();
    let read = bundle(&dir);
    assert_eq!(read.digest(), pin(&dir).unwrap(), "a link is pinned by what it leads to, as `pin` pins it");
    assert_eq!(read.file("shared.luau"), None, "code that lies outside the folder is not the plugin's to run");
    assert_eq!(read.refusal("shared.luau"), Some("is outside the plugin's folder"));
    assert_eq!(read.file("alias.luau"), Some("return 'inside'".as_bytes()), "a link to a file of the folder is that file");
    assert_eq!(read.refusal("alias.luau"), None);

    std::fs::write(outside.join("shared.luau"), "return 'edited'").unwrap();
    assert_ne!(pin(&dir).unwrap(), read.digest(), "and the day that file is written to is a change of the digest");
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_nowhere_is_pinned_as_gone_and_never_served() {
    let dir = folder("bundle-dead-link", &[(LUAU_ENTRY, "return 0")]);
    crate::os_fs::symlink(dir.join("nowhere.luau"), dir.join("lib.luau")).unwrap();
    let read = bundle(&dir);
    assert_eq!(read.digest(), pin(&dir).unwrap());
    assert_eq!(read.file("lib.luau"), None);
    assert_eq!(read.refusal("lib.luau"), Some("cannot be read"));
}

#[test]
fn a_folder_that_is_no_luau_plugins_folder_is_no_bundle_and_says_so_in_the_words_of_pin() {
    let empty = Scratch::new("bundle-empty");
    empty.create();
    let no_entry = folder("bundle-no-entry", &[("lib/util.luau", "return 2")]);
    for dir in [&*empty, &*no_entry] {
        let (said, pinned) = (Bundle::read(dir).err().expect("no entry"), pin(dir).expect_err("no entry"));
        assert_eq!(said, pinned);
        assert!(said.contains(LUAU_ENTRY) && said.contains("there is none"), "{said}");
    }
    let missing = Path::new("/nonexistent/cursio-luau-folder-that-is-not-there");
    let why = Bundle::read(missing).err().expect("a folder that is not there");
    assert!(why.contains("cannot be read"), "{why}");

    let files = [("init.luau", "return 0"), ("a.luau", "return 1"), ("b.luau", "return 2")];
    let dir = folder("bundle-caps", &files);
    let weight: u64 = files.iter().map(|(_, body)| body.len() as u64).sum();
    assert!(Bundle::read_small(&dir, 3, weight, 3).is_ok(), "the caps themselves are not over");
    for (small, why) in [((2, weight, 3), "at most 2 Luau files"), ((3, weight - 1, 3), "weigh at most"), ((3, weight, 2), "more than 2 files and folders")] {
        let said = Bundle::read_small(&dir, small.0, small.1, small.2).err().expect("over a cap");
        assert!(said.contains(why), "{said}");
        assert_eq!(Some(said), pin_small(&dir, small.0, small.1, small.2).err(), "the words are `pin`'s");
    }
}
