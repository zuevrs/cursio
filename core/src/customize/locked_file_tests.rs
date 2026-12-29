//! A file that another program holds open so that nothing else may open it (an editor, a scan of the disk, an agent that is writing it: a Windows program names the share mode of its own
//! open) is a row that says so in the words of the system, and the files beside it are read. `a_file_that_cannot_be_read_is_a_row_that_says_so` of `tests` is for a Unix alone: it takes
//! the permission bits away, which Windows has not, and makes a link that leads nowhere, which a Windows account may not make.

use super::*;
use crate::vendors::customize::Kind;
use std::fs;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-customize-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn a_skill_file_that_another_program_holds_open_is_a_row_that_says_so_and_the_files_beside_it_are_read() {
    let dir = folder("held-open");
    let home = dir.join("home");
    let skills = VendorId::Claude.spec().default_home_in(&home).join("skills");
    for (name, about) in [("good", "Reads"), ("held", "Held")] {
        let file = skills.join(name).join("SKILL.md");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, format!("---\nname: {name}\ndescription: {about}\n---\nBody of {name}.\n")).unwrap();
    }
    let held = skills.join("held").join("SKILL.md");
    // The holder opens it for reading and lets nobody else open it: the second open is how every other program is told so.
    let holder = fs::OpenOptions::new().read(true).share_mode(0).open(&held).expect("the first open is the holder's");
    let refused = fs::File::open(&held).expect_err("a file that is held with no share mode is not opened by a second reader");

    let list = read(&World::under(&home, None));
    let row = |name: &str| list.entries[Kind::Skills.index()].iter().find(|entry| entry.name == name).map(|entry| (entry.reading.clone(), entry.about.clone()));
    assert_eq!(row("good"), Some((Reading::Read, "Reads".to_string())), "one file that is held does not take the others out of the list");
    assert_eq!(
        row("held"),
        Some((Reading::Unreadable(crate::io_words::why(&refused)), String::new())),
        "the file is a row of the list that says why it is not read, in the words that every message of Cursio says that error in, and shows nothing of it as if it were read"
    );
    drop(holder);
    let _ = fs::remove_dir_all(&dir);
}
