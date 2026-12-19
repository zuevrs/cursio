//! The agent that a person chose in the first menu's row of tabs stays in sight, whole and named, and the keys stay with the head, through what the open card is put through: its width made
//! less and more, the `+` opened and walked by the keys to an agent that has no tab, an agent that stops being usable while the card is open and at the next opening, a door that leaves the
//! row for another page, and the longest names at the narrowest width in both languages. What must hold is short: one tab is lit and is drawn with the whole name of its agent; every agent is
//! a tab or a row of the `+`, never both and never neither; the keyboard is in the head's field; and what a reader is told of the tabs is what is drawn (each by its name, the lit one selected).
//! The arithmetic of the row is `agent_tabs::strip_tests`, its boxes at each width and size are `model_tab_names`. No agent runs: the window's list of agents is told by hand.

use super::menus_and_slash::{close_menu, names_with};
use super::model_agent_tabs::{click, lit_tab, press, seen, watch_picks, window_of};
use super::model_tab_names::{agents, opened_at, tabs_of, the_strip_holds, told};
use super::*;
use crate::chat_ui::agent_list::{ADD_AGENT, AgentList};
use gpui_kit::{ElementId, Role};

/// The Thread's own agent (Claude Code) and `count - 1` more after it, in the order of the window's list. More than the row holds, so that some of them are rows of the `+`.
fn crowd(count: usize) -> Vec<String> {
    std::iter::once("Claude Code".to_string()).chain((1..count).map(|n| format!("Stand-in {n:02}"))).collect()
}

fn told_names(cx: &mut TestAppContext, view: &Entity<ChatView>, names: &[String]) {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    told(cx, view, &agents(&names));
}

/// What is drawn when the window that the open card stands in is made `width` points wide: the same menu, laid out again. The pane tells the menu its width one frame after the window has it, so
/// the window is drawn twice over.
fn resized(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(760.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    seen(cx, handle);
    seen(cx, handle)
}

/// Whether the keyboard is in the head's field: where it is, what is typed is searched for and Left and Right walk the tabs.
fn keys_are_in_the_head(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        view.read(cx).model_search.as_ref().and_then(gpui_kit::WeakEntity::upgrade).is_some_and(|field| field.read(cx).focus.is_focused(window))
    })
    .unwrap()
}

/// `slug` of an agent, as the tabs name it.
fn slug_of(name: &str) -> String {
    crate::catalogue::slug(name)
}

