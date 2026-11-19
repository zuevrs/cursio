//! The section `Cursio in <Agent>` of the page of one agent in Settings (`agent_page`, behind its hidden key; `agent_page::cursio`): the rows that stand in it and in which order, the hooks and
//! skill line with its button, the chip of Cursio's tools for this agent (a pick is a word of the person's table; the rule of a project and the master switch are said under it), what a
//! helper may do at most, the rows that moved from the old card of the agent (how it opens, the default, the model for small jobs) and the account menu in the head. Each window has the
//! files of the agents in a home of the test's own: nothing of this computer's agents is read, written or run.

use super::agent_list::scrolled_to;
use super::agent_page::{pick, set_config, the_page};
use super::keyboard_page::touch;
use super::*;
use crate::config::StartWord;

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

/// The line of the dump that begins with these words, without its indent.
fn line_of(seen: &str, start: &str) -> String {
    seen.lines().map(str::trim).find(|line| line.starts_with(start)).unwrap_or_default().to_string()
}

#[gpui_kit::test]
fn the_frame_is_called_for_the_agent_and_has_its_rows_in_order_the_status_first(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-cursio-rows", &[]);
    pick(cx, handle, "claude");
    let seen = said(cx, &view);
    assert!(seen.contains("    cursio: Cursio in Claude Code\n"), "{seen}");
    let boxes = scrolled_to(cx, handle, &view, "agent-page-status");
    let mut above = boxes.at("agent-page-status").y;
    for row in ["agent-page-hooks", "agent-page-tools", "agent-page-helper"] {
        let spot = boxes.at(row);
        assert!(spot.y > above - 0.5, "{row} comes after the row before it: {spot:?} after {above}");
        above = spot.y;
    }
    let frame = boxes.at("agent-page-frame-cursio");
    for row in ["agent-page-status", "agent-page-hooks", "agent-page-tools", "agent-page-helper"] {
        let spot = boxes.at(row);
        assert!(spot.x >= frame.x - 0.5 && spot.right() <= frame.right() + 0.5, "{row}: {spot:?} in {frame:?}");
    }
}

