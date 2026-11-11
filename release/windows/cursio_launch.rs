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

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetStdHandle(which: u32) -> *mut std::ffi::c_void;
    fn GetHandleInformation(object: *mut std::ffi::c_void, flags: *mut u32) -> i32;
    fn SetHandleInformation(object: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
}

/// The standard handles of this program that were inheritable, made not so until this is dropped, which puts them back.
#[cfg(windows)]
struct Withheld(Vec<*mut std::ffi::c_void>);

/// `HANDLE_FLAG_INHERIT`: a program that is started with the handles of this one inherited (which `Command::spawn` always asks for) gets a copy of the handle.
#[cfg(windows)]
const INHERIT: u32 = 1;

/// Takes the standard input, output and error output of this program out of what the program that it starts inherits. `Command::spawn` hands on every
/// inheritable handle, and what a shell or the tool of an agent makes for a command that it runs through a pipe (`x=$(cursio)`) is the command's standard
/// output: the window would hold it for as long as it is open, and what reads the other end of the pipe would not see its end until then. The null handles
/// that the window is given (`Stdio::null`) are copies that are made for it, and are not these. One that this program has none of (Explorer gives none), or
/// one that is not inheritable already, is left as it is.
#[cfg(windows)]
fn withhold_standard_handles() -> Withheld {
    // Input, output and error, by the numbers that the system names them with (minus 10, 11 and 12 as the unsigned number that a call takes).
    const STANDARD: [u32; 3] = [-10i32 as u32, -11i32 as u32, -12i32 as u32];
    let mut handles = Vec::new();
    for which in STANDARD {
        // SAFETY: a plain call that is given a number and no memory of this program's.
        let handle = unsafe { GetStdHandle(which) };
        // None, or `INVALID_HANDLE_VALUE` (minus one): this program has no such handle.
        if handle.is_null() || handle as isize == -1 {
            continue;
        }
        let mut flags = 0_u32;
        // SAFETY: `flags` can be written, and the handle is only asked about.
        let inheritable = unsafe { GetHandleInformation(handle, &mut flags) } != 0 && flags & INHERIT != 0;
        // SAFETY: one flag of the handle is changed, which closes nothing and moves nothing.
        if inheritable && unsafe { SetHandleInformation(handle, INHERIT, 0) } != 0 {
            handles.push(handle);
        }
    }
    Withheld(handles)
}

#[cfg(windows)]
impl Drop for Withheld {
    fn drop(&mut self) {
        for handle in &self.0 {
            // SAFETY: as above; a handle that was closed meanwhile is refused, and nothing comes of that.
            unsafe { SetHandleInformation(*handle, INHERIT, INHERIT) };
        }
    }
}

