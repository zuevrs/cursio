//! What `cursio mcp` gives, lists and says where the system has no screen tools. On Windows each of them would be `cursio screen` run for an agent, and `cursio screen` is refused there (`win_help::runs`), so the
//! options that stand for every tool (`--all`, the scope `all`, the third level of the tools) are every tool but those, an option that names the screen is kept as it was said and refused where it would be written down,
//! and a server that is told to give them gives the others and says why it has not those. The system is a value (`windows`) that `parse_on`, `Server::new_on`, `listing_on` and `usage_on` take, since a test is never
//! run as Windows (`win_help::here`); what any other system does is held to what it did.

use super::*;
use crate::config::{ChatTools, ToolsSet};
use std::collections::BTreeSet;

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// A runner that runs nothing and has no plugins, so that no test of these asks a session server for any.
struct Nothing;

impl Runner for Nothing {
    fn run(&self, _: &Call, _: &Cancel) -> Outcome {
        Outcome { code: -1, out: String::new(), err: String::new(), end: End::Unstarted("not here".to_string()) }
    }

    fn plugin_tools(&self) -> Vec<crate::plugin_proto::PluginListedTool> {
        Vec::new()
    }
}

/// The names that `tools/list` gives of a server of the system that `windows` says, started with `options`.
fn listed_by(windows: bool, options: &Options) -> BTreeSet<String> {
    let server = Server::new_on(windows, options, Box::new(Nothing));
    let answer = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &Cancel::default()).expect("tools/list is answered");
    answer["result"]["tools"].as_array().expect("a list of tools").iter().map(|tool| tool["name"].as_str().expect("a name").to_string()).collect()
}

/// The names of the screen's tools, as the server knows them.
fn screen_names() -> Vec<&'static str> {
    all_tools(&Options::default()).iter().filter(|tool| tool.group == Group::Screen).map(|tool| tool.name).collect()
}

/// Every group of the built-in tools, as an agent that was told `--all` on a Mac asks for them. The plugins' tools come from the computer and are left off, as `listing_tests` leaves them.
fn every_group() -> Options {
    Options { groups: Group::ALL.into_iter().filter(|group| *group != Group::Plugins).collect(), ..Options::default() }
}

#[test]
fn all_is_every_group_that_the_system_serves_and_the_screen_is_served_where_it_is_a_tool_there() {
    assert!(screen_served(false) && !screen_served(true));
    assert_eq!(Group::served_on(false), Group::ALL);
    assert_eq!(Group::served_on(true), [Group::Panes, Group::Browser, Group::Project, Group::Publish, Group::Plugins]);
    for said in [&["--all"][..], &["--scope", "all"], &["--tools=all"], &["--all", "--read-only"], &["--read-only", "--scope", "all"]] {
        let on_windows = Options::parse_on(&words(said), true).unwrap_or_else(|why| panic!("{said:?}: {why}"));
        let elsewhere = Options::parse_on(&words(said), false).unwrap_or_else(|why| panic!("{said:?}: {why}"));
        assert_eq!(on_windows.groups, Group::served_on(true), "{said:?}");
        assert_eq!(elsewhere.groups, Group::ALL, "{said:?}");
        assert_eq!(on_windows.read_only, elsewhere.read_only, "{said:?}: what only looks is the same on both");
        assert!(!on_windows.asks_for_unserved_on(true), "{said:?} asks for what Windows has");
        // What is written for an agent to start says no screen, and is read back as the same set; the other systems write what they wrote.
        let written = on_windows.words();
        assert!(!written.iter().any(|word| word.contains("screen")), "{said:?} is written as {written:?}");
        assert_eq!(Options::parse_on(&written, true).expect("its words are taken"), on_windows, "{said:?}");
        assert_eq!(Options::parse_on(&elsewhere.words(), false).expect("its words are taken"), elsewhere, "{said:?}");
    }
}

#[test]
fn a_screen_that_is_named_stays_asked_for_and_is_never_made_into_other_tools() {
    for said in [
        &["--screen"][..],
        &["--screen", "--read-only"],
        &["--panes", "--screen"],
        &["--screen-only", "Notes"],
        &["--screen-only=Notes,Safari"],
        &["--all", "--screen-only", "Notes"],
        &["--scope", "screen"],
        &["--tools=read,screen"],
        &["--scope", "all,screen"],
    ] {
        let asked = Options::parse_on(&words(said), true).unwrap_or_else(|why| panic!("{said:?}: {why}"));
        assert!(asked.groups.contains(&Group::Screen), "{said:?} is turned into {:?}", asked.groups);
        assert_ne!(asked.groups, Options::default().groups, "{said:?} is made the usual tools, which is more than was asked");
        assert!(asked.asks_for_unserved_on(true), "{said:?}");
        assert!(!asked.asks_for_unserved_on(false), "{said:?} is served where the screen is");
        // Where the screen is served nothing is different from what `parse` gives.
        assert_eq!(Options::parse_on(&words(said), false).expect("taken"), Options::parse(&words(said)).expect("taken"), "{said:?}");
    }
}

