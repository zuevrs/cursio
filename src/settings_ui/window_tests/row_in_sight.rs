//! The row that a search goes to is in sight when the page has come to rest (fix118 s1): not only the head of the group that holds it. A group of
//! rows is one child of the page's scroller, so the page used to go to the head of `More` on the Agents page, which is longer than the window, and
//! left `What a Thread shows` (then `Show thinking`) under the fold with its light on it (`thought_switch_gui.sh` failed six checks on the r117 binary).

use super::*;
use std::time::Duration;

/// The hit `wanted` (`page/title`) of what `typed` finds, pressed: the page is drawn (it is taken to the row in the first two frames), the arrival of
/// the card is let end, and it is drawn once more, as a script that waits would see it.
pub(super) fn gone_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, typed: &str, wanted: &str) -> Drawn {
    let rows = super::agent_list::found(cx, handle, view, typed);
    let at = rows.iter().position(|row| row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    drawn(cx, handle);
    crate::widgets::advance_clock(Duration::from_millis(500));
    drawn(cx, handle)
}

/// Whether `inner` is inside `outer`, to the half point that the layout rounds to.
pub(super) fn inside(inner: Spot, outer: Spot) -> bool {
    inner.y >= outer.y - 0.5 && inner.bottom() <= outer.bottom() + 0.5 && inner.x >= outer.x - 0.5 && inner.right() <= outer.right() + 0.5
}

#[gpui_kit::test]
fn a_search_for_show_thinking_brings_its_row_into_the_pages_window_at_900_by_700(cx: &mut TestAppContext) {
    // Mended to the new fact (the harness opens `More` of Appearance for a test that starts there): the search starts on General, where no fold is open, so the fold that the hit opens is the only one.
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    super::welcome_settings::narrow(cx, handle, 900.0, 700.0);
    let boxes = gone_to(cx, handle, &view, "show thinking", "agents/Thread detail");
    let (body, title, switch) = (boxes.at("settings-body"), boxes.at("settings-row-thread-detail"), boxes.at("select-settings-thread-calls"));
    // Mended to the NEW fact (the tabs): the hit shows the tab Thread and there is no fold to open for the row.
    assert!(said(cx, &view).contains("page: agents\n") && said(cx, &view).contains("  agent tab: thread |") && !said(cx, &view).contains("  advanced open: agents\n"), "{}", said(cx, &view));
    assert!(inside(title, body), "the row's title is inside the page's window: {title:?} in {body:?}");
    assert!(inside(switch, body), "so is its switch, which a person presses: {switch:?} in {body:?}");
    // The light is on the row and not on the head of the group: a box that holds the title and the switch and is no taller than a row with
    // its words under the title.
    let lit = boxes.at("settings-lit");
    assert!(inside(title, lit) && inside(switch, lit), "the light is on the row: {lit:?} over {title:?} and {switch:?}");
    assert!(lit.h < 80.0, "and not on the group, which is longer than the window: {lit:?}");
    assert!(inside(lit, body), "the light is whole: {lit:?} in {body:?}");
    // DELETED (rule 8, a pin of look): that the row is 20 to 28 points under the top of the window. The fold is shorter and cut in parts, so the row comes to rest where the end of the page lets it.
}

#[gpui_kit::test]
fn the_same_search_in_a_narrow_window_brings_the_row_into_sight_too(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 520.0, 560.0);
    let boxes = gone_to(cx, handle, &view, "show thinking", "agents/Thread detail");
    let (body, title, switch) = (boxes.at("settings-body"), boxes.at("settings-row-thread-detail"), boxes.at("select-settings-thread-calls"));
    assert!(inside(title, body) && inside(switch, body), "the row is inside the page's window: {title:?} {switch:?} in {body:?}");
    assert!(boxes.has("settings-lit"), "the row is lit: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

/// What the fault was, kept as a test so that the two above are known to be able to fail: where the page goes to the head of the group alone
/// (`lit_row::old_way`), the row of `What a Thread shows` is under the fold at 900 by 700, in the group `More` that is longer than the window. When
/// `More` is ever short enough to fit, this row is no proof any more and another long group's row takes its place. Mended to the new fact: `More` is shorter now, so the window is shorter too (520), and the row is under the fold in it.
/// Mended to the new fact again (the one kit of forms): the lines to type are rows of one height, and `More` is shorter still, so the window is 500 and the row is under the fold in it.
/// Mended to the NEW fact (the tabs): the long group is Reading on the tab Thread, and its last row, `Show tips`, is the one that is under the fold in that window.
#[gpui_kit::test]
fn where_the_page_goes_to_the_head_of_the_group_alone_the_row_is_under_the_fold(cx: &mut TestAppContext) {
    let _old = crate::settings_ui::lit_row::old_way();
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 900.0, 500.0);
    let boxes = gone_to(cx, handle, &view, "show tips", "agents/Show tips");
    let (body, switch, lit) = (boxes.at("settings-body"), boxes.at("settings-show-tips"), boxes.at("settings-lit"));
    assert!(!inside(switch, body), "the switch is not in the page's window: {switch:?} in {body:?}");
    assert!(lit.y >= body.bottom(), "the light is under the fold: {lit:?} {body:?}");
    assert!(lit.h < 80.0, "it is the row's: {lit:?}");
}

/// The row that `search_threads_gui.sh` goes to and presses (the switch of `Search the words of Threads`), in the window that it opens (1180 by 800). The page of an agent has the
/// words of its four frames a moment after the page is drawn (the look at the computer is back, then its files are read, both out of the way of the window), and until then each
/// frame is a block of no height: the two turns of the page to the row are made on those first frames, and the frames that come in over the row take it down by their own height, so
/// the row that was in sight was under the fold when the page had come to rest, with its light on it, where nobody looked.
#[gpui_kit::test]
fn a_row_that_a_search_went_to_is_in_sight_when_the_words_of_the_agents_page_come_in_over_it_after_the_page_was_taken_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 1180.0, 800.0);
    let boxes = gone_to(cx, handle, &view, "search the words of threads", "agents/Search Threads");
    let (body, switch) = (boxes.at("settings-body"), boxes.at("search-threads"));
    assert!(inside(switch, body), "the page has come to the row (or the words that come in after prove nothing): {switch:?} in {body:?}");
    // What the window has a moment later: the agents as the computer has them, and the files of the one that is picked, read.
    let titles: Vec<&str> = crate::welcome::Agent::all().iter().map(|agent| agent.title()).collect();
    let agents = super::agent_list::entries_named(&titles).into_iter().map(|entry| (entry, crate::catalogue::State::Ready)).collect();
    let home = super::agent_list::home_of("words-come-in-over-the-lit-row");
    std::fs::create_dir_all(home.join("project")).unwrap();
    super::agent_list::put_in(cx, handle, &view, agents, &home);
    drawn(cx, handle);
    let boxes = drawn(cx, handle);
    // Mended to the new fact: a row that is for every agent is on the page for every agent, which has no frame of an agent. Mended to the NEW fact (the tabs): the row is on the tab Thread, which has no list of
    // agents either, so nothing comes in over the row at all, and it stays where the search brought it.
    assert!(!boxes.has("agent-page-row-claude") && !boxes.has("agent-page-frame-cursio"), "nothing of the agents comes in on the tab Thread: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let (body, title, switch) = (boxes.at("settings-body"), boxes.at("settings-row-search-threads"), boxes.at("search-threads"));
    assert!(inside(title, body), "the row's title is inside the page's window: {title:?} in {body:?}");
    assert!(inside(switch, body), "so is its switch, which a person presses: {switch:?} in {body:?}");
    assert!(boxes.has("settings-lit"), "and the row is lit still: {:?}", boxes.0.keys().collect::<Vec<_>>());
}

