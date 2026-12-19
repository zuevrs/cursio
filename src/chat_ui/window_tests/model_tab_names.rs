//! The lit agent's tab in the first menu says its whole name inside its own box (`Tabs::strip`), in a window: at the widths the menu has, at the interface sizes the app has, with the names of agents
//! from short to longer than the card, and when the lit tab is chosen by the keys or from the row of the `+` that an agent without a tab has. What must hold is short: the mark and the name stand
//! inside the lit tab and do not meet, every tab stands inside the card, no two tabs meet, and the lit tab is drawn, whatever was done to light it. The arithmetic of the row is
//! `agent_tabs::strip_tests`. No agent runs: the window's list of agents is told by hand.

use super::menus_and_slash::{chip_of, close_menu, names_with, open_menu};
use super::model_agent_tabs::{click, lit_tab, press, seen, settings, window_of};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use crate::config::{Density, UiScale};
use std::rc::Rc;

/// The windows the card is opened in: the usual one, and panes narrower than the card's own width, which the card is then made to fit.
const WIDTHS: [f32; 4] = [860.0, 420.0, 226.0, 180.0];
/// The interface sizes: the whole and the most the app offers.
const SCALES: [u32; 2] = [100, UiScale::MOST];

/// Every name in `names` ready, the Thread's own (Claude Code) the first.
pub(super) fn agents(names: &[&str]) -> AgentList {
    let rows: Vec<AgentRow> = names
        .iter()
        .enumerate()
        .map(|(n, name)| AgentRow {
            id: crate::catalogue::slug(name),
            name: name.to_string(),
            word: String::new(),
            command: String::new(),
            note: String::new(),
            lacks: String::new(),
            in_use: n == 0,
            open: 0,
        })
        .collect();
    AgentList { current: names[0].to_string(), rows, ..AgentList::default() }
}

pub(super) fn told(cx: &mut TestAppContext, view: &Entity<ChatView>, list: &AgentList) {
    let list = list.clone();
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
}

/// The chip of the model pressed in a window `width` points wide at `percent` per cent, and what is drawn.
pub(super) fn opened_at(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, width: f32, percent: u32) -> Boxes {
    let items = settings();
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    crate::scale::set(UiScale(percent), Density::Comfortable);
    cx.update_window(handle, |_, window, cx| {
        crate::scale::apply(window);
        window.resize(gpui_kit::size(px(width), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, terminal, view, "Claude Code", &items, chip_of(&items, "model"))
    })
    .unwrap()
}

/// Interface size is a number of this thread, so a test that changed it puts it back.
fn whole_again() {
    crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
}

/// Whether two boxes have some of the page in common (the probes are whole points, so a point of touching is no meeting).
fn meet(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 - 1.0 && b.0 < a.0 + a.2 - 1.0 && a.1 < b.1 + b.3 - 1.0 && b.1 < a.1 + a.3 - 1.0
}

/// The tabs of the strip with their boxes: the star, the agents, the `+`; the lit one counted once, the parts of its inside left out.
pub(super) fn tabs_of(boxes: &Boxes) -> Vec<(String, (f32, f32, f32, f32))> {
    let mut tabs: Vec<(String, (f32, f32, f32, f32))> = boxes
        .iter()
        .filter(|(name, _)| name.starts_with("chat-model-tab-") && !name.ends_with("-lit") && !name.starts_with("chat-model-tab-named-"))
        .map(|(name, at)| (name["chat-model-tab-".len()..].to_string(), *at))
        .collect();
    tabs.sort_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)));
    tabs
}

