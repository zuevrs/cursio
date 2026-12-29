//! The folder of a try that an earlier try left, with a file in it that a program of this computer still holds (a scan of what was just written, a viewer, a second window at the same build): the next
//! try cannot take it away. It was taken for a build that is there already, and the card said that the new build was not in its folder, which is not so and sent a person to look in the wrong place.
//! The try stops with the reason that the system gave, and goes through once the program lets go.

#![cfg(windows)]

use super::beside::put_beside;
use super::zip_tests::{release, write_zip};
use super::{EXE, Install, STAGE};
use crate::testkit::scratch::fresh;
use std::os::windows::fs::OpenOptionsExt as _;

#[test]
fn a_folder_of_an_earlier_try_that_a_program_holds_stops_the_try_with_the_reason_and_the_next_try_goes_through_once_it_lets_go() {
    let world = fresh("win-install-held-stage");
    let root = world.join("Programs").join("Cursio");
    let install = Install::at(&root);
    let zip = write_zip(&world, "cursio-9.9.9-windows-x64.zip", &release("9.9.9", b"the new build"));
    let stage = root.join(format!("{STAGE}9.9.9"));
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(stage.join("held.bin"), b"what an earlier try wrote").unwrap();
    // A program that reads the file and lets nobody remove it, as a scan of a file that was just written does.
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(stage.join("held.bin")).unwrap();

    let stopped = put_beside(&install, "9.9.9", &zip).expect_err("a folder that cannot be taken away stops the try, and is not the build that is there");
    let reasons: Vec<String> = [32, 5].iter().map(|code| crate::io_words::why(&std::io::Error::from_raw_os_error(*code))).collect();
    assert!(reasons.contains(&stopped), "the reason of the system, in the window's words: {stopped} (one of {reasons:?})");
    assert!(!root.join("9.9.9").exists(), "nothing of the build is put in its place");
    assert!(stage.join("held.bin").exists(), "what the program holds is left as it is");

    drop(held);
    put_beside(&install, "9.9.9", &zip).expect("the same press goes through when the program has let go");
    assert_eq!(std::fs::read(root.join("9.9.9").join(EXE)).unwrap(), b"the new build");
    assert!(!stage.exists(), "and the folder of the try is gone");
}
