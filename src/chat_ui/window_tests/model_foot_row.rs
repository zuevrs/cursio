//! The ONE fixed row of the first menu in a window (`model_menu::foot_row`): Fast mode, how freely the agent acts in words and the door to the settings, over the levels. The arrows walk its
//! buttons in the order that it is drawn in, Shift keeps the menu where a press on Fast mode was made, and a word typed in the search or a list too long for the menu leave the row whole and
//! where it stood. No agent runs: the settings are what the stand-ins say, and what the window told the agent is read from `said_so`.

use super::effort_card::without_motion;
use super::effort_card_frames::key;
use super::effort_menu_block::menu_as;
use super::menus_and_slash::{chip_of, close_menu, drawn_again, names_with, open_menu, slash_setting};
use super::model_agent_tabs::{opened, seen, settings, tell, three_ready, window_of};
use super::*;
use crate::testkit::chat_options::fixtures;

fn codex() -> Vec<chat::Setting> {
    fixtures::learned(&fixtures::codex_new())
}

fn set(id: &str, value: &str) -> chat::Input {
    chat::Input::Set { id: id.into(), value: value.into() }
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap()
}

/// The rows of the menu that are lit, as the names a script knows them by.
fn lit_rows(boxes: &Boxes) -> Vec<String> {
    names_with(boxes, "chat-model-row-").into_iter().filter(|name| name.ends_with("-lit")).collect()
}

fn at(boxes: &Boxes, name: &str) -> (f32, f32, f32, f32) {
    *boxes.get(name).unwrap_or_else(|| panic!("{name} is drawn: {:?}", names_with(boxes, "chat-")))
}

/// Whether `inner` stands inside `outer`, across and down, to half a point.
fn inside(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}

/// Whether two boxes share no point, to half a point.
fn apart(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 + a.2 <= b.0 + 0.5 || b.0 + b.2 <= a.0 + 0.5 || a.1 + a.3 <= b.1 + 0.5 || b.1 + b.3 <= a.1 + 0.5
}

/// The first menu of the chip over `items` in a window `width` wide, and what is drawn.
fn menu_at(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting], width: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(760.0)));
        window.bounds_changed(cx);
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(items, "model")), cx);
        window.render_frame(cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_arrows_walk_the_rows_then_the_buttons_of_the_fixed_row_in_the_order_they_are_drawn_and_then_the_block(cx: &mut TestAppContext) {
    let items = codex();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let boxes = menu_as(cx, handle, &terminal, &view, "Codex", &items);
        let (model, other, fast, access, block) = (
            at(&boxes, "chat-model-row-model"),
            at(&boxes, "chat-model-row-collaboration-mode"),
            at(&boxes, "chat-model-row-fast-mode"),
            at(&boxes, "chat-model-row-mode"),
            at(&boxes, "chat-effort-card"),
        );
        // Drawn from the top: the rows, then the one fixed row, then the block of the levels.
        assert!(model.1 < other.1 && other.1 < fast.1 && fast.1 <= access.1 + 0.5, "the rows, then Fast mode, then the access: {model:?} {other:?} {fast:?} {access:?}");
        assert!(fast.1 + fast.3 <= block.1 + 0.5 && access.1 + access.3 <= block.1 + 0.5, "and the block of the levels is under the row: {fast:?} {access:?} {block:?}");
        assert!(lit_rows(&boxes).is_empty(), "nothing is lit when the menu opens: {:?}", lit_rows(&boxes));
        let mut walked = Vec::new();
        for _ in 0..5 {
            key(cx, handle, "down");
            walked.push(lit_rows(&drawn(cx, handle)));
        }
        let rows = ["model", "collaboration-mode", "fast-mode", "mode"].map(|row| vec![format!("chat-model-row-{row}-lit")]);
        assert_eq!(walked[..4], rows, "Down walks the places in the order that they are drawn in: {walked:?}");
        assert!(walked[4].is_empty(), "and the block is the last place, which is no row: {walked:?}");
        key(cx, handle, "down");
        assert_eq!(lit_rows(&drawn(cx, handle)), ["chat-model-row-model-lit"], "and Down from the block comes round to the first row");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn a_press_on_fast_mode_with_shift_keeps_the_menu_and_one_without_it_shuts_it(cx: &mut TestAppContext) {
    let items = codex();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        menu_as(cx, handle, &terminal, &view, "Codex", &items);
        for _ in 0..3 {
            key(cx, handle, "down");
        }
        let lit = lit_rows(&drawn(cx, handle));
        assert_eq!(lit, ["chat-model-row-fast-mode-lit"], "the third place is Fast mode");
        cx.update_window(handle, |_, _, _| forget_told()).unwrap();
        // Shift and Return: the agent is asked, and the menu stays for what is chosen next.
        key(cx, handle, "shift-enter");
        let kept = drawn(cx, handle);
        assert_eq!(said_so(), [set("fast-mode", "true")], "Fast mode is asked of the agent");
        assert!(kept.contains_key("chat-model-menu") && kept.contains_key("chat-model-foot"), "with Shift the menu stays: {:?}", names_with(&kept, "chat-"));
        // Return alone: asked again (the agent has not answered here) and the menu is done.
        key(cx, handle, "enter");
        let shut = drawn(cx, handle);
        assert_eq!(said_so(), [set("fast-mode", "true"), set("fast-mode", "true")], "and again");
        assert!(!shut.contains_key("chat-model-menu"), "without Shift the menu is shut: {:?}", names_with(&shut, "chat-"));
    });
}

