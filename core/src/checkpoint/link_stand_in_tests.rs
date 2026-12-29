//! A link that an undo puts back where the account may not make a symbolic link (Windows with no Developer Mode, for an account that is no administrator). Such an account was told
//! `needs Developer Mode or an administrator on Windows` for each link of the turn and the link stayed away. It is given what it can have in its place: a junction for a link to a
//! folder, which needs no right at all, and a copy for a link to a file. Where the account may make a link, and on a Unix, the link is made as it was, so these read the same on every
//! system and only the account that has no right ends in the other two.

use super::*;
use crate::os_fs::Linked;
use crate::testkit::scratch::Scratch;

/// A folder of its own for a test, with `shared/inside.txt` and `file.txt` in it.
fn project(name: &str) -> (Scratch, PathBuf) {
    let place = Scratch::new(name);
    let top = place.create().to_path_buf();
    std::fs::create_dir(top.join("shared")).unwrap();
    std::fs::write(top.join("shared").join("inside.txt"), "inside").unwrap();
    std::fs::write(top.join("file.txt"), "text").unwrap();
    (place, top)
}

fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).unwrap().file_type().is_symlink()
}

#[test]
fn a_link_to_a_folder_is_put_back_where_the_account_may_not_make_a_symbolic_link() {
    let (_place, top) = project("put-link-folder");
    let how = put(&top, Path::new("link"), 0o120000, b"shared").expect("a link to a folder is made as a link, or as a junction by an account that may not make one");
    assert!(matches!(how, Some(Linked::Symbolic | Linked::Junction)), "the answer says which: {how:?}");
    assert!(is_link(&top.join("link")), "std tells a junction for a link, as it does a symbolic one");
    assert_eq!(std::fs::read_to_string(top.join("link").join("inside.txt")).unwrap(), "inside", "the folder is read through it");
    assert_eq!(std::fs::read_dir(top.join("shared")).unwrap().count(), 1, "and the folder it leads to is as it was");
}

#[test]
fn a_link_to_a_file_is_put_back_where_the_account_may_not_make_a_symbolic_link() {
    let (_place, top) = project("put-link-file");
    let how = put(&top, Path::new("link.txt"), 0o120000, b"file.txt").expect("a link to a file is made as a link, or as a copy by an account that may not make one");
    assert!(matches!(how, Some(Linked::Symbolic | Linked::Copy)), "the answer says which: {how:?}");
    assert_eq!(is_link(&top.join("link.txt")), how == Some(Linked::Symbolic), "a copy is a file and no link");
    assert_eq!(std::fs::read_to_string(top.join("link.txt")).unwrap(), "text", "the file is read through it");
    assert!(top.join("file.txt").is_file(), "and the file it leads to is still there");
}

#[test]
fn a_file_has_no_answer_of_a_link_and_a_link_that_is_put_over_a_file_that_is_there_takes_its_place() {
    let (_place, top) = project("put-link-over");
    assert_eq!(put(&top, Path::new("plain.txt"), 0o100644, b"plain\n").unwrap(), None, "a file is no link, and is told as none");
    // What the agent put where a link was: a file. Putting the link back takes the file away, which a folder does not let a rename do.
    std::fs::write(top.join("link"), "an agent made this a file").unwrap();
    put(&top, Path::new("link"), 0o120000, b"shared").expect("a link is put over a file");
    assert!(is_link(&top.join("link")));
    assert_eq!(std::fs::read_to_string(top.join("link").join("inside.txt")).unwrap(), "inside");
}

#[test]
fn a_link_that_leads_nowhere_is_not_made_up_where_the_account_may_not_make_a_symbolic_link() {
    // A copy of nothing is no link, and a junction to a place that is not there is none: an account with no right is told so, in the words of the right that it has not (`os_fs::symlink`),
    // and an account that has it is given a link that leads nowhere, as a Unix is.
    let (_place, top) = project("put-link-nowhere");
    match put(&top, Path::new("dangling"), 0o120000, b"not-there") {
        Ok(how) => {
            assert_eq!(how, Some(Linked::Symbolic), "only a link leads nowhere");
            assert!(is_link(&top.join("dangling")), "what was made is a link");
        }
        Err(error) => {
            let words = crate::io_words::why(&error);
            assert!(words.contains("Developer Mode"), "{words}");
            assert!(std::fs::symlink_metadata(top.join("dangling")).is_err(), "and nothing is left of the try");
        }
    }
    let stray: Vec<_> = std::fs::read_dir(&top).unwrap().filter_map(|entry| entry.ok()).map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.starts_with(".cursio-undo-")).collect();
    assert!(stray.is_empty(), "no half-made name is left behind: {stray:?}");
}

#[test]
fn a_link_that_leads_out_of_the_project_is_put_back_as_a_link_or_not_at_all_and_never_as_a_copy_of_what_is_outside() {
    // A link that git has may say any place: a copy of the file that it names would put a file of the person's, from outside the project, into the project.
    let (place, top) = project("put-link-out");
    let outside = place.create().with_file_name(format!("{}-outside.txt", place.create().file_name().unwrap().to_string_lossy()));
    std::fs::write(&outside, "not a file of the project").unwrap();
    let target = outside.to_string_lossy().into_owned();
    let made = put(&top, Path::new("out.txt"), 0o120000, target.as_bytes());
    let _ = std::fs::remove_file(&outside);
    match made {
        Ok(how) => {
            assert_eq!(how, Some(Linked::Symbolic), "only a link is made of it");
            assert!(is_link(&top.join("out.txt")));
        }
        Err(_) => assert!(std::fs::symlink_metadata(top.join("out.txt")).is_err(), "nothing of the file that is outside is in the project"),
    }
}
