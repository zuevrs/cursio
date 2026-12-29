//! A link that an account may not make is stood in for (`link_or_stand_in`): a junction for a folder, a copy for a file. The refusal is made up here (it is the one that Windows gives an
//! account that has no Developer Mode and is no administrator), so that every system, and an account that may make links, tells what is done with it.

use super::*;
use crate::testkit::scratch::Scratch;
use std::cell::RefCell;

/// `symlink` as an account that has no right to make one is told it.
fn no_right(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::PermissionDenied, NEEDS_PRIVILEGE))
}

/// A junction maker that writes down what it was asked for and makes a folder in its place, so that what stands there can be looked at on any system.
#[derive(Default)]
struct Junctions(RefCell<Vec<(PathBuf, PathBuf)>>);

impl Junctions {
    fn make(&self, original: &Path, link: &Path) -> io::Result<()> {
        self.0.borrow_mut().push((original.to_path_buf(), link.to_path_buf()));
        std::fs::create_dir(link)
    }

    fn asked(&self) -> Vec<(PathBuf, PathBuf)> {
        self.0.borrow().clone()
    }
}

fn place(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let root = canonical(scratch.create()).expect("the folder of the test");
    (scratch, root)
}

#[test]
fn a_link_to_a_folder_that_the_account_may_not_make_is_a_junction_to_the_folder() {
    let (_scratch, root) = place("os-fs-stand-in-folder");
    std::fs::create_dir(root.join("shared")).unwrap();
    let junctions = Junctions::default();

    let how = stand_in_with(Path::new("shared"), &root.join("link"), &root, None, &no_right, &|from, link| junctions.make(from, link));

    assert_eq!(how.expect("a junction asks for no right"), Linked::Junction);
    assert_eq!(
        junctions.asked(),
        [(canonical(root.join("shared")).unwrap(), root.join("link"))],
        "it leads to the whole place of the folder that the link led to, read from the folder that the link is read from"
    );
    // Where the link is read from is not where the link is made: a link that is copied leads where the original led.
    let (_other, elsewhere) = place("os-fs-stand-in-folder-elsewhere");
    let junctions = Junctions::default();
    let how = stand_in_with(Path::new("shared"), &elsewhere.join("link"), &root, None, &no_right, &|from, link| junctions.make(from, link));
    assert_eq!(how.unwrap(), Linked::Junction);
    assert_eq!(junctions.asked(), [(canonical(root.join("shared")).unwrap(), elsewhere.join("link"))]);
}

#[test]
fn a_link_to_a_file_that_the_account_may_not_make_is_a_copy_of_the_file() {
    let (_scratch, root) = place("os-fs-stand-in-file");
    std::fs::write(root.join("notes.txt"), "the notes").unwrap();
    let junctions = Junctions::default();

    let how = stand_in_with(Path::new("notes.txt"), &root.join("link.txt"), &root, None, &no_right, &|from, link| junctions.make(from, link));

    assert_eq!(how.expect("a copy asks for no right"), Linked::Copy);
    assert!(junctions.asked().is_empty(), "a junction leads to a folder only");
    assert!(std::fs::symlink_metadata(root.join("link.txt")).unwrap().is_file(), "what stands there is a file, and no link");
    assert_eq!(std::fs::read_to_string(root.join("link.txt")).unwrap(), "the notes");
    assert_eq!(std::fs::read_to_string(root.join("notes.txt")).unwrap(), "the notes", "and the file that it was made from is as it was");
}

