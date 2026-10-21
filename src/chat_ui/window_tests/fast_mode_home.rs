//! Where Fast mode is chosen (`fix14_fast_mode_home`): one row of the menu of the model's chip, under how much the model thinks, and no
//! longer one of the rows behind the three dots. The owner's words: "Fast mode into the model's menu, not under the more dots". No agent
//! runs: the settings are what `learn_settings` made of the real payloads of Codex 2.2.2, Cursor Agent and Claude Code, and what the
//! window said to the agent is read from `said_so`.

use super::*;
use crate::chat_options::fixtures;

/// Codex 2.2.2: a Fast mode that is a boolean with the one note the adapter gives it, and a Collaboration mode that has no chip while it
/// is on Default and so stays behind the three dots.
fn codex() -> (&'static str, Vec<chat::Setting>) {
    ("Codex", fixtures::learned(&fixtures::codex_new()))
}

/// Cursor Agent: a boolean Fast Mode that says nothing of what it is for, a boolean Thinking, and no other option besides its mode.
fn cursor() -> (&'static str, Vec<chat::Setting>) {
    ("Cursor", fixtures::learned(&fixtures::cursor_boolean()))
}

/// Claude Code: no Fast mode, and no option besides its mode.
fn claude() -> (&'static str, Vec<chat::Setting>) {
    ("Claude", fixtures::learned(&fixtures::claude_code()))
}

/// What the window draws at 860 points once the agent has said who it is and what its settings are (the menu that is open is shut first).
fn agent_says(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) -> Boxes {
    close_menu(window, cx);
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.resize(gpui_kit::size(px(860.0), px(760.0)));
    window.bounds_changed(cx);
    drawn_again(window, cx)
}

/// What the three dots list when they are pressed: the menu of the model, if it is open, is shut first.
fn the_dots(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        close_menu(window, cx);
        click_on(window, cx, "chat-more");
        drawn_again(window, cx)
    })
    .unwrap()
}

/// A press on the row of Fast mode in the open menu, and what the window said to the agent because of it.
fn press_fast(cx: &mut TestAppContext, handle: AnyWindowHandle, row: &str) -> Vec<chat::Input> {
    cx.update_window(handle, |_, window, cx| {
        forget_told();
        click_on(window, cx, row);
        window.render_frame(cx);
        said_so()
    })
    .unwrap()
}

fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

