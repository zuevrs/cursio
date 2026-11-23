//! What `cursio plugin enable` says of a plugin of kind `luau` (b2707): its code runs in the window and no program is started, so the `Run:` line names the file that starts it and there is no `Build:`
//! line, not even in a folder that has a `Cargo.toml`; and what `build` and `dev` say of it: there is nothing to build. Nothing here starts a program.

use super::*;
use crate::plugin_proto::{LUAU_ENTRY, LUAU_SINCE, PluginManifest};
use crate::testkit::scratch::Scratch;

fn luau(extra: &str) -> PluginManifest {
    plugin_host::parse_manifest(
        &format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{LUAU_SINCE}\" }}\n{extra}"),
        "demo",
    )
    .expect("the manifest of the test reads")
}

#[test]
fn enable_says_that_luau_code_runs_in_the_window_names_the_file_that_starts_it_and_has_no_build_line() {
    let dir = Scratch::new("enable-luau");
    dir.create();
    std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();

    let lines = enable_lines(&luau(""), &dir, None, "none");
    let run = lines.iter().find(|line| line.starts_with("Run:")).unwrap_or_else(|| panic!("a Run line: {lines:?}"));
    assert!(run.contains("window") && run.contains(LUAU_ENTRY), "it says where the code runs and which file starts it: {lines:?}");
    assert!(!run.contains("data only"), "code is not a plugin with nothing to run: {lines:?}");
    assert!(lines.iter().all(|line| !line.starts_with("Build:")), "no program is built, whatever else lies in the folder: {lines:?}");
    assert_eq!(lines.len(), 4, "Plugin, Folder, Run and Env, and no line that a plugin that declares nothing has no data for: {lines:?}");
}

#[test]
fn enable_says_the_places_that_luau_code_may_fill_as_it_says_them_for_a_program() {
    let dir = Scratch::new("enable-luau-places");
    dir.create();
    let program = plugin_host::parse_manifest(
        "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"run.sh\"]\ncapabilities = [\"places\"]\n",
        "demo",
    )
    .unwrap();
    let words = |manifest: &PluginManifest| enable_lines(manifest, &dir, None, "none").into_iter().find(|line| line.starts_with("Places:"));
    let code = words(&luau("capabilities = [\"places\"]\n"));
    assert!(code.is_some(), "a Luau plugin that declares `places` is asked for them like any other");
    assert_eq!(code, words(&program), "the same places, in the same words");
    assert_eq!(words(&luau("")), None, "and none where it declares none");
}

#[test]
fn build_and_dev_say_that_luau_code_has_nothing_to_build() {
    let said = luau_not_built("demo");
    assert!(said.contains("`demo`") && said.contains("nothing to build"), "{said}");
}
