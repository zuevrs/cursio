//! Which `codex` the local relay of a Thread starts (fix114 q1, a door that fix107 s7 left). `cursio app-server` ran `codex` by the bare name when
//! no setting said another, and a bare name is looked up by the system on the PATH that the process has, a relative entry of which is a
//! folder of the project that the child starts in. The stand-ins here are programs of the test's own folder; no real Codex is started, and no
//! environment variable is set (the places are handed in).

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A program called `codex` that leaves a file named `started` beside it.
#[cfg(unix)]
fn planted_codex(folder: &Path) -> PathBuf {
    stage::executable(&folder.join("codex"), format!("#!/bin/sh\necho started > '{}'\n", folder.join("started").display()))
}

#[cfg(unix)]
#[test]
fn a_codex_that_a_place_has_is_run_by_its_way_from_that_place() {
    let scratch = Scratch::new("codex-door-found");
    let folder = scratch.create();
    let codex = planted_codex(folder);
    let command = local_server_command("codex", &[folder.to_path_buf()], &["--listen".to_string(), "stdio://".to_string()]).expect("found");
    assert_eq!(command.get_program(), codex.as_os_str());
    let words: Vec<String> = command.get_args().map(|word| word.to_string_lossy().into_owned()).collect();
    assert_eq!(words, ["app-server", "--listen", "stdio://"], "what follows is what the adapter gave");
}

#[cfg(unix)]
#[test]
fn a_codex_that_no_place_has_is_not_started_by_its_name_on_a_path_that_names_one() {
    let scratch = Scratch::new("codex-door-none");
    let folder = scratch.create();
    planted_codex(folder);
    let told = local_server_command("codex", &[], &[]);
    if let Ok(mut command) = told {
        // Whatever is handed back is started with a PATH that names the planted program first, in the folder that holds it.
        let _ = command.env("PATH", folder).current_dir(folder).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    assert!(!folder.join("started").exists(), "a program called codex on the PATH was started although no place has one");
    assert!(local_server_command("codex", &[], &[]).is_err(), "it is told that no codex is there");
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_named_from_the_root_is_no_place_for_it() {
    let scratch = Scratch::new("codex-door-relative");
    let folder = scratch.create();
    planted_codex(folder);
    // What a cloned repository does to a PATH of `.` and `bin`: the planted program is in the folder that the process is in.
    let told = local_server_command("codex", &[PathBuf::from("."), PathBuf::from("bin"), PathBuf::new()], &[]);
    assert!(told.is_err(), "a relative folder was searched: {:?}", told.map(|command| command.get_program().to_owned()));
}

#[test]
fn what_a_setting_names_with_a_slash_is_run_as_it_says() {
    for given in ["/opt/homebrew/bin/codex", "tools/codex"] {
        let command = local_server_command(given, &[], &[]).expect("a way with a slash is the person's own");
        assert_eq!(command.get_program(), std::ffi::OsStr::new(given));
    }
}
