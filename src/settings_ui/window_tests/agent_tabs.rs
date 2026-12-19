//! The four tabs of the Agents page in the window (`agent_page::tabs`): the one agent that is selected stays the same across the tabs, the choice beside the tabs and a search and the line of an agent in
//! Workers & access change it and nothing else, what was typed on a tab is still there when a person comes back to it, the data of an agent that was not read yet is never the data of the one before,
//! and the tab Connections says how the agents stand without asking any agent while it is drawn. Each window has the files of the agents in a home of the test's own and a list that the test says.

use super::agent_list::{at_the_top, scrolled_to};
use super::agent_page::the_page;
use super::agents_calm::open_tab;
use super::project_choice::front;
use super::welcome_settings::narrow;
use super::*;
use crate::agent_page::Source;
use crate::catalogue::State;
use crate::settings_ui::agent_card::Tab;
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;
use crate::welcome::Agent;

pub(super) fn vendor(key: &str) -> VendorId {
    Agent::all().iter().find(|agent| agent.spec().key == key).unwrap_or_else(|| panic!("{key} is one of the agents of the first screen")).id()
}

pub(super) fn selected(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Option<VendorId>, Tab) {
    cx.update(|cx| view.read(cx).agent_page_selected())
}

/// A press on the choice beside the tabs and on the agent that is named in it.
pub(super) fn switch_to(cx: &mut TestAppContext, handle: AnyWindowHandle, title_slug: &str) {
    at_the_top(cx, handle);
    drawn(cx, handle);
    click(cx, handle, "select-agents-switch");
    click(cx, handle, &format!("agents-switch-{title_slug}"));
    drawn(cx, handle);
}