/// What a reader is given of the tabs: how many lists they stand in, and each tab by its name with whether it is the selected one, in the order of the row.
fn tabs_read(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (usize, Vec<(String, bool)>) {
    cx.update_window(handle, |_, window, _| {
        let nodes = gpui_kit::base::test_support::snapshots(window);
        let lists = nodes
            .iter()
            .filter(|node| node.visible() && node.role() == Some(Role::TabList) && matches!(node.path().last(), Some(ElementId::Name(name)) if &**name == "chat-model-tabs"))
            .count();
        // By the place of the tab in the plan, so that a node that a frame left behind is not counted twice.
        let mut tabs: std::collections::BTreeMap<u64, (String, bool)> = std::collections::BTreeMap::new();
        for node in nodes.iter().filter(|node| node.visible() && node.role() == Some(Role::Tab)) {
            if let Some(ElementId::NamedInteger(name, at)) = node.path().last() {
                if &**name == "chat-model-tab" {
                    tabs.insert(*at, (node.label().unwrap_or_default().to_string(), node.selected() == Some(true)));
                }
            }
        }
        (lists, tabs.into_values().collect())
    })
    .expect("the window is open")
}

/// What the tab of `slug` is called to a reader: an agent by its name, the star and the `+` by the words their tips say, with how many agents are behind the `+`.
fn called(slug: &str, names: &[String], behind: usize) -> String {
    match slug {
        "star" => tr!("Starred models").to_string(),
        "more" if behind == 0 => tr!("More agents").to_string(),
        "more" => tr_f!("More agents ({count})", count = behind),
        agent => names.iter().find(|name| slug_of(name) == agent).cloned().unwrap_or_else(|| panic!("a tab of an agent that was not told: {agent}")),
    }
}

/// The Thread's own agent has its tab in the row, whichever tab is lit and however narrow the card is: where the Thread is stays in sight.
fn its_own_agent_stays(boxes: &Boxes, at: &str) {
    assert!(boxes.contains_key("chat-model-tab-claude-code"), "{at}: the Thread's own agent keeps its tab in the row: {:?}", tabs_of(boxes));
}

/// What a reader is told of the row is what is drawn: a tab for each tab, each by its name (the agent's whole name, whatever room the row gave it), one list that holds them, and the one that
/// is lit is the one that is selected. The Thread's own agent is one of the tabs.
fn the_reader_hears_what_is_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, boxes: &Boxes, names: &[String], at: &str) {
    its_own_agent_stays(boxes, at);
    let (lists, read) = tabs_read(cx, handle);
    assert_eq!(lists, 1, "{at}: the tabs are one list to a reader");
    let drawn = tabs_of(boxes);
    let behind = names.len() - drawn.iter().filter(|(slug, _)| slug != "star" && slug != "more").count();
    let mut heard: Vec<String> = read.iter().map(|(name, _)| name.clone()).collect();
    let mut expected: Vec<String> = drawn.iter().map(|(slug, _)| called(slug, names, behind)).collect();
    heard.sort();
    expected.sort();
    assert_eq!(heard, expected, "{at}: a reader is given the tabs that are drawn, each by its name: {read:?} against {drawn:?}");
    let lit = lit_tab(boxes);
    assert_eq!(lit.len(), 1, "{at}: one tab is lit: {lit:?}");
    let selected: Vec<String> = read.iter().filter(|(_, on)| *on).map(|(name, _)| name.clone()).collect();
    assert_eq!(selected, [called(&lit[0], names, behind)], "{at}: the one that is selected is the one that is lit ({lit:?})");
}

/// Every agent of `names` is a tab of the row or a row of the lit `+`, one of the two: the row and the list between them are the whole list, so that what the row has no room for is not lost.
fn nobody_is_lost(boxes: &Boxes, names: &[String], at: &str) {
    let slugs: Vec<String> = names.iter().map(|name| slug_of(name)).collect();
    let tabs: Vec<String> = tabs_of(boxes).into_iter().map(|(slug, _)| slug).filter(|slug| slugs.contains(slug)).collect();
    let rows: Vec<String> = slugs.iter().filter(|slug| boxes.contains_key(&format!("agent-list-{slug}"))).cloned().collect();
    for slug in &slugs {
        let (tab, row) = (tabs.contains(slug), rows.contains(slug));
        assert!(tab != row, "{at}: {slug} is a tab or a row of the plus, one of the two (tab {tab}, row {row}): tabs {tabs:?}, rows {rows:?}");
    }
}

