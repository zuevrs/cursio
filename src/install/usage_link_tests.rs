//! The status line that `cursio hooks install claude --usage` writes on a Computer that Cursio updated (b117). That Computer runs
//! `~/.cursio/bin/cursio-<build>`, and the next updates take that file away, so the line names the link `current`, which every update
//! keeps and points at the build that is run. Every folder here is one of the test's own, and the updates are the scripts that
//! `remote_update` runs there, run here by `sh`.

use super::*;
#[cfg(unix)]
use crate::remote::quote;
#[cfg(unix)]
use crate::remote_update::{There, file_of, look_script, plan_update, switch_script};
#[cfg(unix)]
use crate::testkit::stage;
#[cfg(unix)]
use std::process::Command;

/// The ids of four builds, in the form that `build.rs` writes (`remote_update::is_cursio_program`).
#[cfg(unix)]
const BUILDS: [&str; 4] = ["a1a1a1a1a", "b2b2b2b2b", "c3c3c3c3c", "d4d4d4d4d"];

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-usage-link-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Runs a script of `remote_update` as the shell of a Computer would, and says what it printed.
#[cfg(unix)]
fn sh(script: &str) -> String {
    let done = Command::new("sh").arg("-c").arg(script).output().unwrap();
    assert!(done.status.success(), "{script}\n{}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8_lossy(&done.stdout).into_owned()
}

/// What an update of a Computer does to its folder of builds: the file of `build` comes, `current` is switched to it and the builds
/// beyond the newest three are taken away, by the scripts that the update runs there (`look_script`, `switch_script`).
#[cfg(unix)]
fn update(bin: &Path, build: &str) {
    std::fs::create_dir_all(bin).unwrap();
    let dir = quote(&bin.display().to_string());
    let there = There::parse(&sh(&look_script(&dir)));
    stage::executable(&bin.join(file_of(build).unwrap()), format!("#!/bin/sh\necho {build}\n"));
    sh(&switch_script(&dir, &plan_update(&there, build).unwrap()));
    // The files get later times, which is what tells which is the newest.
    std::thread::sleep(std::time::Duration::from_millis(30));
}

/// The settings of Claude Code in a folder of the test's own (with `text` in them, if any), and where the user's status line is set aside.
fn settings_in(dir: &Path, text: Option<&str>) -> (PathBuf, PathBuf) {
    let settings = dir.join("claude/settings.json");
    if let Some(text) = text {
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, text).unwrap();
    }
    (settings, dir.join("cursio/usage").join(limits::ORIGINAL_FILE))
}

fn command_of_line(settings: &Path) -> String {
    let value: Value = serde_json::from_str(&read(settings)).unwrap();
    value["statusLine"]["command"].as_str().unwrap().to_string()
}

