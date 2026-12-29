//! The status line of Claude Code on a Windows install (b1549). An install keeps each build in a folder of its own, `<root>\<build>\cursio.exe`, and
//! the launcher `cursio.cmd` beside the folders runs the build that the file `current` names, so an update changes what the launcher runs and takes
//! the folder of an old build away. The program that runs is the file of a build, which is called `cursio.exe` and never `cursio`: `cursio hooks
//! install claude --usage` used to refuse it ("known by the program being called cursio"), on every install. The line that is written now names the
//! launcher, and Cursio knows the names of Windows for its own as it knows `cursio` on a Unix. The folders here are the test's own and no program runs.

use super::*;
use crate::testkit::scratch::Scratch;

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

/// Claude Code's settings, with the user's own in them, and the place where Cursio keeps the status line that it took the place of.
fn settings_with(root: &Path, text: &str) -> (PathBuf, PathBuf) {
    let settings = root.join("claude").join("settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(&settings, text).unwrap();
    (settings, root.join("cursio").join("usage").join(limits::ORIGINAL_FILE))
}

#[test]
fn the_status_line_of_a_windows_install_names_the_launcher_and_cursio_knows_it_for_its_own() {
    let (root, exe) = installed("windows-usage-launcher", "0.1.0-alpha.4", "0.1.0-alpha.4\r\n");
    let program = stable_program(&exe);
    assert_eq!(program, root.join("cursio.cmd"), "the folder of a build is taken away by an update, and the launcher is what stays");

    let mine = "{\n  \"model\": \"opus\"\n}\n";
    let (settings, original) = settings_with(&root, mine);
    let told = usage_command_at(&settings, &original, &program.display().to_string(), "install", false);
    assert!(told.1.is_none(), "it was refused: {told:?}");
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    let command = written["statusLine"]["command"].as_str().unwrap();
    assert!(command.contains(&program.display().to_string()) && command.ends_with(" statusline"), "{command}");
    assert!(usage_on_at(&settings), "the line that was set is not known for Cursio's");

    // A second install finds it there, and the uninstall takes it out and leaves what the person had.
    let told = usage_command_at(&settings, &original, &program.display().to_string(), "install", false);
    assert!(told.1.is_none() && told.0[0].contains("already has Cursio's status line"), "{told:?}");
    let told = usage_command_at(&settings, &original, &program.display().to_string(), "uninstall", false);
    assert!(told.1.is_none(), "{told:?}");
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), mine);
}

#[test]
fn a_build_that_the_pointer_does_not_name_is_written_as_it_is_and_so_is_a_program_with_no_launcher_beside_it() {
    // After an update the programs that began before it go on from their folders: the launcher runs another build than theirs.
    let (_old, exe) = installed("windows-usage-old", "0.1.0-alpha.3", "0.1.0-alpha.4\r\n");
    assert_eq!(stable_program(&exe), exe);
    // A program that runs from the folder of the source has no launcher beside its folder, and no pointer either.
    let (root, exe) = installed("windows-usage-bare", "0.1.0-alpha.4", "0.1.0-alpha.4\r\n");
    std::fs::remove_file(root.join("cursio.cmd")).unwrap();
    assert_eq!(stable_program(&exe), exe, "a launcher that is not there is not named");
    std::fs::write(root.join("cursio.cmd"), "@echo off\r\n").unwrap();
    std::fs::remove_file(root.join("current")).unwrap();
    assert_eq!(stable_program(&exe), exe, "a launcher with no build named would only say that none is current");
    // The pointer is read as the launcher reads it: the first line, past the mark of a text that was saved as UTF-8 with one, and a folder is
    // the same folder in the other case.
    std::fs::write(root.join("current"), b"\xEF\xBB\xBF0.1.0-ALPHA.4\r\nthe rest is not read\r\n").unwrap();
    assert_eq!(stable_program(&exe), root.join("cursio.cmd"));
    // What is not a program of a build is not given a launcher: the launcher itself, and any other name.
    assert_eq!(stable_program(&root.join("cursio.cmd")), root.join("cursio.cmd"));
    let other = exe.with_file_name("mine.exe");
    assert_eq!(stable_program(&other), other);
}

#[test]
fn a_status_line_is_cursios_by_the_names_that_windows_has_for_it_wherever_it_is() {
    for ours in [
        r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.cmd statusline",
        r"'C:\Users\Иван Петров\AppData\Local\Programs\Cursio\cursio.cmd' statusline",
        r#""D:\My Tools\Cursio\CURSIO.CMD" statusline"#,
        r"C:\Users\me\AppData\Local\Programs\Cursio\0.1.0-alpha.4\cursio.exe statusline",
        r"C:\src\cursio\target\release\Cursio.exe statusline",
        "C:/Users/me/Cursio/cursio.cmd statusline",
        "cursio.cmd statusline",
        "  cursio.exe statusline  ",
    ] {
        assert!(limits::is_ours(ours), "{ours}");
    }
    // A name that only starts or ends as one of them is no one's of Cursio: the small program that starts the window is no status line either.
    for not in [
        r"C:\Users\me\mine.cmd statusline",
        r"C:\Users\me\AppData\Local\Programs\Cursio\cursio-launch.exe statusline",
        r"C:\Cursio\cursio.cmd.bak statusline",
        r"C:\Cursio\cursio.exe.part statusline",
        r"C:\Cursio\notcursio.exe statusline",
        r"C:\Cursio\cursio.exe\mine.cmd statusline",
        r"C:\Cursio\cursio.cmd hook claude",
        r"C:\Cursio\cursio.cmd statusline --other",
    ] {
        assert!(!limits::is_ours(not), "{not}");
    }
}

#[test]
fn the_names_of_the_install_that_are_written_here_are_the_ones_that_win_install_writes() {
    assert_eq!(LAUNCHER, crate::win_install::LAUNCHER);
    assert_eq!(POINTER, crate::win_install::CURRENT);
    assert_eq!(BUILD_FILE, crate::win_install::EXE);
}
