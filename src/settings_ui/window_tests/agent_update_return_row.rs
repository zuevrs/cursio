//! The switch `Press Return for me when I update an agent` (`build139_agent_update_follows`, t3; key `agent_update_return`, probe `settings-agent-update-return`). It stood on the About page, which is
//! for the facts of this install, and is a row of the tab Connections on the Agents page now: the agent's own Update is a thing of an agent. Off until it is turned on, in every state of the look
//! (it is not Cursio's own download, so it is never dimmed with the look), one sentence that says what Update does with the line it types and where the switch adds Return, found by a search,
//! and in view on its tab, so a file that turns it on has no fold to open for it. The windows are GPUI's test platform; nothing is run.
//!
//! The pin of its place between the line that points to General and the settings file at 410, 700 and 1100 points was a pin of the look of the About page and is deleted with the row's move.

use super::agent_list::found;
use super::*;
use crate::config_edit::Pick;
use crate::settings_ui::catalogue_page::more;

fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>, title: &str) -> (String, &'static str) {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    let row = rows.into_iter().find(|row| row.0 == title).unwrap_or_else(|| panic!("{title} is not a row of the page"));
    (row.1, row.2)
}

#[gpui_kit::test]
fn the_switch_is_a_row_of_the_connections_tab_is_off_from_the_start_and_the_first_press_says_true_and_the_next_says_false(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-agent-update-return");
    assert!(boxes.has("settings-agent-update-return"), "the switch is named for a script: {:?}", boxes.0.keys().filter(|name| name.contains("update")).collect::<Vec<_>>());
    assert!(boxes.has("settings-row-run-update-lines"), "and so is its row");
    click(cx, handle, "settings-agent-update-return");
    assert_eq!(*picked.borrow(), [Pick::AgentUpdateReturn(true)], "off until it is turned on, so the first press says true");
    let on = Config { agent_update_return: Some(true), ..Config::default() };
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config = on;
            cx.notify();
        })
    });
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-agent-update-return");
    click(cx, handle, "settings-agent-update-return");
    assert_eq!(*picked.borrow(), [Pick::AgentUpdateReturn(true), Pick::AgentUpdateReturn(false)]);
}

#[gpui_kit::test]
fn the_switch_is_not_dimmed_where_the_look_is_off_because_an_agents_update_is_not_cursios_download(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &off);
    let (picked, _listening) = listen(cx, &view);
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-agent-update-return");
    click(cx, handle, "settings-agent-update-return");
    assert_eq!(*picked.borrow(), [Pick::AgentUpdateReturn(true)], "a press is taken with the look off: the agents' own Update does not need the look");
}

#[gpui_kit::test]
fn the_row_says_in_one_sentence_what_update_types_and_where_the_switch_adds_return_and_a_search_finds_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (said, words) = detail(cx, &view, more::AGENT_RETURN_TITLE);
    assert_eq!(more::AGENT_RETURN_TITLE, "Run update lines");
    assert_eq!(said, more::AGENT_RETURN_DETAIL);
    // One sentence in the window's words: no `!`, no emoji, the line is typed (the default) and Return is pressed only on this switch. DELETED (rule 8, a pin of look): that it has no full stop, as the calm rows' lines have one.
    assert!(!said.contains('!') && said.is_ascii(), "{said}");
    assert!(said.contains("presses Return") && said.contains("in that tab only"), "{said}");
    for typed in ["return", "enter", "update", "agent", "tab", "automatic", "type"] {
        assert!(words.split_whitespace().any(|word| word == typed), "the row is found by `{typed}`: {words}");
    }
    // The page's search lists it, and a search by what it is about opens the fold on it.
    for typed in ["press return", "update an agent"] {
        let hits = found(cx, handle, &view, typed);
        assert!(hits.iter().any(|hit| hit.ends_with(more::AGENT_RETURN_TITLE)), "`{typed}` finds the row: {hits:?}");
    }
}

#[gpui_kit::test]
fn the_about_page_has_no_row_of_it_any_more_and_a_file_that_turns_it_on_has_no_fold_to_open_for_it(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::About, &Config::default());
    let about = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    assert!(about.iter().all(|row| row.0 != more::AGENT_RETURN_TITLE), "the About page says the facts of this install: {:?}", about.iter().map(|row| row.0).collect::<Vec<_>>());
    let agents = cx.update(|cx| view.read(cx).searchable_of(Page::Agents));
    assert_eq!(agents.iter().filter(|row| row.0 == more::AGENT_RETURN_TITLE).count(), 1, "the Agents page lists it once");
    let turned_on = Config { agent_update_return: Some(true), ..Config::default() };
    // Mended to the NEW fact (the tabs): the switch is in view on the tab Connections, behind no fold, so a file that turns it on opens none: nothing that is set is behind a line to be found.
    assert!(advanced_set(Page::Agents, &turned_on, false).is_empty(), "the switch is in view on its tab: no fold is opened for it");
    assert!(advanced_set(Page::Agents, &Config::default(), false).is_empty());
}
