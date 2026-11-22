//! The line under the three levels of the Tools page that says what the chosen level costs an agent (b1413): `Cursio adds N tools, about X tokens`. N and X are the count that the
//! budget test holds to its lines (`mcp::cost::served_by`), for the level that the card stands on, which is the folder's where `This project` is on show; a folder whose Threads have
//! no tools has no level chosen, and the page says nothing. The page is read as `describe` says it. Nothing is started and nothing is written.

use super::project_choice::{front, project_says};
use super::tools_calm::tools_window;
use super::*;
use crate::mcp::cost::served_by;

/// What the page says under its levels, in the words of `describe`: none where the page says nothing there.
fn cost_says(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    said(cx, view).lines().find_map(|line| line.trim_start().strip_prefix("tools cost: ").map(str::to_string))
}

/// The line that the count of `set` makes, worked out here from its bytes and not by the page's own function: a token is four bytes, the tokens are told to the nearest hundred, and
/// a count over a thousand has its comma.
fn line_of(set: config::ToolsSet) -> String {
    let served = served_by(&set.options());
    let tokens = ((served.list_bytes + served.instructions_bytes) as f64 / 4.0 / 100.0).round() as usize * 100;
    format!("Cursio adds {} tools, about {} tokens", served.tools, crate::diff::thousands(tokens))
}

/// Whether the page's line begins with the count that `set` makes. The words after the count say who is given it (A1061b item 4: each agent that takes them) and are the page's: what this
/// test holds is the figures, which were held as one whole line before, words and all (that pin of a word is let go, as a pin of look is when a change breaks it).
fn counts_as(says: Option<String>, set: config::ToolsSet) -> bool {
    says.is_some_and(|line| line.starts_with(&line_of(set)))
}

#[gpui_kit::test]
fn the_page_says_what_the_chosen_level_adds_by_the_count_of_the_budget_and_a_folder_with_no_tools_says_nothing(cx: &mut TestAppContext) {
    use config::ToolsSet::{Look, Panes, Screen};
    // Each level, chosen in the file, is said by its own count: the lists differ, so the line follows the level and does not say one list for all.
    let mut lines = Vec::new();
    for set in [Panes, Look, Screen] {
        let config = Config { tools: config::ToolsConfig { set }, ..Config::default() };
        let (_guard, handle, view) = tools_window(cx, &config);
        drawn(cx, handle);
        assert!(counts_as(cost_says(cx, &view), set), "{set:?}: {}", said(cx, &view));
        lines.extend(cost_says(cx, &view));
    }
    lines.sort();
    lines.dedup();
    assert_eq!(lines.len(), 3, "the three levels are three lists: {lines:?}");

    // Where `This project` is on show the card stands on the folder's level: its count; and a folder whose Threads have no tools has no level chosen, so no line.
    {
        let (_guard, handle, view) = tools_window(cx, &project_says("", "chat_tools = \"read\"\n"));
        front(cx, handle, &view, true);
        drawn(cx, handle);
        assert!(counts_as(cost_says(cx, &view), Panes), "all projects: the general level's count: {}", said(cx, &view));
        click(cx, handle, "settings-scope-this");
        drawn(cx, handle);
        assert!(counts_as(cost_says(cx, &view), Look), "this project: the count of the level that the folder's Threads are given: {}", said(cx, &view));
    }
    let (_guard, handle, view) = tools_window(cx, &project_says("", "chat_tools = \"none\"\n"));
    front(cx, handle, &view, true);
    click(cx, handle, "settings-scope-this");
    drawn(cx, handle);
    assert!(said(cx, &view).contains("tools: level none;"), "no level is chosen: {}", said(cx, &view));
    assert_eq!(cost_says(cx, &view), None, "a level that serves nothing says nothing");
}
