//! The Windows side of `stage`: a program that a test writes and then runs, or hands to something that runs it, for a system where a shell script is no program.
//!
//! `stage` writes a stand-in as a script that `sh` reads and gives it a mode that lets it run. Windows has no `sh` of its own and no mode to set: a file is a
//! program there by its ending, and a name with no ending is none (`os_exec::program_names`). So the twin of a stand-in is a batch file in a folder of the test's
//! own, named as an agent's program is when a package manager puts it there (`name.cmd`), which the command interpreter of the system runs. A program that
//! has to hold its image open (a stand-in that must still be running when the test looks) is a copy of one of the system's under a name of its own.
//!
//! A file is written whole, as `stage` writes one: to a name of its own in the same folder, and then put in its place, so that a reader that sees the name sees
//! all of it. There is no wait for a copy of the open file that a child holds, which is a fact of Linux: Windows does not let a file that is open for writing be
//! replaced, and the writer here has closed it.
//!
//! A stand-in that has to see its arguments as they were given (a batch file reads `=` and `,` as the end of a word, and quotes what it is given) is a small program of the
//! test's own, written out in the language of the tests and built once in a process by the compiler that builds them (`built`).
//!
//! `program` is the one entry for a test that must run on both systems: the text of a shell script for a Unix, the lines of a batch file for Windows.

use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::process::{Command, Stdio};
#[cfg(windows)]
use std::sync::Mutex;
#[cfg(windows)]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(windows)]
use std::time::{Duration, Instant};

/// A stand-in program called `name` in `dir`, for the system that runs the test: on a Unix the script `unix` (the whole text, `#!/bin/sh` line first) staged by
/// `stage::executable`, on Windows the lines `windows` of a batch file (`batch`). The path that comes back is the program's: `dir/name` on a Unix, `dir/name.cmd` on
/// Windows.
pub fn program(dir: &Path, name: &str, unix: &str, windows: &str) -> PathBuf {
    #[cfg(unix)]
    {
        let _ = windows;
        super::stage::executable(&dir.join(name), unix)
    }
    #[cfg(windows)]
    {
        let _ = unix;
        batch(dir, name, windows)
    }
}

/// So that two stagings in one process never share a name.
#[cfg(windows)]
static NEXT: AtomicU64 = AtomicU64::new(0);

/// How long `first_run` gives a program to end.
#[cfg(windows)]
const FIRST_RUN_WITHIN: Duration = Duration::from_secs(60);

