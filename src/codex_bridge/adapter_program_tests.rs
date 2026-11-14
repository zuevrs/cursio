//! The program that the bridge runs the adapter of Codex as (b1550). A Thread that goes back to a session of Codex runs `cursio codex-bridge --resume ID -- npx -y ...`
//! until the adapter is in its own folder, and the bridge handed the bare `npx` to the system to look up, which finds a file called `npx.exe` and no other: on
//! Windows `npx` is `npx.cmd`, so the bridge ended with `cannot run npx` and code 127 on a computer that has `npx`. The name is looked for as every other start of an
//! agent looks for it (`agents::on_path`: the folders of `search_dirs`, a name with an ending of a program there), and a name that no folder has stays as it was
//! given, so that starting it fails in the words that a program that is not there always failed in, which the Thread's card reads as an agent that is not installed.

use super::*;

fn given_line() -> Vec<String> {
    ["npx", "-y", "@agentclientprotocol/codex-acp"].map(String::from).to_vec()
}

#[test]
fn the_name_that_the_adapter_is_given_is_looked_for_as_every_other_start_of_an_agent_looks_for_it() {
    let here = crate::testkit::programs_first::with(&["npx"]);
    let found = crate::agents::find("npx", &crate::agents::search_dirs()).expect("the stand-in is found");
    assert!(found.starts_with(here.folder()), "{found:?}");
    let run = adapter_command(&given_line(), None, &[], Path::new("/cursio-home/adapters"), &|_| false);
    assert_eq!(Path::new(run.get_program()), found, "a bare `npx` is left to the system, which does not find `npx.cmd`");
    let args: Vec<String> = run.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect();
    assert_eq!(args, given_line()[1..], "the words after the program are as they were given");
}

#[test]
fn a_name_that_no_folder_has_is_left_as_it_was_given_and_the_adapter_of_a_folder_runs_by_its_own_path() {
    let nobody = "codex-bridge-test-nobody-has-this-program";
    let run = adapter_command(&[nobody.to_string(), "-y".to_string()], None, &[], Path::new("/cursio-home/adapters"), &|_| false);
    assert_eq!(run.get_program(), nobody, "starting it fails as a program that is not there always failed");
    // The adapter that is installed is started as `node FILE` by the path that `adapters` found, which is no name to look for.
    let direct = ["/adapters/node".to_string(), "/adapters/codex-acp/bin.js".to_string()];
    let run = adapter_command(&direct, Some(Path::new("/adapters/codex-acp/node_modules/.bin")), &[], Path::new("/cursio-home/adapters"), &|_| false);
    assert_eq!(run.get_program(), "/adapters/node");
}
