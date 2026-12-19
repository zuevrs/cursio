//! The agent that a person chose on the Agents page stays chosen, in sight and said, through what the page is put through: the choice beside the tabs opened and walked by the keys to an agent that its
//! list has to scroll to, the panel made narrower and wider, an agent that is not installed or is not listed any more, a trip to another page of Settings, and the words of the tabs in Russian at the
//! narrowest panel. What must hold is short: the agent that is selected is the one that was chosen, whatever the tab and the panel; the row that the keys stand on is in sight of its list; a reader is
//! told which row is the chosen one; the keyboard stays on the choice; and the tabs and the choice are inside the row they stand in and never over each other. Each window has the files of the agents in a
//! home of the test's own and a list that the test says: no agent is asked.

use super::agent_list::{at_the_top, entries_named, put_in};
use super::agent_page::{nine, the_page};
use super::agent_tabs::{selected, switch_to, vendor};
use super::project_choice::go;
use super::rows_keyboard::{keyboard_is, tap};
use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::{Entry, State};
use crate::settings_ui::agent_card::Tab;
use crate::vendors::VendorId;
use crate::welcome::Agent;
use std::collections::BTreeSet;

/// What the list beside the tabs calls the row of an agent to a script: the title of the agent, as the list names a row.
fn row_slug(agent: Agent) -> String {
    crate::probe::slug(agent.title(), || "agent".to_string())
}

fn agent_of(vendor: VendorId) -> Agent {
    Agent::all().iter().copied().find(|agent| agent.id() == vendor).expect("the agent is one of the first screen")
}

fn agent_of_row(slug: &str) -> Agent {
    Agent::all().iter().copied().find(|agent| row_slug(*agent) == slug).unwrap_or_else(|| panic!("{slug} is a row of the list"))
}

/// The rows of the open list beside the tabs from the top, each with the box it is drawn in, and the box of the list that holds them.
fn rows_of_the_list(boxes: &Drawn) -> (Vec<(String, Spot)>, Spot) {
    let mut rows: Vec<(String, Spot)> = boxes
        .0
        .iter()
        .filter(|(name, _)| name.starts_with("agents-switch-") && !name.ends_with("-lead"))
        .map(|(name, at)| (name["agents-switch-".len()..].to_string(), *at))
        .collect();
    rows.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    (rows, boxes.at("select-agents-switch-list"))
}

/// Whether a row stands inside the box of its list, as a row that the list has scrolled to does and a row that it has not scrolled to does not (the list is a window on its rows).
fn in_sight(row: Spot, list: Spot) -> bool {
    in_sight_by(row, list, 0.5)
}

/// `in_sight` to within `slack` points. A list that the keys walk is scrolled by GPUI's own measure of where the row stands, which at the narrowest panel left the foot of the last row one point under
/// the edge of the list (a row that is not scrolled to is a whole row or more out), so what the walk is held to is a row that is there to be seen and pressed, and not the point.
fn in_sight_by(row: Spot, list: Spot, slack: f32) -> bool {
    row.y >= list.y - slack && row.bottom() <= list.bottom() + slack
}

/// How far the foot of a row may stand under the edge of a list that the keys walked and still be in sight of it.
const WALKED_SLACK: f32 = 2.0;

/// Whether two boxes are side by side or one above the other, never one over the other.
fn apart(a: Spot, b: Spot) -> bool {
    a.right() <= b.x + 0.5 || b.right() <= a.x + 0.5 || a.bottom() <= b.y + 0.5 || b.bottom() <= a.y + 0.5
}

