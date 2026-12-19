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

#[test]
fn the_turn_on_that_the_command_line_asks_for_names_the_folder_that_it_read_and_the_host_holds_it_to_that() {
    let (_scratch, dir) = plugin("enable-pin");
    let read = plugin_host::discover_one("demo", &dir);
    let pin = read.pin().expect("a folder whose manifest was read has a pin");
    assert_eq!(plugin_host::discover_one("demo", &dir).pin().as_deref(), Some(pin.as_str()), "a folder that was left alone says what it said");

    // The host looks at the folder after the command line did, so a program that is written again in between is a pin that is not the one that was read, and a manifest is the same.
    std::fs::write(dir.join("run.sh"), "#!/bin/sh\necho the program was written again\n").unwrap();
    assert_ne!(plugin_host::discover_one("demo", &dir).pin().as_deref(), Some(pin.as_str()));
    std::fs::write(dir.join("run.sh"), "#!/bin/sh\necho one\n").unwrap();
    assert_eq!(plugin_host::discover_one("demo", &dir).pin().as_deref(), Some(pin.as_str()), "the program is back as it was read");
    std::fs::write(dir.join("plugin.toml"), manifest("0.2.0 and a longer word")).unwrap();
    assert_ne!(plugin_host::discover_one("demo", &dir).pin().as_deref(), Some(pin.as_str()));
}

#[test]
fn a_host_that_found_the_plugin_written_again_is_told_as_the_command_line_tells_it_and_every_other_word_is_the_hosts() {
    let host = "plugin `demo` changed since you looked at it, so it was not turned on: look at it again";
    let said = host_refusal("demo", host.to_string());
    assert_eq!(said, changed_while_reading("demo"));
    assert!(said.contains("read it again with `cursio plugin enable demo`"), "the words say what to do here, and not what a window does: {said}");
    for other in ["no plugin is called `demo`", "plugin `demo` has an invalid manifest (line 1)", "failed to save approval: no space left"] {
        assert_eq!(host_refusal("demo", other.to_string()), other);
    }
}