/// Starts `program` with `words`, apart from this one: it is not waited for, and its input and output lead nowhere, as a window's do when nothing
/// started it from a terminal. It holds none of the standard handles of this program either (`withhold_standard_handles`): it is open for hours, and
/// whoever ran this program through a pipe must not wait for it.
fn start(program: &Path, words: impl Iterator<Item = OsString>) -> std::io::Result<()> {
    let mut command = Command::new(program);
    command.args(words).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // CREATE_NO_WINDOW: the program is a console program and gets a console, which has no window of its own and which it lets go of.
        command.creation_flags(0x0800_0000);
    }
    #[cfg(windows)]
    let _withheld = withhold_standard_handles();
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

    // What the launcher leaves of the pipe that ran it (fix351). A shell, or the tool of an agent, that runs `cursio` through a pipe reads until the last copy
    // of the write end of the pipe is closed, and the window stays open. The test is three runs of this test program, each the test that is named, with the
    // folder that they share in `CURSIO_TEST_LAUNCH_FOLDER`: the shell makes a pipe and times how long after the end of the launcher the pipe is at its end;
    // the launcher is `start`, the function of this program, starting the window; the window waits for the file `end`.

    #[cfg(windows)]
    use std::time::{Duration, Instant};

    #[cfg(windows)]
    const FOLDER: &str = "CURSIO_TEST_LAUNCH_FOLDER";
    #[cfg(windows)]
    const SHELL: &str = "tests::a_stand_in_for_the_shell_when_the_test_that_started_it_asks";
    #[cfg(windows)]
    const LAUNCHER: &str = "tests::a_stand_in_for_the_launcher_when_the_test_that_started_it_asks";
    #[cfg(windows)]
    const WINDOW: &str = "tests::a_stand_in_for_the_window_when_the_test_that_started_it_asks";

    /// This test program again, to run the test `name` alone.
    #[cfg(windows)]
    fn again(name: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().expect("this program"));
        command.args(["--exact", name, "--nocapture", "--test-threads=1"]);
        command
    }

    /// The folder of the pipe test: a stand-in is run by the test that started it, and does nothing in a plain run of the tests.
    #[cfg(windows)]
    fn folder_of_the_test() -> Option<PathBuf> {
        std::env::var_os(FOLDER).map(PathBuf::from)
    }

    /// The window: it says that it is up, waits for the file `end`, for a minute at the most, and says that it has gone, however it went.
    #[cfg(windows)]
    #[test]
    fn a_stand_in_for_the_window_when_the_test_that_started_it_asks() {
        struct Gone(PathBuf);
        impl Drop for Gone {
            fn drop(&mut self) {
                let _ = std::fs::write(&self.0, "");
            }
        }
        let Some(folder) = folder_of_the_test() else { return };
        std::fs::write(folder.join("window.up"), "").expect("the window to say that it is up");
        let _gone = Gone(folder.join("window.down"));
        let until = Instant::now() + Duration::from_secs(60);
        while !folder.join("end").exists() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The launcher: `start`, the function of this program, starts the window, and it ends at once, as the launcher does.
    #[cfg(windows)]
    #[test]
    fn a_stand_in_for_the_launcher_when_the_test_that_started_it_asks() {
        if folder_of_the_test().is_none() {
            return;
        }
        let words = ["--exact", WINDOW, "--nocapture", "--test-threads=1"].map(OsString::from);
        start(&std::env::current_exe().expect("this program"), words.into_iter()).expect("the window starts");
    }

    /// The shell: it makes a pipe, runs the launcher with the write end as the standard output and error of the launcher (which a shell does for `$(...)`) and
    /// keeps no copy of it, waits for the launcher to end, and then for the end of the pipe, for two seconds. It tells what it saw, tells the window to end and
    /// waits for it to be gone, so that the folder can be taken away.
    #[cfg(windows)]
    #[test]
    fn a_stand_in_for_the_shell_when_the_test_that_started_it_asks() {
        use std::io::BufRead as _;
        let Some(folder) = folder_of_the_test() else { return };
        let (reader, writer) = std::io::pipe().expect("a pipe");
        let mut command = again(LAUNCHER);
        command.stdin(Stdio::null()).stdout(writer.try_clone().expect("the pipe is shared")).stderr(writer);
        let mut running = command.spawn().expect("the launcher starts");
        // What this program made for the launcher goes with the `Command`: the holders of the write end are the launcher and what it starts.
        drop(command);
        let (heard, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for _line in std::io::BufReader::new(reader).lines().map_while(Result::ok) {}
            let _ = heard.send(());
        });
        let launcher_ended = running.wait().expect("the launcher to be waited for");
        let from = Instant::now();
        let limit = Duration::from_secs(2);
        let pipe_ended_after = lines.recv_timeout(limit).ok().map(|()| from.elapsed());
        // The window is up when the pipe is looked at, or what the test shows is nothing: a launcher whose window did not start leaves no holder.
        let up = (0..500).any(|_| folder.join("window.up").exists() || {
            std::thread::sleep(Duration::from_millis(20));
            false
        });
        let alive = up && !folder.join("window.down").exists();
        std::fs::write(folder.join("end"), "").expect("the window to be told to end");
        for _ in 0..500 {
            if folder.join("window.down").exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let seconds = pipe_ended_after.map_or_else(|| "never".to_string(), |time| format!("{:.3}", time.as_secs_f64()));
        // On a line of its own: the harness has printed the name of the test, without a line end, before it runs.
        println!("\nREPORT launcher_ok={} pipe_ended_after={seconds} limit={:.3} window_alive={alive}", launcher_ended.success(), limit.as_secs_f64());
    }

    #[cfg(windows)]
    #[test]
    fn a_launcher_that_starts_the_window_leaves_the_pipe_that_ran_it_open_no_longer_than_it_runs() {
        struct Folder(PathBuf);
        impl Drop for Folder {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let folder = std::env::temp_dir().join(format!("cursio-launch-pipe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        let _folder = Folder(folder.clone());
        let log = std::fs::File::create(folder.join("shell.log")).expect("the log of the shell");
        let mut command = again(SHELL);
        command.env(FOLDER, &folder).stdin(Stdio::null()).stdout(Stdio::from(log.try_clone().expect("the log is shared"))).stderr(Stdio::from(log));
        let status = command.status().expect("the shell runs");
        let told = std::fs::read_to_string(folder.join("shell.log")).unwrap_or_default();
        let Some(report) = told.lines().find(|line| line.starts_with("REPORT ")) else {
            panic!("the shell ended with {status:?} and did not say what it saw of the pipe:\n{told}");
        };
        // What the shell saw, for a run that is looked at (`--nocapture`), and the seconds that the pipe took to its end after the launcher's.
        println!("{report}");
        let field = |name: &str| report.split_whitespace().find_map(|word| word.strip_prefix(name)?.strip_prefix('=')).unwrap_or_default();
        assert_eq!(field("launcher_ok"), "true", "the launcher of the test did not end well:\n{told}");
        assert_eq!(field("window_alive"), "true", "the window that the launcher started was not there when the pipe was looked at, which shows nothing:\n{told}");
        let (ended, limit) = (field("pipe_ended_after"), field("limit"));
        assert!(
            ended != "never",
            "the pipe of the shell was not at its end {limit} s after the launcher that ran had ended, and the window that it started is open: it holds the \
             write end that the launcher had as its standard output, and the shell reads until the last holder lets go\n{told}"
        );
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