/// What a reader is told of the choice beside the tabs, if the window has the node: what kind of thing it is, its words (the agent that is chosen) and whether its list is open.
fn chip_told(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<(Option<gpui_kit::Role>, Option<String>, Option<bool>)> {
    let chip = ElementId::NamedChild(std::sync::Arc::new(ElementId::from("agents-switch")), "chip".into());
    cx.update_window(handle, |_, window, _| {
        gpui_kit::base::test_support::snapshots(window)
            .iter()
            .find(|node| node.path().last() == Some(&chip))
            .map(|node| (node.role(), node.label().map(str::to_string), node.expanded()))
    })
    .expect("the window is open")
}

/// The agents that the rows of the open list said to a reader since the last `forget_spoken`, as `(title, chosen)`.
fn heard_agents() -> BTreeSet<(String, bool)> {
    let titles: Vec<&str> = Agent::all().iter().map(|agent| agent.title()).collect();
    controls::spoken_choices().into_iter().filter(|(words, _)| titles.contains(&words.as_str())).collect()
}

#[gpui_kit::test]
fn the_agent_chosen_beside_the_tabs_by_the_keys_stays_chosen_in_sight_and_said_through_narrow_and_wide_panels_and_a_trip_to_another_page(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-choice-keys", &[]);
    let mut chosen = selected(cx, &view).0.expect("an agent is chosen when the page opens");
    // The panel narrows and widens; at each width the list is opened, walked to the far end by the keys (the last row when the first agent is chosen and the first when the last is), and Return takes it.
    for width in [900.0, 640.0, 420.0, 900.0] {
        narrow(cx, handle, width, 800.0);
        at_the_top(cx, handle);
        let place = |what: &str| format!("{what}, the panel {width} wide, {} chosen", agent_of(chosen).title());
        let rest = drawn(cx, handle);
        assert!(rest.has("select-agents-switch"), "{}: the choice of the agent is drawn", place("at rest"));
        // A reader finds the choice as one that opens, named by the agent that is chosen, and shut.
        let title = agent_of(chosen).title().to_string();
        assert_eq!(chip_told(cx, handle), Some((Some(gpui_kit::Role::ComboBox), Some(title), Some(false))), "{}: what a reader is told of the choice", place("at rest"));
        click(cx, handle, "select-agents-switch");
        controls::forget_spoken();
        // The frame that opened the list, and the one after it that has taken the list to the row it was asked to be on: what a person sees once it has come up.
        drawn(cx, handle);
        let open = drawn(cx, handle);
        let (rows, list) = rows_of_the_list(&open);
        assert!(rows.len() >= 2, "{}: the list has the agents: {rows:?}", place("opened"));
        assert_eq!(chip_told(cx, handle).and_then(|node| node.2), Some(true), "{}: the choice tells a reader that its list is open", place("opened"));
        // The list opens on the agent that is chosen: its row is in sight, however far down the list it stands, and a reader is told that it is the chosen one and no other is.
        let mine = row_slug(agent_of(chosen));
        let (_, at) = rows.iter().find(|(slug, _)| *slug == mine).unwrap_or_else(|| panic!("{}: the chosen agent has a row: {rows:?}", place("opened")));
        assert!(in_sight_by(*at, list, WALKED_SLACK), "{}: the row of the chosen agent is in sight of the list: {at:?} in {list:?}", place("opened"));
        let heard = heard_agents();
        let said_chosen: Vec<String> = heard.iter().filter(|(_, on)| *on).map(|(words, _)| words.clone()).collect();
        assert_eq!(said_chosen, [agent_of(chosen).title().to_string()], "{}: a reader is told which row is the chosen one: {heard:?}", place("opened"));
        // The keys: End or Home, and the row that they stand on is in sight; then Return takes it.
        let (key, far) = if rows.last().is_some_and(|(slug, _)| *slug == mine) { ("home", rows[0].0.clone()) } else { ("end", rows[rows.len() - 1].0.clone()) };
        tap(cx, handle, key);
        let walked = drawn(cx, handle);
        let (rows, list) = rows_of_the_list(&walked);
        let (_, stands) = rows.iter().find(|(slug, _)| *slug == far).unwrap_or_else(|| panic!("{}: the row {far} is drawn: {rows:?}", place(key)));
        assert!(in_sight_by(*stands, list, WALKED_SLACK), "{}: the row that the keys stand on is in sight of the list: {stands:?} in {list:?}", place(key));
        tap(cx, handle, "enter");
        let after = drawn(cx, handle);
        let to = agent_of_row(&far).id();
        assert_eq!(selected(cx, &view), (Some(to), Tab::Agent), "{}: the agent that Return took is selected, on its card", place("after Return"));
        assert!(!after.has("select-agents-switch-list"), "{}: the list is put away by the choice", place("after Return"));
        assert!(after.has("select-agents-switch"), "{}: the choice is drawn", place("after Return"));
        assert_eq!(
            chip_told(cx, handle),
            Some((Some(gpui_kit::Role::ComboBox), Some(agent_of(to).title().to_string()), Some(false))),
            "{}: a reader is told the agent that Return took, and that the list is shut",
            place("after Return")
        );
        assert!(keyboard_is(cx, &view).0.contains("agents-switch"), "{}: the keyboard stays on the choice: {:?}", place("after Return"), keyboard_is(cx, &view));
        // The choice stands inside the row of tabs that it is the end of, whichever the width.
        let (chip, bar) = (after.at("select-agents-switch"), after.at("agents-tab-bar"));
        assert!(chip.x >= bar.x - 0.5 && chip.right() <= bar.right() + 0.5, "{}: the choice is inside its row: {chip:?} in {bar:?}", place("after Return"));
        chosen = to;
    }
    // A trip to another page of Settings and back, in the narrowest panel: the agent that was chosen is the one on the card, with its choice drawn.
    narrow(cx, handle, 420.0, 800.0);
    go(cx, handle, &view, Page::General);
    drawn(cx, handle);
    go(cx, handle, &view, Page::Agents);
    let back = drawn(cx, handle);
    assert_eq!(selected(cx, &view), (Some(chosen), Tab::Agent), "back from another page, the agent that was chosen is on its card");
    assert!(back.has("select-agents-switch"), "and its choice is drawn");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_list_that_the_choice_opens_for_the_first_time_is_taken_to_the_agent_that_is_chosen_when_that_is_the_last_row_of_a_list_that_scrolls(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-choice-first-open", &[]);
    // The last agent is the chosen one before the list has ever been opened, in the narrowest panel: nothing has taken the list to any row yet.
    let last = *Agent::all().last().expect("the first screen has agents");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_show(Tab::Agent, Some(last.id()), window, cx))).expect("the window is open");
    assert_eq!(selected(cx, &view), (Some(last.id()), Tab::Agent), "the last agent of the list is the chosen one");
    narrow(cx, handle, 420.0, 800.0);
    at_the_top(cx, handle);
    drawn(cx, handle);
    click(cx, handle, "select-agents-switch");
    drawn(cx, handle);
    let open = drawn(cx, handle);
    let (rows, list) = rows_of_the_list(&open);
    let mine = row_slug(last);
    let at = rows.iter().position(|(slug, _)| *slug == mine).unwrap_or_else(|| panic!("the last agent has a row: {rows:?}"));
    assert!(at >= 8, "the row stands below the eight that a list shows before it scrolls, or this does not see the list scroll: row {at} of {}", rows.len());
    assert!(in_sight(rows[at].1, list), "the row of the chosen agent is in sight when the list is opened for the first time: {:?} in {list:?}", rows[at].1);
    let _ = std::fs::remove_dir_all(&home);
}