#[gpui_kit::test]
fn the_row_and_its_buttons_stand_inside_the_menu_and_none_over_another_at_every_width_of_a_pane(cx: &mut TestAppContext) {
    let items = codex();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for width in [860.0, 560.0, 420.0, 340.0] {
        let boxes = menu_at(cx, handle, &terminal, &view, "Codex", &items, width);
        let (menu, foot, fast, access) = (at(&boxes, "chat-model-menu"), at(&boxes, "chat-model-foot"), at(&boxes, "chat-model-row-fast-mode"), at(&boxes, "chat-model-row-mode"));
        assert!(inside(foot, menu), "{width}: the row is inside the menu: {foot:?} {menu:?}");
        assert!(inside(fast, foot) && inside(access, foot), "{width}: its buttons are inside it, whole: {fast:?} {access:?} {foot:?}");
        assert!(apart(fast, access), "{width}: and none is over another: {fast:?} {access:?}");
    }
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn the_row_stands_under_the_list_and_where_it_stood_while_a_word_narrows_the_models(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let boxes = opened(cx, handle, &terminal, &view);
    let (menu, list, foot) = (at(&boxes, "chat-model-menu"), at(&boxes, "chat-model-inline-list"), at(&boxes, "chat-model-foot"));
    assert!(list.1 + list.3 <= foot.1 + 0.5 && inside(foot, menu), "the row is under the list of the models and inside the menu: {list:?} {foot:?} {menu:?}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_text("son", window, cx))).unwrap();
    let typed = seen(cx, handle);
    assert_eq!(names_with(&typed, "chat-setting-model-").len(), 1, "the word narrowed the models to one: {:?}", names_with(&typed, "chat-"));
    let after = at(&typed, "chat-model-foot");
    assert!((after.1 - foot.1).abs() <= 0.5 && (after.3 - foot.3).abs() <= 0.5, "the row is in its place and as tall as it was: {foot:?} {after:?}");
    assert!(typed.contains_key("chat-model-search"), "and the search is still there: {:?}", names_with(&typed, "chat-"));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}

#[gpui_kit::test]
fn with_sixty_models_the_menu_ends_inside_the_window_with_its_row_and_its_levels_whole(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view, _clock) = window_of(cx);
    tell(cx, &view, three_ready);
    let models: Vec<(String, String)> = (0..60).map(|place| (format!("m{place}"), format!("Model {place}"))).collect();
    let choices: Vec<(&str, &str)> = models.iter().map(|(value, name)| (value.as_str(), name.as_str())).collect();
    let mut items = vec![slash_setting("model", "Model", "model", "m3", &choices)];
    items.extend(settings().into_iter().filter(|setting| setting.id != "model"));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(860.0), px(760.0)));
            window.bounds_changed(cx);
            open_menu(window, cx, &terminal, &view, "Claude Code", &items, chip_of(&items, "model"))
        })
        .unwrap();
    let (menu, list, foot) = (at(&boxes, "chat-model-menu"), at(&boxes, "chat-model-inline-list"), at(&boxes, "chat-model-foot"));
    assert!(inside(menu, (0.0, 0.0, 860.0, 760.0)), "the menu is inside the window: {menu:?}");
    assert!(inside(foot, menu) && list.1 + list.3 <= foot.1 + 0.5, "the row is whole in the menu and under the list: {list:?} {foot:?} {menu:?}");
    assert!(boxes.contains_key("chat-model-row-mode"), "with the access in it: {:?}", names_with(&boxes, "chat-"));
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
}
