//! `cursio doctor --agents` says how each agent stands on this computer, beside the cards (`build231_agents_page_health`, item 4): the same six facts that the
//! Agents page shows under a row, as a table and as JSON, with no path of the person's in either, and no agent run.

use super::cards;
use super::health::{document_with, json_of, read_in, text_of, text_with};
use crate::agents_health::Where;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;
use serde_json::Value;

/// A home of a test's own where no agent is.
fn empty_home(scratch: &Scratch) -> std::path::PathBuf {
    let home = scratch.create().to_path_buf();
    std::fs::create_dir_all(home.join("bin")).unwrap();
    home
}

/// A home with Claude Code in it (a program that leaves a mark when it is run, which nothing may do) and its settings file not JSON, so that its hooks
/// need a look. Every other agent is not here.
fn home_with_claude(scratch: &Scratch) -> (std::path::PathBuf, std::path::PathBuf) {
    let home = empty_home(scratch);
    let mark = home.join("it-ran");
    #[cfg(unix)]
    crate::testkit::stage::executable(&home.join("bin/claude"), format!("#!/bin/sh\ntouch '{}'\n", mark.display()));
    // A program of a Windows is a file with an ending that says so: the batch file of a package manager is what the agents are mostly there as.
    #[cfg(windows)]
    std::fs::write(home.join("bin/claude.cmd"), format!("@echo off\r\ntype nul > \"{}\"\r\n", mark.display())).unwrap();
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::write(home.join(".claude/settings.json"), b"{ this is not json").unwrap();
    (home, mark)
}

#[test]
fn the_table_is_a_block_of_six_lines_for_each_card_in_the_order_of_the_cards_and_the_json_says_the_same() {
    let scratch = Scratch::new("doctor-health-shape");
    let health = read_in(&Where::under(&empty_home(&scratch)), false);
    let text = text_of(&health);
    let mut lines = text.lines();
    assert!(lines.next().is_some_and(|heading| heading.starts_with("How each agent stands on this computer")), "{text}");
    let (mut keys, mut indented) = (Vec::new(), Vec::new());
    for line in lines {
        if line.starts_with(' ') {
            *indented.last_mut().expect("a line of facts belongs to an agent") += 1;
        } else {
            keys.push(line.split_whitespace().next().unwrap_or_default().to_string());
            indented.push(0);
        }
    }
    let cards: Vec<&str> = VendorId::ALL.iter().map(|id| id.spec().key).collect();
    assert_eq!(keys, cards, "one block for each card, in the order of the cards");
    assert!(indented.iter().all(|count| *count == 6), "six facts for each: {indented:?}");

    let json = json_of(&health);
    let each = json.as_array().expect("an array");
    assert_eq!(each.iter().map(|one| one["agent"].as_str().unwrap_or_default()).collect::<Vec<_>>(), cards);
    for one in each {
        let kinds: Vec<&str> = one["facts"].as_array().unwrap().iter().map(|fact| fact["kind"].as_str().unwrap_or_default()).collect();
        assert_eq!(kinds, ["installed", "signed_in", "hooks", "adapter", "sessions", "update"], "{}", one["agent"]);
        for fact in one["facts"].as_array().unwrap() {
            assert!(["ok", "attention", "missing", "unknown"].contains(&fact["grade"].as_str().unwrap_or_default()), "{fact}");
            assert!(fact["fix"].is_null() || ["sign_in", "install_hooks", "show_update_line", "open_folder", "move_adapter"].contains(&fact["fix"].as_str().unwrap_or_default()), "{fact}");
        }
        // No agent is here, so each is missing and the worst fact of each is that it is not installed.
        assert_eq!(one["worst"], "installed", "{}", one["agent"]);
    }
}

#[test]
fn a_fact_that_needs_a_look_says_what_is_wrong_and_what_to_do_by_hand_and_nothing_is_run() {
    let scratch = Scratch::new("doctor-health-claude");
    let (home, mark) = home_with_claude(&scratch);
    let health = read_in(&Where::under(&home), false);
    let text = text_of(&health);
    let block: Vec<&str> = text.lines().skip_while(|line| !line.starts_with("claude ")).skip(1).take_while(|line| line.starts_with(' ')).collect();
    assert_eq!(block.len(), 6, "{text}");
    assert!(block[0].contains("Installed") && block[0].contains("ok"), "{block:?}");
    assert!(block[2].contains("Hooks") && block[2].contains("attention") && block[2].contains("Its settings file cannot be read"), "{block:?}");
    assert!(block[2].ends_with("-> look at its folder"), "what the window's button does, told for a person with no window: {block:?}");
    let claude = json_of(&health);
    let claude = &claude[0];
    assert_eq!((claude["agent"].as_str(), claude["worst"].as_str()), (Some("claude"), Some("hooks")));
    assert_eq!((claude["facts"][2]["grade"].as_str(), claude["facts"][2]["fix"].as_str()), (Some("attention"), Some("open_folder")));
    assert!(!mark.exists(), "the agent is never run");
}