/// A person who presses another agent of the list while the row that a search went to is still lit has left that row: the words of the agent that come in after the press are no
/// reason to take the page down to it again, and the page stays at the top that the press gave it.
#[gpui_kit::test]
fn a_press_on_another_agent_leaves_the_row_that_a_search_went_to_and_the_words_that_come_in_do_not_take_the_page_back_to_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    super::welcome_settings::narrow(cx, handle, 1180.0, 800.0);
    gone_to(cx, handle, &view, "search the words of threads", "agents/Search Threads");
    let boxes = super::agent_page::pick(cx, handle, "codex");
    // Mended to the new fact (the calm list): the page of the agent that was pressed is drawn, with the line back to the list over its head; the list is not.
    assert!(boxes.has("agent-page-back") && boxes.has("agent-page-head"), "the page of the agent is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let titles: Vec<&str> = crate::welcome::Agent::all().iter().map(|agent| agent.title()).collect();
    let agents = super::agent_list::entries_named(&titles).into_iter().map(|entry| (entry, crate::catalogue::State::Ready)).collect();
    let home = super::agent_list::home_of("words-come-in-after-a-press");
    std::fs::create_dir_all(home.join("project")).unwrap();
    super::agent_list::put_in(cx, handle, &view, agents, &home);
    drawn(cx, handle);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-frame-cursio"), "the frames of the agent that was pressed are in the page now: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let top = cx.update(|cx| f32::from(view.read(cx).scroll.offset().y));
    assert!(top.abs() < 0.5, "the page is at its top, where the press put it: {top}");
}