/// The nine agents but `key`: the catalogue no longer has it.
fn without(key: &str) -> Vec<(Entry, State)> {
    let titles: Vec<&str> = Agent::all().iter().filter(|agent| agent.spec().key != key).map(|agent| agent.title()).collect();
    entries_named(&titles).into_iter().map(|entry| (entry, State::Ready)).collect()
}

#[gpui_kit::test]
fn the_chosen_agent_stays_chosen_when_it_is_not_installed_or_is_not_listed_and_when_another_agent_is_not_installed(cx: &mut TestAppContext) {
    let (_guard, handle, view, home) = the_page(cx, "agent-choice-gone", &[]);
    switch_to(cx, handle, "codex");
    let on_card = "agent tab: agent | selected: codex";
    assert!(said(cx, &view).contains(on_card), "Codex is chosen on its card: {}", said(cx, &view));
    // Another agent is not installed: the page and the choice are as they were.
    put_in(cx, handle, &view, nine(&[("gemini", State::NotFound)]), &home);
    let other = drawn(cx, handle);
    assert_eq!(selected(cx, &view), (Some(vendor("codex")), Tab::Agent), "another agent going does not move the choice");
    assert!(said(cx, &view).contains(on_card), "{}", said(cx, &view));
    assert!(other.has("select-agents-switch"), "the choice is drawn");
    // The chosen agent is not installed: its card is still the page, for it has one that says how to get it, and the choice names it.
    put_in(cx, handle, &view, nine(&[("codex", State::NotFound)]), &home);
    let not_here = drawn(cx, handle);
    assert_eq!(selected(cx, &view), (Some(vendor("codex")), Tab::Agent), "the agent that is not installed is still the chosen one");
    assert!(said(cx, &view).contains(on_card), "{}", said(cx, &view));
    assert!(not_here.has("select-agents-switch"), "the choice is drawn and says whom the card is for");
    assert_eq!(
        chip_told(cx, handle).and_then(|node| node.1),
        Some(agent_of(vendor("codex")).title().to_string()),
        "a reader is told whom the card is for, though the agent is not installed"
    );
    // It is not in the list at all: the page shows Connections, where no card is drawn, and the agent stays the one that is selected.
    put_in(cx, handle, &view, without("codex"), &home);
    let gone = drawn(cx, handle);
    assert!(said(cx, &view).contains("agent tab: connections | selected: codex"), "the card is left for the tab that can be drawn, and the choice is not lost: {}", said(cx, &view));
    assert!(!gone.has("select-agents-switch"), "no choice stands over a card that is not drawn");
    assert!(gone.has("agents-tab-agent") && gone.has("agents-tab-connections"), "the tabs are all there");
    // It comes back: the card of the agent that was chosen is the page again.
    put_in(cx, handle, &view, nine(&[]), &home);
    let back = drawn(cx, handle);
    assert_eq!(selected(cx, &view), (Some(vendor("codex")), Tab::Agent), "the agent that was chosen is on its card again");
    assert!(said(cx, &view).contains(on_card), "{}", said(cx, &view));
    assert!(back.has("select-agents-switch"), "and its choice is drawn");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn in_russian_the_tabs_and_the_choice_of_the_agent_are_inside_their_row_and_apart_down_to_the_narrowest_panel(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let (_guard, handle, view, home) = the_page(cx, "agent-choice-russian", &[("codex", State::NeedsSignIn), ("gemini", State::NotFound)]);
    for width in [900.0, 640.0, 420.0] {
        narrow(cx, handle, width, 800.0);
        at_the_top(cx, handle);
        let boxes = drawn(cx, handle);
        let bar = boxes.at("agents-tab-bar");
        let names: Vec<String> = Tab::ALL.iter().map(|tab| format!("agents-tab-{}", tab.word())).chain(std::iter::once("select-agents-switch".to_string())).collect();
        let parts: Vec<(&String, Spot)> = names.iter().map(|name| (name, boxes.at(name))).collect();
        for (name, at) in &parts {
            assert!(at.w > 0.0 && at.x >= bar.x - 0.5 && at.right() <= bar.right() + 0.5, "{width}: {name} is inside the row that it stands in: {at:?} in {bar:?}");
        }
        for (ix, (first, one)) in parts.iter().enumerate() {
            for (second, other) in &parts[ix + 1..] {
                assert!(apart(*one, *other), "{width}: {first} and {second} are not one over the other: {one:?} {other:?}");
            }
        }
        // The list that the choice opens is whole in the narrowest panel too, and the agent that is chosen is in sight of it.
        let mine = row_slug(agent_of(selected(cx, &view).0.expect("an agent is chosen")));
        click(cx, handle, "select-agents-switch");
        drawn(cx, handle);
        let open = drawn(cx, handle);
        let (rows, list) = rows_of_the_list(&open);
        let (_, at) = rows.iter().find(|(slug, _)| *slug == mine).expect("the chosen agent has a row");
        assert!(in_sight(*at, list), "{width}: the chosen agent's row is in sight of the list: {at:?} in {list:?}");
        tap(cx, handle, "escape");
        assert!(!drawn(cx, handle).has("select-agents-switch-list"), "{width}: Escape puts the list away");
        assert!(keyboard_is(cx, &view).0.contains("agents-switch"), "{width}: and the keyboard stays on the choice");
    }
    let _ = std::fs::remove_dir_all(&home);
}
