//! The program of an agent of one's own in a folder with a space in its name (`C:\Program Files (x86)\...` on a Windows). `cursio acp -- PROGRAM WORDS` runs the program as ONE argument of the process
//! that it starts (`cli::agent_command`), and no shell reads it there, so the space is safe: the stand-in below is started from such a folder, with the word that follows it. What is typed into a
//! pane to get that far is quoted by `catalogue::shell_word_on`, and tried in the real shells by the tests of `catalogue_windows_program_tests`.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage_windows;

#[test]
fn a_program_in_a_folder_with_a_space_in_its_name_is_started_as_the_one_word_it_is() {
    let root = Scratch::new("agent-program-with-space");
    let folder = root.join("Program Files (x86)").join("My Agent");
    std::fs::create_dir_all(&folder).unwrap();
    let program = stage_windows::program(&folder, "stand-in-agent", "#!/bin/sh\necho \"started $*\"\n", "echo started %*");
    assert!(program.to_string_lossy().contains(' '), "the stand-in is in a folder with a space in its name: {}", program.display());

    let command = vec![program.to_string_lossy().into_owned(), "--acp".to_string()];
    let accounts = crate::testkit::scratch::fresh("agent-program-with-space-accounts");
    let cwd = std::env::temp_dir();
    let own = |_: &str| false;
    let start = cli::Start { command: &command, cwd: &cwd, omp_rpc: false, accounts: &accounts, own: &own, direct: false };
    let mut built = cli::agent_command(&start);
    built.cmd.stdin(std::process::Stdio::null());
    let said = built.cmd.output().unwrap_or_else(|error| panic!("the program in the folder with a space was not started: {error}"));
    let out = String::from_utf8_lossy(&said.stdout);
    assert!(said.status.success(), "it ended with {:?}: {out} {}", said.status.code(), String::from_utf8_lossy(&said.stderr));
    assert!(out.contains("started --acp"), "it was started with the word that follows it: {out:?}");
}
