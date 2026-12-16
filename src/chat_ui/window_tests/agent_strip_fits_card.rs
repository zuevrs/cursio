//! The strip of agents at the head of the first menu stands inside its card for any number of ready agents (the owner's A1163f, with a picture: the star, ten agents' marks and the `+` ran to the
//! card's right edge and under its corner). A tab is as wide as it is tall where the row has the room and narrower, down to its mark with a point of air, where it has not; the agents that
//! the row has no room for are rows under the `+`, in the order of the window's list, and the Thread's own agent, the lit tab and the star are never the ones that go there. No agent runs: the
//! window's list of agents is told by hand.

use super::menus_and_slash::{chip_of, close_menu, names_with, open_menu};
use super::model_agent_tabs::{click, lit_tab, press, seen, settings, window_of};
use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};
use std::cell::RefCell;
use std::rc::Rc;

/// How far the card's rows stand inside it (`model_menu::PAD`): the first tab begins this far from the card's left edge, or later.
const PAD: f32 = 4.0;
/// The mark of an agent's tab: no tab is narrower than it.
const MARK: f32 = 16.0;
/// The windows the card is opened in: the usual one, and one whose pane (226) is narrower than the card's own width, which the card is then made to fit.
const WIDTHS: [f32; 2] = [860.0, 226.0];

/// `count` agents that are all ready, the last of them the Thread's own: the list of a person who has the whole catalogue and some programs of their own.
fn crowd(count: usize) -> AgentList {
    let rows: Vec<AgentRow> = (1..=count)
        .map(|n| {
            let name = format!("Stand-in {n:02}");
            AgentRow { id: crate::catalogue::slug(&name), name, word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use: n == count, open: 0 }
        })
        .collect();
    AgentList { current: rows[count - 1].name.clone(), rows, ..AgentList::default() }
}

fn told(cx: &mut TestAppContext, view: &Entity<ChatView>, list: &AgentList) {
    let list = list.clone();
    view.update(cx, |view, _| view.set_agents_source(Rc::new(move |_: &gpui_kit::App| Some(list.clone()))));
}

/// The chip of the model pressed in a window `width` points wide, and what is drawn.
fn opened_at(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, width: f32) -> Boxes {
    let items = settings();
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(760.0)));
        window.bounds_changed(cx);
        open_menu(window, cx, terminal, view, "Claude Code", &items, chip_of(&items, "model"))
    })
    .unwrap()
}

/// What the menu asked of the window, as short words: `switch ID` where the Thread is to go on with an agent as the row of a tab does, `door ID` where it was a door of the `+` that waits for a sign-in.
fn watch(view: &Entity<ChatView>, cx: &mut TestAppContext) -> (Rc<RefCell<Vec<String>>>, impl Sized + use<>) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::PickAgent { id, alt } => kept.borrow_mut().push(format!("door {id} alt={alt}")),
            ChatEvent::PickAgentModel { id, model, alt } => kept.borrow_mut().push(format!("switch {id} model={model:?} alt={alt}")),
            _ => {}
        })
    });
    (asked, listening)
}

/// The tabs of the strip from the left, each by what follows `chat-model-tab-` (`star`, an agent's slug, `more`) with its box. The lit tab has two names for one box and is counted once, and the
/// mark and the name that stand inside it (`chat-model-tab-named-*`) are no tabs.
fn strip(boxes: &Boxes) -> Vec<(String, (f32, f32, f32, f32))> {
    let mut tabs: Vec<(String, (f32, f32, f32, f32))> = boxes
        .iter()
        .filter(|(name, _)| name.starts_with("chat-model-tab-") && !name.ends_with("-lit") && !name.starts_with("chat-model-tab-named-"))
        .map(|(name, at)| (name["chat-model-tab-".len()..].to_string(), *at))
        .collect();
    tabs.sort_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)));
    tabs
}

/// The tabs of `strip` by line, from the top: the tabs that stand at one height (to a point) are one line, each from the left.
fn lines_of(tabs: &[(String, (f32, f32, f32, f32))]) -> Vec<Vec<&(String, (f32, f32, f32, f32))>> {
    let mut tops: Vec<f32> = tabs.iter().map(|(_, tab)| tab.1).collect();
    tops.sort_by(f32::total_cmp);
    tops.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    tops.into_iter().map(|top| tabs.iter().filter(|(_, tab)| (tab.1 - top).abs() < 1.0).collect()).collect()
}

/// The numbers of the stand-in agents among `names`, in the order given.
fn numbers(names: &[String], prefix: &str) -> Vec<usize> {
    names.iter().filter_map(|name| name.strip_prefix(prefix)).filter_map(|rest| rest.trim_end_matches("-lit").parse().ok()).collect()
}

