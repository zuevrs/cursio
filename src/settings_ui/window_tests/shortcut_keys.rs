//! The keyboard on the Shortcuts page and on the rows of choices (P2-5 and P2-9 of the audit of 2026-10-19): every key box and its cross is
//! a stop of the Tab key, in the order they are drawn; Enter on a box begins recording and Esc stops it; and the arrows move the lit choice
//! of a row and its pick together, round at each end, on every row (the rule is `controls::walk`, by `keys::choice_key`).

use super::*;

/// A key as a person presses it, through the window's own dispatch: the bindings of the library first, then the listeners.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(gpui_kit::Keystroke::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// Who has the keyboard, as the window says it, and whether its ring is drawn.
fn keyboard_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, bool) {
    let said = said(cx, view);
    let line = said.lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).expect("the window says where the keyboard is");
    match line.strip_suffix(" (ring)") {
        Some(name) => (name.to_string(), true),
        None => (line.to_string(), false),
    }
}

/// Tab until the keyboard is on `name`, as far as `most` presses: whether it got there.
fn tab_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str, most: usize) -> bool {
    (0..most).any(|_| {
        press(cx, handle, "tab");
        keyboard_is(cx, view).0 == name
    })
}

/// Whether a control's name is a key box (`shortcut-3`) or the cross that turns its key off (`shortcut-off-3`).
fn is_key_stop(name: &str) -> bool {
    name.strip_prefix("shortcut-off-")
        .or_else(|| name.strip_prefix("shortcut-"))
        .is_some_and(|id| !id.is_empty() && id.chars().all(|ch| ch.is_ascii_digit()))
}

/// What the owner of the window writes after a pick, as a step of a walk (`the_arrows_move_the_lit_choice_and_the_pick…`).
fn set(write: impl Fn(&mut Config) + 'static) -> Box<dyn Fn(&mut Config)> {
    Box::new(write)
}

/// What the window's owner does with a pick (it writes it to the config and tells the window), done by hand: the pick is only heard here.
fn owner_sets(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, set: &dyn Fn(&mut Config)) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            set(&mut view.config);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn tab_reaches_every_key_box_and_every_cross_of_the_shortcuts_page_in_the_order_they_are_drawn(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.hotkey.enabled = true;
    config.region.enabled = true;
    config.voice.enabled = true;
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    let boxes = drawn(cx, handle);
    // What the page draws as a key box or a cross, from the top and from the left: the order a hand reads them in.
    let mut stops: Vec<(String, Spot)> = boxes.0.iter().filter(|(name, _)| is_key_stop(name)).map(|(name, spot)| (name.clone(), *spot)).collect();
    stops.sort_by(|a, b| (a.1.y.round(), a.1.x.round()).partial_cmp(&(b.1.y.round(), b.1.x.round())).expect("numbers"));
    let crosses = stops.iter().filter(|(name, _)| name.starts_with("shortcut-off-")).count();
    assert!(crosses >= 1 && stops.len() - crosses >= 4, "the page draws key boxes and crosses: {stops:?}");
    let drawn_order: Vec<String> = stops.iter().map(|(name, _)| name.clone()).collect();
    // Tab goes on from stop to stop; the key boxes and crosses are among them, each once, in that order.
    let mut walked: Vec<String> = Vec::new();
    for _ in 0..100 {
        press(cx, handle, "tab");
        let (name, ring) = keyboard_is(cx, &view);
        if is_key_stop(&name) {
            assert!(ring, "the ring is drawn on {name}");
            walked.push(name);
        }
        if walked.len() >= drawn_order.len() {
            break;
        }
    }
    assert_eq!(walked, drawn_order, "Tab reaches every key box and every cross, and in the order they are drawn");
}

#[gpui_kit::test]
fn enter_on_a_key_box_begins_recording_and_escape_stops_it_and_enter_on_a_cross_turns_its_key_off(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.hotkey.enabled = true;
    let (_guard, handle, view) = settings_window(cx, Page::Shortcuts, &config);
    drawn(cx, handle);
    let (picked, _listening) = listen(cx, &view);
    assert!(!said(cx, &view).contains("recording"), "nothing is recorded to begin with");
    assert!(tab_to(cx, handle, &view, "shortcut-0", 60), "the key box of the window's shortcut is a stop");
    press(cx, handle, "enter");
    assert!(said(cx, &view).contains("recording Window"), "Enter on the box begins recording its key: {}", said(cx, &view));
    press(cx, handle, "escape");
    assert!(!said(cx, &view).contains("recording"), "Esc stops it: {}", said(cx, &view));
    assert!(picked.borrow().is_empty(), "Esc leaves the key as it was: {:?}", picked.borrow());
    // Space does what Enter does, on the box as on a button.
    assert!(tab_to(cx, handle, &view, "shortcut-0", 60), "the box is a stop again");
    press(cx, handle, "space");
    assert!(said(cx, &view).contains("recording Window"), "Space on the box begins recording its key too");
    press(cx, handle, "escape");
    // Enter on the cross after the box turns that key off.
    assert!(tab_to(cx, handle, &view, "shortcut-off-0", 60), "the cross of the window's shortcut is a stop");
    press(cx, handle, "enter");
    assert_eq!(*picked.borrow(), [Pick::Shortcut(Shortcut::Window, None)], "Enter on the cross turns the key off");
}

