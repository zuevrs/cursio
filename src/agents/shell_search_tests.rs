//! What the two shells of a pane run for a bare name, held against the file that Cursio's own lookup picks for the same name (`find`). A Thread starts the file that `find` picks, and the Terminal is typed the
//! name and takes a file by the rules of its shell, so the two must be one file wherever the folders and the endings are many, or a Thread and a pane of one agent run two programs. The shells are the system's
//! own (`cmd` and Windows PowerShell, given a line as a pane's shell is: `os_shell::command_args` and `push_line`), started with a PATH of folders that the test made, with no profile, and with an account of the
//! test's own (every variable that names a folder of a profile names one of the test's). The programs are fake, and each says which file it is (`ran:FILE`): nothing of an agent is started.
//!
//! What the two shells do, as it was watched on a real Windows and as these tests keep it: a folder of the PATH is looked in whole before the next one, so a shim in the first beats an exe in the second;
//! inside a folder the endings of `PATHEXT` are tried in its order (`.EXE` before `.BAT` before `.CMD`); `cmd` runs no file that has no ending, and no `.ps1`; `cmd` looks in the folder it is in before the PATH
//! and PowerShell never does; PowerShell takes a `.ps1` before any other ending, and a PC that has not allowed scripts (the default) refuses it and does not go on to the shim beside it, which is why a pane of
//! PowerShell is typed `cmd /c NAME` for a shim of npm (`os_shell::start_line_for`). A bare name is never asked of PowerShell where a file with no ending stands in the PATH: it hands such a file to the shell of the
//! desktop, which opens a window that asks what to open it with, and a test must not open one.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows::{built, shell_script, system_program};
use std::cell::Cell;
use std::process::{Command, Output, Stdio};

/// The program that says which file it is: a copy of it called `x.exe` prints the way to that copy.
const WHO: &str = r#"fn main() { println!("ran:{}", std::env::current_exe().unwrap().display()); }"#;

/// A batch file that says which file it is, in the code page that the test reads (UTF-8), so that a folder with letters of a person's own is told as it is.
const BATCH: &str = "@echo off\r\nchcp 65001 >nul\r\necho ran:%~f0\r\n";

fn cmd() -> PathBuf {
    system_program("cmd.exe")
}

fn powershell() -> PathBuf {
    system_program(r"WindowsPowerShell\v1.0\powershell.exe")
}

/// The file that a program said it was (`ran:FILE`), as the disk names it; none where no program said so (a shell that found nothing to run, or a script that says no file).
fn who_ran(output: &Output) -> Option<PathBuf> {
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    let line = said.lines().find_map(|line| line.trim().strip_prefix("ran:"))?;
    crate::os_fs::canonical(line.trim()).ok()
}

/// A way as the disk names it, for two ways to one file to be told equal.
fn on_disk(way: Option<PathBuf>) -> Option<PathBuf> {
    way.and_then(|way| crate::os_fs::canonical(way).ok())
}

/// The endings that the PATHEXT of this process names, lower case.
fn endings() -> Vec<String> {
    std::env::var("PATHEXT").unwrap_or_default().to_lowercase().split(';').map(str::to_string).collect()
}

/// Whether the endings of this PC are in the order that Windows ships (`.EXE`, `.BAT`, `.CMD`), which is the order that the files named in the cases below are for. A PC that changed it is held to the
/// answer being the same for both ways and not to the file.
fn pathext_is_usual() -> bool {
    let list = endings();
    let at = |ending: &str| list.iter().position(|have| have == ending);
    matches!((at(".exe"), at(".bat"), at(".cmd")), (Some(first), Some(second), Some(third)) if first < second && second < third)
}

