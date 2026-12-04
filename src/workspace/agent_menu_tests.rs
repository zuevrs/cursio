//! What the person said of the `+` menu (`[agent_menu]`, `config::AgentMenu`): the order of the agents in the list that the menu, the page of a new tab and the head of a Thread make, and the
//! agents that are left out of it. Said nothing, the list is what it always was. The agent in use and the default lead whatever the order says, and an agent that a Thread is with stays a row
//! though it is hidden. No agent runs: the agents are the person's own, whose programs are looked for and not started.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::agent_switch::{agent_rows_arranged, with_folded_hidden};
use super::agent_switch_tests::own_catalogue;
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::catalogue::{Entry, Kind as EntryKind, State};
use crate::chat_ui::agent_list::AgentList;
use crate::config::AgentMenu;
use gpui_kit::TestAppContext;

const THREAD: PaneId = 61;

/// An agent of the person's own config, whose id is its name in lower case.
fn entry(name: &str) -> Entry {
    Entry {
        id: name.to_lowercase(),
        name: name.to_string(),
        kind: EntryKind::Acp,
        command: vec![name.to_lowercase()],
        how_to_install: Vec::new(),
        homepage: String::new(),
        auth: Vec::new(),
        notes: String::new(),
        cwd: None,
        needs: name.to_lowercase(),
        own: true,
    }
}

/// Alpha and Beta are ready, Gamma waits for a sign-in, Echo is only found.
fn state(entry: &Entry) -> State {
    match entry.id.as_str() {
        "alpha" | "beta" => State::Ready,
        "gamma" => State::NeedsSignIn,
        _ => State::Found,
    }
}

fn four() -> Vec<Entry> {
    ["Alpha", "Beta", "Gamma", "Echo"].into_iter().map(entry).collect()
}

fn ids(list: &AgentList) -> Vec<String> {
    list.rows.iter().map(|row| row.id.clone()).collect()
}

fn rows(named: Option<&str>, last: Option<&str>, who: &str, menu: &AgentMenu) -> Vec<String> {
    ids(&agent_rows_arranged(&four(), named, last, who, &state, &|_| None, &|_| 0, menu))
}

fn menu(order: &[&str], hidden: &[&str]) -> AgentMenu {
    AgentMenu { order: order.iter().map(|id| id.to_string()).collect(), hidden: hidden.iter().map(|id| id.to_string()).collect() }
}

#[test]
fn a_menu_that_says_nothing_is_the_list_as_it_always_was() {
    let none = AgentMenu::default();
    assert_eq!(rows(None, None, "Alpha", &none), ["alpha", "beta", "gamma", "echo"], "the one in use, then the ones that are ready, the sign-in and the found one");
    assert_eq!(rows(Some("Beta"), Some("echo"), "Alpha", &none), ["alpha", "beta", "echo", "gamma"], "in use, the default, the one used last, then the rest");
    // A table that names an agent that is not in the catalogue changes nothing for the ones that are.
    assert_eq!(rows(None, None, "Alpha", &menu(&["nobody"], &["nobody"])), ["alpha", "beta", "gamma", "echo"]);
}

#[test]
fn the_order_of_the_person_stands_before_the_agent_used_last_and_the_state_and_after_the_one_in_use_and_the_default() {
    let order = menu(&["echo", "gamma", "beta", "alpha"], &[]);
    // Nothing in use and no default: the order is the list, whatever is ready and whatever was used last.
    assert_eq!(rows(None, Some("beta"), "", &order), ["echo", "gamma", "beta", "alpha"]);
    // The agent in use and then the default lead, as they always did; the order is the rest.
    assert_eq!(rows(None, None, "Alpha", &order), ["alpha", "echo", "gamma", "beta"]);
    assert_eq!(rows(Some("Beta"), None, "Alpha", &order), ["alpha", "beta", "echo", "gamma"]);
    // An agent that the order does not name stands after the ones it names, in its usual place among the others.
    assert_eq!(rows(None, None, "", &menu(&["echo"], &[])), ["echo", "alpha", "beta", "gamma"]);
}