#[test]
fn no_path_of_the_persons_is_in_the_table_or_in_the_json() {
    let scratch = Scratch::new("doctor-health-paths");
    let (home, _) = home_with_claude(&scratch);
    let health = read_in(&Where::under(&home), false);
    let (text, json) = (text_of(&health), json_of(&health).to_string());
    let at = home.to_string_lossy().to_string();
    // A Windows home is spelt with `\` by the system and with `/` by a program that was told it so, and JSON writes a `\` as two.
    let spellings = [at.clone(), at.replace('\\', "/"), at.replace('\\', "\\\\")];
    for (what, said) in [("the table", &text), ("the JSON", &json)] {
        assert!(spellings.iter().all(|at| !said.contains(at.as_str())), "{what} names the home: {said}");
        assert!(!said.contains(".claude/settings.json") && !said.contains("settings.json"), "{what} names a file of the agent: {said}");
    }
}

#[test]
fn the_agent_with_two_roads_says_which_is_on_and_where_that_was_said_and_no_other_agent_has_the_line() {
    use super::health::{json_with_roads, road_of, text_with_roads};
    use crate::vendors::VendorSpec;
    use crate::vendors::pi::Route;
    let pi = VendorId::Pi.spec();
    // Mended to the new fact: nothing said is pi's own protocol now (it was the adapter), and the adapter is the road that the word `acp` picks.
    assert_eq!(road_of(pi, None, None), Some((Route::Rpc, "default")), "nothing said: the road that Cursio drives itself");
    assert_eq!(road_of(pi, None, Some("rpc")), Some((Route::Rpc, "config")));
    assert_eq!(road_of(pi, None, Some("acp")), Some((Route::Acp, "config")), "route = \"acp\" in the config is the adapter");
    assert_eq!(road_of(pi, Some("acp"), None), Some((Route::Acp, "environment")), "CURSIO_PI_ROUTE=acp is the adapter");
    assert_eq!(road_of(pi, Some(" RPC "), Some("acp")), Some((Route::Rpc, "environment")), "the environment's word wins, in any case and with spaces round it");
    assert_eq!(road_of(pi, Some("acp"), Some("rpc")), Some((Route::Acp, "environment")), "the environment's word wins over a file that says the other road");
    assert_eq!(road_of(pi, Some("fast"), Some("rpc")), Some((Route::Rpc, "config")), "a word that names no road is not heard");
    assert_eq!(road_of(pi, Some("fast"), Some("acp")), Some((Route::Acp, "config")));
    assert_eq!(road_of(pi, Some("fast"), Some("slow")), Some((Route::Rpc, "default")));
    for id in VendorId::ALL.iter().filter(|id| **id != VendorId::Pi) {
        assert_eq!(road_of(id.spec(), Some("rpc"), Some("rpc")), None, "{}", id.spec().key);
    }

    let scratch = Scratch::new("doctor-health-roads");
    let health = read_in(&Where::under(&empty_home(&scratch)), false);
    for (env, setting, on, by) in [
        (None, None, "rpc", "default"),
        (None, Some("rpc"), "rpc", "config"),
        (Some("rpc"), None, "rpc", "environment"),
        (None, Some("acp"), "acp", "config"),
        (Some("acp"), None, "acp", "environment"),
        (Some("acp"), Some("rpc"), "acp", "environment"),
    ] {
        let roads = |card: &VendorSpec| road_of(card, env, setting);
        let json = json_with_roads(&health, &roads);
        let each = json.as_array().expect("an array");
        let one = each.iter().find(|one| one["agent"] == "pi").expect("pi");
        assert_eq!((one["road"]["on"].as_str(), one["road"]["by"].as_str()), (Some(on), Some(by)));
        assert!(each.iter().filter(|other| other["agent"] != "pi").all(|other| other["road"].is_null()), "{json}");
        let text = text_with_roads(&health, &roads);
        let heading = text.lines().find(|line| line.starts_with("pi ")).expect("the block of pi");
        assert!(heading.contains(&format!("Thread road: {on}")), "{heading}");
        assert_eq!(text.matches("Thread road").count(), 1, "only the agent with two roads says one: {text}");
    }
}

#[test]
fn the_document_of_the_cards_is_as_it_was_and_the_facts_are_one_more_key_and_one_more_table() {
    let scratch = Scratch::new("doctor-health-document");
    let health = read_in(&Where::under(&empty_home(&scratch)), false);
    let mut with = document_with(&health);
    let facts = with.as_object_mut().expect("the document is an object").remove("health");
    assert_eq!(facts, Some(json_of(&health)), "the facts are the key `health`");
    assert_eq!(with, cards::document(), "and the rest of the document is the cards' own, the same on every computer");
    let document = cards::document();
    let text = text_with(&document, &health);
    assert!(text.starts_with(&cards::text(&document)), "the cards come first");
    assert!(text.ends_with(&text_of(&health)), "and the table of how each stands after them");
    assert_eq!(document.get("health"), None::<&Value>, "the cards' document alone has none");
}