/// One set of folders of a PATH: the files of each, in the order of the PATH.
struct Case {
    what: &'static str,
    folders: &'static [&'static [&'static str]],
    /// Whether a pane of PowerShell is asked as well: a script of PowerShell alone is a program that PowerShell runs by its name and that Cursio does not look for.
    powershell_too: bool,
    /// The file that is the program, as its folder and its name, where the endings of the PC are the usual ones.
    program: Option<(usize, &'static str)>,
}

const CASES: &[Case] = &[
    Case { what: "one shim", folders: &[&["x.cmd"]], powershell_too: true, program: Some((0, "x.cmd")) },
    Case { what: "two shims in two folders: the first folder's runs and the other is a second copy", folders: &[&["x.cmd"], &["x.cmd"]], powershell_too: true, program: Some((0, "x.cmd")) },
    Case { what: "a shim in the first folder and an exe in the second: the folder comes before the ending", folders: &[&["x.cmd"], &["x.exe"]], powershell_too: true, program: Some((0, "x.cmd")) },
    Case { what: "an exe and a shim in one folder: the ending that PATHEXT names first", folders: &[&["x.cmd", "x.exe"]], powershell_too: true, program: Some((0, "x.exe")) },
    Case { what: "a bat and a cmd in one folder", folders: &[&["x.cmd", "x.bat"]], powershell_too: true, program: Some((0, "x.bat")) },
    Case { what: "what npm writes for one program: a script with no ending, the shim and a script of PowerShell", folders: &[&["x", "x.cmd", "x.ps1"]], powershell_too: true, program: Some((0, "x.cmd")) },
    Case { what: "a file with no ending in the first folder is no program, and the shim in the second is", folders: &[&["x"], &["x.cmd"]], powershell_too: true, program: Some((1, "x.cmd")) },
    Case { what: "an empty first folder", folders: &[&[], &["x.exe"]], powershell_too: true, program: Some((1, "x.exe")) },
    Case { what: "a script of PowerShell alone is no program of cmd", folders: &[&["x.ps1"]], powershell_too: false, program: None },
    Case { what: "no program at all", folders: &[&[]], powershell_too: true, program: None },
];

/// The test's own world: a folder to work in that has nothing of the name, an account for the shells to be of, and the program that says which file it is (none where there is no compiler, which a test says and
/// leaves undone).
struct World {
    _scratch: Scratch,
    root: PathBuf,
    work: PathBuf,
    account: PathBuf,
    who: Option<PathBuf>,
    made: Cell<usize>,
}

impl World {
    fn new(name: &str) -> World {
        let scratch = Scratch::new(name);
        let root = crate::os_fs::canonical(scratch.create()).expect("the folder of the test is there");
        let (work, account) = (root.join("work here"), root.join("account"));
        for dir in [&work, &account] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let who = built(&root, "who.exe", "shell_search_who", WHO);
        World { _scratch: scratch, root, work, account, who, made: Cell::new(0) }
    }

    /// A new folder, with a space in its name, that has the files `files`, each of the kind that goes with its ending: a batch file for `.cmd` and `.bat`, a copy of the program that says which file it is for `.exe`, a
    /// script of PowerShell for `.ps1`, and for no ending the script that npm leaves for a shell that is neither (which `cmd` cannot run).
    fn folder(&self, files: &[&str]) -> PathBuf {
        let at = self.made.get();
        self.made.set(at + 1);
        let dir = self.root.join(format!("path {at}"));
        std::fs::create_dir_all(&dir).unwrap();
        for file in files {
            let place = dir.join(file);
            match file.rsplit_once('.').map(|(_, ending)| ending) {
                Some("exe") => {
                    std::fs::copy(self.who.as_ref().expect("a test that makes an exe has the program that says which file it is"), dir.join(file)).unwrap();
                }
                Some("cmd" | "bat") => {
                    shell_script(&place, BATCH);
                }
                Some("ps1") => {
                    shell_script(&place, "Write-Output 'ran:the script of PowerShell'\r\n");
                }
                _ => {
                    shell_script(&place, "#!/bin/sh\necho 'ran:the script that npm leaves for a shell of another kind'\n");
                }
            }
        }
        dir
    }

    /// `program` made ready to run as a shell of a pane is: the PATH `dirs` and then the system's, the folder to work in, no console of its own, nothing to read and an account of the test's own.
    fn shell(&self, program: &Path, dirs: &[PathBuf]) -> Command {
        let system = system_program("cmd.exe").parent().expect("cmd.exe is in a folder").to_path_buf();
        let windows = system.parent().expect("the folder of the system's programs is in one").to_path_buf();
        let path = std::env::join_paths(dirs.iter().cloned().chain([system, windows])).expect("folders that can stand on a PATH");
        let mut command = crate::os_exec::command(program);
        command.current_dir(&self.work).env("PATH", path).env_remove("NoDefaultCurrentDirectoryInExePath").stdin(Stdio::null());
        for name in ["USERPROFILE", "APPDATA", "LOCALAPPDATA", "TEMP", "TMP"] {
            command.env(name, &self.account);
        }
        command
    }

    /// What the shell `shell` said and did for the line `line`, given as a pane's shell is given a line.
    fn run(&self, shell: &Path, dirs: &[PathBuf], line: &str) -> Output {
        let mut command = self.shell(shell, dirs);
        command.args(crate::os_shell::command_args(shell));
        crate::os_shell::push_line(&mut command, shell, line);
        command.output().expect("the shell of the system starts")
    }

    /// What `program` said, started by its own way as a Thread starts it, with `dirs` for the PATH that it is given.
    fn start(&self, program: &Path, dirs: &[PathBuf]) -> Output {
        self.shell(program, dirs).output().expect("the program starts")
    }

    /// The file that the shell `shell` runs for the line that a pane of it is typed for the program `x` (`start_line_for`), held to the file that a Thread starts for it (`find`) in the folders of `case`.
    fn check(&self, shell: &Path, case: &Case) {
        let has_ps1 = case.folders.iter().flat_map(|files| files.iter()).any(|file| file.ends_with(".ps1"));
        if has_ps1 && endings().iter().any(|ending| ending == ".ps1") {
            println!("SKIPPED: {}: the PATHEXT of this PC names .ps1, which cmd hands to what the desktop opens it with, and that is a window", case.what);
            return;
        }
        let dirs: Vec<PathBuf> = case.folders.iter().map(|files| self.folder(files)).collect();
        let found = |name: &str| crate::agents::find(name, &dirs);
        let thread = on_disk(found("x"));
        let typed = crate::os_shell::start_line_for(shell, "x", found);
        let pane = who_ran(&self.run(shell, &dirs, &typed));
        assert_eq!(pane, thread, "{}: the line {typed:?} ran {pane:?} in {}, and a Thread starts {thread:?}", case.what, shell.display());
        if pathext_is_usual() {
            let program = case.program.map(|(folder, file)| dirs[folder].join(file));
            assert_eq!(pane, on_disk(program), "{}", case.what);
        }
    }
}

#[test]
fn cmd_runs_for_a_bare_name_the_file_that_cursio_finds_wherever_the_folders_and_the_endings_are_many() {
    let world = World::new("shell-search-cmd");
    if world.who.is_none() {
        return;
    }
    for case in CASES {
        world.check(&cmd(), case);
    }
}

#[test]
fn a_pane_of_windows_powershell_runs_the_line_that_cursio_types_for_a_name_as_the_file_that_a_thread_starts() {
    let shell = powershell();
    if !shell.is_file() {
        println!("SKIPPED: Windows PowerShell is not at {}", shell.display());
        return;
    }
    let world = World::new("shell-search-powershell");
    if world.who.is_none() {
        return;
    }
    for case in CASES.iter().filter(|case| case.powershell_too) {
        world.check(&shell, case);
    }
    // The line is what makes it so: for the shim of npm it is `cmd /c NAME`, which runs the shim and not the script of PowerShell that stands beside it, and for an exe it is the name.
    let dirs = vec![world.folder(&["x", "x.cmd", "x.ps1"]), world.folder(&["x.exe"])];
    let found = |name: &str| crate::agents::find(name, &dirs);
    assert_eq!(crate::os_shell::start_line_for(&shell, "x", found), "cmd /c x");
    let dirs = vec![world.folder(&["x.exe"]), world.folder(&["x.cmd"])];
    let found = |name: &str| crate::agents::find(name, &dirs);
    assert_eq!(crate::os_shell::start_line_for(&shell, "x", found), "x");
}

#[test]
fn cmd_looks_in_its_own_folder_before_the_path_and_powershell_never_does_and_a_thread_starts_the_file_it_found_whatever_stands_about_it() {
    let world = World::new("shell-search-folder");
    if world.who.is_none() {
        return;
    }
    let on_the_path = world.folder(&["x.exe"]);
    let dirs = vec![on_the_path.clone()];
    let found = crate::agents::find("x", &dirs).expect("the program of the PATH is found");
    assert_eq!(on_disk(Some(found.clone())), on_disk(Some(on_the_path.join("x.exe"))));
    // The folder that the pane is in holds a shim of the same name, as a project's own does.
    let planted = shell_script(&world.work.join("x.cmd"), BATCH);
    assert_eq!(who_ran(&world.run(&cmd(), &dirs, "x")), on_disk(Some(planted)), "cmd looks in the folder it is in before the PATH");
    let powershell = powershell();
    if powershell.is_file() {
        assert_eq!(who_ran(&world.run(&powershell, &dirs, "x")), on_disk(Some(found.clone())), "PowerShell never looks in the folder it is in");
    }
    // A Thread starts the file that was found, by its way: neither what stands in the folder it works in (the shim above) nor what the PATH that the program is given has first is what runs.
    let decoys = world.folder(&["x.exe", "x.cmd"]);
    assert_eq!(who_ran(&world.start(&found, std::slice::from_ref(&decoys))), on_disk(Some(found.clone())), "an exe");
    let shim_dir = world.folder(&["x.cmd"]);
    let shim = crate::agents::find("x", std::slice::from_ref(&shim_dir)).expect("the shim is found");
    assert_eq!(who_ran(&world.start(&shim, std::slice::from_ref(&decoys))), on_disk(Some(shim)), "a shim");
}

#[test]
fn a_copy_of_a_program_is_told_once_however_its_folder_is_spelt_and_the_copies_follow_the_order_of_the_path() {
    let world = World::new("shell-search-copies");
    let (ahead, behind) = (world.folder(&["x.cmd"]), world.folder(&["x.cmd"]));
    let in_capitals = PathBuf::from(ahead.to_string_lossy().to_uppercase());
    let with_a_separator = PathBuf::from(format!("{}\\", ahead.display()));
    let path_before = std::env::var_os("PATH");
    // The folder that comes first is named again, in capitals and with a separator at its end, after the one that comes second.
    let copies = crate::agents::find_all("x", &[ahead.clone(), behind.clone(), in_capitals, with_a_separator]);
    let told: Vec<Option<PathBuf>> = copies.into_iter().map(|copy| on_disk(Some(copy))).collect();
    assert_eq!(told, [on_disk(Some(ahead.join("x.cmd"))), on_disk(Some(behind.join("x.cmd")))], "the first folder of the PATH is the copy that runs, and each copy is told once");
    assert_eq!(std::env::var_os("PATH"), path_before, "looking for the copies changes no PATH");
}