#[gpui_kit::test]
fn one_agent_stays_selected_across_the_four_tabs_and_the_choice_beside_the_tabs_changes_it_and_nothing_else(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-tabs-selected", &[]);
    assert_eq!(selected(cx, &view), (Some(vendor("claude")), Tab::Agent), "the page of the first agent of the list is where the test begins");
    // Every tab and back to the card: the same agent each time, and the tab that was asked for.
    for tab in [Tab::Thread, Tab::Workers, Tab::Connections, Tab::Agent] {
        open_tab(cx, handle, &view, tab);
        assert_eq!(selected(cx, &view), (Some(vendor("claude")), tab));
    }
    assert!(said(cx, &view).contains("picked: claude |"), "{}", said(cx, &view));
    // The choice beside the tabs changes the agent and stays on the card.
    switch_to(cx, handle, "codex");
    assert_eq!(selected(cx, &view), (Some(vendor("codex")), Tab::Agent));
    assert!(said(cx, &view).contains("picked: codex |"), "{}", said(cx, &view));
    // A tab that holds for every agent is a place to come back from: the agent that was selected is the one on the card.
    open_tab(cx, handle, &view, Tab::Thread);
    open_tab(cx, handle, &view, Tab::Agent);
    assert_eq!(selected(cx, &view), (Some(vendor("codex")), Tab::Agent));
    // And so is the page when it is left for another page of Settings and come back to.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::General, window, cx))).expect("the window is open");
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Agents, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(selected(cx, &view).0, Some(vendor("codex")), "the page remembers whose card it was");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn what_was_read_of_one_agent_is_never_said_on_the_card_of_the_next_while_its_own_read_is_still_to_come(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-tabs-pending", &[]);
    drawn(cx, handle);
    let first = said(cx, &view);
    assert!(first.contains("data: Claude"), "the read of the agent on the card is back: {first}");
    // From here a read is asked for and not answered, as it is while the files of the agent are being read.
    cx.update(|cx| view.update(cx, |view, _| view.agent_page_read_pending()));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_show(Tab::Agent, Some(vendor("codex")), window, cx))).expect("the window is open");
    drawn(cx, handle);
    let pending = said(cx, &view);
    assert!(pending.contains("picked: codex |") && pending.contains("data: not read"), "{pending}");
    assert!(!pending.contains("data: Claude"), "nothing that was read of the last agent is said for the new one: {pending}");
    // Going to the first again while the second is waiting: the read that is still there is the first's, and it is the first's only.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_show(Tab::Agent, Some(vendor("claude")), window, cx))).expect("the window is open");
    drawn(cx, handle);
    let again = said(cx, &view);
    assert!(again.contains("picked: claude |") && again.contains("data: Claude"), "{again}");
    // The answer comes for the second: it is its own.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_show(Tab::Agent, Some(vendor("codex")), window, cx))).expect("the window is open");
    let project = home.join("project");
    cx.update(|cx| view.update(cx, |view, cx| view.agent_page_in(Source::under(&home, &project), cx)));
    drawn(cx, handle);
    let own = said(cx, &view);
    assert!(own.contains("picked: codex |") && own.contains("data: Codex") && !own.contains("data: Claude"), "{own}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_search_goes_to_the_tab_of_each_row_and_back_to_the_card_and_the_agent_and_the_typed_words_are_as_they_were(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-tabs-search-back", &[]);
    switch_to(cx, handle, "codex");
    // Words are typed into the field of the Workers tab and left there, not sent.
    open_tab(cx, handle, &view, Tab::Workers);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_custom_instructions("Answer in French.", window, cx))).expect("the window is open");
    drawn(cx, handle);
    let typed = |cx: &mut TestAppContext| cx.update(|cx| view.read(cx).instructions.read(cx).value().to_string());
    assert_eq!(typed(cx), "Answer in French.");
    // A row of each tab, by the title that the page lists it with: the search finds it, the page goes to the tab of the row, and the agent that is selected is the one that it was.
    let table = cx.update(|cx| view.read(cx).agents_entries());
    for tab in [Tab::Thread, Tab::Connections, Tab::Workers, Tab::Agent] {
        let rows: Vec<&str> = table.iter().filter(|(of, _)| *of == tab).map(|(_, hit)| hit.0).collect();
        assert!(!rows.is_empty(), "{tab:?} has rows that a search looks through");
        for title in [rows[0], rows[rows.len() / 2]] {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.search.update(cx, |field, cx| field.clear(window, cx));
                    view.type_search(title, window, cx);
                })
            })
            .expect("the window is open");
            drawn(cx, handle);
            let Some(at) = cx.update(|cx| view.read(cx).results_shown.iter().position(|(page, found, ..)| *page == Page::Agents && *found == title)) else {
                // A title that several pages share may not be the first hit of its own page; the tab of the row is what is under test, and it is told by the table.
                continue;
            };
            cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
            drawn(cx, handle);
            assert_eq!(selected(cx, &view), (Some(vendor("codex")), tab), "{title}");
            // Back to the card of the agent with the tab, as a person presses it.
            open_tab(cx, handle, &view, Tab::Agent);
            assert_eq!(selected(cx, &view), (Some(vendor("codex")), Tab::Agent), "{title}: back on the card");
        }
    }
    assert_eq!(typed(cx), "Answer in French.", "what was typed is still in the field after every trip");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_connections_tab_counts_how_the_agents_stand_says_how_old_the_look_is_and_asks_no_agent_while_it_is_drawn(cx: &mut TestAppContext) {
    let states = [("codex", State::NeedsSignIn), ("gemini", State::NotFound), ("cursor", State::Failed("did not answer".into()))];
    let (_guard, handle, view, home) = the_page(cx, "agent-tabs-counts", &states);
    let boxes = open_tab(cx, handle, &view, Tab::Connections);
    for name in ["agents-summary", "agents-count-ready", "agents-count-sign-in", "agents-count-repair", "agents-look-says"] {
        assert!(boxes.has(name), "{name}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("agents-count-missing"), "an agent that is not installed is folded in the list and is not a count of its own");
    assert!(!boxes.has("agents-count-looking") && !boxes.has("agents-count-unconfirmed"), "only the ways that some agent stands are counted: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // Drawn again and again: nothing is asked of any agent, so none is said to be at work.
    for _ in 0..3 {
        drawn(cx, handle);
    }
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("codex {}", Stand::SignIn.word())) && seen.contains(&format!("cursor {}", Stand::Failed.word())), "{seen}");
    let ids: Vec<String> = cx.update(|cx| view.read(cx).catalogue_entries().iter().map(|entry| entry.id.clone()).collect());
    assert!(cx.update(|cx| ids.iter().all(|id| !view.read(cx).catalogue_busy(id))), "drawing asks nobody");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_line_of_an_agent_in_workers_and_access_opens_its_card_and_changes_nothing_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-tabs-per-agent", &[("gemini", State::NotFound)]);
    let before = cx.update(|cx| view.read(cx).config.clone());
    let boxes = open_tab(cx, handle, &view, Tab::Workers);
    assert!(boxes.has("agents-per-claude") && boxes.has("agents-per-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agents-per-gemini"), "an agent that is not here has no line: what it does of its own is not set from here");
    let (picks, _listening) = listen(cx, &view);
    scrolled_to(cx, handle, &view, "agents-per-codex");
    click(cx, handle, "agents-per-codex");
    assert_eq!(selected(cx, &view), (Some(vendor("codex")), Tab::Agent), "the press opens the card of that agent");
    assert!(picks.borrow().is_empty(), "and writes nothing: {:?}", picks.borrow());
    assert!(cx.update(|cx| view.read(cx).config == before), "the table of the person is as it was");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_row_of_tabs_the_choice_of_agent_and_the_summary_stay_inside_a_narrow_window_on_every_tab(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-tabs-narrow", &[("codex", State::NeedsSignIn), ("gemini", State::NotFound)]);
    for width in [860.0, 560.0] {
        narrow(cx, handle, width, 800.0);
        for tab in [Tab::Connections, Tab::Agent, Tab::Thread, Tab::Workers] {
            let boxes = open_tab(cx, handle, &view, tab);
            assert!(boxes.has("agents-tab-bar"), "{width} {tab:?}: the row of tabs is drawn");
            for name in ["agents-tab-bar", "agents-switch", "agents-summary", "agents-look-says", "agents-scope-thread", "agents-scope-workers", "agents-scope-agent"] {
                if !boxes.has(name) {
                    continue;
                }
                let at = boxes.at(name);
                assert!(at.x >= 0.0 && at.right() <= width + 0.5, "{width} {tab:?}: {name} is inside the window: {at:?}");
            }
            // Every tab of the row can still be pressed: its box is inside the window and not under the one beside it.
            let names: Vec<String> = Tab::ALL.iter().map(|one| format!("agents-tab-{}", one.word())).collect();
            for pair in names.windows(2) {
                let (left, right) = (boxes.at(&pair[0]), boxes.at(&pair[1]));
                assert!(left.right() <= right.x + 0.5 || left.bottom() <= right.y + 0.5, "{width} {tab:?}: {} is not over {}: {left:?} {right:?}", pair[0], pair[1]);
            }
        }
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_row_of_tabs_stands_under_the_head_outside_the_scroller_and_keeps_its_place_on_every_tab_and_down_a_long_page(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-tabs-fixed", &[("codex", State::NeedsSignIn), ("gemini", State::NotFound)]);
    // A project is in front, so that the choice of project is drawn on two of the four tabs and not on the other two.
    front(cx, handle, &view, true);
    narrow(cx, handle, 900.0, 700.0);
    let mut places = Vec::new();
    for tab in [Tab::Connections, Tab::Agent, Tab::Thread, Tab::Workers] {
        let boxes = open_tab(cx, handle, &view, tab);
        let (head, bar, body) = (boxes.at("settings-title"), boxes.at("agents-tab-bar"), boxes.at("settings-body"));
        assert!(bar.y >= head.bottom() - 0.5 && bar.bottom() <= body.y + 0.5, "{tab:?}: the row of tabs is between the head and the rows, outside the scroller: {head:?} {bar:?} {body:?}");
        places.push(bar.y);
        // Down to the end of the tab the row is where it was: the page scrolls under it.
        cx.update(|cx| view.update(cx, |view, _| view.scroll.set_offset(gpui_kit::point(px(0.0), -view.scroll.max_offset().y))));
        let down = drawn(cx, handle);
        assert!(same(down.at("agents-tab-bar").y, bar.y), "{tab:?}: the row of tabs does not scroll away: {:?} after {bar:?}", down.at("agents-tab-bar"));
    }
    assert!(places.iter().all(|y| same(*y, places[0])), "the row of tabs keeps its place from tab to tab, whether or not the choice of project is drawn: {places:?}");
    let _ = std::fs::remove_dir_all(&home);
}
