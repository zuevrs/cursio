//! The last look at an agent's list before its new one takes its place (`replace_file`). The list is read first, and then a copy of it, the ledger and the new file are written, which for
//! the big file of an agent that saves it all the time (Claude Code's `~/.claude.json`) is a while: what the agent saved in that time must not be written over by a list that was made
//! from what it had before. Every file is in a folder of the test's own.

use super::*;
use crate::testkit::scratch::names_in;

fn home(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("cursio-library-last-look-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    crate::os_fs::canonical(&path).unwrap()
}

const HAD: &str = "{}\n";
const SAVED_BY_THE_AGENT: &str = "{\"mcpServers\": {\"mine\": {\"command\": \"x\"}}}\n";
const WANTED: &str = "{\"mcpServers\": {\"docs\": {\"command\": \"npx\"}}}\n";

#[test]
fn a_list_that_the_agent_saved_while_the_new_one_was_being_written_is_not_written_over() {
    let dir = home("replace");
    let file = dir.join("mcp.json");
    std::fs::write(&file, HAD).unwrap();
    let asked = std::cell::Cell::new(0);
    let as_read = || {
        asked.set(asked.get() + 1);
        // The agent saves its list as the new file is ready, and the look finds it no longer as it was read.
        std::fs::write(&file, SAVED_BY_THE_AGENT).unwrap();
        std::fs::read_to_string(&file).unwrap() == HAD
    };
    let said = replace_file(&file, WANTED.as_bytes(), 0o600, &as_read);
    assert!(said.is_err(), "the list was written over what the agent saved: {said:?}");
    assert_eq!(asked.get(), 1, "the look is made once, with the new file on the disk");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SAVED_BY_THE_AGENT);
    assert_eq!(names_in(&dir), ["mcp.json"], "no piece of the new file is left beside the list");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_list_that_is_as_it_was_read_is_replaced() {
    let dir = home("replace-quiet");
    let file = dir.join("mcp.json");
    std::fs::write(&file, HAD).unwrap();
    replace_file(&file, WANTED.as_bytes(), 0o600, &|| std::fs::read_to_string(&file).unwrap() == HAD).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), WANTED);
    assert_eq!(names_in(&dir), ["mcp.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_copy_that_a_change_made_is_taken_away_with_the_change_that_was_not_made() {
    let dir = home("copy");
    let file = dir.join("mcp.json");
    let backup = dir.join("mcp.json.cursio-backup");
    std::fs::write(&file, HAD).unwrap();
    let as_read = || {
        std::fs::write(&file, SAVED_BY_THE_AGENT).unwrap();
        false
    };
    assert!(put_text(&file, WANTED, &backup, Some(HAD.as_bytes()), &as_read).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), SAVED_BY_THE_AGENT);
    assert_eq!(names_in(&dir), ["mcp.json"], "a copy of a file that was not changed is not left beside it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_new_list_that_a_program_holds_when_the_rename_gives_up_is_taken_away_once_the_program_lets_go() {
    let dir = home("piece-held");
    let file = dir.join("mcp.json");
    std::fs::write(&file, HAD).unwrap();
    let held = std::cell::RefCell::new(None);
    let as_read = || {
        // The new file is on the disk, and a program that looks at what was just made (a virus scanner does) holds it: it cannot be put in place.
        *held.borrow_mut() = Some(crate::atomic_file::kit::hold_a_piece(&dir, |name| name.ends_with(".part")));
        true
    };
    let said = replace_file(&file, WANTED.as_bytes(), 0o600, &as_read).expect_err("a new list that a program holds took the old one's place");
    assert!(said.starts_with("cannot write "), "{said}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), HAD, "the list was changed");
    let pieces = || names_in(&dir).into_iter().filter(|name| name.ends_with(".part")).count();
    assert_eq!(pieces(), 1, "the new file is held, so it is still there");
    drop(held.take());
    // The next write of this process, of whichever file, asks for it again, and the program has let go.
    let mut later = 0;
    while pieces() > 0 && later < 100 {
        crate::atomic_file::write(&dir.join("other.json"), b"{}\n", crate::atomic_file::Mode::Usual).unwrap();
        later += 1;
        if pieces() > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    assert_eq!(names_in(&dir), ["mcp.json", "other.json"], "the new file that was held is taken away once the program lets go ({later} writes later)");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), HAD);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_list_that_is_a_pipe_is_told_and_not_waited_for() {
    let dir = home("pipe");
    let file = dir.join("mcp.json");
    let at = std::ffi::CString::new(file.to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made at {}", file.display());
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(read_agent_file_once(&file));
    });
    let said = told
        .recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(20)))
        .expect("the read of a list that is a pipe comes back and does not wait for a writer");
    assert!(said.is_err(), "a pipe is no list: {said:?}");
}
