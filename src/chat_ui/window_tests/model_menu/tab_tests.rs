//! Tab in the menu of the model's chip (`build96_tabs_panes_keys_moves`, t9): it takes what Return takes, wherever the keyboard is in the
//! menu (on a row, in a list, in the field that searches a long list), and the menu is shut by it as by Return. Each walk is done twice,
//! once with Return and once with Tab, and the two must end the same way: what was said to the agent and whether the menu is gone.

use super::*;

/// What a choice that ends with `key` said to the agent, and whether the menu is gone after it. `how` walks the keys up to the choice.
fn ended_with(cx: &mut TestAppContext, key: &str, how: impl FnOnce(&mut TestAppContext, AnyWindowHandle, &Entity<Terminal>, &Entity<ChatView>)) -> (Vec<chat::Input>, bool) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    how(cx, handle, &terminal, &view);
    forget_told();
    press(cx, handle, key);
    let said = said_so();
    let gone = !seen(cx, handle).contains_key("chat-model-menu");
    (said, gone)
}

#[gpui_kit::test]
fn tab_in_the_list_of_a_row_chooses_the_row_that_is_lit_as_return_does_and_the_menu_is_shut(cx: &mut TestAppContext) {
    let items = with_all_three();
    let walk = |cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>| {
        step(cx, handle, |window, cx| {
            pane(window, cx, 860.0);
            tell(window, cx, terminal, view, "Claude", &items);
            press_chip(window, cx, &items);
        });
        // Down, Down: the model row. Right opens its list with the first row lit, and one Down is the second.
        press(cx, handle, "down");
        press(cx, handle, "down");
        press(cx, handle, "right");
        press(cx, handle, "down");
    };
    let by_return = ended_with(cx, "enter", walk);
    assert_eq!(by_return, (vec![chat::Input::Set { id: "model".into(), value: "sonnet".into() }], true), "what Return does is the measure");
    let by_tab = ended_with(cx, "tab", walk);
    assert_eq!(by_tab, by_return, "Tab chooses the same row and shuts the same menu");
}

#[gpui_kit::test]
fn tab_in_the_field_that_searches_a_long_list_chooses_the_first_row_that_is_left_as_return_does(cx: &mut TestAppContext) {
    let items = vec![thirty_models(), levels_of("medium")];
    let walk = |cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>| {
        step(cx, handle, |window, cx| {
            pane(window, cx, 860.0);
            tell(window, cx, terminal, view, "OpenCode", &items);
            press_chip(window, cx, &items);
        });
        click(cx, handle, "chat-model-row-model");
        step(cx, handle, |window, cx| window.input("flash", cx));
        // What is lit after the words is lit by a step that is deferred: let it be done before the key.
        cx.run_until_parked();
        let left = names_with(&seen(cx, handle), "chat-setting-model-");
        assert_eq!(left.len(), 3, "three models have the word: {left:?}");
    };
    let by_return = ended_with(cx, "enter", walk);
    assert_eq!(by_return.0.len(), 1, "Return chooses one model: {by_return:?}");
    assert!(matches!(&by_return.0[0], chat::Input::Set { id, value } if id == "model" && value.contains("flash")), "{by_return:?}");
    assert!(by_return.1, "the menu is gone after it");
    let by_tab = ended_with(cx, "tab", walk);
    assert_eq!(by_tab, by_return, "Tab chooses the same model and shuts the same menu");
}

#[gpui_kit::test]
fn tab_on_a_row_that_has_a_list_opens_the_list_as_return_does_and_on_none_it_does_nothing_and_says_nothing(cx: &mut TestAppContext) {
    let items = with_all_three();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        press_chip(window, cx, &items);
    });
    // With no row lit Tab does nothing: the menu stays as it was and the agent is told nothing.
    forget_told();
    press(cx, handle, "tab");
    let idle = seen(cx, handle);
    assert!(idle.contains_key("chat-model-menu") && !idle.contains_key("chat-model-side"), "{:?}", names_with(&idle, "chat-"));
    assert!(said_so().is_empty(), "{:?}", said_so());
    // On the row of Context it opens the two sizes, as the Return of the old test of the arrows does.
    press(cx, handle, "down");
    press(cx, handle, "tab");
    let open = seen(cx, handle);
    assert_eq!(names_with(&open, "chat-setting-context-").len(), 2, "Tab on Context opens its two sizes: {:?}", names_with(&open, "chat-"));
    assert!(said_so().is_empty(), "opening a list asks the agent for nothing: {:?}", said_so());
    shut(cx, handle);
    shut(cx, handle);
}

#[gpui_kit::test]
fn tab_on_the_block_of_the_levels_ends_the_menu_as_return_does(cx: &mut TestAppContext) {
    let items = with_all_three();
    let walk = |cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>| {
        step(cx, handle, |window, cx| {
            pane(window, cx, 860.0);
            tell(window, cx, terminal, view, "Claude", &items);
            press_chip(window, cx, &items);
        });
        // Context, Model, Mode and then the block under them.
        for _ in 0..4 {
            press(cx, handle, "down");
        }
    };
    let by_return = ended_with(cx, "enter", walk);
    let by_tab = ended_with(cx, "tab", walk);
    assert_eq!(by_tab, by_return, "the block ends the menu for Tab as it does for Return");
}
