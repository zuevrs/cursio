//! `cursio plugin check` as the command line has it (b2709): the arguments it reads, the exit code that a person's script can lean on (0 for a plugin that is whole, 1 for one with a problem) and the places that
//! say the subcommand exists. What it finds in a folder is `plugin_check`'s own tests.

use super::*;
use crate::testkit::scratch::Scratch;

fn words(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| part.to_string()).collect()
}

/// A folder holding the manifest of a plugin that is a program, which a check reads and never starts.
fn whole_plugin(name: &str) -> Scratch {
    let scratch = Scratch::new(name);
    std::fs::write(scratch.create().join("plugin.toml"), "id = \"prog\"\nname = \"Prog\"\nversion = \"0.1.0\"\nprotocol = 1\nrun = [\"target/release/prog\"]\n").expect("a manifest");
    scratch
}

#[test]
fn check_ends_with_0_for_a_plugin_that_is_whole_and_with_1_for_a_folder_that_is_not() {
    let whole = whole_plugin("check-cmd-whole");
    let folder = whole.path().display().to_string();
    assert_eq!(check_plugin_cmd(&words(&[&folder])), Ok(0));
    assert_eq!(check_plugin_cmd(&words(&[&folder, "--json"])), Ok(0), "the flag changes how it is told and not what is found");

    let empty = Scratch::new("check-cmd-empty");
    let nothing = empty.create().display().to_string();
    assert_eq!(check_plugin_cmd(&words(&[&nothing])), Ok(1));
    assert_eq!(check_plugin_cmd(&words(&["--json", &nothing])), Ok(1), "a flag may come first");
}

#[test]
fn check_wants_one_folder_and_reads_call_and_with_as_a_pair() {
    let one = |message: Result<i32, String>| message.expect_err("an error");
    assert!(one(check_plugin_cmd(&[])).contains("which folder"), "no folder is asked for");
    assert!(one(check_plugin_cmd(&words(&["a", "b"]))).contains("which folder"), "two folders are not one");
    assert!(one(check_plugin_cmd(&words(&["a", "--with", "{}"]))).contains("`--with` goes with `--call NAME`"));
    let said = one(check_plugin_cmd(&words(&["a", "--call", "ground_for", "--with", "{not json"])));
    assert!(said.contains("`--with` is not JSON"), "{said}");

    let args = Args::read(&words(&["a", "--call", "ground_for", "--with", "{\"name\":\"api\"}"]), &["--json"], &["--call", "--with"]).expect("the arguments read");
    let ask = check_ask(&args).expect("a pair").expect("a function to call");
    assert_eq!((ask.function.as_str(), ask.with), ("ground_for", serde_json::json!({ "name": "api" })));
    let bare = Args::read(&words(&["a", "--call", "ground_for"]), &["--json"], &["--call", "--with"]).expect("the arguments read");
    assert_eq!(check_ask(&bare).expect("a function alone").map(|ask| ask.with), Some(serde_json::Value::Null), "with no data the function is called with nil");
    let none = Args::read(&words(&["a"]), &["--json"], &["--call", "--with"]).expect("the arguments read");
    assert!(check_ask(&none).expect("nothing asked").is_none());
}

#[test]
fn check_is_one_of_the_subcommands_and_the_usage_has_its_line() {
    // The completions, `cursio --help` and docs/REFERENCE.md are held to the table by their own tests (`new_verbs_tests`, `cli_tests::plugin_teaching_tests`).
    assert!(SUBCOMMANDS.iter().any(|(name, _)| *name == "check"));
    assert!(USAGE.contains("cursio plugin check DIR [--call NAME [--with JSON]] [--json]"), "the usage has its line");
}
