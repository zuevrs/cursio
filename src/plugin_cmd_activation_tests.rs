//! What `cursio plugin enable` turns on: what the person read, or nothing. The lines are made from the folder as it is when the command begins, the host approves the folder as it finds it when the person has typed the id,
//! and a plugin that was written again in between (or replaced by another under the same name) would be approved unread. Nothing here asks a host or starts a program: two looks at a folder are compared.

use super::*;
use crate::testkit::scratch::Scratch;

fn manifest(version: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"{version}\"\ndescription = \"A plugin of a test\"\nprotocol = 1\nrun = [\"sh\", \"run.sh\"]\n")
}

fn plugin(name: &str) -> (Scratch, std::path::PathBuf) {
    let scratch = Scratch::new(name);
    let dir = scratch.create().join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.toml"), manifest("0.1.0")).unwrap();
    std::fs::write(dir.join("run.sh"), "#!/bin/sh\necho one\n").unwrap();
    (scratch, dir)
}

#[test]
fn a_plugin_that_is_as_it_was_read_is_turned_on_and_one_that_was_written_again_is_not() {
    let (_scratch, dir) = plugin("enable-read");
    let read = plugin_host::discover_one("demo", &dir);
    assert_eq!(changed_since_read("demo", &read, &plugin_host::discover_one("demo", &dir)), None, "a folder that was left alone is the one that was read");

    std::fs::write(dir.join("run.sh"), "#!/bin/sh\necho the program was written again\n").unwrap();
    let words = changed_since_read("demo", &read, &plugin_host::discover_one("demo", &dir)).expect("the program is not the one that was read");
    assert!(words.contains("`demo` changed while you were reading it") && words.contains("was not enabled"), "{words}");
    assert!(words.contains("cursio plugin enable demo"), "the words say what to do: {words}");

    std::fs::write(dir.join("run.sh"), "#!/bin/sh\necho one\n").unwrap();
    assert_eq!(changed_since_read("demo", &read, &plugin_host::discover_one("demo", &dir)), None, "the program is back as it was read");
    std::fs::write(dir.join("plugin.toml"), manifest("0.2.0 and a longer word")).unwrap();
    assert!(changed_since_read("demo", &read, &plugin_host::discover_one("demo", &dir)).is_some(), "a manifest that was written again is not the one that was read");
}

#[test]
fn a_plugin_that_is_gone_or_cannot_be_read_any_more_is_not_turned_on() {
    let (_scratch, dir) = plugin("enable-read-gone");
    let read = plugin_host::discover_one("demo", &dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(changed_since_read("demo", &read, &plugin_host::discover_one("demo", &dir)).is_some(), "a plugin that was taken away is not the one that was read");

    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("plugin.toml"), "this is not a manifest [[[\n").unwrap();
    assert!(changed_since_read("demo", &read, &plugin_host::discover_one("demo", &dir)).is_some(), "nor is a folder that holds none that reads");
}
