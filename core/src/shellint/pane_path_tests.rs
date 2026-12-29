//! The PATH of a pane (`build115_new_tab_starts_calm`, t5): the folder of Cursio's own, with `cursio` in it, goes in front of the PATH of EVERY shell that a pane
//! starts, which `prepare_with` puts at the end of the shell's plan. What the folder holds and when its link is made is `command_link::panes`'s; this is what
//! the plan does with it, for the shells that are covered (zsh, bash and fish: each is started with the same variable, and the files of the integration
//! that each reads are untouched by it), for a shell that is not, and for a person who has switched the integration off; and that a real shell on a pty
//! finds the command when it is typed (the one pty test of this file, which is skipped where a pty cannot be opened, as the others are).

use super::*;
#[cfg(unix)]
use crate::atomic_file::kit;
#[cfg(unix)]
use crate::command_link::{self, COMMAND, RealDisk};

fn env_of(plan: &Plan, name: &str) -> Option<String> {
    plan.env.iter().find(|(key, _)| key == name).map(|(_, value)| value.clone())
}

#[test]
fn every_shell_is_started_with_the_path_that_the_folder_makes_and_it_goes_last() {
    let path = Some("/Users/me/.cursio/bin:/usr/bin:/bin".to_string());
    for (shell, enabled) in [
        ("/bin/zsh", true),
        ("-zsh", true),
        ("/bin/bash", true),
        ("/opt/homebrew/bin/fish", true),
        ("/bin/zsh", false),
        ("/usr/local/bin/nu", true),
        ("/bin/sh", false),
        ("/bin/sh", true),
        ("", true),
    ] {
        let plan = prepare_with(shell, enabled, path.clone());
        assert_eq!(env_of(&plan, "PATH"), path, "{shell:?} (integration {enabled})");
        assert_eq!(plan.env.last().map(|(key, _)| key.as_str()), Some("PATH"), "{shell:?}: it is the last, so no other source of the name overrides it");
        assert_eq!(plan.env.iter().filter(|(key, _)| key == "PATH").count(), 1, "{shell:?}: once");
    }
}

#[cfg(unix)]
#[test]
fn the_files_of_the_integration_that_each_shell_reads_are_the_ones_they_were_and_the_path_is_beside_them_not_in_them() {
    let path = Some("/Users/me/.cursio/bin:/usr/bin".to_string());
    for shell in ["/bin/zsh", "/bin/bash", "/opt/homebrew/bin/fish"] {
        let with = prepare_with(shell, true, path.clone());
        let without = prepare_with(shell, true, None);
        assert_eq!(with.args, without.args, "{shell}: the arguments are the same");
        assert_eq!(with.not_login, without.not_login, "{shell}: it is started as a login shell as it was");
        let mut rest = with.env.clone();
        rest.retain(|(key, _)| key != "PATH");
        assert_eq!(rest, without.env, "{shell}: every variable of the integration is as it was: PATH is the only one added");
        assert_eq!(env_of(&without, "PATH"), None);
    }
    // What each of the three reads for its own: bash is started as one that is not a login shell, with the file of ours in the place of `.bashrc`, and
    // fish reads the folder of ours through `XDG_DATA_DIRS`: neither is touched by what is said of PATH, so what is said of bash and of fish is the
    // same as of zsh: the shell is started with the variable, and a login shell's own files (macOS's `path_helper`) put the folders of `/etc/paths`
    // in front of it and the rest behind.
    assert!(prepare_with("/bin/bash", true, path.clone()).not_login);
    assert!(env_of(&prepare_with("/opt/homebrew/bin/fish", true, path.clone()), "XDG_DATA_DIRS").is_some_and(|dirs| dirs.contains("fish")));
    assert!(env_of(&prepare_with("/bin/zsh", true, path), "ZDOTDIR").is_some());
}