#[gpui_kit::test]
fn codex_has_fast_mode_in_the_menu_of_the_model_under_how_much_it_thinks_and_not_behind_the_three_dots(cx: &mut TestAppContext) {
    let (who, items) = codex();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // The bar: the model and the mode, and the three dots, for the Collaboration mode that is as it is by default. Fast mode is off, so it
    // is not in the bar either.
    let bar = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &items)).unwrap();
    for name in ["chat-setting-model", "chat-setting-mode", "chat-more"] {
        assert!(bar.contains_key(name), "{name} is in the bar: {:?}", names_with(&bar, "chat-"));
    }
    assert!(!bar.contains_key("chat-setting-fast-mode"), "Fast mode is off: nothing of it in the bar: {:?}", names_with(&bar, "chat-"));

    // The three dots keep the rest: the Collaboration mode, its two values and what it is for, once. Nothing of Fast mode is behind them.
    let dots = the_dots(cx, handle);
    for row in ["chat-setting-collaboration_mode-default", "chat-setting-collaboration_mode-plan", "chat-menu-collaboration_mode-note"] {
        assert!(dots.contains_key(row), "{row} is behind the three dots: {:?}", names_with(&dots, "chat-"));
    }
    assert!(
        names_with(&dots, "chat-setting-fast").is_empty() && names_with(&dots, "chat-menu-fast").is_empty(),
        "Fast mode is no row of the three dots: {:?}",
        names_with(&dots, "chat-")
    );

    // The menu of the model: its models, then how much it thinks (Codex's four levels are a track), and under the track ONE row for Fast
    // mode, a switch with no On and no Off, and what it is for in the adapter's own words, said once.
    let open = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, "model"));
    let name = |at: &str| *open.get(at).unwrap_or_else(|| panic!("{at} is in the menu of the model: {:?}", names_with(&open, "chat-")));
    let (track, fast, title, note) = (name("chat-level-track"), name("chat-setting-fast-mode-switch"), name("chat-menu-fast-mode-switch-title"), name("chat-menu-fast-mode-switch-note"));
    assert!(track.1 + track.3 <= fast.1, "Fast mode is under the track of how much it thinks: {track:?} {fast:?}");
    assert!(fast.1 <= title.1 && title.1 + title.3 <= note.1 && note.1 + note.3 <= fast.1 + fast.3 + 0.5, "its name, then what it is for, inside its row: {title:?} {note:?} {fast:?}");
    assert!(
        !open.contains_key("chat-setting-fast-mode-true") && !open.contains_key("chat-setting-fast-mode-false"),
        "a switch is one row: there is no On and no Off: {:?}",
        names_with(&open, "chat-")
    );
    assert_eq!(names_with(&open, "chat-menu-fast-mode-switch-note"), ["chat-menu-fast-mode-switch-note"], "what Fast mode is for is said once");
    let models = names_with(&open, "chat-setting-model-");
    assert_eq!(models.len(), 2, "the two models are the first rows, as they were: {:?}", names_with(&open, "chat-"));
    assert!(open[&models[1]].1 + open[&models[1]].3 <= track.1, "and the track is under them: {:?}", names_with(&open, "chat-"));
    assert!(!open.contains_key("chat-setting-collaboration_mode-default"), "the Collaboration mode is not a row of the model's menu: {:?}", names_with(&open, "chat-"));

    // A press on the row asks the agent for the other value of the option, and shuts the menu.
    assert_eq!(press_fast(cx, handle, "chat-setting-fast-mode-switch"), [set("fast-mode", "true")], "the row sends the other value of the switch");
    let after = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!after.contains_key("chat-setting-fast-mode-switch"), "the menu is shut by it: {:?}", names_with(&after, "chat-"));

    // Fast mode turned on: the bar has a short chip for it with its marker, as it had, the row in the menu of the model is the way to turn it
    // off, and the three dots still have nothing of it.
    let mut on = items.clone();
    on.iter_mut().find(|setting| setting.id == "fast-mode").unwrap().current = "true".into();
    let lit = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &on)).unwrap();
    assert!(lit.contains_key("chat-setting-fast-mode") && lit.contains_key("chat-opt-fast-mode-mark"), "Fast mode is on: {:?}", names_with(&lit, "chat-"));
    let (fast_chip, mode) = (lit["chat-setting-fast-mode"], lit["chat-setting-mode"]);
    assert_eq!((fast_chip.3, fast_chip.1), (mode.3, mode.1), "it is a chip like the mode: as high, on the same row");
    assert!(fast_chip.0 > mode.0 + mode.2 && fast_chip.2 < 100.0, "after the mode, a short word and not `Fast mode: On`: {fast_chip:?} {mode:?}");
    let dots = the_dots(cx, handle);
    assert!(
        !dots.contains_key("chat-setting-fast-mode-switch") && names_with(&dots, "chat-menu-fast").is_empty(),
        "the three dots have no row of Fast mode when it is on either (its chip is in the bar behind them): {:?}",
        names_with(&dots, "chat-")
    );
    menu_boxes(cx, handle, &terminal, &view, who, &on, chip_of(&on, "model"));
    assert_eq!(press_fast(cx, handle, "chat-setting-fast-mode-switch"), [set("fast-mode", "false")], "on, the row sends the other value: off");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn cursor_has_fast_mode_under_its_thinking_switch_and_no_three_dots_for_nothing(cx: &mut TestAppContext) {
    let (who, items) = cursor();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    // Fast Mode was the only option of Cursor that the three dots had: with it gone from them there is nothing behind them, and they are
    // not drawn (the overflow stands only where something is behind it).
    let bar = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &items)).unwrap();
    assert!(bar.contains_key("chat-setting-model") && bar.contains_key("chat-setting-mode"), "{:?}", names_with(&bar, "chat-"));
    assert!(!bar.contains_key("chat-more"), "nothing is left for the three dots: {:?}", names_with(&bar, "chat-"));
    assert!(!bar.contains_key("chat-setting-fast_mode"), "Fast Mode is off: not in the bar: {:?}", names_with(&bar, "chat-"));

    // Its menu of the model: Thinking is a switch there (two levels, one of them off), and Fast Mode is the next row, a switch as well, with
    // no words under its name: Cursor says none, and none is made up.
    let open = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, "model"));
    let (thinking, fast) = (open.get("chat-setting-thinking-switch").copied(), open.get("chat-setting-fast_mode-switch").copied());
    let (thinking, fast) = (thinking.unwrap_or_else(|| panic!("a row for Thinking: {:?}", names_with(&open, "chat-"))), fast.unwrap_or_else(|| panic!("a row for Fast Mode: {:?}", names_with(&open, "chat-"))));
    assert!(thinking.1 + thinking.3 <= fast.1, "Fast Mode is under Thinking: {thinking:?} {fast:?}");
    assert!(open.contains_key("chat-menu-fast_mode-switch-title"), "the row says its name: {:?}", names_with(&open, "chat-"));
    assert!(!open.contains_key("chat-menu-fast_mode-switch-note"), "and nothing under it: {:?}", names_with(&open, "chat-"));
    assert_eq!(press_fast(cx, handle, "chat-setting-fast_mode-switch"), [set("fast_mode", "true")], "the row sends the other value of the switch");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn an_agent_with_no_fast_mode_has_nothing_of_it_in_the_menu_of_the_model_or_behind_the_three_dots(cx: &mut TestAppContext) {
    let (who, items) = claude();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let bar = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &items)).unwrap();
    assert!(!bar.contains_key("chat-more"), "Claude has no option for the three dots to hold: {:?}", names_with(&bar, "chat-"));
    let open = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, "model"));
    assert!(!names_with(&open, "chat-setting-model-").is_empty(), "the menu of the model is open: {:?}", names_with(&open, "chat-"));
    assert!(
        names_with(&open, "chat-setting-fast").is_empty() && names_with(&open, "chat-menu-fast").is_empty() && names_with(&bar, "chat-setting-fast").is_empty(),
        "nothing of Fast mode anywhere: {:?}",
        names_with(&open, "chat-")
    );
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

