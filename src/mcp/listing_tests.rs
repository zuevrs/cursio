//! The list of the built-in tools that `cursio actions` prints (`build105`, t7) is held to what the server itself lists: every tool that `tools/list`
//! gives with all the groups on is in it and every tool in it is one the server gives, and the first sentence of a tool's words is cut whole.

use super::*;
use std::collections::BTreeSet;

/// What `tools/list` gives with every group of the built-in tools on. The plugins' tools are left off: they come from the plugins that are
/// installed on the computer, and they are not in `cursio actions`.
fn served_with_all_groups() -> BTreeSet<String> {
    let groups = Group::ALL.into_iter().filter(|group| *group != Group::Plugins).collect();
    let options = Options { groups, ..Options::default() };
    let server = Server::new(&options, Box::new(NoRunner));
    let answer = server.answer(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}), &Cancel::default()).expect("tools/list is answered");
    answer["result"]["tools"]
        .as_array()
        .expect("a list of tools")
        .iter()
        .map(|tool| tool["name"].as_str().expect("a name").to_string())
        .collect()
}

#[test]
fn the_listing_is_every_tool_the_server_lists_with_all_its_groups_and_no_other_and_each_once() {
    let served = served_with_all_groups();
    let listed: Vec<&str> = listing().iter().map(|tool| tool.name).collect();
    let once: BTreeSet<String> = listed.iter().map(|name| name.to_string()).collect();
    assert_eq!(once.len(), listed.len(), "a tool is listed twice: {listed:?}");
    assert!(served.len() >= 20, "the server gave only {served:?}");
    let missing: Vec<&String> = served.iter().filter(|name| !once.contains(*name)).collect();
    let extra: Vec<&String> = once.iter().filter(|name| !served.contains(*name)).collect();
    assert!(missing.is_empty(), "the server lists them and `cursio actions` does not: {missing:?}");
    assert!(extra.is_empty(), "`cursio actions` lists them and the server does not: {extra:?}");
    for name in listed {
        assert!(is_builtin_tool_name(name), "`{name}` is listed and is not a built-in tool's name");
    }
}

#[test]
fn a_tools_group_level_and_effect_are_the_servers_own() {
    let by_name = |name: &str| listing().into_iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("no tool `{name}`"));
    let list = by_name("pane_list");
    assert_eq!((list.group, list.level, list.effect), ("panes", "read", "reads"));
    let send = by_name("pane_send");
    assert_eq!((send.group, send.level, send.effect), ("panes", "panes", "does"));
    assert!(send.args.contains(&("pane", true)) && send.args.contains(&("text", true)) && send.args.contains(&("enter", false)), "{:?}", send.args);
    for tool in listing() {
        assert!(["panes", "browser", "screen", "project", "publish"].contains(&tool.group), "{}: {}", tool.name, tool.group);
        assert!(["read", "panes", "all"].contains(&tool.level), "{}: {}", tool.name, tool.level);
        // What may do anything is never at the level that only reads.
        assert!(tool.effect != "does" || tool.level != "read", "{} may do anything and is at the level `read`", tool.name);
        assert!(!tool.title.is_empty() && !tool.about.is_empty() && !tool.about.contains('\n'), "{}", tool.name);
    }
}

#[test]
fn the_first_sentence_is_cut_at_the_first_full_stop_on_one_line_and_never_in_the_middle_of_a_cluster() {
    assert_eq!(first_sentence("Reads a pane. And more."), "Reads a pane.");
    assert_eq!(first_sentence("One line\n   with a break  and gaps. Next"), "One line with a break and gaps.");
    assert_eq!(first_sentence("no full stop at all"), "no full stop at all");
    assert_eq!(first_sentence("Version 1.2 is fine. Next"), "Version 1.2 is fine.");
    assert_eq!(first_sentence("ends with a stop."), "ends with a stop.");
    assert_eq!(first_sentence(""), "");
    assert_eq!(first_sentence("   \n  "), "");
    assert_eq!(first_sentence(&"a".repeat(5000)).chars().count(), 200);
    // A family of four emoji (seven chars) that would straddle the 200th letter goes whole, not in halves.
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}\u{200D}\u{1F466}";
    assert_eq!(first_sentence(&format!("{}{family}{family} end", "a".repeat(199))), "a".repeat(199));
    // A flag (two regional indicators) and a letter with its accents the same.
    let flag = "\u{1F1F3}\u{1F1F4}";
    assert_eq!(first_sentence(&format!("{}{flag}", "a".repeat(199))), "a".repeat(199));
    let accented = "e\u{301}\u{302}\u{303}";
    assert_eq!(first_sentence(&format!("{}{accented}", "a".repeat(198))), format!("{}{accented}", "a".repeat(198)).chars().take(198).collect::<String>());
}