#[test]
fn a_plan_that_is_given_no_path_is_the_plan_it_always_was_and_a_test_binary_is_given_none() {
    for shell in ["/bin/zsh", "/opt/homebrew/bin/fish", "/usr/local/bin/nu", "/bin/sh"] {
        for enabled in [true, false] {
            let plan = prepare_with(shell, enabled, None);
            assert_eq!(env_of(&plan, "PATH"), None, "{shell} {enabled}");
            if Kind::of(shell).is_none() || !enabled {
                assert_eq!(plan, Plan::default(), "{shell} {enabled}: a shell that is not started with marks is started as it always was");
            }
        }
    }
    // `prepare` asks the program: this one is a test binary, which never makes a link or touches the home of whoever runs it.
    assert_eq!(env_of(&prepare("/bin/zsh", true), "PATH"), None);
    assert_eq!(env_of(&prepare("/usr/local/bin/nu", false), "PATH"), None);
}

/// What the pane shows after `line` is typed at its first prompt and the shell is left: the shell is started as a pane starts it, with the plan of
/// `prepare_with` for the path that is given, and a home of its own, so that no file of the person's is read.
#[cfg(unix)]
fn shown_after_typing(shell: &str, home: &Path, path: &str, line: &str) -> String {
    use std::io::Write as _;
    let base = kit::folder("pane-path-run");
    let integration = install_in(&base).unwrap();
    let mut plan = plan(shell, true, &integration, &|_| None);
    plan.env.push(("PATH".to_string(), path.to_string()));
    let extra: Vec<(&str, String)> = vec![("HOME", home.to_string_lossy().into_owned())];
    let size = crate::pty::Size { cols: 100, rows: 30, cell_w: 8, cell_h: 16 };
    let spawned = crate::pty::spawn_shell(shell, Some(home), size, &extra, false, &plan).unwrap();
    let mut master = spawned.master.try_clone().unwrap();
    let mut said = Vec::new();
    let mut buffer = [0_u8; 4096];
    let began = std::time::Instant::now();
    let (mut typed, mut last_new) = (false, std::time::Instant::now());
    while began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(20)) {
        match crate::pty::read_timeout(&spawned.master, &mut buffer, 100) {
            Ok(Some(0)) | Err(_) => break,
            Ok(Some(count)) => {
                said.extend_from_slice(&buffer[..count]);
                last_new = std::time::Instant::now();
            }
            Ok(None) => {}
        }
        if !typed && String::from_utf8_lossy(&said).contains("\x1b]133;B") && last_new.elapsed() > crate::testkit::slack_for(std::time::Duration::from_millis(300)) {
            master.write_all(line.as_bytes()).unwrap();
            master.write_all(b"exit\r").unwrap();
            typed = true;
        }
    }
    let mut child = spawned.child;
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&base);
    String::from_utf8_lossy(&said).into_owned()
}

#[cfg(unix)]
#[test]
fn a_program_typed_into_the_shell_of_a_pane_finds_cursio_through_the_folder_of_the_panes() {
    let Some(zsh) = ["/bin/zsh", "/usr/bin/zsh", "/opt/homebrew/bin/zsh", "/usr/local/bin/zsh"].iter().find(|path| Path::new(path).exists()) else {
        eprintln!("SKIPPED: zsh is not on this machine");
        return;
    };
    let home = kit::folder("pane-path-home");
    std::fs::write(home.join(".zshrc"), "PS1='$ '\n").unwrap();
    // The program that runs, under a name with a space and an emoji in it, and the folder of the panes in a home of such a name.
    let exe = home.join("Cursio \u{1f642}.app/Contents/MacOS/cursio");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    crate::testkit::stage::executable(&exe, "#!/bin/sh\nprintf 'the-cursio-of-the-pane:%s\\n' \"$1\"\n");
    let bin = home.join("a home \u{1f642}/.cursio/bin");
    let path = command_link::panes::path_for(&bin, &exe, &RealDisk, Some(std::ffi::OsStr::new("/usr/bin:/bin"))).expect("the link is made and the folder goes in front");
    assert!(bin.join(COMMAND).exists());
    let shown = shown_after_typing(zsh, &home, &path, "cursio ps\r");
    assert!(shown.contains("the-cursio-of-the-pane:ps"), "{shown:?}");
    let _ = std::fs::remove_dir_all(&home);
}