#[gpui_kit::test]
fn every_tab_of_the_strip_stands_inside_the_card_for_fifteen_agents_and_for_thirty(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    for count in [15usize, 30] {
        told(cx, &view, &crowd(count));
        for width in WIDTHS {
            let boxes = opened_at(cx, handle, &terminal, &view, width);
            let at = format!("{count} agents in a window of {width}");
            let card = *boxes.get("chat-model-menu").unwrap_or_else(|| panic!("{at}: the first menu is drawn: {:?}", boxes.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
            let tabs = strip(&boxes);
            assert!(tabs.len() >= 3, "{at}: the star, the Thread's own agent and the plus at least: {tabs:?}");
            assert_eq!(tabs.first().map(|(name, _)| name.as_str()), Some("star"), "{at}: the star is the first: {tabs:?}");
            assert_eq!(tabs.last().map(|(name, _)| name.as_str()), Some("more"), "{at}: the plus is the last: {tabs:?}");
            for (name, tab) in &tabs {
                assert!(tab.0 >= card.0 + PAD - 0.5, "{at}: the tab {name} begins inside the card: {tab:?} in {card:?}");
                // MENDED to the new fact (b4861): the room at the right (`PAD`) was a pin of a gap. A row that holds eleven tabs is full to the last point of its room and is laid out in whole points, so the last tab
                // can end a point into that padding; what stays is what the owner saw (A1163f), that no tab runs past the card.
                assert!(tab.0 + tab.2 <= card.0 + card.2 + 0.5, "{at}: the tab {name} ends inside the card: {tab:?} in {card:?}");
                assert!(tab.2 >= MARK, "{at}: the tab {name} is as wide as its mark at least: {tab:?}");
            }
            // The tabs of a line stand one after another; where the lit tab has no room beside the others it has a line of its own under them, as wide as the row (`Strip::own_line`).
            for line in lines_of(&tabs) {
                for pair in line.windows(2) {
                    assert!(pair[0].1.0 + pair[0].1.2 <= pair[1].1.0 + 0.5, "{at}: {} ends before {} begins: {:?} {:?}", pair[0].0, pair[1].0, pair[0].1, pair[1].1);
                }
            }
            let own = format!("stand-in-{count:02}");
            assert_eq!(lit_tab(&boxes), std::slice::from_ref(&own), "{at}: the Thread's own agent is the lit tab: {tabs:?}");
            assert!(tabs.iter().any(|(name, _)| *name == own), "{at}: and its tab is drawn: {tabs:?}");
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        }
    }
}

#[gpui_kit::test]
fn an_agent_with_no_tab_is_a_row_under_the_plus_and_a_press_lights_it_and_the_row_that_goes_on_with_it_switches(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    told(cx, &view, &crowd(15));
    let (asked, _listening) = watch(&view, cx);
    let boxes = opened_at(cx, handle, &terminal, &view, 860.0);
    // The tabs are the Thread's own agent and then the first agents of the window's list, in its order: the rest is under the plus, in the same order.
    let drawn: Vec<usize> = numbers(&strip(&boxes).into_iter().map(|(name, _)| name).collect::<Vec<_>>(), "stand-in-");
    assert_eq!(drawn.first(), Some(&15), "the Thread's own agent stands first of the agents: {drawn:?}");
    let kept = drawn.len() - 1;
    assert!((1..14).contains(&kept), "some of the others have a tab and some have not: {drawn:?}");
    assert_eq!(drawn[1..], (1..=kept).collect::<Vec<_>>()[..], "the tabs that follow are the first of the list, in its order: {drawn:?}");
    click(cx, handle, "chat-model-tab-more");
    let list = seen(cx, handle);
    assert_eq!(lit_tab(&list), ["more"], "the plus is lit: {list:?}");
    let rows = numbers(&names_with(&list, "agent-list-"), "agent-list-stand-in-");
    assert_eq!(rows, (kept + 1..=14).collect::<Vec<_>>(), "the agents that have no tab are the rows under the plus, in the order of the list: {list:?}");
    // Mended to the new fact (the menu of the model, the plus): a press on a row lights that agent, whose tab is drawn with its name (as a press on its tab would), and asks nothing of the window; the Thread
    // goes on with the agent when the row that goes on with it, or a model of its list, is pressed (it was a switch at once, and a tab that was never seen could lose the Thread its agent).
    let next = format!("stand-in-{:02}", kept + 1);
    click(cx, handle, &format!("agent-list-{next}"));
    cx.run_until_parked();
    assert!(asked.borrow().is_empty(), "a press on a row of the plus asks nothing of the window: {:?}", asked.borrow());
    let lit = seen(cx, handle);
    assert_eq!(lit_tab(&lit), [next.clone()], "the agent is the lit tab and has its tab: {lit:?}");
    click(cx, handle, &format!("chat-model-continue-{next}"));
    cx.run_until_parked();
    assert_eq!(*asked.borrow(), [format!("switch {next} model=None alt=false")]);
    // The keys: Right walks the tabs that are drawn and comes to the plus, whose list is walked with the arrows and taken with Return.
    asked.borrow_mut().clear();
    opened_at(cx, handle, &terminal, &view, 860.0);
    let mut walked = seen(cx, handle);
    for _ in 0..40 {
        if lit_tab(&walked) == ["more"] {
            break;
        }
        walked = press(cx, handle, "right");
    }
    assert_eq!(lit_tab(&walked), ["more"], "Right came to the plus through the tabs that are drawn: {walked:?}");
    press(cx, handle, "down");
    // The rows under the plus are the agents that the row has no room for beside the one that was lit last, which the walk made the last of the list: the first of them is read, not counted.
    let first = names_with(&seen(cx, handle), "agent-list-stand-in-").first().cloned().expect("the plus lists the agents that have no tab");
    press(cx, handle, "enter");
    cx.run_until_parked();
    // Mended to the new fact: Return on the first row of the plus lights that agent, as a press does.
    assert!(asked.borrow().is_empty(), "the first row of the plus, by the keys, lights the agent: {:?}", asked.borrow());
    assert_eq!(lit_tab(&seen(cx, handle)), [first.trim_start_matches("agent-list-").to_string()], "the first row of the plus, by the keys");
    // Words in the field of the plus narrow the rows by the agents' names.
    asked.borrow_mut().clear();
    opened_at(cx, handle, &terminal, &view, 860.0);
    click(cx, handle, "chat-model-tab-more");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("12", window, cx))).unwrap();
    let narrowed = seen(cx, handle);
    assert_eq!(numbers(&names_with(&narrowed, "agent-list-"), "agent-list-stand-in-"), [12], "the words that a name has: {narrowed:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_lit_tab_stays_a_tab_when_the_card_gets_narrower_and_the_agents_that_it_makes_room_by_go_under_the_plus(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    told(cx, &view, &crowd(15));
    let wide = opened_at(cx, handle, &terminal, &view, 860.0);
    let drawn = numbers(&strip(&wide).into_iter().map(|(name, _)| name).collect::<Vec<_>>(), "stand-in-");
    let last = *drawn.last().expect("agents have tabs");
    assert_ne!(last, 15, "the last tab is no longer the Thread's own: {drawn:?}");
    // The last tab of the agents is the lit one, and then the card gets narrower: it has room for fewer tabs, and the lit one is not among those that go.
    click(cx, handle, &format!("chat-model-tab-stand-in-{last:02}"));
    let lit = seen(cx, handle);
    assert_eq!(lit_tab(&lit), [format!("stand-in-{last:02}")], "{lit:?}");
    // Mended to the new fact: a row never holds more than nine agents' tabs with the star and the `+` (`MOST_TABS`, `FRAME_TABS`: eleven places), and a card of 226 still has the room of eleven, so the card is
    // made narrower than that: 180 holds eight.
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(180.0), px(760.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    let narrow = seen(cx, handle);
    let card = *narrow.get("chat-model-menu").unwrap_or_else(|| panic!("the menu stays open: {:?}", narrow.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>()));
    assert_eq!(lit_tab(&narrow), [format!("stand-in-{last:02}")], "the lit tab is still drawn and still lit: {narrow:?}");
    for (name, tab) in strip(&narrow) {
        assert!(tab.0 + tab.2 <= card.0 + card.2 - PAD + 0.5, "the tab {name} stands inside the narrower card: {tab:?} in {card:?}");
    }
    // MENDED to the new fact: a lit tab that has no room beside the others stands on a line of its own under them (`Strip::own_line`) and is still a tab, so the card that is narrower holds fewer
    // tabs in the row that has the plus, and the whole count of tabs may stay what it was.
    let tabs = strip(&narrow);
    let row_top = tabs.iter().find(|(name, _)| name == "more").map(|(_, tab)| tab.1).expect("the plus is drawn");
    let in_row = numbers(&tabs.iter().filter(|(_, tab)| (tab.1 - row_top).abs() < 1.0).map(|(name, _)| name.clone()).collect::<Vec<_>>(), "stand-in-");
    let still = numbers(&tabs.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>(), "stand-in-");
    assert!(in_row.len() < drawn.len() && still.contains(&15) && still.contains(&last), "fewer tabs in the row, and the Thread's own agent and the lit one among all of them: {in_row:?} of {still:?} against {drawn:?}");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
