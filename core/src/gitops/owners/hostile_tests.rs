//! The CODEOWNERS file of a repository is read on the thread of the window when the list of changes is narrowed to an owner, and a repository that was cloned is another person's: a pipe in the place
//! of the file never answers, a link to a device never ends, a file of gigabytes fills the memory, and rules without number are matched against every path one after the other.

use super::*;
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("cursio-owners-hostile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".github")).unwrap();
    root
}

#[cfg(unix)]
#[test]
fn a_pipe_in_the_place_of_the_file_is_no_file_and_the_read_comes_back() {
    let root = folder("pipe");
    let name = std::ffi::CString::new(root.join(".github/CODEOWNERS").to_str().unwrap()).unwrap();
    // SAFETY: a valid, nul-terminated path; mkfifo makes a file and touches nothing else.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0, "a pipe for the test");
    std::fs::write(root.join("CODEOWNERS"), "* @second\n").unwrap();
    // The read is made on a thread of its own, so that one that blocks fails the test and does not hold it.
    let (tell, told) = std::sync::mpsc::channel();
    let at = root.clone();
    std::thread::spawn(move || {
        let _ = tell.send(Owners::read(&at).map(|owners| owners.of("a.txt")));
    });
    let found = told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).expect("the read of a folder with a pipe in it came back");
    assert_eq!(found, Some(vec!["@second".to_string()]), "a pipe is no file: the next place is read, as for a file that cannot be read");
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a_link_to_a_device_is_no_file() {
    let root = folder("device");
    std::os::unix::fs::symlink("/dev/null", root.join("CODEOWNERS")).unwrap();
    assert!(Owners::read(&root).is_none(), "a device that is read to its end (`/dev/zero` has none) is not the file");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_of_more_than_three_megabytes_is_not_read_and_one_of_three_is() {
    let root = folder("size");
    let rules = root.join("CODEOWNERS");
    let line = "#".repeat(63) + "\n";
    let whole = line.repeat(MOST_BYTES as usize / line.len());
    assert_eq!(whole.len() as u64, MOST_BYTES);
    std::fs::write(&rules, &whole).unwrap();
    assert!(Owners::read(&root).is_some(), "a file of the size that GitHub reads");
    std::fs::write(&rules, format!("{whole}#")).unwrap();
    assert!(Owners::read(&root).is_none(), "one byte more is a file that GitHub reads none of");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_file_of_more_rules_than_the_cap_is_not_used_and_blank_lines_and_comments_are_no_rules() {
    let root = folder("rules");
    let rules = root.join("CODEOWNERS");
    std::fs::write(&rules, format!("{}# a comment\n\n   \n", "/a @x\n".repeat(MOST_RULES))).unwrap();
    let owners = Owners::read(&root).expect("a file of as many rules as the cap, with lines that are none");
    assert_eq!(owners.of("a"), ["@x"]);
    std::fs::write(&rules, "/a @x\n".repeat(MOST_RULES + 1)).unwrap();
    assert!(Owners::read(&root).is_none(), "one rule more than the cap");
    let _ = std::fs::remove_dir_all(&root);
}