/// What the strip must be in one window, where `lit` is the slug of the agent that is lit.
pub(super) fn the_strip_holds(boxes: &Boxes, lit: &str, at: &str) {
    let card = *boxes.get("chat-model-menu").unwrap_or_else(|| panic!("{at}: the first menu is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
    let tabs = tabs_of(boxes);
    assert_eq!(lit_tab(boxes), [lit.to_string()], "{at}: the tab that was lit is the lit one, and is drawn: {tabs:?}");
    for (name, tab) in &tabs {
        assert!(tab.0 >= card.0 - 0.5 && tab.0 + tab.2 <= card.0 + card.2 + 0.5, "{at}: the tab {name} stands inside the card: {tab:?} in {card:?}");
    }
    for (ix, (a, first)) in tabs.iter().enumerate() {
        for (b, second) in &tabs[ix + 1..] {
            assert!(!meet(*first, *second), "{at}: the tabs {a} and {b} meet: {first:?} {second:?}");
        }
    }
    // The mark and the name of the lit agent stand inside its tab, the name after the mark and whole: the tab is as wide as the two measured together.
    let tab = boxes[&format!("chat-model-tab-{lit}")];
    let (mark, label) = (boxes["chat-model-tab-named-mark"], boxes["chat-model-tab-named-label"]);
    assert!(mark.0 >= tab.0 - 0.5 && mark.0 + mark.2 <= label.0 + 0.5, "{at}: the mark is in the tab and before the name: {mark:?} {label:?} in {tab:?}");
    assert!(label.0 + label.2 <= tab.0 + tab.2 + 0.5, "{at}: the name ends inside its tab: {label:?} in {tab:?}");
    assert!(label.1 >= tab.1 - 0.5 && label.1 + label.3 <= tab.1 + tab.3 + 0.5, "{at}: and is one line inside its height: {label:?} in {tab:?}");
}

#[gpui_kit::test]
fn the_lit_tab_says_its_whole_name_inside_its_box_at_every_width_and_interface_size(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let lists = [
        agents(&["Claude Code", "OpenCode", "Codex", "Gemini CLI", "Cursor"]),
        agents(&["Claude Code", "OpenCode", "A name of an agent that is longer than the card"]),
    ];
    for list in &lists {
        told(cx, &view, list);
        for percent in SCALES {
            for width in WIDTHS {
                let own = opened_at(cx, handle, &terminal, &view, width, percent);
                the_strip_holds(&own, "claude-code", &format!("Claude Code lit, {width} wide, {percent} per cent"));
                // OpenCode and the agent with the long name are lit by a press on their tabs, where they have one, and by the keys where they have not.
                for (slug, name) in list.rows.iter().skip(1).take(2).map(|row| (row.id.clone(), row.name.clone())) {
                    // Each press is made on a menu as it opens, with Claude Code lit: a tab that the row had room for beside the lit Claude Code may have none once another tab says its whole name,
                    // and a press on a tab that is not drawn is no press.
                    let fresh = opened_at(cx, handle, &terminal, &view, width, percent);
                    if !fresh.contains_key(&format!("chat-model-tab-{slug}")) {
                        continue;
                    }
                    // Where the press is made, said with the failure of a menu that the press ends: the tab and the card as they stood.
                    let target = format!("chat-model-tab-{slug}");
                    let room = cx.update_window(handle, |_, window, _| window.bounds().size).unwrap();
                    let place = format!("pressed at {:?} on {:?} in the card {:?} of a window {room:?}", crate::probe::centre(&target), fresh.get(&target), fresh.get("chat-model-menu"));
                    click(cx, handle, &target);
                    let lit = seen(cx, handle);
                    the_strip_holds(&lit, &slug, &format!("{name} lit, {width} wide, {percent} per cent ({place})"));
                }
                cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
            }
        }
    }
    whole_again();
}

#[gpui_kit::test]
fn the_keys_light_every_agent_in_turn_and_each_is_drawn_with_its_name_where_the_row_has_no_room_for_all(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names: Vec<String> = std::iter::once("Claude Code".to_string()).chain((1..=14).map(|n| format!("Stand-in {n:02}"))).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    told(cx, &view, &agents(&names));
    opened_at(cx, handle, &terminal, &view, 860.0, 100);
    let mut seen_lit = Vec::new();
    for step in 0..names.len() + 1 {
        let boxes = seen(cx, handle);
        let lit = lit_tab(&boxes);
        assert_eq!(lit.len(), 1, "step {step}: one tab is lit: {boxes:?}");
        if lit[0] != "star" && lit[0] != "more" {
            the_strip_holds(&boxes, &lit[0], &format!("step {step}, {} lit by the keys", lit[0]));
        }
        seen_lit.push(lit[0].clone());
        press(cx, handle, "right");
    }
    // Right goes through every agent, the ones that have no tab too, and each of them is lit on its turn.
    for name in &names[1..] {
        let slug = crate::catalogue::slug(name);
        assert!(seen_lit.contains(&slug), "{slug} was lit by the keys: {seen_lit:?}");
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_plus_lists_what_the_row_has_no_room_for_and_a_press_on_an_agent_lights_its_tab_with_its_name(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    let names: Vec<String> = std::iter::once("Claude Code".to_string()).chain((1..=14).map(|n| format!("Stand-in {n:02}"))).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    told(cx, &view, &agents(&names));
    let boxes = opened_at(cx, handle, &terminal, &view, 860.0, 100);
    let drawn = tabs_of(&boxes).len();
    assert!(drawn < names.len() + 2, "some agents have no tab: {drawn} tabs");
    click(cx, handle, "chat-model-tab-more");
    let list = seen(cx, handle);
    let rows = names_with(&list, "agent-list-stand-in-");
    assert!(!rows.is_empty(), "the agents with no tab are rows of the plus: {list:?}");
    // The first row of the plus, which the card shows at once: a press that lands outside the card (where a row that the list has scrolled out of it stands) ends the menu.
    let first = rows.first().cloned().expect("a row");
    let (card, row) = (list["chat-model-menu"], list[first.as_str()]);
    assert!(row.1 >= card.1 && row.1 + row.3 <= card.1 + card.3, "the row that is pressed is inside the card: {row:?} in {card:?}");
    click(cx, handle, &first);
    cx.run_until_parked();
    let lit = seen(cx, handle);
    let slug = first.trim_start_matches("agent-list-").to_string();
    the_strip_holds(&lit, &slug, "an agent of the plus lit by a press");
    assert!(lit.contains_key(&format!("chat-model-continue-{slug}")) || !names_with(&lit, "chat-setting-model-").is_empty(), "its tab lists its models or the row that goes on with it: {lit:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