#[cfg(unix)]
#[test]
fn the_status_line_of_a_computer_names_the_link_that_every_update_keeps_and_not_the_file_that_one_takes_away() {
    let home = folder("updates");
    let bin = home.join(".cursio/bin");
    update(&bin, BUILDS[0]);
    // On Linux a program is told the file that the link points at and not the link: this is what `current_exe` says there.
    let exe = bin.join(file_of(BUILDS[0]).unwrap());
    let program = stable_program(&exe);
    assert_eq!(program, bin.join("current"), "the line would name the file of a build, which an update takes away");

    let (settings, original) = settings_in(&home, Some("{\n  \"model\": \"opus\"\n}\n"));
    let told = usage_command_at(&settings, &original, &program.display().to_string(), "install", false);
    assert!(told.1.is_none(), "{told:?}");
    let command = command_of_line(&settings);
    assert_eq!(command, format!("{} statusline", program.display()));
    assert!(usage_on_at(&settings), "the line that was set is not known for Cursio's");

    // Three updates later the first build's file is gone (the newest three are kept, and what `current` and `previous` name): the file
    // that was running when the line was set is not there, and a line that named it could not be run by Claude Code.
    for build in &BUILDS[1..] {
        update(&bin, build);
    }
    assert!(!exe.exists(), "the first build is still there, so this shows nothing of what an update takes away");
    // What the line names is still there, and runs the build that is the newest.
    let run = Command::new(command.strip_suffix(" statusline").unwrap()).arg("--build").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), BUILDS[3]);
    assert!(usage_on_at(&settings), "after the updates the line is no longer known for Cursio's");
    // A second install finds it there already, and the uninstall takes it out and leaves the rest.
    let told = usage_command_at(&settings, &original, &program.display().to_string(), "install", false);
    assert!(told.1.is_none() && told.0[0].contains("already has Cursio's status line"), "{told:?}");
    let told = usage_command_at(&settings, &original, &program.display().to_string(), "uninstall", false);
    assert!(told.1.is_none(), "{told:?}");
    assert_eq!(read(&settings), "{\n  \"model\": \"opus\"\n}\n");
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_status_line_that_names_the_link_or_the_file_of_a_build_is_cursios_and_uninstall_puts_the_users_back_for_either() {
    let mine = r#"{"statusLine": {"type": "command", "command": "./mine.sh"}}"#;
    for (n, program) in ["/home/me/.cursio/bin/current", "/home/me/.cursio/bin/cursio-9d8b40f12"].into_iter().enumerate() {
        let home = folder(&format!("either-{n}"));
        let (settings, original) = settings_in(&home, Some(mine));
        let told = usage_command_at(&settings, &original, program, "install", false);
        assert!(told.1.is_none(), "{program}: {told:?}");
        assert_eq!(command_of_line(&settings), format!("{program} statusline"));
        assert!(usage_on_at(&settings), "{program}");
        // The line of the other name is Cursio's too, and not the user's own to be run inside this one.
        let other = if n == 0 { "/home/me/.cursio/bin/cursio-0123456789" } else { "/home/me/.cursio/bin/current" };
        let told = usage_command_at(&settings, &original, other, "install", false);
        assert!(told.1.is_none() && told.0[0].contains("already has Cursio's status line"), "{program}: {told:?}");
        // Whatever the uninstall is run as, it finds the line and puts the user's own back.
        let told = usage_command_at(&settings, &original, "/Applications/Cursio.app/Contents/MacOS/cursio", "uninstall", false);
        assert!(told.1.is_none() && told.0[1].contains("is back as it was"), "{program}: {told:?}");
        assert_eq!(command_of_line(&settings), "./mine.sh", "{program}");
        let _ = std::fs::remove_dir_all(&home);
    }
}

#[test]
fn only_the_link_of_an_update_is_known_as_the_link_and_a_program_that_is_called_so_is_not_cursios() {
    for ours in [
        "/home/me/.cursio/bin/current statusline",
        "'/home/my name/.cursio/bin/current' statusline",
        "\"/opt/home/.cursio/bin/current\" statusline",
        "  /root/.cursio/bin/current statusline  ",
    ] {
        assert!(limits::is_ours(ours), "{ours}");
    }
    for not in [
        // A program called `current` that no update of Cursio made.
        "current statusline",
        "/usr/local/bin/current statusline",
        "/home/me/bin/current statusline",
        "/home/me/.cursio/current statusline",
        "/home/me/cursio/bin/current statusline",
        "/home/me/x.cursio/bin/current statusline",
        // The other links and files of the folder, and what the link is run with.
        "/home/me/.cursio/bin/previous statusline",
        "/home/me/.cursio/bin/current2 statusline",
        "/home/me/.cursio/bin/current statusline --other",
        "/home/me/.cursio/bin/current hook claude",
        "/home/me/.cursio/bin/current",
    ] {
        assert!(!limits::is_ours(not), "{not}");
    }
}