#[test]
fn options_that_leave_the_screen_alone_ask_for_nothing_that_windows_lacks_and_are_what_they_were() {
    for said in [
        &[][..],
        &["--read-only"],
        &["--panes"],
        &["--browser", "--read-only"],
        &["--project"],
        &["--git", "--publish"],
        &["--plugins"],
        &["--scope", "read"],
        &["--scope", "panes,browser,git"],
        &["--scope", "none"],
        &["--profile", "work"],
    ] {
        let on_windows = Options::parse_on(&words(said), true).unwrap_or_else(|why| panic!("{said:?}: {why}"));
        assert!(!on_windows.asks_for_unserved_on(true), "{said:?}");
        assert_eq!(on_windows, Options::parse_on(&words(said), false).expect("taken"), "{said:?}: Windows takes them as the other systems do");
    }
}

#[test]
fn what_is_wrongly_said_is_refused_in_the_same_words_on_every_system() {
    for said in [
        &["--screen-only"][..],
        &["--screen-only", ""],
        &["--screen-only", "--read-only"],
        &["--screen-only", ","],
        &["--scope"],
        &["--scope", ""],
        &["--scope", "everything"],
        &["--scope", "none,screen"],
        &["--tools", "read,,screen"],
        &["--profile"],
        &["--profile", "-x"],
        &["--nonsense"],
        &["screen"],
    ] {
        let on_windows = Options::parse_on(&words(said), true).err();
        assert!(on_windows.is_some(), "{said:?} is taken");
        assert_eq!(on_windows, Options::parse_on(&words(said), false).err(), "{said:?}");
    }
    assert!(Options::from_scope_on("", true).is_err() && Options::from_scope_on("everything", true).is_err());
    // `none` is no tools anywhere, and asks for nothing that Windows lacks.
    assert_eq!(Options::from_scope_on("none", true), Ok(None));
}

#[test]
fn a_server_of_windows_lists_no_screen_tool_asked_for_or_not_and_the_others_it_was_asked_for() {
    let screen = screen_names();
    assert!(screen.len() >= 3 && screen.contains(&"screen_windows"), "the screen has its tools: {screen:?}");
    let on_a_mac = listed_by(false, &every_group());
    for name in &screen {
        assert!(on_a_mac.contains(*name), "a server of the other systems does not give {name}");
    }
    // A list that was written for a Mac (`--all` before this was known, or the third level of the tools) starts a server on Windows, and it has the tools that Windows has.
    let on_windows = listed_by(true, &every_group());
    let rest: BTreeSet<String> = on_a_mac.iter().filter(|name| !screen.contains(&name.as_str())).cloned().collect();
    assert_eq!(on_windows, rest);
    for name in ["pane_list", "browser_open", "git_status", "git_commit"] {
        assert!(on_windows.contains(name), "Windows has no {name}");
    }
    // A server that was asked for the screen alone has no tool at all, and one that was asked for it with others has theirs.
    let alone = Options::parse_on(&words(&["--screen", "--read-only"]), true).expect("taken");
    assert!(listed_by(true, &alone).is_empty());
    let with_panes = listed_by(true, &Options { groups: vec![Group::Panes, Group::Screen], ..Options::default() });
    assert!(with_panes.contains("pane_list") && !with_panes.iter().any(|name| name.starts_with("screen_")), "{with_panes:?}");
}

#[test]
fn a_call_of_a_screen_tool_on_windows_is_refused_with_the_reason_and_runs_nothing() {
    let server = Server::new_on(true, &every_group(), Box::new(Nothing));
    for name in screen_names() {
        let call = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": name, "arguments": {}}});
        let answer = server.answer(&call, &Cancel::default()).expect("a call is answered");
        let message = answer["error"]["message"].as_str().unwrap_or_else(|| panic!("{name} was not refused: {answer}"));
        assert!(message.contains(name) && message.contains("not one of this server's tools") && message.contains(SCREEN_NOT_SERVED), "{name}: {message}");
    }
    // A tool of another group that is not given says its own reason, and not the screen's.
    let call = json!({"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": {"name": "git_commit", "arguments": {}}});
    let answer = Server::new_on(true, &Options::default(), Box::new(Nothing)).answer(&call, &Cancel::default()).expect("a call is answered");
    assert!(!answer.to_string().contains(SCREEN_NOT_SERVED), "{answer}");
}

