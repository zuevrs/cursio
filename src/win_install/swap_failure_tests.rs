//! The swap of a build, met by a file that another program holds, and cut off on the way: a pointer that cannot be written, an old build with a file in use, a swap that stopped between its two pointers
//! or after them. Nothing is started and nothing is installed here. The folders are the test's own, a file that a program holds is held by the test itself (`share_mode`: it may be read and not replaced,
//! renamed or taken away, which is what a program that runs from a file, or a scan of it, does to it), and a cut is the folder as the cut leaves it. Only Windows refuses a held file so.

#![cfg(windows)]

use super::beside::switch;
use super::{Applied, CURRENT, EXE, Install, PREVIOUS, STAGE, STAMP, STUB, keep, pointer_text};
use crate::testkit::scratch::fresh;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

/// The folder of an install with these builds, the oldest first: each has a program that says which it is, a licence file, and a stamp that is a second newer than the one before it (a disk and a clock
/// would not tell them apart). `current` and `previous` are what the pointers name, none where none is given, and the small program stands beside them.
pub(super) fn computer(root: &Path, builds: &[&str], current: Option<&str>, previous: Option<&str>) -> Install {
    for (at, build) in builds.iter().enumerate() {
        arrives(root, build);
        keep(&root.join(build)).unwrap();
        let stamp = std::fs::OpenOptions::new().write(true).open(root.join(build).join(STAMP)).unwrap();
        stamp.set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000 + at as u64)).unwrap();
    }
    for (pointer, build) in [(CURRENT, current), (PREVIOUS, previous)] {
        if let Some(build) = build {
            std::fs::write(root.join(pointer), pointer_text(build).unwrap()).unwrap();
        }
    }
    std::fs::write(root.join(STUB), b"small program").unwrap();
    Install::at(root)
}

/// A build that came beside the others, as `put_beside` leaves it before a swap writes its stamp: a program that says which it is, and a licence file.
pub(super) fn arrives(root: &Path, build: &str) {
    let folder = root.join(build);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(EXE), format!("program {build}")).unwrap();
    std::fs::write(folder.join("LICENSE"), format!("licence {build}")).unwrap();
}

/// A file that another program has open: it may be read, and not be written, replaced, renamed or taken away, as a program that runs from it or a scan of it leaves it. It is let go when this is dropped.
pub(super) fn held(path: &Path) -> std::fs::File {
    std::fs::OpenOptions::new().read(true).share_mode(1).open(path).unwrap()
}

/// What a file holds, or none where it is not there.
pub(super) fn raw(path: &Path) -> Option<Vec<u8>> {
    std::fs::read(path).ok()
}

/// What is in a folder, by name, in order.
pub(super) fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    names.sort();
    names
}

/// The two pointers as the install reads them: the build that starts, and the build that going back goes to.
pub(super) fn both(install: &Install) -> (Option<String>, Option<String>) {
    (install.current(), install.previous())
}

pub(super) fn named(current: &str, previous: &str) -> (Option<String>, Option<String>) {
    (Some(current.to_string()), Some(previous.to_string()))
}

/// The two pointers as the bytes that are on the disk, and what the root holds: what a swap that did not happen must leave as it was.
pub(super) fn on_disk(install: &Install) -> (Option<Vec<u8>>, Option<Vec<u8>>, Vec<String>) {
    let root = install.root();
    (raw(&root.join(CURRENT)), raw(&root.join(PREVIOUS)), names(root))
}

pub(super) fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_pointer_that_another_program_holds_stops_the_swap_and_leaves_the_way_back_as_it_was() {
    let world = fresh("win-swap-held-current");
    let root = world.join("Programs").join("Cursio");
    let install = computer(&root, &["v1", "v2", "v3"], Some("v2"), Some("v1"));
    let before = on_disk(&install);

    let hold = held(&root.join(CURRENT));
    let said = switch(&install, "v3").unwrap_err();
    assert!(said.contains("another program holds it"), "the words say what stops it: {said}");
    assert_eq!(both(&install), named("v2", "v1"), "the next start is the build that ran, and the way back is the one that there was: no way back is written for a change that did not happen");
    assert_eq!(on_disk(&install), before, "not a byte of either pointer is changed, and no piece of a write is left in the root");
    drop(hold);

    // The press that comes again, once the program has let go, makes the swap whole.
    switch(&install, "v3").unwrap();
    assert_eq!(both(&install), named("v3", "v2"));
}

#[test]
fn the_first_swap_that_cannot_write_the_pointer_writes_no_way_back_either() {
    let world = fresh("win-swap-held-first");
    let root = world.join("Programs").join("Cursio");
    let install = computer(&root, &["v1", "v2"], Some("v1"), None);

    let hold = held(&root.join(CURRENT));
    assert!(switch(&install, "v2").is_err());
    assert!(!root.join(PREVIOUS).exists(), "there was no way back, and none is made for a change that did not happen");
    assert_eq!(both(&install), (Some("v1".to_string()), None));
    drop(hold);

    switch(&install, "v2").unwrap();
    assert_eq!(both(&install), named("v2", "v1"));
}

