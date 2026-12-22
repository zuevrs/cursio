//! The files that make the Windows image (`release/windows`, build183) agree with the code that reads what they make. A script that writes a
//! `cursio.cmd` and a program that expects another one, a zip that is named one way and a notice that looks for it by another, an installer
//! that puts the program where the updater does not look: a compiler sees none of them and a Mac can run none of them, so each fact is pinned
//! here as text, and the tests of every system read it.


/// A file of the repository, as text.
fn read(relative: &str) -> String {
    let path = crate::testkit::tree::root().join(relative);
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
// The script that makes the setup program from the stage (`release/windows/make_setup.ps1`), held as text, and on Windows run against a stand-in for the compiler.
mod setup_build_tests;
// The script that writes down what a setup program may change and what it must leave alone (`release/windows/check_install.ps1`), and the page of steps that uses it.
// (Both files have `tests` in their names: they start programs, and the table of the programs that Cursio starts reads a file without it as the program's.)
mod install_check_tests;
// The setup program told as stories over a PC in memory (no setup, registry, installation or shell is run): the script is read by the rows and the code that it has (`pascal_script` runs the `[Code]`
// section), and what a window of Cursio would be told of the folder that the setup leaves is asked of the code of the program.
mod pascal_script;
mod setup_model;
mod setup_model_tests;
// The window's way back over the folder that a cut setup leaves, where a start fails or a pointer is held while it is put back or written.
mod setup_model_back_tests;
// The entry of the Start menu at the removal: what the uninstaller does with one that another install wrote, one that leads nowhere or cannot be read, and the one that the setup made, over an update too.
mod setup_model_entry_tests;
// The Path of the person at the removal: the uninstaller takes the folder of the install out of a value that holds it, and writes nothing to one that does not.
mod setup_model_path_tests;
// The folder menu and the address that another program registered under the names of the setup's, and the files and folders of the person in the folder of the install: the setup and its uninstaller leave them.
mod setup_model_foreign_tests;
// The script that runs the life of the setup program on a disposable Windows and checks what is not Cursio's (`release/windows/verify_lifecycle.ps1`), held as text, over the model of the setup and,
// on Windows, by the parser of PowerShell. (The file has `tests` in its name for the reason given at `install_check_tests`.)
mod lifecycle_check_tests;