/// The two places that know what Fast mode is (`chat_options::is_fast_mode`, which the menu of the model is made by, and `chat_offer::fast_switch`,
/// which the command `/fast` takes its option from) say the same of every option: the first is in a module that is built without a window and the
/// second is not, so they cannot be one function, and this keeps them together.
#[test]
fn the_option_that_the_menu_of_the_model_holds_is_the_one_that_the_command_fast_takes_and_no_other() {
    let base = fixtures::learned(&fixtures::codex_new()).into_iter().find(|setting| setting.id == "fast-mode").expect("Codex has Fast mode");
    let said = [
        ("fast-mode", "Fast mode"),
        ("fast_mode", "Fast Mode"),
        ("fast", "Fast mode"),
        ("speed", "Fast"),
        ("tier", "FAST MODE"),
        ("FAST", "Speed"),
        ("service_tier", "Service tier"),
        ("fast_forward", "Fast forward"),
        ("fastmode", "Fastmode"),
        ("sandbox", "Sandbox"),
    ];
    for (id, name) in said {
        let setting = chat::Setting { id: id.into(), name: name.into(), ..base.clone() };
        let footer = crate::chat_options::footer("Codex", std::slice::from_ref(&setting));
        let held = footer.model.as_ref().and_then(|model| model.fast.as_ref()).map(|fast| fast.id.clone());
        let taken = crate::chat_offer::fast_switch(&footer).map(|switch| switch.id);
        assert_eq!(held, taken, "{id} / {name}: the menu of the model holds the option that /fast takes, and no other");
        assert_eq!(held.is_some(), crate::chat_options::is_fast_mode(id) || crate::chat_options::is_fast_mode(name), "{id} / {name}");
    }
}