#[gpui_kit::test]
fn the_arrows_move_the_lit_choice_and_the_pick_of_a_row_together_and_go_round_at_each_end(cx: &mut TestAppContext) {
    use config::{AgentIcons, RailShow, RailSide};
    let mut config = Config::default();
    config.rail.show = RailShow::Auto;
    config.rail.side = RailSide::Left;
    config.agent_icons = AgentIcons::Plain;
    // Each row: the page it is on, its name, and the walk: the key, what that key picks, and what the owner of the window then writes.
    type Step = (&'static str, Pick, Box<dyn Fn(&mut Config)>);
    let rows: Vec<(Page, &str, Vec<Step>)> = vec![
        (
            Page::Rail,
            "rail-show",
            vec![
                ("right", Pick::RailShow(RailShow::Always), set(|config| config.rail.show = RailShow::Always)),
                ("right", Pick::RailShow(RailShow::Never), set(|config| config.rail.show = RailShow::Never)),
                ("right", Pick::RailShow(RailShow::Auto), set(|config| config.rail.show = RailShow::Auto)),
                ("left", Pick::RailShow(RailShow::Never), set(|config| config.rail.show = RailShow::Never)),
                ("left", Pick::RailShow(RailShow::Always), set(|config| config.rail.show = RailShow::Always)),
            ],
        ),
        (
            Page::Rail,
            "rail-side",
            vec![
                ("right", Pick::RailSide(RailSide::Right), set(|config| config.rail.side = RailSide::Right)),
                ("right", Pick::RailSide(RailSide::Left), set(|config| config.rail.side = RailSide::Left)),
                ("left", Pick::RailSide(RailSide::Right), set(|config| config.rail.side = RailSide::Right)),
            ],
        ),
        (
            Page::Appearance,
            "agent-icons",
            vec![
                // build147: the row has a fourth choice, Tile, after Colour, so the walk goes round at Tile and not at Colour.
                ("right", Pick::AgentIcons(AgentIcons::Brand), set(|config| config.agent_icons = AgentIcons::Brand)),
                ("right", Pick::AgentIcons(AgentIcons::Colour), set(|config| config.agent_icons = AgentIcons::Colour)),
                ("right", Pick::AgentIcons(AgentIcons::Tile), set(|config| config.agent_icons = AgentIcons::Tile)),
                ("right", Pick::AgentIcons(AgentIcons::Plain), set(|config| config.agent_icons = AgentIcons::Plain)),
                ("left", Pick::AgentIcons(AgentIcons::Tile), set(|config| config.agent_icons = AgentIcons::Tile)),
                ("left", Pick::AgentIcons(AgentIcons::Colour), set(|config| config.agent_icons = AgentIcons::Colour)),
                ("left", Pick::AgentIcons(AgentIcons::Brand), set(|config| config.agent_icons = AgentIcons::Brand)),
                ("left", Pick::AgentIcons(AgentIcons::Plain), set(|config| config.agent_icons = AgentIcons::Plain)),
            ],
        ),
    ];
    let mut shown: Option<(Page, WindowGuard, AnyWindowHandle, Entity<SettingsView>)> = None;
    for (page, row, steps) in rows {
        // One window for each page; the guard of the last is let go before the next is asked for.
        if shown.as_ref().is_none_or(|(on, ..)| *on != page) {
            drop(shown.take());
            let (guard, handle, view) = settings_window(cx, page, &config);
            shown = Some((page, guard, handle, view));
        }
        let (_, _, handle, view) = shown.as_ref().expect("a window");
        let (handle, view) = (*handle, view.clone());
        drawn(cx, handle);
        let (picked, _listening) = listen(cx, &view);
        assert!(tab_to(cx, handle, &view, row, 80), "{row} is a stop");
        for (key, pick, owner) in &steps {
            press(cx, handle, key);
            assert_eq!(picked.borrow().last(), Some(pick), "{row}: {key} picks {pick:?}");
            assert_eq!(keyboard_is(cx, &view).0, row, "{row}: the arrows leave the keyboard on the row");
            // The lit choice is where the owner of the window put the setting: the next key goes on from there.
            owner_sets(cx, handle, &view, owner.as_ref());
        }
        assert_eq!(picked.borrow().len(), steps.len(), "{row}: one pick for each key: {:?}", picked.borrow());
    }
}

#[test]
fn every_row_of_choices_in_the_settings_is_a_stop_that_the_arrows_walk_by_the_one_rule() {
    use crate::words_test::{ui_sources, without_test_items};
    let mut bars = 0;
    for (file, source) in ui_sources() {
        if !(file == "src/settings_ui.rs" || file.starts_with("src/settings_ui/")) || file.contains("tests") {
            continue;
        }
        let source = without_test_items(&source);
        let (drawn_bars, ruled) = (source.matches(".segmented()").count(), source.matches("keys::choice_key(").count());
        bars += drawn_bars;
        assert!(ruled >= drawn_bars, "{file} draws {drawn_bars} row(s) of choices (`.segmented()`) and gives the arrows to {ruled} (`keys::choice_key`)");
    }
    assert!(bars >= 4, "the rows of choices of the settings were found: {bars}");
}
