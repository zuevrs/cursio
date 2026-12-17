//! The shell of a pane on Windows, started as a pane starts it (`spawn_shell`) on a real pseudo-console: each shell that this Windows has is
//! typed `exit` with a code and ends with that code, a pane is given the environment of a pane and the PATH that has the folder of `cursio.exe`
//! first, and a shell that is not there is told in words. The shells are the ones of the system (`cmd`, Windows PowerShell, and PowerShell 7
//! where the PATH has it); a pane here never starts an agent. Every wait has a limit, and what came is in the failure.

use super::*;
use crate::shellint::Plan;
use crate::testkit::slack_for;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub(super) fn patience() -> Duration {
    slack_for(Duration::from_secs(60))
}

/// A console wide enough that no line of `set` is folded: the PATH of a laptop is long.
fn size() -> Size {
    Size { cols: 4000, rows: 30, cell_w: 8, cell_h: 16 }
}

/// Everything the screen gives until it ends, as text, and whether it did end within `patience`.
fn read_to_the_end(master: &WinPtyHandle) -> (String, bool) {
    let deadline = Instant::now() + patience();
    let mut all = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        if Instant::now() >= deadline {
            return (String::from_utf8_lossy(&all).into_owned(), false);
        }
        match master.read_timeout(&mut buffer, 100) {
            Some(0) => return (String::from_utf8_lossy(&all).into_owned(), true),
            Some(count) => all.extend_from_slice(&buffer[..count]),
            None => {}
        }
    }
}

pub(super) fn system32(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
}

/// The shells of this Windows that are there, with what each is started with so that no profile of the person is read, and the code it is told to leave with.
fn shells_here() -> Vec<(&'static str, PathBuf, Vec<&'static str>, i32)> {
    let mut found = Vec::new();
    match crate::agents::find("pwsh", &crate::agents::search_dirs()) {
        Some(pwsh) => found.push(("pwsh", pwsh, vec!["-NoLogo", "-NoProfile"], 11)),
        None => println!("SKIPPED: PowerShell 7 (pwsh) is not on the PATH of this machine, so its start is not held here"),
    }
    found.push(("powershell", system32(r"WindowsPowerShell\v1.0\powershell.exe"), vec!["-NoLogo", "-NoProfile"], 12));
    found.push(("cmd", system32("cmd.exe"), vec!["/d"], 13));
    found.retain(|(name, path, _, _)| {
        let there = path.is_file();
        if !there {
            println!("SKIPPED: {name} is not at {}", path.display());
        }
        there
    });
    found
}

