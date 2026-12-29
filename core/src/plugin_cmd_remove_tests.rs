//! `cursio plugin remove`: what it refuses before it looks at anything, the lines it prints before it asks for the id, and the removal that
//! needs no session server (it takes the same places in the same order as the host does).

use super::*;
use crate::plugin_host::remove::Kept;
use crate::testkit::scratch::Scratch;
use std::path::Path;
use crate::testkit::small::{strings as words};

#[test]
fn a_removal_is_refused_from_an_agent_pane_and_with_a_yes_that_would_answer_for_the_person() {
    assert_eq!(remove_refusal(true, &words(&["demo"])).as_deref(), Some("only a person outside an agent pane may remove a plugin"));
    assert_eq!(
        remove_refusal(false, &words(&["demo", "--yes"])).as_deref(),
        Some("`cursio plugin remove` has no --yes: a person must confirm by typing the plugin id")
    );
    assert!(remove_refusal(false, &words(&["-y", "demo"])).is_some());
    assert_eq!(remove_refusal(false, &words(&["demo"])), None);
    assert!(remove_refusal(true, &words(&["demo", "--yes"])).unwrap().contains("agent pane"), "the pane comes first");
}

#[test]
fn the_lines_before_the_id_is_asked_for_say_which_plugin_where_and_what_is_taken() {
    let kept = Kept { folder: true, approval: true, settings: true, data: true, snapshots: false };
    assert_eq!(
        remove_lines("demo", Path::new("/home/me/plugins/demo"), &kept),
        vec![
            "Plugin:  demo".to_string(),
            "Folder:  /home/me/plugins/demo".to_string(),
            "Takes:   its folder, its approval, its settings and its stored data".to_string(),
        ]
    );
}

#[test]
fn a_removal_with_no_server_takes_the_same_places_and_the_config_forgets_the_plugin() {
    let base = Scratch::new("plugin-remove-cmd");
    base.create();
    let (plugins, data, config_file) = (base.join("plugins"), base.join("data"), base.join("config.toml"));
    for id in ["demo", "other"] {
        std::fs::create_dir_all(plugins.join(id)).unwrap();
        std::fs::write(plugins.join(id).join("plugin.toml"), "x = 1\n").unwrap();
        let kept = plugin_host::plugin_data_dir(&data, id);
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("log.txt"), "hello\n").unwrap();
    }
    std::fs::write(
        &config_file,
        "# mine\n[plugins]\nenabled = [\"demo\", \"other\"]\n\n[plugin.demo]\nlevel = 3\n\n[plugin.other]\nlevel = 4\n",
    )
    .unwrap();
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", "aaa", "cli", 1);
    approvals.approve("other", "bbb", "cli", 1);
    approvals.save(&data).unwrap();

    let taken = remove_without_server_in(&config_file, &plugins, &data, "demo").expect("it is removed");
    assert_eq!(taken, Kept { folder: true, approval: true, settings: true, data: true, snapshots: false });

    assert!(!plugins.join("demo").exists() && plugins.join("other").join("plugin.toml").is_file(), "its folder and no other");
    assert!(!plugin_host::plugin_data_dir(&data, "demo").exists() && plugin_host::plugin_data_dir(&data, "other").join("log.txt").is_file(), "its data and no other");
    let table = ApprovalStore::load(&data);
    assert!(!table.plugins.contains_key("demo") && table.plugins.contains_key("other"), "its approval and no other");
    let text = std::fs::read_to_string(&config_file).unwrap();
    assert!(text.contains("# mine") && text.contains("[plugin.other]") && !text.contains("demo"), "the config forgot it and kept the rest: {text}");

    let again = remove_without_server_in(&config_file, &plugins, &data, "demo").unwrap_err();
    assert_eq!(again, "no plugin is called `demo`", "a second removal finds nothing");
    let odd = remove_without_server_in(&config_file, &plugins, &data, "../other").unwrap_err();
    assert!(odd.contains("is not a valid plugin id"), "{odd}");
    assert!(plugins.join("other").join("plugin.toml").is_file(), "a path that was asked for took nothing");
}

#[test]
fn the_request_to_remove_is_asked_for_by_its_own_word_that_the_greeting_lists_after_wake_mode() {
    use crate::wire::{self, Request};
    assert_eq!(wire::READS_PLUGIN_REMOVE, "plugin_remove");
    assert_eq!(Request::PluginRemove { id: "demo".into(), from_pane: false }.needs_read(), Some(wire::READS_PLUGIN_REMOVE));
    // Mended to the new fact (b3716): the word `away` was put after it, so it is no longer the last of the list. A new word still goes at the end, so this one
    // stays right after the word that was last before it.
    let words = wire::reads();
    let at = words.iter().position(|word| word == wire::READS_PLUGIN_REMOVE).expect("the greeting lists it");
    assert_eq!(at.checked_sub(1).and_then(|before| words.get(before)).map(String::as_str), Some(wire::READS_WAKE_MODE), "a new word goes at the end of the list");
    let turn_on = Request::PluginSetEnabled { id: "demo".into(), enabled: true, from_pane: false, reviewed: None };
    assert_eq!(turn_on.needs_read(), None, "what came before is not asked for by a word");
    let held = Request::PluginSetEnabled { id: "demo".into(), enabled: true, from_pane: false, reviewed: Some("0a1b:2c3d".into()) };
    assert_eq!(held.needs_read(), None, "a yes that says what it was given for is a key on the request that came before, so a server that does not read the key is not asked for a word either");
}

#[test]
fn the_server_that_does_not_know_remove_is_told_in_the_words_every_such_command_uses() {
    assert!(OLDER_SERVER_FOR_PLUGIN_REMOVE.contains("`plugin remove`") && OLDER_SERVER_FOR_PLUGIN_REMOVE.contains("Quit and End All Panes"), "{OLDER_SERVER_FOR_PLUGIN_REMOVE}");
}
