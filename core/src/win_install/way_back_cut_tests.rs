//! The way back of an install that was cut between the two writes of a switch (`previous` first, the pointer after it): `previous` then names the build that is current, and the build that it named until
//! then is on its second line (`way_back_text`). What `Install::previous` reads there and where it does not, what a switch that is made or tried again writes, and a switch whose pointer cannot be
//! written. The folders are the test's own, a program is bytes and nothing is started; a cut is the folder as it leaves it, and a pointer that cannot be written is a folder at its place.

use super::{CURRENT, EXE, Install, PREVIOUS, read_older, read_pointer, way_back_text};
use crate::testkit::scratch::Scratch;

/// An install with these builds (each has its program) and the two pointers as the texts that are given, as a disk holds them after a cut.
struct Kept {
    _dir: Scratch,
    install: Install,
}

fn kept(name: &str, builds: &[&str], current: &str, previous: Option<&str>) -> Kept {
    let dir = Scratch::new(name);
    dir.create();
    let root = dir.path().join("Cursio");
    for build in builds {
        std::fs::create_dir_all(root.join(build)).unwrap();
        std::fs::write(root.join(build).join(EXE), format!("program {build}")).unwrap();
    }
    std::fs::write(root.join(CURRENT), current).unwrap();
    if let Some(previous) = previous {
        std::fs::write(root.join(PREVIOUS), previous).unwrap();
    }
    Kept { install: Install::at(&root), _dir: dir }
}

/// What a pointer holds, or none where it is not there.
fn bytes(one: &Kept, pointer: &str) -> Option<Vec<u8>> {
    std::fs::read(one.install.root().join(pointer)).ok()
}

/// The two pointers as the install reads them: the build that starts, and the build that going back goes to.
fn both(one: &Kept) -> (Option<String>, Option<String>) {
    (one.install.current(), one.install.previous())
}

fn named(current: &str, previous: &str) -> (Option<String>, Option<String>) {
    (Some(current.to_string()), Some(previous.to_string()))
}

#[test]
fn the_text_of_a_way_back_names_the_build_on_its_first_line_and_the_one_it_kept_on_its_second() {
    let text = way_back_text("v2", Some("v1")).unwrap();
    assert_eq!(text, "v2\r\nv1\r\n");
    assert_eq!((read_pointer(text.as_bytes()).as_deref(), read_older(text.as_bytes()).as_deref()), (Some("v2"), Some("v1")), "the first line is what every reader of a pointer reads");
    // The same build, none before it and a name that cannot be a folder's make no second line; a build that cannot be a folder's name makes no text.
    for older in [Some("v2"), None, Some("CON")] {
        assert_eq!(way_back_text("v2", older).as_deref(), Some("v2\r\n"), "{older:?}");
    }
    assert_eq!(way_back_text("CON", Some("v1")), None);
}

#[test]
fn only_a_second_line_that_names_a_build_is_read_and_none_is_found_by_skipping_a_line() {
    for text in ["v2\r\n", "v2", "v2\r\n\r\nv1\r\n", "v2\r\n..\\v1\r\n", "v2\r\nCON\r\n", "v2\r\nv 1\r\n", ""] {
        assert_eq!(read_older(text.as_bytes()), None, "{text:?}");
    }
    assert_eq!(read_older(b"\xEF\xBB\xBFv2\nv1\n").as_deref(), Some("v1"), "past the mark of a text saved as UTF-8, with the line end of a Unix");
    assert_eq!(read_older(b"v2\r\n  v1 \r\n").as_deref(), Some("v1"), "with spaces around it");
    assert_eq!(read_older(b"v2\r\nv1\0\r\n"), None, "a zero is in no name");
    assert_eq!(read_pointer(b"v2\r\nCON\r\n").as_deref(), Some("v2"), "a second line that is no build changes nothing of the first");
}

#[test]
fn a_cut_between_the_two_writes_leaves_the_build_before_as_the_way_back_across_a_restart() {
    // What a switch from v2 to v3 leaves when it is cut after `previous` and before `current`: both name v2, and v1, which was the way back, is on the second line.
    let cut = kept("win-cut-reads", &["v1", "v2", "v3"], "v2\r\n", Some("v2\r\nv1\r\n"));
    assert_eq!(both(&cut), named("v2", "v1"), "the way back that was kept is the way back after the cut");
    assert_eq!(cut.install.there().previous.as_deref(), Some("cursio-v1"), "the planner and the card read the same way back");
    // A start that comes later reads the disk again, and finds the same.
    assert_eq!(Install::at(cut.install.root()).previous().as_deref(), Some("v1"));
}

