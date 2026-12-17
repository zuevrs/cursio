//! The program that the line of a hook outside a pane runs on a Windows install (`outside_program`). The line is written into an agent's own settings, by Continue on the first run or by
//! `cursio hooks install`, and it stays there through every update. An install keeps each build in a folder of its own and an update takes the folders of old builds away, so a line that
//! named the folder of the build that wrote it went quiet one day: outside a pane it tests that its program is there, runs nothing and says nothing, and `hooks status` still said that the
//! hooks were in. What stays beside the folders is the launcher `cursio.cmd`, which is what the status line of Claude Code names too (`install::stable_program`). The folders here are the
//! test's own and no program runs.

use super::*;
use crate::os_shell::hook_line_outside;
use crate::testkit::scratch::Scratch;
use serde_json::json;

const SOCKET: &str = r"C:\Users\Иван Петров\AppData\Local\cursio\server.json";

/// What the installer and the zip of a release leave: the launcher and the pointer beside the folder of one build, the pointer saying `pointer`.
/// Gives the folder of the install and the program of the build.
fn installed(name: &str, build: &str, pointer: &str) -> (Scratch, PathBuf) {
    let root = Scratch::new(name);
    let exe = root.create().join(build).join("cursio.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"the program of a build").unwrap();
    std::fs::write(root.join("cursio.cmd"), "@echo off\r\n").unwrap();
    std::fs::write(root.join("current"), pointer).unwrap();
    (root, exe)
}

#[test]
fn the_program_of_a_hook_outside_a_pane_is_the_launcher_that_an_update_leaves_and_not_the_folder_of_a_build() {
    let (root, exe) = installed("hook-launcher", "0.1.0-alpha.4", "0.1.0-alpha.4\r\n");
    assert_eq!(PathBuf::from(outside_program(&exe)), root.join("cursio.cmd"), "the folder of a build is taken away by an update, and the launcher is what stays");

    // An update puts the next build beside it and moves the pointer: the program of that build is the launcher too, and a program that began before the update and goes on from the
    // old folder is written as it is, for the launcher no longer runs its build.
    let newer = root.join("0.1.0-alpha.5").join("cursio.exe");
    std::fs::create_dir_all(newer.parent().unwrap()).unwrap();
    std::fs::write(&newer, b"the program of the next build").unwrap();
    std::fs::write(root.join("current"), "0.1.0-alpha.5\r\n").unwrap();
    assert_eq!(PathBuf::from(outside_program(&newer)), root.join("cursio.cmd"));
    assert_eq!(PathBuf::from(outside_program(&exe)), exe, "a build that the pointer does not name is written as it is");
}

#[test]
fn a_program_with_no_launcher_beside_its_folder_is_written_as_it_is() {
    let (root, exe) = installed("hook-launcher-bare", "0.1.0-alpha.4", "0.1.0-alpha.4\r\n");
    std::fs::remove_file(root.join("cursio.cmd")).unwrap();
    assert_eq!(PathBuf::from(outside_program(&exe)), exe, "a launcher that is not there is not named");
    // A build of the source tree is in no folder of a build, and has no pointer or launcher beside it.
    let made = root.join("target").join("release").join("cursio.exe");
    std::fs::create_dir_all(made.parent().unwrap()).unwrap();
    std::fs::write(&made, b"a build of the tree").unwrap();
    assert_eq!(PathBuf::from(outside_program(&made)), made);
}

/// A line that an earlier build wrote names the folder of that build. The next `install` brings it up to date (`install::hooks_add` puts the line of this build in the place of a line that
/// is Cursio's and differs), what a person has put there stays, and a second `install` finds nothing to do.
#[test]
fn a_line_that_names_a_folder_of_a_build_is_brought_up_to_date_by_the_next_install_and_the_persons_own_hooks_stay() {
    let launcher = r"C:\Users\Иван Петров\AppData\Local\Programs\Cursio\cursio.cmd";
    let folder = r"C:\Users\Иван Петров\AppData\Local\Programs\Cursio\0.1.0-alpha.3\cursio.exe";
    for agent in ["claude", "codex", "gemini"] {
        let new = hook_line_outside(agent, launcher, SOCKET).unwrap_or_else(|| panic!("{agent}: plain places are written in the line"));
        let old = hook_line_outside(agent, folder, SOCKET).unwrap_or_else(|| panic!("{agent}: plain places are written in the line"));
        assert!(new.contains(&format!("& '{launcher}' hook {agent}")), "{new}");
        assert!(!new.contains("alpha.3"), "{new}");
        assert!(crate::install::ours(&new, agent) && crate::install::ours(&old, agent), "{agent}: both are Cursio's, whichever program they run");

        let before = json!({ "theme": "dark", "hooks": { "Stop": [
            { "hooks": [{ "type": "command", "command": "echo mine" }] },
            { "hooks": [{ "type": "command", "command": old }] },
        ] } })
        .to_string();
        let hook = json!({ "type": "command", "command": new });
        let (after, added) = crate::install::hooks_add(Some(&before), agent, &["Stop"], &hook).unwrap().expect("a line of an earlier build is brought up to date");
        assert_eq!(added, ["Stop"], "{agent}");
        let after: Value = serde_json::from_str(&after).unwrap();
        let commands: Vec<&str> = after["hooks"]["Stop"].as_array().unwrap().iter().flat_map(|entry| entry["hooks"].as_array().unwrap()).map(|hook| hook["command"].as_str().unwrap()).collect();
        assert_eq!(commands, ["echo mine", new.as_str()], "{agent}: the person's own hook stays where it was, and the line of Cursio's names the launcher now");
        assert_eq!(after["theme"], "dark");

        let again = crate::install::hooks_add(Some(&serde_json::to_string(&after).unwrap()), agent, &["Stop"], &hook).unwrap();
        assert!(again.is_none(), "{agent}: there is nothing to add the second time");
    }
}
