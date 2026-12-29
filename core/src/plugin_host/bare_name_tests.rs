//! A bare name in a manifest's `run` line (`npm`). Windows knows a program by the endings of its own list (`PATHEXT`: `npm` is `npm.cmd`), and
//! `Command::new` adds `.exe` to a bare name and nothing else, so the name is looked for as the system looks for it and is started as the file
//! that it is. Every other system leaves a bare name to the program that starts it.

use super::*;
use crate::testkit::scratch::Scratch;

fn running(words: &[&str]) -> PluginManifest {
    let list: Vec<String> = words.iter().map(|word| format!("{word:?}")).collect();
    let raw = format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\ndescription = \"A plugin of a test\"\nprotocol = 1\nrun = [{}]\n", list.join(", "));
    parse_manifest(&raw, "demo").expect("a manifest")
}

#[test]
fn a_bare_name_that_windows_knows_by_an_ending_of_its_own_is_started_as_the_file_it_is() {
    let tools = Scratch::new("bare-name-tools");
    tools.create();
    // Where a program has no ending the file is the name itself.
    let file = if cfg!(windows) { "npm.cmd" } else { "npm" };
    std::fs::write(tools.join(file), "x").unwrap();
    let path = std::env::join_paths([tools.path()]).unwrap();
    let plugin = Scratch::new("bare-name-plugin");
    plugin.create();

    let (program, args) = resolve_run_argv_on(&running(&["npm", "start"]), &plugin, &path).expect("a bare name is not a failure");
    if cfg!(windows) {
        assert_eq!(program, tools.join("npm.cmd"), "`npm` is `npm.cmd` there, which `Command::new(\"npm\")` does not find");
    } else {
        assert_eq!(program, PathBuf::from("npm"), "a Unix finds a bare name by the PATH that the program is started with");
    }
    assert_eq!(args, ["start"]);
}
