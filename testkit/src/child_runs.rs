//! A test that runs itself again, alone, as a child process of the test binary with a folder and a home of its own and none of the variables that
//! agents read: what the tests of the files that Cursio writes into an agent's own folders use, and the tests of the engine that do the same.

use std::path::{Path, PathBuf};

/// The variable that tells this test binary it was started by `run_child_with` for one test, and names the folder that the test works in.
pub const CHILD: &str = "CURSIO_AGENT_FILES_CHILD";

/// The folder that this process works in when it is the child of `run_child_with`, and None in the process of the test run itself.
pub fn child_folder() -> Option<PathBuf> {
    std::env::var_os(CHILD).map(PathBuf::from)
}

/// The variables that agents read to find their own folder, and that Cursio reads after them. A child starts with none of them, so that what
/// the test says of one is what it sets.
pub const AGENT_VARIABLES: [&str; 12] = [
    "CLAUDE_CONFIG_DIR",
    "CODEX_HOME",
    "GEMINI_CLI_HOME",
    "GROK_HOME",
    "PI_CODING_AGENT_DIR",
    "OMP_CODING_AGENT_DIR",
    "OPENCODE_CONFIG_DIR",
    "XDG_CONFIG_HOME",
    "DSH_HOME",
    "CURSOR_CONFIG_DIR",
    "CURSIO_HOME",
    "CURSIO_CONFIG",
];

/// The command that runs the test with the whole path `test` again, alone, as a child process of this test binary with `folder` for its folder
/// (`child_folder`), `HOME` at `home`, none of the variables that agents read, and the ones that the test names. `run_child_with` runs it and waits;
/// a test that must end the child itself, as a crash would, starts it from here.
pub fn child_command(test: &str, folder: &Path, home: &Path, envs: &[(&str, &Path)]) -> std::process::Command {
    let exe = std::env::current_exe().expect("the test binary");
    let mut command = std::process::Command::new(exe);
    command.args([test, "--exact", "--nocapture", "--test-threads=1"]).env(CHILD, folder).env("HOME", home);
    // A Windows program reads its home from `USERPROFILE` and takes no word from `HOME`: without this the child's home is the person's own.
    if cfg!(windows) {
        command.env("USERPROFILE", home);
    }
    for variable in AGENT_VARIABLES {
        command.env_remove(variable);
    }
    for (name, value) in envs {
        command.env(name, value);
    }
    command
}

/// Runs the test with the whole path `test` again (`child_command`) and waits for it. Panics, with what the child printed, when it did
/// not pass: the test that is run says `if let Some(folder) = child_folder() { ...; return; }` first.
pub fn run_child_with(test: &str, folder: &Path, home: &Path, envs: &[(&str, &Path)]) {
    let out = child_command(test, folder, home, envs).output().expect("the child starts");
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "the child failed:\n{stdout}\n{stderr}");
    assert!(stdout.contains("1 passed"), "the child did not run the test: {stdout}");
}