#[test]
fn an_agent_that_is_hidden_is_left_out_unless_a_thread_is_with_it() {
    let hidden = menu(&[], &["beta", "echo"]);
    assert_eq!(rows(None, None, "Alpha", &hidden), ["alpha", "gamma"]);
    assert_eq!(rows(None, None, "Beta", &hidden), ["beta", "alpha", "gamma"], "the agent that a Thread is with stays a row, ticked");
    // A default that is hidden is left out too: hiding is the person's last word on what the list shows.
    assert_eq!(rows(Some("Beta"), None, "Alpha", &hidden), ["alpha", "gamma"]);
    // Hidden and named in the order: left out all the same.
    assert_eq!(rows(None, None, "", &menu(&["beta", "alpha"], &["beta"])), ["alpha", "gamma", "echo"]);
}

#[test]
fn an_agent_that_is_another_ones_second_name_is_left_out_as_a_hidden_one_is_and_stays_a_row_where_a_thread_is_with_it() {
    let entries = four();
    let beta_is_a_second_name = |entry: &Entry| entry.id == "beta";
    // The person's own table stands as it was, and the folded agent is added to what it hides (once, though the person hid it too).
    let table = with_folded_hidden(&menu(&["gamma"], &["echo"]), &entries, &beta_is_a_second_name);
    assert_eq!((table.order.clone(), table.hidden.clone()), (vec!["gamma".to_string()], vec!["echo".to_string(), "beta".to_string()]));
    assert_eq!(with_folded_hidden(&menu(&[], &["beta"]), &entries, &beta_is_a_second_name).hidden, ["beta"]);
    // Nothing is folded: the table is the person's, as it was.
    assert_eq!(with_folded_hidden(&menu(&["gamma"], &["echo"]), &entries, &|_| false), menu(&["gamma"], &["echo"]));
    // The list leaves it out, and keeps it where a Thread is with it.
    let table = with_folded_hidden(&menu(&[], &["echo"]), &entries, &beta_is_a_second_name);
    let list = |who: &str| ids(&agent_rows_arranged(&entries, None, None, who, &state, &|_| None, &|_| 0, &table));
    assert_eq!(list("Alpha"), ["alpha", "gamma"]);
    assert_eq!(list("Beta"), ["beta", "alpha", "gamma"]);
}

#[gpui_kit::test]
fn the_page_of_a_new_tab_and_the_list_of_a_thread_follow_the_menu_of_the_config(cx: &mut TestAppContext) {
    let home = TestHome::new("agent-menu-door");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(THREAD, "claude")], false);
    cx.update(|cx| ws.update(cx, |ws, _| own_catalogue(ws)));
    begins_a_thread(&ws, THREAD, "Alpha", &home, cx);
    let tiles = |cx: &mut TestAppContext| cx.update(|cx| ids(&ws.read(cx).start_list_for_new_tab(None)));
    let list = |cx: &mut TestAppContext| cx.update(|cx| ws.read(cx).agent_list_for(THREAD, cx).map(|list| ids(&list)));
    // As the config has it: the default leads (Alpha), Beta is the other one that is here, Delta's program is nowhere.
    assert_eq!(tiles(cx), ["alpha", "beta"]);
    assert_eq!(list(cx), Some(vec!["alpha".to_string(), "beta".to_string()]));
    // The default is taken away, and the order puts Beta first: the page of tiles has it first, and the list of the Thread, whose agent is in use, keeps its own first.
    cx.update(|cx| ws.update(cx, |ws, _| {
        ws.config.default_chat_agent = None;
        ws.config.agent_menu = menu(&["beta", "alpha"], &[]);
    }));
    assert_eq!(tiles(cx), ["beta", "alpha"]);
    assert_eq!(list(cx), Some(vec!["alpha".to_string(), "beta".to_string()]));
    // Beta is hidden: it is not on the page, and not in the list of the Thread that is with Alpha.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.agent_menu = menu(&[], &["beta"])));
    assert_eq!(tiles(cx), ["alpha"]);
    assert_eq!(list(cx), Some(vec!["alpha".to_string()]));
    // Said nothing again: as it was.
    cx.update(|cx| ws.update(cx, |ws, _| ws.config.agent_menu = AgentMenu::default()));
    assert_eq!(tiles(cx), ["alpha", "beta"]);
}
