//! The door of an agent to what the person has (`open`, `pack_agents_one_briefing`): a tool of the panes, one that does (a Thread that is gone back to is an agent that starts, as `agent_start` is),
//! given wherever the panes are given and never where only looking is, and with nothing of what an agent says able to be taken for an option. What it opens (a folder, a Thread that the person already
//! has, behind the front tab) is `control::open`'s, tested there with the server made up.

use super::*;
use crate::config::ChatTools;

/// The names of the tools that a level of `chat_tools` gives, or none where the level gives no tools at all.
fn names_at(level: ChatTools) -> Option<Vec<&'static str>> {
    let words: Vec<String> = level.serve()?.iter().map(|word| word.to_string()).collect();
    let options = Options::parse(&words).expect("the words of a level are options");
    Some(server(&options, &Fake::saying("")).tools().iter().map(|tool| tool.name).collect())
}

#[test]
fn the_door_is_given_with_the_panes_and_never_where_only_looking_is_or_where_there_are_no_tools() {
    assert!(names_at(ChatTools::Panes).expect("tools").contains(&"open"), "the panes level has the door");
    assert!(names_at(ChatTools::All).expect("tools").contains(&"open"), "so has the level above it");
    assert!(!names_at(ChatTools::Read).expect("tools").contains(&"open"), "a Thread that may only look opens nothing");
    assert!(names_at(ChatTools::None).is_none(), "no tools is no door");
    // The server that a person starts with no words after `cursio mcp` is the new Thread's, and has it.
    assert!(all_tools(&Options::default()).iter().any(|tool| tool.name == "open"));
}

#[test]
fn the_door_is_a_tool_that_does_and_needs_what_it_opens_and_takes_nothing_for_an_option() {
    let tools = all_tools(&Options::default());
    let tool = tools.iter().find(|tool| tool.name == "open").expect("the door is a tool");
    assert!(tool.group == Group::Panes, "it is a tool of the panes: it opens a tab");
    assert_eq!(tool.effect, Effect::Does, "a Thread that is gone back to starts an agent, so a client that lets a small tool through unasked is told it is not one");
    let listed = tool.listed();
    assert_eq!(listed["inputSchema"]["required"], json!(["what"]));
    assert_eq!(tool.args.len(), 1, "the door has one argument: what to open; `tab_go` is the way to ask for the tab in front");
    assert!(comes_to("open", json!({}), &Options::default()).is_err(), "the door asks what to open");
    // What an agent says is the word after `--`, so a folder or a link that looks like an option is still a word.
    let hostile = comes_to("open", json!({ "what": "--machine=x" }), &Options::default()).expect("a word is a word");
    assert_eq!(hostile.argv, words(&["open", "--", "--machine=x"]));
}
