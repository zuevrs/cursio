//! `cursio-launch.exe`: what a double-click starts. It starts the window of Cursio and ends, so that nothing of ours is seen but that window.
//!
//! `cursio.exe` is the window and every verb of the command line, so it is a program of the console subsystem, and Windows makes a console for it
//! when Explorer, a shortcut or `start` runs it. The window lets that console go as soon as it starts (`src/os_console.rs`), but a console window
//! is on the screen for the moments before it does. This program is of the window subsystem, so Windows makes no console for it at all, and it
//! starts `cursio.exe` with `CREATE_NO_WINDOW`: the console that Windows still makes for the window has no window of its own to be seen, and goes
//! when the program lets it go.
//!
//! It is a second program of the same package so that it is built, tested and put in the zip with the app, and it shares no code with it: it is
//! small, and it has to start whatever is wrong with the app. It stands where `cursio.cmd` stands, beside the file `current`, and reads it as that
//! launcher does: the file names the build, the folder of the build has the program, and the program is started with the words that this one was
//! given. It does not wait for it. The launcher starts this program when it is given no words, so a double-click and `cursio` typed into a terminal
//! go the same way. A verb is not for this program: its words and its code are for a terminal, where `cursio.cmd` runs it in place. It starts the
//! program by hand, with the flag that `os_exec` gives every child of the app, because it shares no code with the app.
//!
//! It has no console to write to, so what goes wrong is said in a message box, in the words of the launcher, and it ends with 9009, the code that
//! the system gives for a program that is not there. On any other system it is a plain program with the same steps and says it on the error output.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The file beside this program that names the build to run: one line, the name of a folder beside it.
const POINTER: &str = "current";
/// The program in the folder of a build.
const PROGRAM: &str = "cursio.exe";
/// What the system says of a program that is not there, and what `cursio.cmd` ends with when it has none to run.
const NOT_THERE: i32 = 9009;

/// The build that the bytes of the pointer name: the first line, past the mark of a text that was saved as UTF-8 with one and any spaces around it.
/// Nothing for an empty line, bytes that are no text, or a name that is not one folder beside the pointer (a place, a path, a drive).
fn build_named(bytes: &[u8]) -> Option<String> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    let line = std::str::from_utf8(bytes).ok()?.lines().next()?.trim();
    let one_folder = !line.is_empty() && line != "." && line != ".." && !line.contains(['\\', '/', ':', '\0']);
    one_folder.then(|| line.to_string())
}

/// What this program does: start a program, or say why it cannot.
#[derive(Debug, PartialEq)]
enum Plan {
    Start(PathBuf),
    Say(String),
}

/// What to do in the folder `root`, given the bytes of the pointer (none when there is no such file) and a question: is there a program at this place.
/// The words are the ones that `cursio.cmd` says of the same two cases.
fn plan(root: &Path, pointer: Option<&[u8]>, is_program: impl Fn(&Path) -> bool) -> Plan {
    let Some(build) = pointer.and_then(build_named) else {
        return Plan::Say(format!("no build is current in \"{}\"", root.display()));
    };
    let program = root.join(&build).join(PROGRAM);
    if !is_program(&program) {
        return Plan::Say(format!("the build \"{build}\" is not in \"{}\"", root.display()));
    }
    Plan::Start(program)
}

/// Starts `program` with `words`, apart from this one: it is not waited for, and its input and output lead nowhere, as a window's do when nothing
/// started it from a terminal.
fn start(program: &Path, words: impl Iterator<Item = OsString>) -> std::io::Result<()> {
    let mut command = Command::new(program);
    command.args(words).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // CREATE_NO_WINDOW: the program is a console program and gets a console, which has no window of its own and which it lets go of.
        command.creation_flags(0x0800_0000);
    }
    command.spawn().map(|_child| ())
}