#[test]
fn the_first_write_of_a_switch_leaves_the_way_back_to_a_kill_a_restart_and_a_try_that_is_killed_again_and_the_try_that_follows_ends_whole() {
    let one = kept("win-cut-first-write", &["v1", "v2", "v3"], "v2\r\n", Some("v1\r\n"));
    // The real first write of the switch from v2 to v3 and a kill before the pointer is written (the second write): both name v2, and v1 is on the second line.
    let _was = one.install.keep_way_back("v2").unwrap();
    assert_eq!((bytes(&one, CURRENT), bytes(&one, PREVIOUS)), (Some(b"v2\r\n".to_vec()), Some(b"v2\r\nv1\r\n".to_vec())));
    assert_eq!(both(&one), named("v2", "v1"), "the way back survives the kill, and a start that comes later finds it");
    // The try that comes again is killed at the same place: it finds the way back on the second line and writes the same two lines, not v2 over its own second line.
    let _was = one.install.keep_way_back("v2").unwrap();
    assert_eq!(bytes(&one, PREVIOUS), Some(b"v2\r\nv1\r\n".to_vec()));
    assert_eq!(both(&one), named("v2", "v1"));
    // The try that is not killed makes the switch whole: the pointer moves, and the build that was current is the way back, on one line.
    let plan = one.install.plan("v3").unwrap();
    one.install.apply(&plan).unwrap();
    assert_eq!((bytes(&one, CURRENT), bytes(&one, PREVIOUS)), (Some(b"v3\r\n".to_vec()), Some(b"v2\r\n".to_vec())));
    assert_eq!(both(&one), named("v3", "v2"));
}

#[test]
fn the_second_line_is_read_only_where_the_first_is_the_build_that_is_current_and_names_a_build_that_is_there() {
    // One step back, as always: the build that `previous` names. A second line beside a first that is not the current build is not a second way back.
    let whole = kept("win-cut-whole", &["v1", "v2", "v3"], "v3\r\n", Some("v2\r\nv1\r\n"));
    assert_eq!(both(&whole), named("v3", "v2"));
    // Where the first line is the build that is current, a second that names this build again, no build, or a build that has no program is no way back: what is read is the first line, as before.
    for (name, previous) in [("none", "v2\r\n"), ("same", "v2\r\nv2\r\n"), ("gone", "v2\r\nv9\r\n"), ("path", "v2\r\n..\\v1\r\n"), ("blank", "v2\r\n\r\nv1\r\n")] {
        let cut = kept(&format!("win-cut-{name}"), &["v1", "v2"], "v2\r\n", Some(previous));
        assert_eq!(both(&cut), named("v2", "v2"), "{name}: no way back is made up");
    }
    // An old build of Cursio, which reads only the first line, finds the same pointer as the one that wrote it.
    let cut = kept("win-cut-old-reader", &["v1", "v2"], "v2\r\n", Some("v2\r\nv1\r\n"));
    assert_eq!(read_pointer(&bytes(&cut, PREVIOUS).unwrap()).as_deref(), Some("v2"));
}

#[test]
fn a_switch_that_is_made_leaves_one_line_in_each_pointer_whether_or_not_a_cut_came_before() {
    for (name, previous) in [("whole", "v1\r\n"), ("cut", "v2\r\nv1\r\n")] {
        let one = kept(&format!("win-cut-made-{name}"), &["v1", "v2", "v3"], "v2\r\n", Some(previous));
        let plan = one.install.plan("v3").unwrap();
        assert_eq!(plan.previous.as_deref(), Some("cursio-v2"), "{name}: what is current is what going back goes to");
        one.install.apply(&plan).unwrap();
        assert_eq!((bytes(&one, CURRENT), bytes(&one, PREVIOUS)), (Some(b"v3\r\n".to_vec()), Some(b"v2\r\n".to_vec())), "{name}: the second line has done its work");
        assert_eq!(both(&one), named("v3", "v2"), "{name}");
        assert!(one.install.versions().contains(&"v1".to_string()), "{name}: the build that was the way back is kept");
    }
}

#[test]
fn a_switch_that_cannot_write_the_pointer_leaves_both_pointers_as_the_cut_left_them_and_one_that_comes_again_ends_whole() {
    let cut = kept("win-cut-refused", &["v1", "v2", "v3"], "v2\r\n", Some("v2\r\nv1\r\n"));
    let plan = cut.install.plan("v3").unwrap();
    let before = bytes(&cut, PREVIOUS);
    // A folder where the pointer should be: the write is refused (`atomic_file::write`), after the one of `previous`, which is put back as it was.
    let pointer = cut.install.root().join(CURRENT);
    std::fs::remove_file(&pointer).unwrap();
    std::fs::create_dir(&pointer).unwrap();
    assert!(cut.install.apply(&plan).is_err());
    assert_eq!(bytes(&cut, PREVIOUS), before, "the way back that the cut kept is not taken away by a try that fails");
    // The pointer is let be again: the way back is the one that the cut kept, and the try that comes again makes the switch whole.
    std::fs::remove_dir(&pointer).unwrap();
    std::fs::write(&pointer, "v2\r\n").unwrap();
    assert_eq!(both(&cut), named("v2", "v1"));
    cut.install.apply(&plan).unwrap();
    assert_eq!(both(&cut), named("v3", "v2"));
    assert_eq!(bytes(&cut, PREVIOUS), Some(b"v2\r\n".to_vec()));
}
