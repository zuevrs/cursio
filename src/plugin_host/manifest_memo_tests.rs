//! What the host keeps of a plugin's manifest between its looks (`manifest_memo`): a file that was left alone is not read, digested or parsed again; one that was written again is what it holds now, whatever
//! its size and its time of writing say; what does not read is kept as what it is; and what is kept is bounded. The looks are made at a moment of the test's own (`discover_one_by`), so that a file that was
//! written a moment ago counts as left alone, and reads and parses are counted, never timed.

use super::*;
use crate::testkit::scratch::Scratch;
use std::time::Duration;

/// The text of a manifest whose description is `words`.
fn manifest(id: &str, words: &str) -> String {
    format!("id = \"{id}\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"{words}\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n")
}

/// A folder of the test's own, with `text` as its `plugin.toml`.
fn plugin(name: &str, text: &str) -> Scratch {
    let dir = Scratch::new(name);
    dir.create();
    std::fs::write(dir.join("plugin.toml"), text).unwrap();
    dir
}

/// A moment far enough on for every file of a test to have been left alone.
fn later() -> SystemTime {
    SystemTime::now() + Duration::from_secs(3600)
}

fn look(dir: &Path, now: SystemTime) -> DiscoveredPlugin {
    discover_one_by("demo", dir, now, run_files::Stamp::of)
}

fn description(found: &DiscoveredPlugin) -> String {
    found.manifest.as_ref().expect("the manifest reads").description.clone()
}

/// Writes `text` to the manifest with its size the same as before and its time of writing put back to `written`: what nothing but the time of change and the digest can tell from the file as it was.
fn write_putting_the_time_back(path: &Path, text: &str, written: SystemTime) {
    // The pause is the time that the time of change needs to be another one on a file system that counts it coarsely.
    std::thread::sleep(Duration::from_millis(30));
    std::fs::write(path, text).unwrap();
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(written).unwrap();
}

/// The fault as it was measured: the host looks at every plugin every two seconds, and the manifest of the scenes that the app carries is 344 KB, which was read, digested and parsed again at each look of a file
/// that had not moved. Six looks at a file that was left alone read it once and parse it once. That is what a system that names its files does (a Unix); on Windows the stamp stands for nothing, so every look reads the
/// file and only the parse is kept, which `where_the_system_names_no_file_each_look_reads_and_only_another_digest_is_parsed` pins.
#[cfg(unix)]
#[test]
fn a_manifest_that_was_left_alone_is_read_and_parsed_once_however_often_it_is_looked_at() {
    let dir = plugin("manifest-memo-still", &manifest("demo", "words"));
    let now = later();
    let (reads, parses) = (manifest_memo::reads(), manifest_memo::parses());
    let first = look(&dir, now);
    assert_eq!(description(&first), "words");
    assert_eq!(first.manifest_sha256, Some(crate::sha256::hex(&std::fs::read(dir.join("plugin.toml")).unwrap())), "the digest is the file's own, as an approval pins it");
    for _ in 0..5 {
        assert_eq!(look(&dir, now), first, "a look at a file that has not moved says what the first said");
    }
    assert_eq!(manifest_memo::reads() - reads, 1, "six looks of a file that was left alone read it once");
    assert_eq!(manifest_memo::parses() - parses, 1, "six looks of a file that was left alone parse it once");
}

/// A file that was written a moment ago says nothing of the next write that comes in the same tick, so it is never taken for what it was (`Stamp::at_rest`), and a parse that was made of the same text is still used.
#[test]
fn a_manifest_that_was_written_a_moment_ago_is_read_at_each_look_and_parsed_once() {
    let dir = plugin("manifest-memo-racy", &manifest("demo", "words"));
    let moment = std::fs::metadata(dir.join("plugin.toml")).unwrap().modified().unwrap();
    let (reads, parses) = (manifest_memo::reads(), manifest_memo::parses());
    let first = look(&dir, moment);
    assert_eq!(look(&dir, moment), first);
    assert_eq!(look(&dir, moment + Duration::from_secs(1)), first);
    assert_eq!(manifest_memo::reads() - reads, 3, "what was written in the last two seconds is read each time");
    assert_eq!(manifest_memo::parses() - parses, 1, "and the same words are parsed once");
}

/// A manifest that was saved again with the same words (an editor, a `touch`, a checkout that wrote the same file) moves the stamp, so it is read and digested; the digest says that nothing changed and nothing is
/// parsed. Other words are parsed.
#[test]
fn a_manifest_saved_again_with_the_same_words_is_read_and_not_parsed_again_and_other_words_are() {
    let dir = plugin("manifest-memo-same", &manifest("demo", "words"));
    let path = dir.join("plugin.toml");
    let now = later();
    let (reads, parses) = (manifest_memo::reads(), manifest_memo::parses());
    let first = look(&dir, now);
    std::thread::sleep(Duration::from_millis(30));
    std::fs::write(&path, manifest("demo", "words")).unwrap();
    assert_eq!(look(&dir, now), first, "the same words are the same plugin");
    assert_eq!(manifest_memo::reads() - reads, 2, "a file that was written again is read");
    assert_eq!(manifest_memo::parses() - parses, 1, "and it is not parsed, as its digest is the one that was kept");
    std::thread::sleep(Duration::from_millis(30));
    std::fs::write(&path, manifest("demo", "other words")).unwrap();
    let second = look(&dir, now);
    assert_eq!(description(&second), "other words");
    assert_ne!(second.manifest_sha256, first.manifest_sha256);
    assert_eq!(manifest_memo::parses() - parses, 2, "other words are parsed");
}

/// The write that a stamp of the size and the time of writing alone would miss (`run_files` has the same test for the program): the same size, the time of writing put back. The time of change, which nobody can
/// set, tells it, and the digest says what it holds.
#[cfg(unix)]
#[test]
fn a_manifest_written_again_with_its_size_and_time_of_writing_put_back_is_what_it_holds_now() {
    let dir = plugin("manifest-memo-put-back", &manifest("demo", "first words"));
    let path = dir.join("plugin.toml");
    let written = std::fs::metadata(&path).unwrap().modified().unwrap();
    let now = later();
    let first = look(&dir, now);
    assert_eq!(look(&dir, now), first);
    write_putting_the_time_back(&path, &manifest("demo", "other words"), written);
    let second = look(&dir, now);
    assert_eq!(description(&second), "other words", "a manifest that was written again is not what it was, whatever its time of writing says");
    assert_ne!(second.manifest_sha256, first.manifest_sha256);
}

/// Where the system names no file (Windows: no device, no inode, and a time of change that is the time of writing, which can be put back) the stamp stands for nothing: every look reads the file, so a file that
/// was written again with its size and its time of writing put back is what it holds now, and only a digest that moved is parsed.
#[test]
fn where_the_system_names_no_file_each_look_reads_and_only_another_digest_is_parsed() {
    let dir = plugin("manifest-memo-unnamed", &manifest("demo", "first words"));
    let path = dir.join("plugin.toml");
    let written = std::fs::metadata(&path).unwrap().modified().unwrap();
    let now = later();
    let at = |dir: &Path| discover_one_by("demo", dir, now, run_files::Stamp::windows_tells);
    let (reads, parses) = (manifest_memo::reads(), manifest_memo::parses());
    let first = at(&dir);
    assert_eq!(at(&dir), first);
    assert_eq!(manifest_memo::reads() - reads, 2, "where no file is named every look reads");
    assert_eq!(manifest_memo::parses() - parses, 1, "and the same digest is parsed once");
    write_putting_the_time_back(&path, &manifest("demo", "other words"), written);
    let second = at(&dir);
    assert_eq!(description(&second), "other words", "a file that was written again with its time of writing put back is what it holds now");
    assert_eq!(manifest_memo::parses() - parses, 2);
}

/// A manifest that does not read (cut, empty, a key of the wrong type) is kept as what it is: its words are the same at each look and it is parsed once, not at every look of every two seconds.
#[test]
fn a_manifest_that_does_not_read_says_the_same_at_each_look_and_is_parsed_once() {
    for (name, text) in [("cut", "id = \"demo\"\nname = \"De"), ("empty", ""), ("wrong-type", "id = 5\nname = \"Demo\"\n")] {
        let dir = plugin(&format!("manifest-memo-bad-{name}"), text);
        let now = later();
        let parses = manifest_memo::parses();
        let first = look(&dir, now);
        assert!(first.manifest.is_err(), "{name}: {first:?}");
        for _ in 0..3 {
            assert_eq!(look(&dir, now), first, "{name}");
        }
        assert_eq!(manifest_memo::parses() - parses, 1, "{name}: a manifest that does not read is parsed once");
    }
}

/// What was parsed is the parse of a text for the folder's name: the same manifest looked at as another folder's is that folder's (its id does not match), and a manifest that is gone is gone, not what it was.
#[test]
fn what_was_kept_is_for_the_folder_it_was_parsed_for_and_a_manifest_that_is_gone_is_not_served() {
    let dir = plugin("manifest-memo-names", &manifest("demo", "words"));
    let now = later();
    assert!(look(&dir, now).manifest.is_ok());
    let other = discover_one_by("other", &dir, now, run_files::Stamp::of);
    let why = other.manifest.as_ref().expect_err("the id of the manifest is not the folder's");
    assert!(why.contains("does not match folder name `other`"), "{why}");
    assert!(look(&dir, now).manifest.is_ok(), "and the folder that it fits is still served");
    std::fs::remove_file(dir.join("plugin.toml")).unwrap();
    let gone = look(&dir, now);
    let why = gone.manifest.as_ref().expect_err("a manifest that was taken away is not served from what was kept");
    assert!(why.contains("cannot read plugin.toml"), "{why}");
    assert_eq!(gone.manifest_sha256, None);
}

/// What is kept is bounded in how many manifests and in the bytes of their text, so that a person who tries plugins one after another, or a plugin that makes folders, cannot make the host hold them all.
#[test]
fn what_is_kept_of_manifests_is_bounded_in_number_and_in_bytes() {
    let now = later();
    let many: Vec<Scratch> = (0..manifest_memo::KEPT_AT_MOST + 8).map(|n| plugin(&format!("manifest-memo-many-{n}"), &manifest("demo", &format!("words {n}")))).collect();
    for dir in &many {
        let _ = look(dir, now);
    }
    let (count, _) = manifest_memo::held();
    assert!(count <= manifest_memo::KEPT_AT_MOST, "{count} manifests are kept");
    // The biggest manifests that may be, more of them than the bytes allow.
    let comment = format!("# {}\n", "x".repeat(98));
    let text = format!("{}{}", manifest("demo", "big"), comment.repeat((MAX_MANIFEST_BYTES - 500) / comment.len()));
    assert!(text.len() < MAX_MANIFEST_BYTES);
    let big: Vec<Scratch> = (0..manifest_memo::KEPT_BYTES / text.len() + 3).map(|n| plugin(&format!("manifest-memo-big-{n}"), &text)).collect();
    for dir in &big {
        assert!(look(dir, now).manifest.is_ok());
    }
    let (_, bytes) = manifest_memo::held();
    assert!(bytes <= manifest_memo::KEPT_BYTES, "{bytes} bytes of text are kept");
}

/// Only a file is read as a manifest. A device has no size that the cap on a manifest could stop (the size of `/dev/zero` is nothing) and is read for as long as it gives, which for that one is for ever, and
/// a pipe is waited for until somebody writes to it; a folder of work that is a link to a repository that somebody else made can hold a link of the kind at the place of `plugin.toml`. A device that ends at
/// once is the one that a test can try: what it gives is not what is asked, it is not read at all.
#[cfg(unix)]
#[test]
fn a_manifest_that_is_not_a_file_is_not_read_whatever_it_would_give() {
    let device = Scratch::new("manifest-memo-device");
    device.create();
    std::os::unix::fs::symlink("/dev/null", device.join("plugin.toml")).unwrap();
    let folder = Scratch::new("manifest-memo-folder");
    folder.create();
    std::fs::create_dir(folder.join("plugin.toml")).unwrap();
    for (name, dir) in [("a link to a device", &device), ("a folder", &folder)] {
        let reads = manifest_memo::reads();
        let found = look(dir, later());
        assert_eq!(found.manifest.as_ref().expect_err("what is no file is no manifest"), "line 1: cannot read plugin.toml (it is not a file)", "{name}");
        assert_eq!((found.manifest_sha256, found.run_sha256), (None, None), "{name}");
        assert_eq!(manifest_memo::reads() - reads, 0, "{name}: it was read, and a device that does not end is read until the memory does");
    }
}