#[test]
fn what_an_agent_is_told_of_the_tools_has_no_screen_where_there_is_none() {
    let on_windows = Server::new_on(true, &every_group(), Box::new(Nothing)).instructions();
    let elsewhere = Server::new_on(false, &every_group(), Box::new(Nothing)).instructions();
    assert!(elsewhere.contains("screen_windows"), "the other systems tell of the screen's tools");
    for word in ["screen_windows", "screen_screenshot", "The screen tools"] {
        assert!(!on_windows.contains(word), "Windows tells of the screen: {word}");
    }
    assert!(on_windows.contains("pane_list") && on_windows.contains("browser_open"), "the rest is told");
}

#[test]
fn the_list_of_actions_of_windows_has_no_screen_tool_and_is_what_its_server_gives_with_every_group() {
    let on_a_mac = listing_on(false);
    assert_eq!(on_a_mac, listing(), "a test is run as a Mac is");
    let screen = screen_names();
    assert_eq!(on_a_mac.iter().filter(|tool| tool.group == "screen").count(), screen.len());
    let on_windows = listing_on(true);
    let names: Vec<&str> = on_windows.iter().map(|tool| tool.name).collect();
    assert!(on_windows.iter().all(|tool| tool.group != "screen" && !tool.name.starts_with("screen_")), "{names:?}");
    assert_eq!(on_windows.len() + screen.len(), on_a_mac.len());
    let listed: BTreeSet<String> = names.iter().map(|name| name.to_string()).collect();
    assert_eq!(listed.len(), names.len(), "a tool is listed twice: {names:?}");
    assert_eq!(listed, listed_by(true, &every_group()), "`cursio actions` is held to the list of the server on Windows too");
}

#[test]
fn the_usage_of_windows_offers_no_screen_and_says_so_and_the_other_systems_keep_theirs() {
    // The lines of the text are cut where the width ends, so it is read with its white space as one space.
    let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let elsewhere = usage_on(false);
    assert_eq!(elsewhere, usage());
    for word in ["[--screen [--screen-only APP]]", "--all is all six", "project, screen, publish,", "The screen's (screen_*", "--screen-only APP[,APP]", "`cursio screen check`", "macOS"] {
        assert!(flat(&elsewhere).contains(word), "the usage of the other systems lost {word}");
    }
    let on_windows = usage_on(true);
    for word in ["--screen", "screen_", "all six", "cursio screen check", "macOS"] {
        assert!(!flat(&on_windows).contains(word), "the usage of Windows still says {word}:\n{on_windows}");
    }
    for word in ["--all is all five", "The screen's tools are not on Windows yet (`cursio screen` is refused there).", "The publishing tools"] {
        assert!(flat(&on_windows).contains(word), "the usage of Windows does not say {word}:\n{on_windows}");
    }
    // Every other word of it is still there.
    for word in [
        "--read-only",
        "--panes",
        "--browser",
        "--project",
        "--publish",
        "--plugins",
        "--all",
        "--scope SET",
        "--profile NAME",
        "cursio mcp install",
        "cursio mcp uninstall",
        "cursio mcp status",
        "cursio mcp tools",
        "cursio mcp config",
        "CURSIO_MCP_LOG",
    ] {
        assert!(on_windows.contains(word), "the usage of Windows lost {word}");
    }
}

#[test]
fn the_third_level_of_the_tools_and_the_all_level_of_a_thread_are_what_windows_has() {
    let third = ToolsSet::Screen;
    assert_eq!(third.options_on(false).groups, Group::ALL);
    assert_eq!(third.options_on(true).groups, Group::served_on(true));
    assert!(!third.options_on(true).asks_for_unserved_on(true));
    assert_eq!(third.options_on(true).words(), words(&["--panes", "--browser", "--project", "--publish", "--plugins"]));
    assert_eq!(Options::parse_on(&third.options_on(true).words(), true).expect("taken"), third.options_on(true));
    for other in [ToolsSet::Panes, ToolsSet::Look] {
        assert_eq!(other.options_on(true), other.options_on(false), "{other:?} is the same on every system");
    }
    // The all level of a Thread starts `cursio mcp --all`, which Windows reads as what it has.
    let serve: Vec<String> = ChatTools::All.serve().expect("the level gives tools").iter().map(|word| word.to_string()).collect();
    let started = Options::parse_on(&serve, true).expect("the words are taken");
    assert_eq!(started.groups, Group::served_on(true));
    assert!(!started.asks_for_unserved_on(true));
}