#[cfg(unix)]
#[test]
fn the_program_of_a_mac_computer_is_the_link_already_and_is_written_as_it_is() {
    // `current_exe` says the link that a Computer's Cursio was run through on a Mac (Linux says the file it points at), so there
    // `stable_program` is given `<home>/.cursio/bin/current` itself, which is the name that every update keeps: nothing is to be put in
    // its place, and the line that names it is Cursio's for the next `install`, `status` and `uninstall` (b129, a pin: it was so).
    let home = folder("mac-link");
    let bin = home.join(".cursio/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let build = file_of(BUILDS[0]).unwrap();
    stage::executable(&bin.join(&build), "#!/bin/sh\necho x\n");
    crate::os_fs::symlink(&build, bin.join("current")).unwrap();
    let link = bin.join("current");
    assert_eq!(stable_program(&link), link);
    assert!(limits::is_ours(&format!("{} statusline", stable_program(&link).display())));
    let _ = std::fs::remove_dir_all(&home);
}

#[cfg(unix)]
#[test]
fn what_is_not_the_file_of_a_build_that_the_link_names_is_written_as_it_is_today() {
    let home = folder("as-is");
    let build = file_of(BUILDS[0]).unwrap();
    let older = file_of(BUILDS[1]).unwrap();
    let link = |dir: &Path, target: &str| {
        std::fs::create_dir_all(dir).unwrap();
        let _ = std::fs::remove_file(dir.join("current"));
        crate::os_fs::symlink(target, dir.join("current")).unwrap();
    };
    let at = |dir: &Path, name: &str| {
        std::fs::create_dir_all(dir).unwrap();
        stage::executable(&dir.join(name), "#!/bin/sh\necho x\n")
    };

    // The one that is made the link: the file of a build, in the folder that an update makes, and `current` pointing at it.
    let bin = home.join("one/.cursio/bin");
    at(&bin, &build);
    link(&bin, &build);
    assert_eq!(stable_program(&bin.join(&build)), bin.join("current"));
    // The build in its own name with a build in the link's: one that `current` does not name is that file, as it was run by hand.
    at(&bin, &older);
    assert_eq!(stable_program(&bin.join(&older)), bin.join(&older));
    // A link that points at it by a path of its own (not the bare name) is the link too.
    link(&bin, &bin.join(&older).display().to_string());
    assert_eq!(stable_program(&bin.join(&older)), bin.join("current"));
    assert_eq!(stable_program(&bin.join(&build)), bin.join(&build));

    // The bare `cursio` is never replaced, whatever `current` says (the program of an app, of a cargo build, of a pipeline).
    let bare = home.join("two/.cursio/bin");
    at(&bare, "cursio");
    link(&bare, "cursio");
    assert_eq!(stable_program(&bare.join("cursio")), bare.join("cursio"));
    // A name that is no build's: a person's own, and cargo's test binary.
    for name in ["cursio-notes", "cursio-585a734bdabb9712", "cursio-9d8b40f12.part"] {
        let dir = home.join(format!("three-{name}/.cursio/bin"));
        at(&dir, name);
        link(&dir, name);
        assert_eq!(stable_program(&dir.join(name)), dir.join(name), "{name}");
    }
    // No `current` at all, a `current` that is a file and not a link (a copy of the build), and one that dangles.
    let none = home.join("four/.cursio/bin");
    at(&none, &build);
    assert_eq!(stable_program(&none.join(&build)), none.join(&build));
    let copy = home.join("five/.cursio/bin");
    at(&copy, &build);
    at(&copy, "current");
    assert_eq!(stable_program(&copy.join(&build)), copy.join(&build));
    let dangling = home.join("six/.cursio/bin");
    at(&dangling, &build);
    link(&dangling, &older);
    assert_eq!(stable_program(&dangling.join(&build)), dangling.join(&build));
    // A folder that no update made: `limits::is_ours` knows the link by where an update puts it, so the line would not be known for
    // Cursio's there, and the file's own name is what is written.
    let elsewhere = home.join("seven/opt/cursio");
    at(&elsewhere, &build);
    link(&elsewhere, &build);
    assert_eq!(stable_program(&elsewhere.join(&build)), elsewhere.join(&build));
    // Nothing on the disk at all: an app's program, and a bare file name.
    let app = Path::new("/Applications/Cursio.app/Contents/MacOS/cursio");
    assert_eq!(stable_program(app), app);
    assert_eq!(stable_program(Path::new("cursio")), Path::new("cursio"));
    assert_eq!(stable_program(Path::new(&build)), Path::new(&build));
    assert_eq!(stable_program(Path::new("")), Path::new(""));
    let _ = std::fs::remove_dir_all(&home);
}