#[test]
fn each_shell_that_this_windows_has_starts_as_a_pane_starts_it_and_ends_with_the_code_it_is_told_to_exit_with() {
    let shells = shells_here();
    assert!(shells.iter().any(|(name, ..)| *name == "cmd"), "cmd is on every Windows");
    for (name, path, args, code) in shells {
        let plan = Plan { args: args.iter().map(|word| word.to_string()).collect(), ..Plan::default() };
        let mut spawned = spawn_shell(&path.to_string_lossy(), None, size(), &[], false, &plan).unwrap_or_else(|error| panic!("{name} did not start: {error}"));
        wait_for_prompt(&spawned.master, patience());
        {
            use std::io::Write as _;
            let mut keyboard = &spawned.master;
            keyboard.write_all(format!("exit {code}\r").as_bytes()).expect("the keys go in");
        }
        let deadline = Instant::now() + patience();
        let status = loop {
            if let Some(status) = spawned.child.try_wait().expect("the shell can be asked") {
                break status;
            }
            assert!(Instant::now() < deadline, "{name} did not end after `exit {code}`");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(exit_code(status), code, "{name} ends with the code it was told to exit with");
        let (_, ended) = read_to_the_end(&spawned.master);
        assert!(ended, "the screen of {name} did not end with the shell");
    }
}

#[test]
fn a_pane_is_given_the_environment_of_a_pane_and_the_path_that_has_the_folder_of_cursio_exe_first() {
    let inherited = std::env::var("PATH").expect("the PATH of the process that runs the tests");
    let exe = r"C:\Fake Apps\Cursio\cursio.exe";
    let path = crate::command_link::panes::exe_folder_in_front(exe, &inherited).expect("the folder goes in front of a PATH that has none of it");
    let plan = Plan { env: vec![("PATH".to_string(), path)], args: ["/d", "/c", "set"].map(String::from).to_vec(), ..Plan::default() };
    let extra = [("CURSIO_PANE", "7".to_string()), ("CURSIO_BIN", exe.to_string())];
    let spawned = spawn_shell(&system32("cmd.exe").to_string_lossy(), None, size(), &extra, false, &plan).expect("cmd starts");
    let (seen, ended) = read_to_the_end(&spawned.master);
    assert!(ended, "{seen:?}");
    let value = |name: &str| {
        seen.lines().find_map(|line| {
            let (found, value) = line.trim_end().split_once('=')?;
            found.eq_ignore_ascii_case(name).then(|| value.to_string())
        })
    };
    assert_eq!(value("TERM_PROGRAM").as_deref(), Some("Cursio"), "{seen:?}");
    assert_eq!(value("COLORTERM").as_deref(), Some("truecolor"));
    assert_eq!(value("TERM").as_deref(), Some("xterm-256color"));
    assert_eq!(value("CURSIO_PANE").as_deref(), Some("7"));
    assert_eq!(value("CURSIO_BIN").as_deref(), Some(exe));
    let path = value("PATH").expect("a pane has a PATH");
    assert!(path.starts_with(r"C:\Fake Apps\Cursio;"), "the folder of cursio.exe is first: {path}");
    assert!(path.ends_with(&inherited), "and the rest is what the PATH was");
    assert_eq!(seen.lines().filter(|line| line.to_ascii_uppercase().starts_with("PATH=")).count(), 1, "one PATH, whatever case the system wrote its name in");
}

/// A pane that is begun in a folder works in it, whatever the folder is called and however its path is written: the shell is asked where it is and for a file by a name that has no folder in it,
/// in folders that hold a file of that name with other words in each. A folder that is not there is no error and no other folder of the person's: the shell begins where the server is
/// (`spawn_shell` leaves the folder out), which is why a window never takes the start of a pane for proof that it works in the folder it was asked for (`workspace::thread_attach`).
#[test]
fn a_pane_begun_in_a_folder_works_in_it_by_every_spelling_beside_folders_with_the_same_files_and_a_folder_that_is_gone_is_the_servers_own() {
    let work = crate::testkit::scratch::Scratch::new("pane-in-folder");
    let root = crate::os_fs::canonical(work.create()).expect("the folder of the test is there");
    let names = [("with spaces", "PLAN-OF-SPACES"), ("Мой проект \u{2014} app é 日本", "PLAN-OF-LETTERS"), ("beside", "PLAN-OF-BESIDE")];
    for (name, words) in names {
        std::fs::create_dir_all(root.join(name).join("notes")).unwrap();
        std::fs::write(root.join(name).join("notes").join("plan.txt"), words).unwrap();
    }
    // What the shell says when it begins in `folder` and is asked for its own folder and for the file `notes\plan.txt`.
    let seen_in = |folder: &std::path::Path| -> String {
        let plan = Plan { args: ["/d", "/c", "cd & type notes\\plan.txt"].map(String::from).to_vec(), ..Plan::default() };
        let spawned = spawn_shell(&system32("cmd.exe").to_string_lossy(), Some(folder), size(), &[], false, &plan).unwrap_or_else(|error| panic!("cmd did not start in {folder:?}: {error}"));
        let (seen, ended) = read_to_the_end(&spawned.master);
        assert!(ended, "{folder:?}: {seen:?}");
        seen
    };
    let written = |name: &str| root.join(name).to_string_lossy().into_owned();
    for (name, words) in names {
        let spellings = [
            ("as the disk has it", root.join(name)),
            ("with slashes", PathBuf::from(written(name).replace('\\', "/"))),
            ("in capitals", PathBuf::from(written(name).to_uppercase())),
            ("with a separator at its end", PathBuf::from(format!("{}\\", written(name)))),
        ];
        for (how, folder) in spellings {
            let seen = seen_in(&folder);
            assert!(seen.contains(words), "{name}, {how}: the shell found the file of its own folder ({words}): {seen:?}");
            for (other, other_words) in names {
                assert!(other == name || !seen.contains(other_words), "{name}, {how}: the shell read the file of {other}: {seen:?}");
            }
        }
    }
    let here = std::env::current_dir().expect("the folder of the test").to_string_lossy().into_owned();
    let seen = seen_in(&root.join("was-here"));
    assert!(seen.to_lowercase().contains(&here.to_lowercase()), "a folder that is gone does not stop the shell: it begins where the server is ({here}): {seen:?}");
    assert!(!seen.contains("PLAN-OF"), "and it finds no file of another folder there: {seen:?}");
}

#[test]
fn a_shell_that_is_not_there_is_told_in_words_and_no_pane_starts() {
    let gone = std::env::temp_dir().join("no-such-folder-for-a-shell").join("shell.exe");
    let shell = gone.to_string_lossy().into_owned();
    let error = spawn_shell(&shell, None, size(), &[], false, &Plan::default()).err().expect("a shell that is not there does not start");
    assert_eq!(error.to_string(), format!("cannot start {shell}: it is not there"));
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}

/// An agent that a Thread finds in a folder that the PATH of the process lacks (a folder that an installer made after this program began, or one that no PATH names, like `npm` under the roaming folder) is typed by its bare name in
/// a pane, which has the PATH that `path_on_windows` gives: the folder of the agent is behind what the PATH of the process has. The same line in a pane that has the PATH of the process alone finds nothing, which is what the folder
/// makes the difference of. `cmd` is typed the name, and Windows PowerShell the line that Cursio types for a shim of npm (`cmd /c NAME`).
#[test]
fn a_pane_finds_by_its_name_the_agent_that_a_thread_starts_from_a_folder_that_the_path_of_the_process_lacks() {
    let work = crate::testkit::scratch::Scratch::new("pane-agent-folder");
    let root = crate::os_fs::canonical(work.create()).expect("the folder of the test is there");
    let bin = root.join("Ann Lee").join("AppData").join("npm");
    std::fs::create_dir_all(&bin).unwrap();
    crate::testkit::stage_windows::shell_script(&bin.join("agentx.cmd"), "@echo off\r\necho THE-AGENT-RAN-FROM-%~dp0\r\n");
    // What a Thread starts: the file that Cursio finds for the name in the folders that it looks in, of which this is one.
    let started = crate::agents::find("agentx", std::slice::from_ref(&bin)).expect("Cursio finds the shim by its name");
    assert_eq!(started, bin.join("agentx.cmd"));
    // The PATH of a process that began before the folder was on any PATH: the folders of the system and no more.
    let windows = system32("cmd.exe").parent().and_then(|folder| folder.parent()).expect("the folders of the system").to_path_buf();
    let system = format!("{};{}", windows.join("System32").display(), windows.display());
    let folder = bin.to_string_lossy().into_owned();
    let pane = crate::command_link::panes::path_on_windows(r"C:\Fake Apps\Cursio\cursio.exe", &system, std::slice::from_ref(&folder)).expect("the folder of the agent is put behind the PATH");
    assert_eq!(pane, format!(r"C:\Fake Apps\Cursio;{system};{folder}"));
    let marker = "THE-AGENT-RAN-FROM-";
    let said_by = |shell: &std::path::Path, args: &[&str], path: &str| -> String {
        let plan = Plan { env: vec![("PATH".to_string(), path.to_string())], args: args.iter().map(|word| word.to_string()).collect(), ..Plan::default() };
        let spawned = spawn_shell(&shell.to_string_lossy(), None, size(), &[], false, &plan).unwrap_or_else(|error| panic!("{} did not start: {error}", shell.display()));
        let (seen, ended) = read_to_the_end(&spawned.master);
        assert!(ended, "{seen:?}");
        seen
    };
    let ran_from_the_folder = |seen: &str| seen.contains(marker) && seen.to_lowercase().contains(&format!("{}\\", folder.to_lowercase()));
    let cmd = system32("cmd.exe");
    let args = ["/d", "/c", "agentx"];
    let without = said_by(&cmd, &args, &system);
    assert!(!without.contains(marker), "a pane that has the PATH of the process alone does not find the agent: {without:?}");
    let with = said_by(&cmd, &args, &pane);
    assert!(ran_from_the_folder(&with), "a pane that has the folder behind its PATH runs the shim that a Thread starts: {with:?}");
    let powershell = system32(r"WindowsPowerShell\v1.0\powershell.exe");
    if !powershell.is_file() {
        println!("SKIPPED: Windows PowerShell is not at {}", powershell.display());
        return;
    }
    let typed = crate::os_shell::start_line_for(&powershell, "agentx", |name| crate::agents::find(name, std::slice::from_ref(&bin)));
    assert_eq!(typed, "cmd /c agentx", "a shim of npm is typed to PowerShell through cmd, which runs the shim and not a script beside it");
    let args = ["-NoLogo", "-NoProfile", "-Command", typed.as_str()];
    let without = said_by(&powershell, &args, &system);
    assert!(!without.contains(marker), "PowerShell with the PATH of the process alone does not find the agent: {without:?}");
    let with = said_by(&powershell, &args, &pane);
    assert!(ran_from_the_folder(&with), "PowerShell with the folder behind its PATH runs the shim that a Thread starts: {with:?}");
}