/// Says `words` where a person can read them: a message box. This program has no console to write to.
#[cfg(windows)]
fn say(words: &str) {
    use std::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(window: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }
    // `MB_OK | MB_ICONERROR`.
    const KIND: u32 = 0x10;

    let text: Vec<u16> = words.encode_utf16().chain(Some(0)).collect();
    let caption: Vec<u16> = "Cursio".encode_utf16().chain(Some(0)).collect();
    // SAFETY: both texts end in a zero and are only read by the call, which belongs to no window.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), KIND) };
}

/// Says `words` on the error output, as `cursio.cmd` does.
#[cfg(not(windows))]
fn say(words: &str) {
    eprintln!("cursio: {words}");
}

fn main() {
    let Some(root) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) else {
        say("this program cannot tell which folder it is in");
        std::process::exit(NOT_THERE);
    };
    let pointer = std::fs::read(root.join(POINTER)).ok();
    match plan(&root, pointer.as_deref(), |program| program.is_file()) {
        Plan::Say(words) => {
            say(&words);
            std::process::exit(NOT_THERE);
        }
        Plan::Start(program) => {
            if let Err(why) = start(&program, std::env::args_os().skip(1)) {
                say(&format!("could not start \"{}\": {why}", program.display()));
                std::process::exit(1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_names_one_folder_past_a_mark_and_the_line_end_and_nothing_else() {
        assert_eq!(build_named(b"0.1.0-alpha.3\r\n").as_deref(), Some("0.1.0-alpha.3"));
        assert_eq!(build_named(b"v2").as_deref(), Some("v2"), "no line end at all");
        assert_eq!(build_named(b"\xEF\xBB\xBF v1 \nnext").as_deref(), Some("v1"), "a mark, spaces and a second line that is not read");
        for no_build in [&b""[..], b"\r\n", b"   \n", b".", b"..", b"..\\x", b"a/b", b"C:\\x", b"d:", b"a\0b", b"\xFF\xFE1\0"] {
            assert_eq!(build_named(no_build), None, "{no_build:?}");
        }
    }

    #[test]
    fn a_build_that_is_there_is_started_from_its_folder_beside_the_pointer_and_one_that_is_not_is_said_in_the_launchers_words() {
        let root = Path::new("Program Files (x86)").join("Cursio");
        let there = |program: &Path| program == root.join("v1").join("cursio.exe");
        assert_eq!(plan(&root, Some(b"v1\r\n"), there), Plan::Start(root.join("v1").join("cursio.exe")));
        let said = |pointer: Option<&[u8]>| match plan(&root, pointer, there) {
            Plan::Say(words) => words,
            other => panic!("{other:?}"),
        };
        let folder = root.display();
        assert_eq!(said(None), format!("no build is current in \"{folder}\""), "no pointer");
        assert_eq!(said(Some(b"\r\n")), format!("no build is current in \"{folder}\""), "a pointer that names nothing");
        assert_eq!(said(Some(b"..\\evil\r\n")), format!("no build is current in \"{folder}\""), "a pointer that names a place outside");
        assert_eq!(said(Some(b"v2\r\n")), format!("the build \"v2\" is not in \"{folder}\""), "a build with no program");
    }

    #[test]
    fn the_words_are_the_ones_the_launcher_says() {
        let launcher = include_str!("cursio.cmd");
        for words in ["no build is current in \"%ROOT%\"", "the build \"%VERSION%\" is not in \"%ROOT%\""] {
            assert!(launcher.contains(&format!("echo cursio: {words} 1>&2")), "cursio.cmd does not say `{words}`");
        }
        assert!(launcher.contains(&format!("exit /b {NOT_THERE}")), "and ends with the same code");
    }

    #[cfg(windows)]
    use super::pe;

    #[cfg(windows)]
    #[test]
    fn this_program_has_the_icon_the_version_block_and_the_manifest_that_build_rs_puts_into_it() {
        let exe = std::env::current_exe().expect("this program");
        let program = pe::Pe::open(&exe);
        let held = |kind: u32, what: &str| {
            program.resource(kind, 1).unwrap_or_else(|| panic!("{} has no {what} numbered 1; it has the numbers {:?}", exe.display(), program.numbers(kind)))
        };
        // The icon of the app, in the group that Explorer, a shortcut and the taskbar take: a picture of each size that Windows asks for, each of them in the program.
        let pictures = pe::pictures_of(&held(pe::RT_GROUP_ICON, "group of icons"));
        let mut sides: Vec<u32> = pictures.iter().map(|picture| picture.side).collect();
        sides.sort();
        assert_eq!(sides, [16, 24, 32, 48, 64, 128, 256]);
        for picture in &pictures {
            let number = picture.number;
            assert!(program.resource(pe::RT_ICON, number).is_some(), "the group names the picture {number} and {} has none", exe.display());
        }
        // The version block: the name of the product, which file this is, and the version of the package (its major, minor and patch numbers, for the file and for the product).
        let version = pe::version_of(&held(pe::RT_VERSION, "version block"));
        let package: [u16; 3] = [
            env!("CARGO_PKG_VERSION_MAJOR").parse().expect("a number"),
            env!("CARGO_PKG_VERSION_MINOR").parse().expect("a number"),
            env!("CARGO_PKG_VERSION_PATCH").parse().expect("a number"),
        ];
        assert_eq!(version.file[..3], package, "the file version");
        assert_eq!(version.product[..3], package, "the product version");
        assert_eq!(version.string("FileDescription"), Some("Cursio"));
        assert_eq!(version.string("OriginalFilename"), Some("cursio-launch.exe"));
        assert_eq!(version.string("ProductVersion"), Some(env!("CARGO_PKG_VERSION")));
        // The manifest, which is ours alone: this program has no GPUI to bring one, and has what the app has of GPUI's and long paths besides.
        let manifest = String::from_utf8(held(24, "manifest")).expect("a manifest is text");
        assert!(manifest.contains("PerMonitorV2") && manifest.contains("longPathAware"), "{manifest}");
    }

    /// Of the window subsystem in the file, and not only in the source: Windows reads that field when it starts a program, and makes no console for one that says
    /// so, which is what a double-click on this program is there for. The test build is linked as the program is, with the same mark at the top of the source.
    #[cfg(windows)]
    #[test]
    fn this_program_says_in_its_file_that_it_is_of_the_window_subsystem_so_windows_makes_no_console_for_it() {
        let exe = std::env::current_exe().expect("this program");
        // `IMAGE_SUBSYSTEM_WINDOWS_GUI` in `winnt.h`; the reader of the package names only the console one, which its own tests ask for and this program is not.
        const WINDOWS_GUI: u16 = 2;
        let subsystem = pe::Pe::open(&exe).subsystem();
        assert_eq!(subsystem, WINDOWS_GUI, "{} is not of the window subsystem", exe.display());
        assert_ne!(subsystem, pe::WINDOWS_CUI, "{} is of the console subsystem, which Windows gives a console when it is started from Explorer", exe.display());
    }
}

// The reader stands here, at the level of the file, and not in `mod tests`: the path of a module that is declared inside an inline module is read from a folder
// named for it (`release/windows/tests/`), which does not exist, and a system that walks the real folders, as a Unix does when it checks this file for Windows,
// stops there, where Windows folds the `..` by name and finds the file. It is after the tests because `win_image_tests/stub.rs` reads what is above them as the
// program, which shares no code with the app.
/// What `build.rs` links into this program, read from the test build of it, which is linked as the program is: what it holds is what `cursio-launch.exe`
/// holds. The reader is the one of the tests of the package; it reads bytes and calls nothing of Windows. It is the package's file whole and the tests of the
/// package use the parts of it that these two have no use for, which is why it is not told off here for the parts that nothing of this program calls.
#[cfg(all(test, windows))]
#[allow(dead_code)]
#[path = "../../src/win_image_tests/pe.rs"]
mod pe;