#[test]
fn a_swap_that_was_cut_between_its_pointers_keeps_the_way_back_through_a_try_that_a_held_pointer_stops() {
    let world = fresh("win-swap-held-after-cut");
    let root = world.join("Programs").join("Cursio");
    // What a swap from v2 to v3 leaves when it is cut after `previous` and before `current`: both name v2, and v1, which was the way back, is on the second line.
    let install = computer(&root, &["v1", "v2", "v3"], Some("v2"), None);
    std::fs::write(root.join(PREVIOUS), "v2\r\nv1\r\n").unwrap();
    let before = on_disk(&install);
    assert_eq!(both(&install), named("v2", "v1"), "the cut took no way back away");

    let hold = held(&root.join(CURRENT));
    assert!(switch(&install, "v3").is_err());
    assert_eq!(both(&install), named("v2", "v1"), "a try that fails after the cut leaves the way back that the cut kept");
    assert_eq!(on_disk(&install), before, "not a byte of either pointer is changed");
    drop(hold);

    // The press that comes again, once the program has let go, makes the swap whole.
    switch(&install, "v3").unwrap();
    assert_eq!(both(&install), named("v3", "v2"));
}

#[test]
fn a_swap_that_was_cut_between_its_pointers_or_after_them_is_made_whole_by_the_press_that_comes_again() {
    let world = fresh("win-swap-cut");

    // Cut between the two: `previous` is written and names the build that ran, `current` is not written. The build that ran is what starts, and the press that comes again goes through.
    let between = computer(&world.join("between"), &["v1", "v2", "v3"], Some("v2"), Some("v2"));
    assert_eq!(both(&between), named("v2", "v2"));
    switch(&between, "v3").unwrap();
    assert_eq!(both(&between), named("v3", "v2"));

    // Cut after the two, before the new build was started: the press that comes again changes nothing, and the way back stays the build that ran (the build that never ran is not made the way back
    // of itself), however often it comes.
    let after = computer(&world.join("after"), &["v1", "v2", "v3"], Some("v3"), Some("v2"));
    let made = on_disk(&after);
    for _ in 0..2 {
        assert_eq!(switch(&after, "v3"), Ok(Applied::default()));
        assert_eq!(on_disk(&after), made);
    }
    assert_eq!(both(&after), named("v3", "v2"));
}

#[test]
fn an_old_build_with_a_file_in_use_is_kept_whole_and_goes_at_the_update_after_the_file_is_free() {
    let world = fresh("win-swap-held-old-build");
    let root = world.join("Programs").join("Cursio");
    let install = computer(&root, &["v1", "v2", "v3", "v4", "v5"], Some("v4"), Some("v3"));
    // What an earlier take-away that was cut left: the moved folder of v1, with a file in it.
    let left = root.join(format!("{STAGE}gone-v1"));
    std::fs::create_dir_all(&left).unwrap();
    std::fs::write(left.join("LICENSE"), b"left by a cut").unwrap();

    // The program of v2 is in use (a program runs from it), and a licence file of v1 is open in a viewer. Both builds are beyond the newest three, so the swap to v5 would take both away.
    let program = held(&root.join("v2").join(EXE));
    let licence = held(&root.join("v1").join("LICENSE"));
    let applied = switch(&install, "v5").unwrap();
    assert_eq!(applied, Applied { removed: Vec::new(), kept_in_use: strings(&["v2", "v1"]) }, "neither could be taken away, and neither is said to be gone");
    assert_eq!(both(&install), named("v5", "v4"), "the swap itself is made");
    assert_eq!(install.versions(), strings(&["v5", "v4", "v3", "v2", "v1"]), "each build that stays has its program: none is half taken away");
    assert_eq!(std::fs::read(root.join("v1").join("LICENSE")).unwrap(), b"licence v1");
    assert_eq!(std::fs::read(root.join("v2").join(EXE)).unwrap(), b"program v2");
    drop((program, licence));

    // The next update finds both free, and takes both, with the one that has fallen beyond the newest three since. Nothing of them is left, and nothing of the cut either.
    arrives(&root, "v6");
    let applied = switch(&install, "v6").unwrap();
    assert_eq!(applied, Applied { removed: strings(&["v3", "v2", "v1"]), kept_in_use: Vec::new() });
    assert_eq!(names(&root), strings(&["current", "cursio-launch.exe", "previous", "v4", "v5", "v6"]));
    assert_eq!(both(&install), named("v6", "v5"));
}

#[test]
fn builds_that_a_cut_left_beyond_the_newest_three_go_at_the_next_update() {
    let world = fresh("win-swap-cut-before-take-away");
    let root = world.join("Programs").join("Cursio");
    // The swap to v5 made both pointers whole and was cut before it took anything away: five builds stand.
    let install = computer(&root, &["v1", "v2", "v3", "v4", "v5"], Some("v5"), Some("v4"));
    assert_eq!(install.versions().len(), 5);

    arrives(&root, "v6");
    let applied = switch(&install, "v6").unwrap();
    assert_eq!(applied, Applied { removed: strings(&["v3", "v2", "v1"]), kept_in_use: Vec::new() });
    assert_eq!(install.versions(), strings(&["v6", "v5", "v4"]));
    assert_eq!(both(&install), named("v6", "v5"));
}