#[gpui_kit::test]
fn the_hooks_and_skill_line_says_how_far_it_is_set_up_and_has_the_button_that_finishes_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-cursio-hooks", &[]);
    pick(cx, handle, "claude");
    let boxes = scrolled_to(cx, handle, &view, "agent-page-hooks");
    // The home of the test has nothing of Cursio's in Claude Code: the word says so, and the one button sets it up. There is nothing to take out.
    assert_eq!(line_of(&said(cx, &view), "cursio hooks:"), "cursio hooks: Not set up | Set up", "{}", said(cx, &view));
    assert!(boxes.has("agent-page-hooks-set-up") && !boxes.has("agent-page-hooks-take-out"), "{:?}", names(&boxes));
    assert!(boxes.has("agent-page-hooks-value"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn the_chip_of_tools_is_the_agents_own_and_a_pick_is_a_word_of_the_table_for_that_agent_alone(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-cursio-tools", &[]);
    let (picked, _listening) = listen(cx, &view);
    pick(cx, handle, "claude");
    let seen = said(cx, &view);
    assert!(line_of(&seen, "cursio tools:").starts_with("cursio tools: Same as all agents | "), "{seen}");
    touch(cx, handle, &view, "select-agent-page-tools");
    click(cx, handle, "agent-page-tools-look-only");
    assert_eq!(*picked.borrow(), [Pick::AgentStart("claude", StartWord::Tools, Some("read".to_string()))]);
    // The table says a level now: the chip lights it, and the entry that follows the Tools page takes the word out again.
    set_config(cx, handle, &view, Config::parse("[agent_start.claude]\ntools = \"all\"\n").unwrap());
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(line_of(&seen, "cursio tools:").starts_with("cursio tools: Also the screen | Set for Claude Code only"), "{seen}");
    touch(cx, handle, &view, "select-agent-page-tools");
    click(cx, handle, "agent-page-tools-same-as-all-agents");
    assert_eq!(picked.borrow().last(), Some(&Pick::AgentStart("claude", StartWord::Tools, None)));
    // Another agent of the same file has the first entry: nothing is set for it.
    pick(cx, handle, "codex");
    assert!(line_of(&said(cx, &view), "cursio tools:").starts_with("cursio tools: Same as all agents | "), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_rule_of_the_project_and_the_master_switch_are_said_under_the_chip(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-cursio-caps", &[]);
    let project = crate::os_fs::canonical(home.join("project")).unwrap();
    let text = format!("chat_tools = \"all\"\n\n[agent_start.claude]\ntools = \"all\"\n\n[projects.\"{}\"]\nchat_tools = \"panes\"\n", crate::testkit::in_toml(&project));
    set_config(cx, handle, &view, Config::parse(&text).unwrap());
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.set_project(Some((project.clone(), "project".to_string())), cx))).expect("the window is open");
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(
        line_of(&seen, "cursio tools:").starts_with("cursio tools: Also the screen | Set for Claude Code only | This project\u{2019}s rule lowers it to Panes and browser"),
        "the agent's own level is the chip, and the words say that the project lowers it: {seen}"
    );
    // With the master switch off every level is off, and the row says why.
    set_config(cx, handle, &view, Config::parse(&format!("remote_control = false\n{text}")).unwrap());
    drawn(cx, handle);
    assert!(line_of(&said(cx, &view), "cursio tools:").ends_with("Off while remote control is off"), "{}", said(cx, &view));
}

#[gpui_kit::test]
fn what_a_helper_may_do_follows_the_mode_that_the_agent_starts_with(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-cursio-helper", &[]);
    pick(cx, handle, "claude");
    // A plain start of Claude Code begins in auto, which changes files without asking, so that is the most a helper of it may do.
    let boxes = scrolled_to(cx, handle, &view, "agent-page-helper");
    assert!(boxes.has("agent-page-helper-value"), "{:?}", names(&boxes));
    assert_eq!(line_of(&said(cx, &view), "cursio helper:"), "cursio helper: edit files", "{}", said(cx, &view));
    // With the mode that only plans, a helper may ask first and no more.
    set_config(cx, handle, &view, Config::parse("[agent_start.claude]\nmode = \"plan\"\n").unwrap());
    drawn(cx, handle);
    assert_eq!(line_of(&said(cx, &view), "cursio helper:"), "cursio helper: ask first", "{}", said(cx, &view));
}

#[gpui_kit::test]
fn the_rows_that_moved_from_the_old_card_are_here_and_do_what_they_did(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-cursio-moved", &[]);
    let (picked, _listening) = listen(cx, &view);
    pick(cx, handle, "claude");
    let boxes = scrolled_to(cx, handle, &view, "agent-page-default");
    assert!(boxes.has("agent-page-default") && boxes.has("settings-small-job-claude-same"), "{:?}", names(&boxes));
    // Make default is the pick that the old card made.
    click(cx, handle, "agent-page-default");
    assert!(matches!(picked.borrow().last(), Some(Pick::DefaultChatAgent(name)) if !name.is_empty()), "{:?}", picked.borrow());
    // An agent that opens both ways has the choice of how, under the names that the old card gave it. Claude Code opens as the Terminal here, so the press that changes
    // something is the one on the Thread, and it is the pick that the old card made; a press on the way that is chosen already changes nothing, as it did there.
    let boxes = scrolled_to(cx, handle, &view, "opens-claude-code-terminal");
    assert!(boxes.has("opens-claude-code-thread"), "{:?}", names(&boxes));
    assert!(said(cx, &view).contains("agent claude-code: ready; opens as the terminal"), "{}", said(cx, &view));
    let before = picked.borrow().len();
    click(cx, handle, "opens-claude-code-terminal");
    assert_eq!(picked.borrow().len(), before, "the way that is chosen is not picked again: {:?}", picked.borrow());
    click(cx, handle, "opens-claude-code-thread");
    assert_eq!(picked.borrow().last(), Some(&Pick::AcpAgent("Claude Code".to_string(), true)));
}

#[gpui_kit::test]
fn an_agent_with_accounts_has_the_account_menu_in_its_head_and_one_without_has_none(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-page-cursio-accounts", &[]);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_stand_in(home.join("accounts")))).expect("the window is open");
    let boxes = pick(cx, handle, "claude");
    let (head, menu) = (boxes.at("agent-page-head"), boxes.at("select-agent-page-account"));
    assert!(menu.x >= head.x - 0.5 && menu.right() <= head.right() + 0.5 && menu.y >= head.y - 0.5 && menu.bottom() <= head.bottom() + 0.5, "the menu is in the head: {menu:?} in {head:?}");
    // Its last entry makes the form of a new account, which stands in the frame of Cursio's own part.
    click(cx, handle, "select-agent-page-account");
    click(cx, handle, "agent-page-account-add-account");
    let form = scrolled_to(cx, handle, &view, "agent-account-name");
    assert!(form.has("agent-account-name") && form.has("agent-account-save"), "{:?}", names(&form));
    // An agent that has no accounts has no menu.
    let boxes = pick(cx, handle, "gemini");
    assert!(!boxes.has("select-agent-page-account"), "{:?}", names(&boxes));
}
