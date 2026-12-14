//! What the line of the Terminal command is read as while the folders of the PATH have not answered (`resolve_kept`): with no wait, and as it was typed. The folder is a stand-in whose
//! question is held (`DeadFolder`), which is what a share that is gone does.

use super::{Why, resolve_kept};
use crate::testkit::agents::kept_programs::stand_in::{DeadFolder, HELD_FOR};
use crate::testkit::{slack_below, slack_for};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[test]
fn the_line_of_the_terminal_command_is_read_with_no_wait_and_says_the_program_as_it_was_typed_until_the_folders_answer() {
    let _dead = DeadFolder::in_path();
    let began = Instant::now();
    let bare = resolve_kept("kept-dead-folder-shell", None);
    let nowhere = resolve_kept("/folders-of-a-path/dead-way/shell", None);
    let took = began.elapsed();
    assert!(took < slack_below(Duration::from_secs(1), HELD_FOR), "two reads waited {took:?} for a folder that holds its question for {HELD_FOR:?}");
    assert_eq!(bare, Ok(PathBuf::from("kept-dead-folder-shell")), "what nobody has looked for is the program as it was typed, never `not found`");
    assert!(matches!(nowhere, Err(Why::NotFound(_))), "a way to no file is not found: {nowhere:?}");
    #[cfg(unix)]
    assert_eq!(resolve_kept("/bin/sh", None), Ok(PathBuf::from("/bin/sh")), "a way to a program is that program");
    let until = Instant::now() + slack_for(Duration::from_secs(30));
    while resolve_kept("kept-dead-folder-shell", None) == bare {
        assert!(Instant::now() < until, "the answer never came in");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(matches!(resolve_kept("kept-dead-folder-shell", None), Err(Why::NotFound(_))), "the folders answered, and none has it");
}
