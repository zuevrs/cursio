//! A way that the person's own setting or file names as a place (a `command` of an agent, an `editor`, the server of a plugin): it is run as it says, and where programs are run by their ending a way that
//! has none is the program that an ending makes of it, as a bare name is found (`os_exec::way_with_ending`). `where codex` on a PC that has npm names the script that has no ending first, beside
//! `codex.cmd` and `codex.ps1`, and the system adds `.exe` to a name that has none and to no other ending: a way that was copied from there was not started, while the same program by its name was.
//! Nothing is started here: the files are empty, and every folder is the test's own.

use super::*;
use crate::testkit::scratch::Scratch;

/// What npm leaves for one program in its folder: the script that has no ending, `NAME.cmd` and `NAME.ps1`.
#[cfg(windows)]
fn leave_what_npm_leaves(dir: &Path, name: &str) {
    for file in [name.to_string(), format!("{name}.cmd"), format!("{name}.ps1")] {
        std::fs::write(dir.join(file), "").unwrap();
    }
}

/// The folder of an account whose name is in Cyrillic and has a space in it, with a folder of npm's below it that has a space too; made.
#[cfg(windows)]
fn npm_folder(scratch: &Scratch) -> PathBuf {
    let dir = scratch.create().join("Иван Петров").join("npm global");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_way_that_no_ending_makes_another_file_of_is_run_as_it_was_said_by_every_door() {
    let scratch = Scratch::new("explicit-way-as-said");
    let dir = scratch.create().join("Иван Петров").join("npm global");
    // Nothing is there: a way with its ending, with none, in capitals, and with a dot that is no ending of a program.
    for way in ["agent", "agent.exe", "agent.cmd", "AGENT.CMD", "agent.ps1", "agent.v2"] {
        let said = dir.join(way);
        let text = said.to_string_lossy().into_owned();
        assert_eq!(crate::os_exec::way_with_ending(&said), said, "{way}");
        assert_eq!(way_to(&text, &[]), Some(said.clone()), "{way}");
        assert_eq!(on_path(&text), said, "{way}");
    }
    // A way that is not named from the root is the folder that the program that is started knows, and is never completed from the disk.
    let mut relative = vec!["tools/agent", "./agent", "../agent"];
    // On Windows a place is also what has a backslash or a drive in it, and none of these is named from the root.
    if cfg!(windows) {
        relative.extend([r"tools\agent", r"..\agent", r"\agent", "C:agent"]);
    }
    for way in relative {
        assert_eq!(crate::os_exec::way_with_ending(Path::new(way)), PathBuf::from(way), "{way}");
        assert_eq!(way_to(way, &[]), Some(PathBuf::from(way)), "{way}");
        assert_eq!(on_path(way), PathBuf::from(way), "{way}");
    }
}

#[test]
fn a_bare_name_is_looked_for_in_the_places_that_were_handed_in_and_is_no_way_to_complete() {
    let scratch = Scratch::new("explicit-way-bare");
    let dir = scratch.create().to_path_buf();
    assert_eq!(way_to("agent", std::slice::from_ref(&dir)), None, "nothing is there");
    assert_eq!(way_to("agent", &[]), None);
    assert_eq!(way_to("", std::slice::from_ref(&dir)), None);
    assert_eq!(crate::os_exec::way_with_ending(Path::new("agent")), PathBuf::from("agent"), "a bare name is no way from the root");
}

#[cfg(windows)]
#[test]
fn a_way_with_no_ending_is_the_cmd_that_npm_left_beside_it_and_the_exe_where_there_is_one() {
    let scratch = Scratch::new("explicit-way-npm");
    let dir = npm_folder(&scratch);
    leave_what_npm_leaves(&dir, "agent");
    let (said, cmd, exe) = (dir.join("agent"), dir.join("agent.cmd"), dir.join("agent.exe"));
    let text = said.to_string_lossy().into_owned();
    let one_dir = std::slice::from_ref(&dir);
    // The script with no ending and the one for PowerShell are no program of a PC; the `.cmd` is.
    assert_eq!(crate::os_exec::way_with_ending(&said), cmd);
    assert_eq!(way_to(&text, &[]), Some(cmd.clone()));
    assert_eq!(on_path(&text), cmd);
    assert!(!crate::os_exec::way_is_no_program(&text), "the way is a program that an ending makes");
    assert_eq!(find("agent", one_dir), Some(cmd.clone()), "and it is the file that the bare name finds");
    // An `.exe` is a program of the same name that comes first of the endings, for the way as for the name.
    std::fs::write(&exe, "").unwrap();
    assert_eq!(crate::os_exec::way_with_ending(&said), exe);
    assert_eq!(way_to(&text, &[]), Some(exe.clone()));
    assert_eq!(on_path(&text), exe);
    assert_eq!(find("agent", one_dir), Some(exe));
    // Only what npm leaves and no `.cmd`: no ending makes a program of it, and the way stays as it was said.
    std::fs::remove_file(dir.join("agent.exe")).unwrap();
    std::fs::remove_file(&cmd).unwrap();
    assert_eq!(crate::os_exec::way_with_ending(&said), said);
    assert_eq!(way_to(&text, &[]), Some(said.clone()));
    assert_eq!(on_path(&text), said);
    assert!(crate::os_exec::way_is_no_program(&text), "no ending makes a program of it");
    assert_eq!(find("agent", one_dir), None);
}

#[cfg(windows)]
#[test]
fn a_way_with_its_ending_is_that_file_in_the_case_it_was_said_even_where_another_ending_is_beside_it() {
    let scratch = Scratch::new("explicit-way-ending");
    let dir = npm_folder(&scratch);
    leave_what_npm_leaves(&dir, "agent");
    std::fs::write(dir.join("agent.exe"), "").unwrap();
    for way in ["agent.cmd", "agent.CMD", "AGENT.cmd", "Agent.Cmd", "agent.exe", "AGENT.EXE", "agent.ps1"] {
        let said = dir.join(way);
        let text = said.to_string_lossy().into_owned();
        assert_eq!(crate::os_exec::way_with_ending(&said), said, "{way}: it is the file that the person chose");
        assert_eq!(way_to(&text, &[]), Some(said.clone()), "{way}");
        assert_eq!(on_path(&text), said, "{way}");
    }
}

#[cfg(windows)]
#[test]
fn a_way_in_a_folder_that_is_gone_or_in_the_place_of_a_file_is_as_it_was_said() {
    let scratch = Scratch::new("explicit-way-gone");
    let dir = npm_folder(&scratch);
    leave_what_npm_leaves(&dir, "agent");
    std::fs::create_dir_all(dir.join("folder.cmd")).unwrap();
    std::fs::write(dir.join("a-file"), "").unwrap();
    for said in [dir.join("gone").join("agent"), dir.join("a-file").join("agent"), dir.join("folder"), dir.join("other")] {
        // A folder that is named like the shim is no program, and nothing under a file or a folder that is not there is.
        assert_eq!(crate::os_exec::way_with_ending(&said), said);
        assert_eq!(way_to(&said.to_string_lossy(), &[]), Some(said.clone()));
    }
}
