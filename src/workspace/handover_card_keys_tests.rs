//! The keys of the card of a hand-over. Tab and Shift-Tab move the ring between Hand over and Cancel, and the keyboard stays in the card: the window root's Tab would take it to a button of the
//! card and then to the stops behind it, and the Return that follows would press that button, not the one that the ring is drawn on (a native run saw it: Tab, then Return with the ring on
//! Cancel, handed the message over). The window of a test has the library's keys, where Tab moves the keyboard from one control to the next, so the test sees the fault as the app did.

use super::assistant_sheets_click_away_tests::{keyboard_path, sheet_has_the_keyboard};
use super::assistants_tests::{changed, found_agents, project_folder, scene, with};
use super::handover_card::Stand;
use super::popover_kit::arrived;
use super::profile_tab::NoProgramsOnPath;
use super::*;
use crate::assistants::record::Draft;
use crate::chat_ui::Handing;
use crate::testkit::assistants::{of_project, seat};
use gpui_kit::{AnyWindowHandle, TestAppContext};

// Numbers that no other test gives a pane: what the window knows of what an agent does is kept for each pane number for the whole run.
const TAB: PaneId = 9793;
const OTHER: PaneId = 9794;

/// Where the ring of the card stands, and whether the keyboard is on the card's own place (not on a button of it, nor behind it). None where no card is open.
fn ring_and_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, ws: &Entity<Workspace>) -> Option<(Stand, bool)> {
    with(cx, handle, ws, |ws, window, _| ws.assistants.handing.as_ref().map(|card| (card.stand, card.focus.is_focused(window))))
}

#[gpui_kit::test]
fn tab_in_the_card_of_a_hand_over_moves_the_ring_and_a_return_on_cancel_hands_nothing_over(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "card-keys", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("card-keys");
    for pane in [TAB, OTHER] {
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone())));
    }
    let mira = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).expect("made");
    changed(cx, &ws);
    let said = Handing { assistant: mira.as_str().to_string(), words: "check this".to_string(), selection: String::new(), files: Vec::new(), repeats: Vec::new(), typed: "@Mira".to_string(), at: 0, draft: "@Mira check this".to_string() };

    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(TAB, said.clone(), window, cx));
    arrived(cx, handle, "handover-card");
    let tabs = ws.read_with(cx, |ws, _| ws.tabs.len());
    assert_eq!(ring_and_keyboard(cx, handle, &ws), Some((Stand::Hand, true)), "the card opens with the ring on Hand over and the keyboard on the card");

    cx.simulate_keystrokes(handle, "tab");
    assert_eq!(ring_and_keyboard(cx, handle, &ws), Some((Stand::Cancel, true)), "Tab moves the ring to Cancel and the keyboard stays on the card");
    cx.simulate_keystrokes(handle, "shift-tab");
    assert_eq!(ring_and_keyboard(cx, handle, &ws), Some((Stand::Hand, true)), "Shift-Tab moves it back");
    cx.simulate_keystrokes(handle, "tab");
    cx.simulate_keystrokes(handle, "tab");
    cx.simulate_keystrokes(handle, "tab");
    assert_eq!(ring_and_keyboard(cx, handle, &ws), Some((Stand::Cancel, true)), "Tab goes on stepping between the two buttons and never to the stops behind the card");
    assert!(sheet_has_the_keyboard(&keyboard_path(cx, handle), "handover-card"), "the keyboard is in the card");

    cx.simulate_keystrokes(handle, "enter");
    assert_eq!(ring_and_keyboard(cx, handle, &ws), None, "Return on Cancel leaves the card");
    assert_eq!(ws.read_with(cx, |ws, _| ws.tabs.len()), tabs, "and hands nothing over: no Thread of the assistant came up");
}

#[gpui_kit::test]
fn a_return_with_the_ring_on_hand_over_hands_over_and_a_tab_beside_no_card_is_the_windows(cx: &mut TestAppContext) {
    let _no_path = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "card-keys-hand", &[(TAB, "one"), (OTHER, "two")]);
    let (_guard, handle, ws, _clock) = opened;
    found_agents(cx, &ws, &["claude"]);
    let root = project_folder("card-keys-hand");
    for pane in [TAB, OTHER] {
        let terminal = cx.update(|cx| ws.read(cx).panes[&pane].terminal.clone());
        cx.update(|cx| terminal.update(cx, |terminal, _| terminal.cwd = Some(root.clone())));
    }
    let mira = store.create(Draft { talks: seat("claude"), ..of_project("Mira", &root.to_string_lossy()) }).expect("made");
    changed(cx, &ws);
    let said = Handing { assistant: mira.as_str().to_string(), words: "check this".to_string(), selection: String::new(), files: Vec::new(), repeats: Vec::new(), typed: "@Mira".to_string(), at: 0, draft: "@Mira check this".to_string() };

    with(cx, handle, &ws, |ws, window, cx| ws.show_handover(TAB, said.clone(), window, cx));
    arrived(cx, handle, "handover-card");
    let tabs = ws.read_with(cx, |ws, _| ws.tabs.len());
    // Two Tabs and the ring is where it began: Return hands over, as it does on a card that nobody pressed Tab in.
    cx.simulate_keystrokes(handle, "tab");
    cx.simulate_keystrokes(handle, "tab");
    cx.simulate_keystrokes(handle, "enter");
    assert_eq!(ring_and_keyboard(cx, handle, &ws), None, "Return on Hand over takes the card away");
    assert_eq!(ws.read_with(cx, |ws, _| ws.tabs.len()), tabs + 1, "and the Thread of the assistant comes up");
}