/// `bytes` written to `path` whole: to a name of its own in the same folder, and put in its place by a rename. Panics when it cannot, as a test's own setup does.
#[cfg(windows)]
fn write_whole(path: &Path, bytes: &[u8]) -> PathBuf {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let name = path.file_name().unwrap_or_else(|| panic!("cannot stage {}: it has no file name", path.display()));
    let staged = folder.join(format!(".{}.{}.{}.stage", name.to_string_lossy(), std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    if let Err(error) = std::fs::write(&staged, bytes).and_then(|()| std::fs::rename(&staged, path)) {
        let _ = std::fs::remove_file(&staged);
        panic!("cannot stage {}: {error}", path.display());
    }
    path.to_path_buf()
}

/// A batch file `name.cmd` in `dir` (made if it is not there), with `lines` for its body after the line that turns the echo of its commands off, and a line end
/// of the system's own (`\r\n`) after each. The command interpreter runs it as it runs the program of an agent that was installed by a package manager.
#[cfg(windows)]
pub fn batch(dir: &Path, name: &str, lines: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap_or_else(|error| panic!("cannot make {}: {error}", dir.display()));
    let body = lines.replace("\r\n", "\n").replace('\n', "\r\n");
    write_whole(&dir.join(format!("{name}.cmd")), format!("@echo off\r\n{body}\r\n").as_bytes())
}

/// A file that a shell reads and the system does not run, with its text as it is (the line ends that it was written with: a `\r` before the end of a `#!/bin/sh`
/// line is a program that is not found). What git runs for a hook on Windows is one: it reads the first line, which names its shell, whatever the file is called
/// and whatever its mode.
#[cfg(windows)]
pub fn shell_script(path: &Path, text: impl AsRef<[u8]>) -> PathBuf {
    write_whole(path, text.as_ref())
}

/// A program `name` in `dir` that prints `count` bytes of `byte` and ends well, for the test of what is done with more than there is room for: the batch file prints
/// (`type`) a file beside it that holds them, so that it is the system's own program that writes the flood and not a loop of the batch file's.
#[cfg(windows)]
pub fn flood(dir: &Path, name: &str, byte: u8, count: usize) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap_or_else(|error| panic!("cannot make {}: {error}", dir.display()));
    let bytes = dir.join(format!("{name}.flood"));
    std::fs::write(&bytes, vec![byte; count]).unwrap_or_else(|error| panic!("cannot write {}: {error}", bytes.display()));
    batch(dir, name, &format!("type \"{}\"", bytes.display()))
}

/// Runs the program once, with no arguments and nothing to read, and waits for it to end (or for `FIRST_RUN_WITHIN`), whatever it says and however it ends: the
/// twin of `stage::first_run`, for a program that does nothing when it has nothing to read.
#[cfg(windows)]
pub fn first_run(program: &Path) {
    first_run_with(program, |_| {});
}

/// `first_run` for a program that must be told to end at once (a switch of its environment says that this run is only its first): `setup` is given the command
/// before it is started.
#[cfg(windows)]
pub fn first_run_with(program: &Path, setup: impl FnOnce(&mut Command)) {
    let mut command = crate::os_exec::command(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    setup(&mut command);
    let deadline = Instant::now() + super::slack_for(FIRST_RUN_WITHIN);
    let Ok(mut child) = crate::catalogue::spawn_until(&mut command, deadline) else { return };
    while Instant::now() < deadline {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(2)),
            _ => return,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// A program that the test writes out in the language of the tests and has the compiler that builds them make: `source` is the text of its `main`, and `name` is what this process
/// calls it. Each is built once in a process (into the folder of the process, which is taken away when it ends) and a copy of it is put in `dir` as `file`. None, with a line that
/// says so, where the compiler cannot be started (a test that cannot go on without a stand-in says it was left undone); a source that the compiler refuses is the test's own fault,
/// and it panics with what the compiler said.
#[cfg(windows)]
pub fn built(dir: &Path, file: &str, name: &str, source: &str) -> Option<PathBuf> {
    static BUILT: Mutex<Vec<(String, PathBuf)>> = Mutex::new(Vec::new());
    let mut built = BUILT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let program = match built.iter().find(|(known, _)| known == name) {
        Some((_, program)) => program.clone(),
        None => {
            let folder = super::scratch::process_dir(&format!("built-{name}"));
            std::fs::create_dir_all(&folder).unwrap_or_else(|error| panic!("cannot make {}: {error}", folder.display()));
            let (source_file, program) = (folder.join(format!("{name}.rs")), folder.join(format!("{name}.exe")));
            std::fs::write(&source_file, source).unwrap_or_else(|error| panic!("cannot write {}: {error}", source_file.display()));
            let beside_cargo = std::env::var_os("CARGO").map(|cargo| PathBuf::from(cargo).with_file_name("rustc.exe")).filter(|path| path.is_file());
            let mut command = crate::os_exec::command(beside_cargo.unwrap_or_else(|| PathBuf::from("rustc")));
            command.args(["--edition", "2021", "-C", "opt-level=0", "-C", "debuginfo=0", "-o"]).arg(&program).arg(&source_file);
            let Ok(done) = command.output() else {
                println!("SKIPPED: there is no compiler here to build the program {name}");
                return None;
            };
            assert!(done.status.success(), "the program {name} does not build:\n{}", String::from_utf8_lossy(&done.stderr));
            built.push((name.to_string(), program.clone()));
            program
        }
    };
    drop(built);
    let placed = dir.join(file);
    std::fs::create_dir_all(dir).unwrap_or_else(|error| panic!("cannot make {}: {error}", dir.display()));
    std::fs::copy(&program, &placed).unwrap_or_else(|error| panic!("cannot copy {} to {}: {error}", program.display(), placed.display()));
    Some(placed)
}

/// A program of the system, by its name, in the folder of the system's own programs.
#[cfg(windows)]
pub fn system_program(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32").join(name)
}

/// A copy of the program `system_name` of the system in `dir`, under `name`: a stand-in that has to keep running (`PING.EXE` with a long count) and that the test can
/// tell is running by its image (`runs`), for the file that a program runs from cannot be written while it runs.
#[cfg(windows)]
pub fn copy_of_system_program(dir: &Path, name: &str, system_name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap_or_else(|error| panic!("cannot make {}: {error}", dir.display()));
    let image = dir.join(name);
    std::fs::copy(system_program(system_name), &image).unwrap_or_else(|error| panic!("cannot copy {system_name} to {}: {error}", image.display()));
    image
}

/// Whether a program that runs from the file `image` is there: the system does not let a file that a program runs from be opened for writing, which is how a
/// program that was ended is told from one that was not, with no list of what runs.
#[cfg(windows)]
pub fn runs(image: &Path) -> bool {
    match std::fs::OpenOptions::new().write(true).open(image) {
        Ok(_) => false,
        Err(error) => matches!(error.raw_os_error(), Some(5 | 32)),
    }
}

/// The bash of Git for Windows, for a test that needs a POSIX shell to stand for a computer that has one (the far end of ssh): the one that stands beside the git that Cursio finds
/// (`limits::git_bash_beside`), and, for a git that is only a shim of a package manager (the `shims\git.exe` of scoop has nothing beside it), the one of the root that `git --exec-path`
/// leads to. None where there is no git of that kind: a test that cannot go on without it says so and is left undone.
#[cfg(windows)]
pub fn git_bash() -> Option<PathBuf> {
    let git = crate::disk::git()?;
    if let Some(bash) = crate::limits::git_bash_beside(&git) {
        return Some(bash);
    }
    let said = crate::os_exec::command(&git).arg("--exec-path").stdin(Stdio::null()).output().ok()?;
    let path = PathBuf::from(String::from_utf8_lossy(&said.stdout).trim());
    path.ancestors().skip(1).take(5).find_map(|root| [root.join("bin").join("bash.exe"), root.join("usr").join("bin").join("bash.exe")].into_iter().find(|bash| bash.is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;

    #[cfg(windows)]
    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    /// What a program that was run said, and how it ended.
    fn ran(program: &Path) -> (String, Option<i32>) {
        let mut command = crate::os_exec::command(program);
        command.stdin(std::process::Stdio::null());
        let out = command.output().unwrap();
        (String::from_utf8_lossy(&out.stdout).trim().to_string(), out.status.code())
    }

    #[test]
    fn a_stand_in_for_the_system_says_its_word_and_ends_with_its_code_whichever_system_runs_the_test() {
        let scratch = Scratch::new("stage-program");
        let dir = scratch.create().to_path_buf();
        let program = program(&dir, "says", "#!/bin/sh\necho word\nexit 3\n", "echo word\nexit /b 3");
        assert_eq!(ran(&program), ("word".to_string(), Some(3)));
        assert_eq!(program.file_name().unwrap(), if cfg!(windows) { "says.cmd" } else { "says" }, "a program is called by an ending that the system takes for one");
    }

    #[cfg(windows)]
    #[test]
    fn a_built_program_is_given_its_words_as_they_were_and_is_built_once_for_every_copy() {
        let scratch = Scratch::new("stage-built");
        let dir = scratch.create().to_path_buf();
        let source = "fn main() { for word in std::env::args().skip(1) { println!(\"[{word}]\"); } std::process::exit(5); }";
        let first = built(&dir.join("one"), "echo.exe", "stage-built-echo", source).expect("a compiler");
        let mut command = crate::os_exec::command(&first);
        command.args(["=https", "a,b;c", "two words", "", "50%"]).stdin(std::process::Stdio::null());
        let out = command.output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"), "[=https]\n[a,b;c]\n[two words]\n[]\n[50%]\n", "a program is given each word whole, which a batch file is not");
        assert_eq!(out.status.code(), Some(5));
        // The second is a copy of the first, not a second build: the source is not read again.
        let second = built(&dir.join("two"), "again.exe", "stage-built-echo", "this is not a program").expect("the one that was built");
        assert_eq!(std::fs::read(&first).unwrap(), std::fs::read(&second).unwrap());
        assert_ne!(first, second);
        // A source that does not build is the test's fault, and says so.
        let refused = std::panic::catch_unwind(|| built(&std::env::temp_dir(), "never.exe", "stage-built-bad", "fn main() { this is not rust }"));
        assert!(refused.is_err(), "a program that does not build is no stand-in");
    }

    #[cfg(windows)]
    #[test]
    fn a_batch_file_is_whole_with_the_line_ends_of_the_system_and_is_the_only_name_in_the_folder() {
        let scratch = Scratch::new("stage-batch");
        let dir = scratch.create().to_path_buf();
        let path = batch(&dir.join("not-made-yet"), "ends", "echo one\necho two\r\nexit /b 7");
        assert_eq!(std::fs::read(&path).unwrap(), b"@echo off\r\necho one\r\necho two\r\nexit /b 7\r\n");
        assert_eq!(names(path.parent().unwrap()), ["ends.cmd"], "no name of the staging is left");
        assert_eq!(ran(&path), ("one\r\ntwo".to_string(), Some(7)));
        // A name that is there already is replaced whole.
        batch(path.parent().unwrap(), "ends", "exit /b 0");
        assert_eq!(std::fs::read(&path).unwrap(), b"@echo off\r\nexit /b 0\r\n");
        assert_eq!(ran(&path).1, Some(0));
        assert_eq!(names(path.parent().unwrap()), ["ends.cmd"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_flood_is_as_many_bytes_of_the_one_byte_as_it_was_told_and_ends_well() {
        let scratch = Scratch::new("stage-flood");
        let dir = scratch.create().to_path_buf();
        let program = flood(&dir.join("not-made-yet"), "many", b'a', 300_000);
        let mut command = crate::os_exec::command(&program);
        command.stdin(std::process::Stdio::null());
        let out = command.output().unwrap();
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stdout.len(), 300_000);
        assert!(out.stdout.iter().all(|byte| *byte == b'a'), "nothing but the byte, and no line end that the batch file would add");
    }

    #[cfg(windows)]
    #[test]
    fn a_shell_script_is_written_with_the_line_feeds_it_was_given_and_no_other_name_is_left() {
        let scratch = Scratch::new("stage-shell-script");
        let dir = scratch.create().to_path_buf();
        let path = shell_script(&dir.join("pre-commit"), "#!/bin/sh\nexit 1\n");
        assert_eq!(std::fs::read(&path).unwrap(), b"#!/bin/sh\nexit 1\n", "a carriage return in the first line would make its shell a program that is not found");
        shell_script(&path, "#!/bin/sh\nexit 0\n");
        assert_eq!(std::fs::read(&path).unwrap(), b"#!/bin/sh\nexit 0\n");
        assert_eq!(names(&dir), ["pre-commit"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_staging_leaves_nothing_under_any_name() {
        let scratch = Scratch::new("stage-failed");
        let dir = scratch.create().to_path_buf();
        // The name is a folder: the rename is refused, and the staged file is taken away again.
        std::fs::create_dir(dir.join("taken")).unwrap();
        let refused = std::panic::catch_unwind(|| {
            let _ = write_whole(&dir.join("taken"), b"x");
        });
        assert!(refused.is_err(), "a name that is a folder is no program");
        assert_eq!(names(&dir), ["taken"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_first_run_has_ended_when_it_comes_back_and_a_program_that_is_not_there_is_no_error() {
        let scratch = Scratch::new("stage-first-run");
        let dir = scratch.create().to_path_buf();
        let program = batch(&dir, "marks", "echo x>> \"%~dp0ran.txt\"");
        first_run(&program);
        assert_eq!(std::fs::read_to_string(dir.join("ran.txt")).unwrap().trim(), "x", "it ran once and had ended when the call came back");
        first_run_with(&program, |command| {
            command.env("CURSIO_STAGE_FIRST_RUN", "1");
        });
        assert_eq!(std::fs::read_to_string(dir.join("ran.txt")).unwrap().lines().count(), 2);
        first_run(&dir.join("not-there.cmd"));
    }

    #[cfg(windows)]
    #[test]
    fn the_image_of_a_copy_of_a_system_program_is_held_while_it_runs_and_free_after() {
        let scratch = Scratch::new("stage-image");
        let dir = scratch.create().to_path_buf();
        let image = copy_of_system_program(&dir, "waits.exe", "PING.EXE");
        assert!(!runs(&image), "a program that was never started is not running");
        let mut command = crate::os_exec::command(&image);
        command.args(["-n", "120", "127.0.0.1"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = command.spawn().unwrap();
        let began = Instant::now();
        while !runs(&image) && began.elapsed() < super::super::slack_for(Duration::from_secs(10)) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(runs(&image), "the image is held while the program runs");
        child.kill().unwrap();
        child.wait().unwrap();
        let ended = Instant::now();
        while runs(&image) && ended.elapsed() < super::super::slack_for(Duration::from_secs(10)) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!runs(&image), "and let go of when it has ended");
    }

    #[cfg(windows)]
    #[test]
    fn the_bash_of_git_for_windows_is_found_where_there_is_one_and_runs_a_line_of_sh() {
        let Some(bash) = git_bash() else {
            println!("SKIPPED: there is no Git for Windows with a bash here");
            return;
        };
        assert!(bash.is_file(), "{}", bash.display());
        assert_eq!(bash.file_name().unwrap().to_string_lossy().to_ascii_lowercase(), "bash.exe");
        let mut command = crate::os_exec::command(&bash);
        command.args(["-c", "echo one two | tr a-z A-Z"]).stdin(Stdio::null());
        assert_eq!(String::from_utf8_lossy(&command.output().unwrap().stdout).trim(), "ONE TWO");
    }
}
