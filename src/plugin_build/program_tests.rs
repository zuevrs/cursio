//! The program that a build line starts. A bare name in it (`npm`) is a program that Windows knows by the endings of its own list (`PATHEXT`: `npm.cmd`),
//! and `Command::new` adds `.exe` to a bare name and nothing else, so the name is looked for in the PATH that the build is given and started as the
//! file that it is. Every other system leaves a bare name to the program that starts it.

use super::*;
use crate::testkit::scratch::Scratch;

#[test]
fn a_bare_name_in_a_build_line_is_started_as_the_file_that_windows_means_by_it() {
    let tools = Scratch::new("build-program-tools");
    tools.create();
    // Where a program has no ending the file is the name itself.
    let file = if cfg!(windows) { "npm.cmd" } else { "npm" };
    fs::write(tools.join(file), "x").unwrap();
    let path = std::env::join_paths([tools.path()]).unwrap().into_string().unwrap();
    let env = BTreeMap::from([("PATH".to_string(), path)]);

    if cfg!(windows) {
        assert_eq!(build_program("npm", &env), tools.join("npm.cmd"), "`npm` is `npm.cmd` there, which `Command::new(\"npm\")` does not find");
    } else {
        assert_eq!(build_program("npm", &env), PathBuf::from("npm"), "a Unix finds a bare name by the PATH that the build is started with");
    }
    assert_eq!(build_program("tools/npm", &env), PathBuf::from("tools/npm"), "a word with a place in it is the plugin's own file, and is not looked for in the PATH");
    assert_eq!(build_program("no-such-program", &env), PathBuf::from("no-such-program"), "a name that no folder has is left as it is, and starting it fails as it always did");
}
