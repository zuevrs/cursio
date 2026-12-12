//! The words of the in-window menus are written one way (S2-11 of the audit of 2026-10-19): a sentence, "Close other tabs", with a capital
//! only for a name (`Manager`, `Terminal`, an agent's name). The Mac's menu bar (`app.rs`) and the titles of the palette's commands are
//! other places and keep Title Case.

use crate::words_test::{KEPT_CAPITALS, title_case_in, ui_sources, without_test_items};
use crate::workspace::bar_menu::{MoreFacts, more_lines};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::managers::manager_menu;
use crate::workspace::menus::{PaneMenuKind, pane_menu_lines};
use crate::workspace::popover_kit::window;
use crate::workspace::send::Taker;
use crate::workspace::sidebar::tab_menu_items;
use gpui_kit::{AppContext as _, TestAppContext};

/// The names of keys, which a shortcut is spelled with; a menu's words never name one, so `Tab` in a menu is the noun and is written `tab`.
const KEYS: &[&str] = &["Enter", "Return", "Tab", "Esc", "Escape", "Shift", "Space", "Backspace", "Delete"];

/// The first word after the first that starts with a capital and is not a name that keeps it (see `KEPT_CAPITALS`, less the keys).
fn second_capital(label: &str) -> Option<String> {
    let plain = label.replace('\u{2026}', " ").replace('\u{2019}', "'");
    for word in plain.split_whitespace().skip(1) {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        // A name that owns something ("Cursio's") is the name.
        let bare = bare.strip_suffix("'s").unwrap_or(bare);
        let capital = bare.chars().next().is_some_and(char::is_uppercase) && bare.chars().skip(1).any(char::is_lowercase);
        if capital && (KEYS.contains(&bare) || !KEPT_CAPITALS.contains(&bare)) {
            return Some(bare.to_string());
        }
    }
    None
}

#[test]
fn the_check_knows_a_name_from_a_word_that_was_given_a_capital() {
    assert_eq!(second_capital("Close Other Tabs"), Some("Other".to_string()));
    assert_eq!(second_capital("Close other tabs"), None);
    assert_eq!(second_capital("Make this agent a Manager"), None, "Manager is a name");
    assert_eq!(second_capital("Show Terminal"), None);
    assert_eq!(second_capital("Close Tab"), Some("Tab".to_string()), "Tab is a key's name in the list of kept capitals and a noun in a menu");
    assert_eq!(second_capital("Add to manager\u{2026}"), None);
    assert_eq!(second_capital("Select all"), None);
    assert_eq!(second_capital("Close Cursio's tabs"), None, "a name that owns something is still the name");
    // The other check, the one that the words test makes, lets `Tab` through: a menu is stricter.
    assert_eq!(title_case_in("Close Tab"), None);
}

#[gpui_kit::test]
fn no_in_window_menu_mixes_title_case_with_sentences(cx: &mut TestAppContext) {
    let (_guard, handle, view) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1, 2], "alpha", window, cx);
        tab_of(&mut ws, &[3], "beta", window, cx);
        ws
    });
    let mut said: Vec<(String, String)> = Vec::new();
    // The menus of a pane: the right button on its screen (with and without a selection, in each way an ask is taken), the whole menu of its
    // head, and the one that carries a session on.
    cx.update_window(handle, |_, _, cx| {
        let ws = view.read(cx);
        for (kind, name) in [(PaneMenuKind::Screen, "the menu of a screen"), (PaneMenuKind::Head, "the menu of a head")] {
            for taker in [Taker::Pick, Taker::NewThread, Taker::Nobody] {
                let mut facts = ws.pane_facts(1, kind, cx);
                facts.selected = true;
                facts.taker = Some(taker);
                for line in pane_menu_lines(kind, facts).groups.into_iter().flatten() {
                    said.push((name.to_string(), line.label));
                }
            }
            // The list that `Move to…` opens: the tabs, and the places that are new.
            for line in ws.move_places(1, cx).into_iter().flatten() {
                said.push(("the list of places".to_string(), line.label));
            }
        }
    })
    .expect("the window is open");
    // What the menu of a pane says of managers, in every state.
    // Mended to the new fact: the menu has no line that makes a Manager, so what it is told of a pane is four things (the server reads managers, the
    // pane is one, it has an agent, there is a Manager to join) and not five.
    for bits in 0..16u32 {
        let flag = |bit: u32| bits & (1 << bit) != 0;
        for line in manager_menu(flag(0), flag(1), flag(2), flag(3)) {
            said.push(("the managers' lines".to_string(), line.label));
        }
    }
    // The menu of a tab, in each of its shapes, and the bar's menu with and without each of its lines.
    for (pinned, kept, in_project, vertical) in (0..16).map(|bits| (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0)) {
        for (label, _, _) in tab_menu_items(pinned, kept, in_project, vertical) {
            said.push(("the menu of a tab".to_string(), label.to_string()));
        }
    }
    for computers in [false, true] {
        let facts = MoreFacts { schedules: "2 automations".to_string(), computers, ..Default::default() };
        for line in more_lines(&facts) {
            said.push(("the bar's menu".to_string(), line.label.to_string()));
        }
    }
    // Lines that are really there: zoom, break out, the move, the ask, a tab's own words (the split of the head is made in `pane_view.rs`,
    // and the test over the literals of that file reads it). Mended to the new fact: `Make this agent a Manager` is in no menu now (the palette makes
    // a Manager), so the managers' group is held by the line that a Manager has, `Brief this manager`.
    for wanted in ["Zoom pane", "New tab", "Ask agent", "Ask agent\u{2026}", "Close other tabs", "Brief this manager"] {
        assert!(said.iter().any(|(_, label)| label == wanted), "{wanted:?} is in no menu; the menus say: {said:?}");
    }
    for (place, label) in &said {
        assert_eq!(second_capital(label), None, "{place} says {label:?}: a menu is a sentence, with a capital for a name only");
    }
}

#[test]
fn no_literal_in_the_files_that_make_the_menus_is_a_title_cased_label() {
    // What the menus are made from that a run of the window cannot reach: the tables of the files that hold them.
    let files = ["src/workspace/sidebar.rs", "src/workspace/managers.rs", "src/workspace/move_pane.rs", "src/workspace/menus.rs", "src/workspace/bar_menu.rs", "src/workspace/pane_view.rs"];
    let mut read = 0;
    for (file, source) in ui_sources() {
        if !files.contains(&file.as_str()) {
            continue;
        }
        read += 1;
        for (ix, line) in without_test_items(&source).lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            let mut rest = line;
            while let Some(open) = rest.find('"') {
                let after = &rest[open + 1..];
                let mut end = None;
                let mut escaped = false;
                for (at, ch) in after.char_indices() {
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        end = Some(at);
                        break;
                    }
                }
                let Some(end) = end else { break };
                let literal = after[..end].replace("\\u{2026}", "\u{2026}").replace("\\u{2019}", "'");
                let words = literal.split_whitespace().count();
                if words >= 2 && literal.len() <= 40 && !literal.contains(['{', '}', '.', '?', ':']) && !literal.contains("\\u") {
                    assert_eq!(second_capital(&literal), None, "{file}:{} has the label {literal:?}", ix + 1);
                }
                rest = &after[end + 1..];
            }
        }
    }
    assert_eq!(read, files.len(), "every file of the menus was read");
}