#[gpui_kit::test]
fn an_agent_that_was_lit_stays_lit_whole_and_named_while_the_open_card_is_made_narrower_and_wider(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names = crowd(15);
    told_names(cx, &view, &names);
    // The third agent after the Thread's own is lit by the keys, and then one that has no tab at all: three presses to the left go round the star and the `+` to the last agent of the list.
    for (opening, keys, lit) in [("a tab of the row", ["right", "right", "right"], &names[3]), ("an agent behind the plus", ["left", "left", "left"], &names[14])] {
        let first = opened_at(cx, handle, &terminal, &view, 860.0, 100);
        the_strip_holds(&first, "claude-code", &format!("{opening}: the card opens with the Thread's own agent lit"));
        for key in keys {
            press(cx, handle, key);
        }
        let chosen = slug_of(lit);
        let at = format!("{opening}: {chosen} lit by the keys");
        let boxes = seen(cx, handle);
        the_strip_holds(&boxes, &chosen, &at);
        the_reader_hears_what_is_drawn(cx, handle, &boxes, &names, &at);
        // The card is made narrower than the row of tabs and wider again, as the pane that holds it is: the same agent stays the lit one at each width, and the keys stay in the head.
        for width in [420.0, 226.0, 180.0, 226.0, 420.0, 860.0, 180.0, 860.0] {
            let at = format!("{opening}: the open card made {width} wide with {chosen} lit");
            let boxes = resized(cx, handle, width);
            the_strip_holds(&boxes, &chosen, &at);
            the_reader_hears_what_is_drawn(cx, handle, &boxes, &names, &at);
            assert!(keys_are_in_the_head(cx, handle, &view), "{at}: the keyboard is still in the head's field");
        }
        // And the keys still walk from where it stands: one to the right lights the next agent of the list, with its name, and after the last agent comes the `+`.
        let place = names.iter().position(|name| slug_of(name) == chosen).expect("the agent is in the list");
        let boxes = press(cx, handle, "right");
        match names.get(place + 1) {
            Some(next) => the_strip_holds(&boxes, &slug_of(next), &format!("{opening}: one more to the right after the card was made narrower and wider")),
            None => assert_eq!(lit_tab(&boxes), ["more"], "{opening}: after the last agent the `+` is lit"),
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        // A card that was not chosen from is as it was for the next opening: the Thread's own agent is lit.
        let again = opened_at(cx, handle, &terminal, &view, 860.0, 100);
        the_strip_holds(&again, "claude-code", &format!("{opening}: the next opening is with the Thread's own agent lit"));
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    }
}

#[gpui_kit::test]
fn the_plus_lists_every_agent_without_a_tab_at_each_width_and_the_keys_light_one_from_its_last_row(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names = crowd(15);
    told_names(cx, &view, &names);
    opened_at(cx, handle, &terminal, &view, 860.0, 100);
    click(cx, handle, "chat-model-tab-more");
    for width in [860.0, 420.0, 226.0, 180.0, 420.0, 860.0] {
        let at = format!("the plus lit in a card {width} wide");
        let boxes = resized(cx, handle, width);
        assert_eq!(lit_tab(&boxes), ["more"], "{at}: the plus stays the lit tab");
        nobody_is_lost(&boxes, &names, &at);
        the_reader_hears_what_is_drawn(cx, handle, &boxes, &names, &at);
        assert!(keys_are_in_the_head(cx, handle, &view), "{at}: the keyboard is in the head's field");
    }
    // The card is narrow now, where most of the agents are rows of the plus: the arrow down walks them one at a time, and the row that it stands on is in sight of the list.
    let narrow = resized(cx, handle, 180.0);
    let rows = names_with(&narrow, "agent-list-stand-in-");
    assert!(rows.len() > 4, "most agents are rows of the plus in a narrow card: {rows:?}");
    let mut stood = Boxes::new();
    for (step, row) in rows.iter().enumerate() {
        stood = press(cx, handle, "down");
        let list = *stood.get("chat-model-inline-list").unwrap_or_else(|| panic!("step {step}: the list of the plus is drawn: {:?}", names_with(&stood, "chat-model")));
        let at = *stood.get(row.as_str()).unwrap_or_else(|| panic!("step {step}: the row {row} is drawn: {:?}", names_with(&stood, "agent-list-")));
        assert!(at.1 >= list.1 - 0.5 && at.1 + at.3 <= list.1 + list.3 + 0.5, "step {step}: the row {row} that the arrow stands on is inside the list: {at:?} in {list:?}");
    }
    assert_eq!(lit_tab(&stood), ["more"], "walking the rows lights no other tab");
    assert!(keys_are_in_the_head(cx, handle, &view), "the keyboard is in the head's field after the walk");
    // Return takes the last row: that agent is the lit tab now, with its whole name, and the keys are where they were.
    let last = rows.last().cloned().expect("a row").trim_start_matches("agent-list-").to_string();
    let boxes = press(cx, handle, "enter");
    the_strip_holds(&boxes, &last, "the agent of the last row of the plus, lit by Return");
    the_reader_hears_what_is_drawn(cx, handle, &boxes, &names, "the agent of the last row of the plus, lit by Return");
    assert!(keys_are_in_the_head(cx, handle, &view), "the keyboard is in the head's field after Return");
    // The card is widened again: the agent stays lit.
    let wide = resized(cx, handle, 860.0);
    the_strip_holds(&wide, &last, "the agent that was lit from the plus, in a card widened again");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

/// `names` as the window's list has them, with the agent `who` saying `word` at its right: it is not ready, and is a row of the `+` and no tab.
fn with_word(names: &[&str], who: &str, word: &str) -> AgentList {
    let mut list = agents(names);
    for row in list.rows.iter_mut().filter(|row| row.name == who) {
        row.word = word.to_string();
    }
    list
}

#[gpui_kit::test]
fn an_agent_that_stops_being_usable_leaves_the_row_at_the_next_opening_and_comes_back_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names = ["Claude Code", "Codex", "Gemini CLI"];
    let all: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    told(cx, &view, &agents(&names));
    let open = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    the_strip_holds(&open, "claude-code", "three agents ready");
    click(cx, handle, "chat-model-tab-codex");
    let lit = seen(cx, handle);
    the_strip_holds(&lit, "codex", "Codex lit");
    // Codex has lost its sign-in while the card is open: the card is what it was made of, the tab is lit and drawn with its name, and the keys walk on from it.
    told(cx, &view, &with_word(&names, "Codex", "Sign in"));
    let under = seen(cx, handle);
    the_strip_holds(&under, "codex", "Codex lit while its sign-in went");
    the_reader_hears_what_is_drawn(cx, handle, &under, &all, "Codex lit while its sign-in went");
    assert!(keys_are_in_the_head(cx, handle, &view), "the keyboard is in the head's field when the agent went");
    let next = press(cx, handle, "right");
    the_strip_holds(&next, "gemini-cli", "the keys go on from the agent that went");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    // The next opening is made of what is so now: the Thread's own agent is lit, Codex has no tab, and the keys never light it; it is a row of the `+` with the word of its state.
    let now = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    the_strip_holds(&now, "claude-code", "the opening after Codex lost its sign-in");
    assert!(!now.contains_key("chat-model-tab-codex"), "an agent that is not ready has no tab: {:?}", tabs_of(&now));
    let ready: Vec<String> = ["Claude Code", "Gemini CLI"].iter().map(|name| name.to_string()).collect();
    the_reader_hears_what_is_drawn(cx, handle, &now, &ready, "the opening after Codex lost its sign-in");
    for step in 1..=5 {
        let boxes = press(cx, handle, "right");
        assert_ne!(lit_tab(&boxes), ["codex"], "step {step}: the keys do not light an agent that is not ready");
        if let [lit] = lit_tab(&boxes).as_slice() {
            if lit != "star" && lit != "more" {
                the_strip_holds(&boxes, lit, &format!("step {step}: {lit} lit by the keys"));
            }
        }
    }
    // The keys have gone round: the `+` was lit on the way, and its rows hold the agent that waits, the way to add one, and no tab's agent.
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    opened_at(cx, handle, &terminal, &view, 860.0, 100);
    click(cx, handle, "chat-model-tab-more");
    let plus = seen(cx, handle);
    assert!(plus.contains_key("agent-list-codex"), "the agent that waits is a row of the plus: {:?}", names_with(&plus, "agent-list-"));
    assert!(!plus.contains_key("agent-list-gemini-cli"), "an agent that has a tab is no row of the plus: {:?}", names_with(&plus, "agent-list-"));
    // A door of the plus leaves the row: the window is asked for it, the card is done, and the next opening is the Thread's own agent again, not the plus.
    let (asked, _watching) = watch_picks(&view, cx);
    click(cx, handle, "chat-agent-add");
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), [format!("agent {ADD_AGENT} alt=false")], "the door asked the window for the page that adds an agent");
    let after = seen(cx, handle);
    assert!(!after.contains_key("chat-model-menu"), "the card is done after a door: {:?}", names_with(&after, "chat-model"));
    let back = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    the_strip_holds(&back, "claude-code", "the opening after a door of the plus");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    // Codex signs in again: its tab is back at the next opening, and the Thread's own agent is the lit one.
    told(cx, &view, &agents(&names));
    let recovered = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    the_strip_holds(&recovered, "claude-code", "the opening after Codex signed in again");
    assert!(recovered.contains_key("chat-model-tab-codex"), "its tab is back: {:?}", tabs_of(&recovered));
    the_reader_hears_what_is_drawn(cx, handle, &recovered, &all, "the opening after Codex signed in again");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_agent_of_the_thread_keeps_its_tab_and_the_light_when_it_is_the_one_that_is_not_ready_and_when_it_is_the_last(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names = ["Claude Code", "Codex", "Gemini CLI"];
    // The Thread is with Claude Code, which is not ready (its list says `Failed`): the Thread is still with it, and its tab is the lit one.
    told(cx, &view, &with_word(&names, "Claude Code", "Failed"));
    let own = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    the_strip_holds(&own, "claude-code", "the Thread's own agent says Failed");
    // Another agent is lit and the Thread's own is lit again by a press on its tab, as a hand does to go back.
    click(cx, handle, "chat-model-tab-gemini-cli");
    let other = seen(cx, handle);
    the_strip_holds(&other, "gemini-cli", "Gemini CLI lit");
    click(cx, handle, "chat-model-tab-claude-code");
    let again = seen(cx, handle);
    the_strip_holds(&again, "claude-code", "back on the Thread's own agent");
    assert!(keys_are_in_the_head(cx, handle, &view), "the keyboard is in the head's field");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    // Only one agent is ready: there is nobody to switch to, and no row of tabs; the card is the menu it was.
    told(cx, &view, &agents(&names[..1]));
    let alone = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    assert!(!alone.contains_key("chat-model-tabs"), "one agent ready has no row of tabs: {:?}", names_with(&alone, "chat-model-tab"));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    // The others are ready again: the row is back with the Thread's own agent lit.
    told(cx, &view, &agents(&names));
    let back = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    the_strip_holds(&back, "claude-code", "the others are ready again");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn a_reader_is_told_each_tab_by_name_with_the_lit_one_selected_in_both_languages_and_at_the_narrowest_card(cx: &mut TestAppContext) {
    for russian in [false, true] {
        let _speaking = russian.then(|| crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru));
        let (_guard, handle, terminal, view, _clock) = window_of(cx);
        // The longest name that an agent has is one tab, whole, and the others are at the least width.
        let mut names = crowd(15);
        names[2] = "A name of an agent that is longer than the card".to_string();
        told_names(cx, &view, &names);
        for width in [860.0, 226.0, 180.0] {
            let at = format!("{} in a card {width} wide", if russian { "Russian" } else { "English" });
            let boxes = opened_at(cx, handle, &terminal, &view, width, 100);
            the_strip_holds(&boxes, "claude-code", &at);
            the_reader_hears_what_is_drawn(cx, handle, &boxes, &names, &at);
            // The keys light the agent before the long name, the long name, and then go back through the Thread's own agent and the star to the `+`: each in turn is the one that is selected, as it
            // is the one that is drawn lit.
            let long = slug_of(&names[2]);
            for (step, key) in ["right", "right", "left", "left", "left", "left"].into_iter().enumerate() {
                let boxes = press(cx, handle, key);
                let at = format!("{at}, step {step}");
                let lit = lit_tab(&boxes);
                assert_eq!(lit.len(), 1, "{at}: one tab is lit: {lit:?}");
                if lit[0] == long {
                    the_strip_holds(&boxes, &long, &at);
                }
                the_reader_hears_what_is_drawn(cx, handle, &boxes, &names, &at);
                assert!(keys_are_in_the_head(cx, handle, &view), "{at}: the keyboard is in the head's field");
            }
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        }
    }
}
