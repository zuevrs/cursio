//! Where Fast mode is chosen (`fix14_fast_mode_home`): a button of the first menu of the model's chip, the first of its ONE fixed row over the levels with the access and the door to the
//! settings (`model_menu::foot_row`), and no longer one of the rows behind the three dots or a line of the list of models. No agent runs: the settings are what `learn_settings` made of the real payloads of Codex 2.2.2, Cursor Agent and Claude Code, and what the window said to the agent is
//! read from `said_so`.

use super::*;
use crate::testkit::chat_options::fixtures;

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

/// What the first menu of the model's chip draws (`build16_form_calm`: what the three dots held of an agent's settings is below its second
/// hairline now): a menu that is open is shut first, and the list of models is not opened.
fn the_first_menu(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        close_menu(window, cx);
        click_on(window, cx, "chat-setting-model");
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
    // The bar: the model, and nothing else of what the agent is set to (the mode is a row of the model's menu, the owner's A1399): the three dots, which held the Collaboration mode
    // that is as it is by default, have nothing left to hold. Fast mode is off, so it is not in the bar either.
    let bar = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &items)).unwrap();
    assert!(bar.contains_key("chat-setting-model") && !bar.contains_key("chat-setting-mode"), "the model is in the bar and the mode is not: {:?}", names_with(&bar, "chat-"));
    for name in ["chat-more", "chat-setting-fast-mode"] {
        assert!(!bar.contains_key(name), "{name} is not in the bar at rest: {:?}", names_with(&bar, "chat-"));
    }

    // The first menu of the model keeps the rest below its second hairline: the Collaboration mode, its two values and what it is for, once, and the fixed row with Fast mode and the access.
    // MENDED to the new fact: Fast mode is a button of the fixed row of the first menu, no row of the list of models and no row of the rows under the hairline.
    let first = the_first_menu(cx, handle);
    assert!(first.contains_key("chat-model-row-collaboration-mode") && first.contains_key("chat-model-row-mode"), "the rows of the settings: {:?}", names_with(&first, "chat-"));
    assert!(first.contains_key("chat-model-foot") && first.contains_key("chat-model-row-fast-mode"), "Fast mode is a button of the fixed row: {:?}", names_with(&first, "chat-"));
    let dots = cx
        .update_window(handle, |_, window, cx| {
            click_on(window, cx, "chat-model-row-collaboration-mode");
            drawn_again(window, cx)
        })
        .unwrap();
    for row in ["chat-setting-collaboration_mode-default", "chat-setting-collaboration_mode-plan", "chat-menu-collaboration_mode-note"] {
        assert!(dots.contains_key(row), "{row} is in the list of the row: {:?}", names_with(&dots, "chat-"));
    }
    assert!(
        names_with(&dots, "chat-setting-collaboration_mode-").iter().all(|name| !name.contains("fast")),
        "Fast mode is no row of this list: {:?}",
        names_with(&dots, "chat-")
    );

    // The first menu of the model has Model and, under it, the block of Codex's four levels (MENDED for `build43_effort_in_menu`: it had a row Effort
    // over Model); Fast mode is ONE button of the fixed row over the block (MENDED to the new fact: it was a row at the top of the list of models, with what it is
    // for under its name), a switch with no On and no Off, and the list of models is the models.
    let open = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, "model"));
    let name = |at: &str| *open.get(at).unwrap_or_else(|| panic!("{at} is in the menu of the model: {:?}", names_with(&open, "chat-")));
    let (effort, model_row) = (name("chat-effort-card"), name("chat-model-row-model"));
    assert!(!open.contains_key("chat-model-row-effort"), "the levels are no row: {:?}", names_with(&open, "chat-"));
    assert!(model_row.1 + model_row.3 <= effort.1, "the block of the levels is under the row Model: {effort:?} {model_row:?}");
    let (fast, title) = (name("chat-setting-fast-mode-switch"), name("chat-menu-fast-mode-switch-title"));
    assert!(fast.1 <= title.1 && title.1 + title.3 <= fast.1 + fast.3 + 0.5, "its name is inside its button: {title:?} {fast:?}");
    assert!(
        !open.contains_key("chat-setting-fast-mode-true") && !open.contains_key("chat-setting-fast-mode-false"),
        "a switch is one row: there is no On and no Off: {:?}",
        names_with(&open, "chat-")
    );
    // DELETED (a pin of words): what Fast mode is for, said once under its name; the button has its name and its switch, and the adapter's words are not drawn.
    let models = names_with(&open, "chat-setting-model-");
    assert_eq!(models.len(), 2, "the two models are the rows of the list, and nothing else is: {:?}", names_with(&open, "chat-"));
    assert!(model_row.1 + model_row.3 <= fast.1 && fast.1 + fast.3 <= effort.1, "Fast mode is under the row Model and over the block of the levels: {model_row:?} {fast:?} {effort:?}");
    // MENDED for `build43_effort_in_menu`: Codex's levels are named by its own setting (`reasoning_effort`) and are the stops of the block, not rows of this list.
    let stops = names_with(&open, "chat-setting-reasoning_effort-");
    assert!(
        names_with(&open, "chat-level-").is_empty() && !stops.is_empty() && stops.iter().all(|stop| super::effort_menu_block::within(open[stop], effort)),
        "the levels are the stops of the block, not rows of the list of models: {:?}",
        names_with(&open, "chat-")
    );
    assert!(!open.contains_key("chat-setting-collaboration_mode-default"), "the Collaboration mode is not a row of the model's menu: {:?}", names_with(&open, "chat-"));

    // A press on the row asks the agent for the other value of the option, and shuts the menu.
    assert_eq!(press_fast(cx, handle, "chat-setting-fast-mode-switch"), [set("fast-mode", "true")], "the row sends the other value of the switch");
    let after = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    assert!(!after.contains_key("chat-setting-fast-mode-switch"), "the menu is shut by it: {:?}", names_with(&after, "chat-"));

    // Fast mode turned on: the bar has a short chip for it with its marker, as it had, the button in the menu of the model is the way to turn it
    // off, and the first menu has it in its fixed row as before.
    let mut on = items.clone();
    on.iter_mut().find(|setting| setting.id == "fast-mode").unwrap().current = "true".into();
    let lit = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &on)).unwrap();
    assert!(lit.contains_key("chat-setting-fast-mode") && lit.contains_key("chat-opt-fast-mode-mark"), "Fast mode is on: {:?}", names_with(&lit, "chat-"));
    let (fast_chip, model_chip) = (lit["chat-setting-fast-mode"], lit["chat-setting-model"]);
    // Mended to the new fact (the owner's A1395: the line under the card is gone): Fast mode is a chip of the card's bar, as high as its chips, in the line of the model's chip and before it.
    assert!((fast_chip.3 - slots::HEIGHT).abs() <= 0.5 && ((fast_chip.1 + fast_chip.3 / 2.0) - (model_chip.1 + model_chip.3 / 2.0)).abs() <= 1.0, "it is a chip of the card's bar: as high as its chips, in the line of the model's: {fast_chip:?} {model_chip:?}");
    assert!(fast_chip.0 + fast_chip.2 <= model_chip.0 + 0.5 && fast_chip.2 < 100.0, "before the model's chip, a short word and not `Fast mode: On`: {fast_chip:?} {model_chip:?}");
    let first = the_first_menu(cx, handle);
    assert!(
        first.contains_key("chat-setting-fast-mode-switch") && first.contains_key("chat-menu-fast-mode-switch-track") && !lit.contains_key("chat-more"),
        "the first menu has the button of Fast mode when it is on as well as when it is off, and the bar has no three dots: {:?}",
        names_with(&first, "chat-")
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
    // Cursor begins in its own mode (`Agent`): it leaves no mark on the chip of the model, and the bar has no chip of the mode.
    let bar = cx.update_window(handle, |_, window, cx| agent_says(window, cx, &terminal, &view, who, &items)).unwrap();
    assert!(bar.contains_key("chat-setting-model") && !bar.contains_key("chat-setting-mode") && !bar.contains_key("chat-opt-mode-mark"), "{:?}", names_with(&bar, "chat-"));
    assert!(!bar.contains_key("chat-more"), "nothing is left for the three dots: {:?}", names_with(&bar, "chat-"));
    assert!(!bar.contains_key("chat-setting-fast_mode"), "Fast Mode is off: not in the bar: {:?}", names_with(&bar, "chat-"));

    // Its menu of the model: Thinking is the two rows of Effort there (two levels, one of them off), and Fast Mode is a button of the fixed row under the rows, a switch as well, with
    // no words under its name: Cursor says none, and none is made up.
    let open = menu_boxes(cx, handle, &terminal, &view, who, &items, chip_of(&items, "model"));
    assert!(open.contains_key("chat-model-row-effort") && !open.contains_key("chat-setting-thinking-switch"), "Thinking is a row of the menu, not a switch in it: {:?}", names_with(&open, "chat-"));
    let fast = open.get("chat-setting-fast_mode-switch").copied().unwrap_or_else(|| panic!("a row for Fast Mode: {:?}", names_with(&open, "chat-")));
    let model_row = open.get("chat-model-row-model").copied().unwrap_or_else(|| panic!("the row Model: {:?}", names_with(&open, "chat-")));
    assert!(!names_with(&open, "chat-setting-model-").is_empty(), "the models are rows of the list: {:?}", names_with(&open, "chat-"));
    assert!(model_row.1 + model_row.3 <= fast.1, "Fast Mode is under the row Model, in the fixed row, and no row of the list of models: {fast:?} {model_row:?}");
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
