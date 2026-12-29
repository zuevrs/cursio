//! The file that a viewer is given is the file that the person chose (`viewer_grant`), also when what lies at its place changes at the last moment: a link that leaves the project, a folder, another file,
//! nothing. Each test changes the place at one `Stage` of the read, as a program that is quicker than the read could, and says what is given and what is not. The folders are the test's own and no
//! viewer's code is run.

use super::viewer_grant::{Granted, Refusal, Stage, read_between, read_up_to};
use crate::testkit::scratch::Scratch;
use std::path::Path;

const STAGES: [Stage; 3] = [Stage::Resolved, Stage::Looked, Stage::Opened];

fn project(name: &str) -> Scratch {
    let root = Scratch::new(name);
    root.create();
    root
}

/// A read of `name` in `root` that does `change` to the file's place when it comes to `at`.
fn read_changed(root: &Path, name: &str, at: Stage, mut change: impl FnMut(&Path)) -> Result<Granted, Refusal> {
    let file = root.join(name);
    read_between(root, &file, 1024, |stage| {
        if stage == at {
            change(&file);
        }
    })
}

/// The place `file` is put to a link to `target`.
#[cfg(unix)]
fn to_a_link(file: &Path, target: &Path) {
    std::fs::remove_file(file).unwrap();
    std::os::unix::fs::symlink(target, file).unwrap();
}

/// The place `file` is put to a file that is another file on the disk: written beside it and moved over it, as an editor saves. It has the same size and the same time written as `file` had, so that nothing
/// but the file's own identity tells the two apart.
#[cfg(unix)]
fn to_a_twin(file: &Path, bytes: &[u8]) {
    let written = std::fs::metadata(file).unwrap().modified().unwrap();
    let twin = file.with_extension("twin");
    std::fs::write(&twin, bytes).unwrap();
    std::fs::File::options().write(true).open(&twin).unwrap().set_modified(written).unwrap();
    std::fs::rename(&twin, file).unwrap();
}

/// A name that is put to a link out of the project at any moment between the first look and the opening is not read: what the viewer would be given is the text of a file that was never chosen.
#[cfg(unix)]
#[test]
fn a_name_put_to_a_link_out_of_the_project_at_the_last_moment_is_not_read() {
    for at in STAGES {
        let root = project("identity-link-out");
        let other = project("identity-link-out-other");
        std::fs::write(other.join("secret.csv"), "never,given\n").unwrap();
        std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
        let got = read_changed(&root, "people.csv", at, |file| to_a_link(file, &other.join("secret.csv")));
        assert!(matches!(got, Err(Refusal::Outside | Refusal::Gone)), "{at:?}: the file of the other folder is not given: {got:?}");
    }
}

/// A folder put at the place of the file, or nothing, is not read; a folder is not opened as a file and a file that is gone is not there.
#[cfg(unix)]
#[test]
fn a_name_put_to_a_folder_or_to_nothing_at_the_last_moment_is_not_read() {
    for at in STAGES {
        let root = project("identity-folder");
        std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
        let folder = read_changed(&root, "people.csv", at, |file| {
            std::fs::remove_file(file).unwrap();
            std::fs::create_dir(file).unwrap();
        });
        assert!(matches!(folder, Err(Refusal::NotAFile | Refusal::Gone)), "{at:?}: a folder is not given: {folder:?}");

        let root = project("identity-nothing");
        std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
        let gone = read_changed(&root, "people.csv", at, |file| std::fs::remove_file(file).unwrap());
        assert_eq!(gone, Err(Refusal::Gone), "{at:?}: a file that went away is not there");
    }
}

/// Another file that has the same size and the same time written is not the file that was looked at: after the look and after the opening the file's own identity is what tells, and neither its size nor
/// its time can.
#[cfg(unix)]
#[test]
fn a_file_that_has_taken_the_place_is_not_the_file_that_was_looked_at_though_it_looks_the_same() {
    for at in [Stage::Looked, Stage::Opened] {
        let root = project("identity-twin");
        std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
        let got = read_changed(&root, "people.csv", at, |file| to_a_twin(file, b"NAME,AGE\n"));
        assert_eq!(got, Err(Refusal::Gone), "{at:?}: the file that was chosen is not the file that is there now");
    }
}

/// A file saved over just before the read is simply the file as it is now: nothing was judged of the old one yet, so nothing is refused.
#[cfg(unix)]
#[test]
fn a_file_saved_over_before_it_was_looked_at_is_read_as_it_is_now() {
    let root = project("identity-saved");
    std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
    let got = read_changed(&root, "people.csv", Stage::Resolved, |file| to_a_twin(file, b"NAME,AGE\n")).expect("a file of the project");
    assert_eq!((got.name.as_str(), got.text.as_str()), ("people.csv", "NAME,AGE\n"));
}

/// A link to a file that stays in the project is the file it names, at the last moment as at any other (the rule of `viewer_grant`), and the viewer is told the name of the file that it is given.
#[cfg(unix)]
#[test]
fn a_name_put_to_a_link_that_stays_in_the_project_is_the_file_it_names_and_says_so() {
    let root = project("identity-link-in");
    std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
    std::fs::write(root.join("other.csv"), "x,y\n").unwrap();
    let got = read_changed(&root, "people.csv", Stage::Resolved, |file| to_a_link(file, &root.join("other.csv"))).expect("a link inside the project");
    assert_eq!((got.name.as_str(), got.text.as_str()), ("other.csv", "x,y\n"), "the file that is given is the file that it was read from");
}

/// What the file is identified by is the file, not its size: a file that is written to while it is read is still the file.
#[cfg(unix)]
#[test]
fn a_file_that_is_written_to_while_it_is_read_is_still_the_file() {
    use std::io::Write;
    let root = project("identity-appended");
    std::fs::write(root.join("log.txt"), "one\n").unwrap();
    let got = read_changed(&root, "log.txt", Stage::Opened, |file| {
        std::fs::OpenOptions::new().append(true).open(file).unwrap().write_all(b"two\n").unwrap();
    })
    .expect("the same file");
    assert!(got.text.starts_with("one\n"), "{got:?}");
}

/// A refused read leaves nothing behind: asked again once the original file is back, the file is given as it is.
#[cfg(unix)]
#[test]
fn the_original_file_is_given_when_it_is_asked_for_again_after_a_refusal() {
    let root = project("identity-retry");
    let other = project("identity-retry-other");
    std::fs::write(other.join("secret.csv"), "never,given\n").unwrap();
    std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
    let first = read_changed(&root, "people.csv", Stage::Resolved, |file| to_a_link(file, &other.join("secret.csv")));
    assert!(first.is_err(), "{first:?}");

    std::fs::remove_file(root.join("people.csv")).unwrap();
    std::fs::write(root.join("people.csv"), "name,age\n").unwrap();
    let again = read_up_to(&root, &root.join("people.csv"), 1024).expect("the original file is back");
    assert_eq!((again.name.as_str(), again.text.as_str()), ("people.csv", "name,age\n"));
}
