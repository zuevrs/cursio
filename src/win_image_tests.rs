//! The files that make the Windows image (`release/windows`, build183) agree with the code that reads what they make. A script that writes a
//! `cursio.cmd` and a program that expects another one, a zip that is named one way and a notice that looks for it by another, an installer
//! that puts the program where the updater does not look: a compiler sees none of them and a Mac can run none of them, so each fact is pinned
//! here as text, and the tests of every system read it.

use std::path::PathBuf;

/// A file of the repository, as text.
fn read(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("cannot read {relative}: {why}"))
}

/// The text with the line ends of a Unix: a file kept with the line ends of Windows reads as the one that is kept with ours.
fn unix(text: &str) -> String {
    text.replace("\r\n", "\n")
}

// What a double-click starts: the second program of the package (`release/windows/cursio_launch.rs`), of the window subsystem. The launcher, the zip,
// the installer and the pages that tell a person to start Cursio name it, and each is held to the name that the code of the install has for it.
use crate::win_install::STUB;

mod package;
mod installer;
mod workflows;
mod readme;
mod clean_pc;
mod stub;
// The reader of a program's resources is for the tests of Windows alone (the test program of another system is no PE file), so no other system builds it:
// there it would be code that nothing calls, which `dead_rules` does not let an `allow(dead_code)` hide.
#[cfg(windows)]
mod pe;
mod resources;
// The script of resources that `build.rs` writes for each program of Windows is a file of release/windows that the build script includes: the tests include it
// too, to try the script that it makes on every system (the build script's own call of the resource compiler is left out of them).
#[path = "../release/windows/resource.rs"]
mod resource_script;
mod manifest;
mod told;
mod first_pages;
// The scene tool puts no question to the system that waits for ever (b2600).
mod scene_tool;
