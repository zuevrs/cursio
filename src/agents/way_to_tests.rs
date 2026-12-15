//! `way_to`: the program that a door runs for a name that a file or a setting gave (fix114 q1). A bare name is a way from the root that `find`
//! found in the places handed in, or nothing; it is never left bare for the system to look up.

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

#[cfg(unix)]
#[test]
fn a_bare_name_is_the_way_to_the_first_place_that_has_it() {
    let scratch = Scratch::new("way-to-found");
    let (first, second) = (scratch.path().join("first"), scratch.path().join("second"));
    std::fs::create_dir_all(&first).unwrap();
    std::fs::create_dir_all(&second).unwrap();
    stage::executable(&second.join("tool"), "#!/bin/sh\n");
    assert_eq!(way_to("tool", &[first.clone(), second.clone()]), Some(second.join("tool")));
    stage::executable(&first.join("tool"), "#!/bin/sh\n");
    assert_eq!(way_to("tool", &[first.clone(), second]), Some(first.join("tool")), "the first of the places wins");
}

#[test]
fn a_bare_name_that_no_place_has_is_no_program() {
    let scratch = Scratch::new("way-to-none");
    let folder = scratch.create().to_path_buf();
    assert_eq!(way_to("tool", std::slice::from_ref(&folder)), None);
    assert_eq!(way_to("tool", &[]), None);
    assert_eq!(way_to("", &[folder]), None, "an empty name is not one");
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_named_from_the_root_is_no_place() {
    let scratch = Scratch::new("way-to-relative");
    let folder = scratch.create();
    stage::executable(&folder.join("tool"), "#!/bin/sh\n");
    // `.` and `bin` are the folder that the child happens to start in: the program stood there, and a relative place is never searched.
    assert_eq!(way_to("tool", &[PathBuf::from("."), PathBuf::from("bin"), PathBuf::new()]), None);
}

#[test]
fn a_name_with_a_slash_is_run_as_it_says() {
    assert_eq!(way_to("/opt/homebrew/bin/codex", &[]), Some(PathBuf::from("/opt/homebrew/bin/codex")));
    assert_eq!(way_to("tools/server", &[]), Some(PathBuf::from("tools/server")), "a way of the person's own, as it says");
}

/// The global programs of npm are in `npm` under `%APPDATA%` on Windows, and that folder is a place to look in whether or not the PATH of the program names it: Node's installer puts it on the PATH,
/// but what began before that never saw it, and an agent that npm had installed was said not to be installed (build263b).
#[cfg(windows)]
#[test]
fn on_windows_npms_own_folder_is_a_place_to_look_in_though_the_path_does_not_name_it() {
    let npm = crate::os_paths::config_dir().join("npm");
    let places = search_dirs_of_the_process_by(true);
    assert!(places.contains(&npm), "the places: {places:?}");
}

/// The cards on Windows, in a folder that has a space and letters that are not ASCII in its name (a person called Иван Петров): an agent's program is found by its bare name as `<name>.exe` and as
/// `<name>.cmd` (what npm and the agents' own installers put there), the first of the endings of `PATHEXT` winning where both are there. A `.ps1` alone is no program that the system starts by a name
/// (`CreateProcess` does not run a script of PowerShell, and `PATHEXT` has no `.PS1`), so the card says that it is not installed, which no installer of the nine leaves as the only file (npm and bun write a
/// `.cmd` or an `.exe` beside it).
#[cfg(windows)]
#[test]
fn each_card_s_program_is_found_as_an_exe_and_as_a_cmd_in_a_folder_with_a_space_and_cyrillic_letters_and_not_as_a_ps1_alone() {
    let scratch = Scratch::new("cards-forms");
    let base = scratch.path().join("Иван Петров").join("Application Data");
    let mut seen = 0;
    for id in crate::vendors::VendorId::ALL {
        let program = id.spec().tui_binary;
        let place = |form: &str| {
            let dir = base.join(id.spec().key).join(form);
            std::fs::create_dir_all(&dir).unwrap();
            dir
        };
        let (exe, cmd, ps1, both) = (place("exe"), place("cmd"), place("ps1"), place("both"));
        std::fs::write(exe.join(format!("{program}.exe")), "").unwrap();
        std::fs::write(cmd.join(format!("{program}.cmd")), "@echo off\r\n").unwrap();
        std::fs::write(ps1.join(format!("{program}.ps1")), "").unwrap();
        std::fs::write(both.join(format!("{program}.cmd")), "@echo off\r\n").unwrap();
        std::fs::write(both.join(format!("{program}.exe")), "").unwrap();
        assert_eq!(find(program, std::slice::from_ref(&exe)), Some(exe.join(format!("{program}.exe"))), "{id:?}: an .exe");
        assert_eq!(find(program, std::slice::from_ref(&cmd)), Some(cmd.join(format!("{program}.cmd"))), "{id:?}: a .cmd");
        assert_eq!(find(program, std::slice::from_ref(&ps1)), None, "{id:?}: a .ps1 alone is not a program that the system starts by its name");
        assert_eq!(find(program, std::slice::from_ref(&both)), Some(both.join(format!("{program}.exe"))), "{id:?}: where both are there the ending that PATHEXT lists first wins");
        seen += 1;
    }
    assert_eq!(seen, crate::vendors::VendorId::ALL.len(), "every card");
}

/// A `.cmd` shim, which is what npm puts for an agent, in a folder with a space and Cyrillic letters in its name is run by `os_exec::command` with each argument as it was given: a word with a space
/// stays one word, and a `&` in a word is no end of the command. (The shim writes each argument between brackets, as it was handed to it.)
#[cfg(windows)]
#[test]
fn a_cmd_shim_in_a_folder_with_a_space_and_cyrillic_letters_is_run_with_its_arguments_as_they_were_given() {
    let scratch = Scratch::new("cmd-shim-run");
    let dir = scratch.path().join("Иван Петров").join("npm global");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("agent.cmd"), "@echo off\r\n:next\r\nif \"%~1\"==\"\" goto done\r\necho [%1]\r\nshift\r\ngoto next\r\n:done\r\n").unwrap();
    let program = find("agent", std::slice::from_ref(&dir)).expect("the shim is found by its bare name");
    let out = crate::os_exec::command(&program).args(["plain", "two words", "a&b"]).output().expect("the shim is started");
    assert!(out.status.success(), "status {:?}, said {:?}", out.status, String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8_lossy(&out.stdout).lines().map(|line| line.trim().to_string()).collect::<Vec<_>>();
    assert_eq!(said, ["[plain]", "[\"two words\"]", "[\"a&b\"]"], "one line for each argument");
}

/// The places that a Windows account has for its agents beyond the PATH: the folders of the installers that the cards name (Cursor Agent's is in `%LOCALAPPDATA%`, wherever the account has that), and npm's own
/// folder in `%APPDATA%`. The three folders are the account's own and none is under another.
#[test]
fn a_windows_account_looks_in_the_folders_of_the_installers_and_in_npms_own_where_its_variables_say() {
    let (home, roaming, local) = if cfg!(windows) { (r"C:\Users\Ann Lee", r"D:\Roaming Data", r"E:\Local Data") } else { ("/home/ann", "/data/roaming", "/data/local") };
    let (home, roaming, local) = (Path::new(home), Path::new(roaming), Path::new(local));
    let cards: Vec<_> = crate::vendors::VendorId::ALL.iter().map(|id| id.spec()).collect();
    assert_eq!(windows_dirs(Some(home), roaming, local, &cards), vec![home.join(".local").join("bin"), local.join("cursor-agent"), roaming.join("npm")]);
    assert_eq!(windows_dirs(None, roaming, local, &cards), vec![roaming.join("npm")], "npm's folder is a place whether or not the profile is known");
}