#[test]
fn a_link_that_leads_nowhere_is_told_as_it_was_and_nothing_is_made() {
    let (_scratch, root) = place("os-fs-stand-in-nowhere");
    let junctions = Junctions::default();

    let how = stand_in_with(Path::new("not-there"), &root.join("link"), &root, None, &no_right, &|from, link| junctions.make(from, link));

    let refused = how.expect_err("there is nothing to stand in with");
    assert_eq!(refused.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(crate::io_words::why(&refused), NEEDS_PRIVILEGE, "it says what the person can do about it");
    assert!(junctions.asked().is_empty());
    assert!(std::fs::symlink_metadata(root.join("link")).is_err(), "nothing is left where the link was to be");
}

#[test]
fn a_junction_that_cannot_be_made_is_told_with_the_refusal_that_says_what_to_do_and_leaves_nothing() {
    let (_scratch, root) = place("os-fs-stand-in-junction-fails");
    std::fs::create_dir(root.join("shared")).unwrap();

    let how = stand_in_with(Path::new("shared"), &root.join("link"), &root, None, &no_right, &|_, _| Err(io::Error::other("cmd said no")));

    let told = crate::io_words::why(&how.expect_err("the junction was refused too"));
    assert!(told.starts_with(NEEDS_PRIVILEGE), "the refusal that says what to do comes first: {told}");
    assert!(told.contains("cmd said no"), "and the refusal of what stood in for it is not lost: {told}");
    assert!(std::fs::symlink_metadata(root.join("link")).is_err());
}

#[test]
fn a_refusal_that_is_not_for_want_of_the_right_is_not_stood_in_for() {
    let (_scratch, root) = place("os-fs-stand-in-other-refusal");
    std::fs::write(root.join("notes.txt"), "the notes").unwrap();
    let junctions = Junctions::default();

    for refusal in [io::ErrorKind::AlreadyExists, io::ErrorKind::PermissionDenied, io::ErrorKind::NotFound] {
        let how = stand_in_with(Path::new("notes.txt"), &root.join("link.txt"), &root, None, &|_, _| Err(io::Error::new(refusal, "the folder said so")), &|from, link| {
            junctions.make(from, link)
        });
        assert_eq!(how.expect_err("the same refusal").kind(), refusal);
    }
    assert!(std::fs::symlink_metadata(root.join("link.txt")).is_err(), "a copy would meet the same refusal, and is not made");
    assert!(junctions.asked().is_empty());
}

#[test]
fn a_link_that_can_be_made_is_the_link_and_nothing_stands_in_for_it() {
    let (_scratch, root) = place("os-fs-stand-in-link");
    std::fs::write(root.join("notes.txt"), "the notes").unwrap();
    let junctions = Junctions::default();
    let made = RefCell::new(Vec::new());

    let how = stand_in_with(
        Path::new("notes.txt"),
        &root.join("link.txt"),
        &root,
        None,
        &|original, link| {
            made.borrow_mut().push((original.to_path_buf(), link.to_path_buf()));
            Ok(())
        },
        &|from, link| junctions.make(from, link),
    );

    assert_eq!(how.unwrap(), Linked::Symbolic);
    assert_eq!(*made.borrow(), [(PathBuf::from("notes.txt"), root.join("link.txt"))], "the link is asked for as it was given");
    assert!(junctions.asked().is_empty());
}

#[test]
fn a_file_is_copied_only_from_where_the_caller_stays_and_never_from_a_place_that_is_far() {
    let (_scratch, root) = place("os-fs-stand-in-within");
    std::fs::create_dir_all(root.join("project")).unwrap();
    std::fs::write(root.join("project").join("inside.txt"), "inside").unwrap();
    std::fs::write(root.join("outside.txt"), "a file that is none of the project's").unwrap();
    let project = root.join("project");

    let outside = stand_in_with(Path::new("../outside.txt"), &project.join("a.txt"), &project, Some(&project), &no_right, &|_, _| Ok(()));
    assert_eq!(outside.expect_err("a file out of the project is not copied into it").kind(), io::ErrorKind::PermissionDenied);
    assert!(std::fs::symlink_metadata(project.join("a.txt")).is_err());

    let inside = stand_in_with(Path::new("inside.txt"), &project.join("b.txt"), &project, Some(&project), &no_right, &|_, _| Ok(()));
    assert_eq!(inside.unwrap(), Linked::Copy);
    assert_eq!(std::fs::read_to_string(project.join("b.txt")).unwrap(), "inside");

    // A share is never looked at: that would go to the network with the name of the person (`is_far`). The name is one that no disk of this computer has.
    let far = if cfg!(windows) { r"\\cursio-stand-in-test.invalid\share\file.txt" } else { "/cursio-stand-in-test/file.txt" };
    let far = stand_in_with(Path::new(far), &project.join("c.txt"), &project, None, &no_right, &|_, _| Ok(()));
    assert!(far.is_err() && std::fs::symlink_metadata(project.join("c.txt")).is_err());
}

#[test]
fn a_copy_is_never_written_over_a_file_that_is_there_and_leaves_no_half_of_a_file() {
    let (_scratch, root) = place("os-fs-copy-new");
    std::fs::write(root.join("one"), "one").unwrap();
    std::fs::write(root.join("two"), "two").unwrap();

    assert!(copy_new(&root.join("one"), &root.join("two")).is_err(), "the name is taken");
    assert_eq!(std::fs::read_to_string(root.join("two")).unwrap(), "two", "and what was there is as it was");

    copy_new(&root.join("one"), &root.join("three")).unwrap();
    assert_eq!(std::fs::read_to_string(root.join("three")).unwrap(), "one");
    assert!(copy_new(&root.join("none"), &root.join("four")).is_err());
    assert!(std::fs::symlink_metadata(root.join("four")).is_err(), "a file that cannot be read is no file that is made");
}

#[test]
fn a_copy_that_fails_once_its_name_is_taken_takes_the_name_away_again() {
    let (_scratch, root) = place("os-fs-copy-half");
    std::fs::create_dir(root.join("folder")).unwrap();

    // A Unix opens a folder for reading and fails at the first read, when the new file is there already; Windows cannot open it, and then no file was made at all. Either way none stands there.
    assert!(copy_new(&root.join("folder"), &root.join("half")).is_err(), "a folder is no file to copy");
    assert!(std::fs::symlink_metadata(root.join("half")).is_err(), "and what was made for the copy is taken away again");
}

#[cfg(unix)]
#[test]
fn a_copy_has_the_mode_of_the_file_it_is_made_from() {
    use std::os::unix::fs::PermissionsExt;
    let (_scratch, root) = place("os-fs-copy-mode");
    std::fs::write(root.join("run.sh"), "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(root.join("run.sh"), std::fs::Permissions::from_mode(0o751)).unwrap();

    copy_new(&root.join("run.sh"), &root.join("again.sh")).unwrap();

    let mode = std::fs::metadata(root.join("again.sh")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o751, "a program that is copied is still one that runs, and no more open than it was");
}

#[test]
fn a_link_that_climbs_out_of_its_folder_is_given_to_the_junction_as_the_whole_place_it_leads_to() {
    let (_scratch, root) = place("os-fs-stand-in-whole");
    std::fs::create_dir_all(root.join("shared")).unwrap();
    std::fs::create_dir_all(root.join("project")).unwrap();
    let junctions = Junctions::default();
    let link = root.join("project").join("link");

    // A symbolic link may lead by a relative way, and a junction is given the whole place: the `..` is not left in it.
    let how = stand_in_with(Path::new("../shared"), &link, &root.join("project"), None, &no_right, &|from, link| junctions.make(from, link));

    assert_eq!(how.unwrap(), Linked::Junction);
    assert_eq!(junctions.asked(), [(canonical(root.join("shared")).unwrap(), link)]);
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_to_another_link_is_stood_in_for_by_what_the_last_one_leads_to() {
    let (_scratch, root) = place("os-fs-stand-in-chain");
    std::fs::create_dir(root.join("shared")).unwrap();
    std::os::unix::fs::symlink(root.join("shared"), root.join("hop")).unwrap();
    let junctions = Junctions::default();

    let how = stand_in_with(Path::new("hop"), &root.join("link"), &root, None, &no_right, &|from, link| junctions.make(from, link));

    assert_eq!(how.expect("a link to a folder is a folder, by however many links it is reached"), Linked::Junction);
    assert_eq!(junctions.asked(), [(canonical(root.join("shared")).unwrap(), root.join("link"))]);
}

#[test]
fn a_link_that_is_read_and_made_again_elsewhere_is_a_link_or_what_this_account_can_make_and_leads_to_the_same_files() {
    // What a copy of a link does (a paste in the Files tree): it reads where the link leads, a junction as well as a symbolic link, and makes another that leads there, with the right that this account has.
    let (_scratch, root) = place("os-fs-stand-in-read-back");
    std::fs::create_dir(root.join("shared")).unwrap();
    std::fs::write(root.join("shared").join("inside.txt"), "inside").unwrap();
    std::fs::write(root.join("a.txt"), "a").unwrap();

    link_folder(&root.join("shared"), &root.join("first")).unwrap();
    let leads_to = std::fs::read_link(root.join("first")).unwrap();
    let how = link_or_stand_in(&leads_to, &root.join("second"), &root, None).expect("a link, or a junction where the account may not make one");
    assert!(matches!(how, Linked::Symbolic | Linked::Junction), "{how:?}");
    assert_eq!(std::fs::read_to_string(root.join("second").join("inside.txt")).unwrap(), "inside", "it leads to the same files");
    remove_link(&root.join("second")).unwrap();
    remove_link(&root.join("first")).unwrap();
    assert!(root.join("shared").join("inside.txt").exists(), "and taking the links away leaves what they led to");

    // A link to a file, where this account may make one: read and made again, it is a link or a copy.
    if symlink(root.join("a.txt"), root.join("link.txt")).is_ok() {
        let leads_to = std::fs::read_link(root.join("link.txt")).unwrap();
        let how = link_or_stand_in(&leads_to, &root.join("again.txt"), &root, None).expect("a link, or a copy where the account may not make one");
        assert!(matches!(how, Linked::Symbolic | Linked::Copy), "{how:?}");
        assert_eq!(std::fs::read_to_string(root.join("again.txt")).unwrap(), "a");
    }
}
