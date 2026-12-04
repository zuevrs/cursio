//! The star on a row of the list of models (`t2`, `build138_thread_send_models`): a press on it stars the model and does not pick it, a press on the rest of the row
//! still picks it, a starred row stands first in its group where the list is made, and an agent that is no card has no star. No agent runs: what the window tells it
//! is read from `said_so`, and what the Thread tells the window from the event it emits.

use super::*;
use crate::testkit::chat_options::fixtures;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;

/// An agent that says it has three models of one company and none of another's.
fn three_models() -> Vec<chat::Setting> {
    fixtures::learned(&json!({
        "sessionId": "stars-s1",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opus", "options": [
                {"value": "opus", "name": "Opus 4.5"}, {"value": "sonnet", "name": "Sonnet 4.5"}, {"value": "haiku", "name": "Haiku 4.5"}
            ]},
        ]
    }))
}

/// Tells the Thread which agent it has and what the agent says of its settings, and draws it.
fn tell(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting]) {
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
}

fn step<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, what: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    cx.update_window(handle, |_, window, cx| what(window, cx)).unwrap()
}

fn seen(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    step(cx, handle, drawn_again)
}

/// The boxes after the clocks have run a moment: a list that opens or changes settles by the wall clock, and a loaded machine read its rows a point from where a
/// quiet one reads them (the lane's run f801 read 295 for the row of Sonnet before the press on its star and 294 after it, and the same tree passed in f799).
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    seen(cx, handle);
    let moment = std::time::Duration::from_millis(600);
    cx.executor().advance_clock(moment);
    crate::widgets::advance_clock(moment);
    cx.run_until_parked();
    seen(cx, handle)
}

fn click(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    step(cx, handle, |window, cx| click_on(window, cx, name));
}

/// A pane that is `width` wide, tall enough for a menu.
fn pane(window: &mut Window, cx: &mut App, width: f32) {
    window.resize(gpui_kit::size(px(width), px(760.0)));
    window.bounds_changed(cx);
    window.render_frame(cx);
}

/// The list of models, open: the chip pressed (an agent with one row has the list at once, and the first menu has its row of models pressed).
fn open_list(cx: &mut TestAppContext, handle: AnyWindowHandle, items: &[chat::Setting]) -> Boxes {
    step(cx, handle, |window, cx| {
        window.click(("setting", chip_of(items, "model")), cx);
        drawn_again(window, cx)
    });
    if !seen(cx, handle).contains_key("chat-setting-model-opus") {
        click(cx, handle, "chat-model-row-model");
    }
    settled(cx, handle)
}

/// What a Thread told the window about stars, in the order it was told: the agent's key and the values that it now has starred.
type Told = Rc<RefCell<Vec<(String, Vec<String>)>>>;

/// Listens to the Thread for what it tells the window about stars.
fn listen(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Told {
    let told = Rc::new(RefCell::new(Vec::new()));
    let hearing = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::ModelStars { agent, values } = event {
                hearing.borrow_mut().push((agent.to_string(), values.clone()));
            }
        })
        .detach()
    });
    told
}

fn y_of(boxes: &Boxes, name: &str) -> f32 {
    boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", names_with(boxes, "chat-"))).1
}

#[gpui_kit::test]
fn every_row_of_a_known_agents_list_has_a_star_and_the_press_stars_without_choosing_the_model(cx: &mut TestAppContext) {
    let items = three_models();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let told = listen(cx, &view);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
    });
    let open = open_list(cx, handle, &items);
    for value in ["opus", "sonnet", "haiku"] {
        assert!(open.contains_key(&format!("chat-model-star-{value}")), "{value} has its star: {:?}", names_with(&open, "chat-model-star"));
    }
    assert!(names_with(&open, "chat-model-star-on-").is_empty(), "none is starred yet");
    let row = open["chat-setting-model-sonnet"];
    let star = open["chat-model-star-sonnet"];
    assert!(star.0 >= row.0 + row.2 - star.2 - 12.0 && star.0 + star.2 <= row.0 + row.2 + 12.0, "the star is at the right end of its row: {star:?} {row:?}");
    assert!((star.1 + star.3 / 2.0 - (row.1 + row.3 / 2.0)).abs() <= 2.0, "and level with the name: {star:?} {row:?}");

    forget_told();
    click(cx, handle, "chat-model-star-sonnet");
    assert!(said_so().is_empty(), "the press on a star does not choose the model: {:?}", said_so());
    assert_eq!(*told.borrow(), [("claude".to_string(), vec!["sonnet".to_string()])], "the window is told what is starred now, under the agent's key");
    let after = settled(cx, handle);
    assert!(after.contains_key("chat-model-star-on-sonnet"), "the star is filled at once: {:?}", names_with(&after, "chat-model-star"));
    assert!(after.contains_key("chat-setting-model-opus"), "the list stays open after a star is pressed: {:?}", names_with(&after, "chat-"));
    assert_eq!(after["chat-setting-model-sonnet"].1, open["chat-setting-model-sonnet"].1, "the row did not move for it");
    assert_eq!(names_with(&after, "chat-setting-model-"), names_with(&open, "chat-setting-model-"), "no row went away");

    click(cx, handle, "chat-model-star-haiku");
    assert_eq!(told.borrow().len(), 2);
    assert_eq!(told.borrow()[1], ("claude".to_string(), vec!["sonnet".to_string(), "haiku".to_string()]), "the second star is last in the order of the stars");
    click(cx, handle, "chat-model-star-sonnet");
    assert_eq!(told.borrow()[2], ("claude".to_string(), vec!["haiku".to_string()]), "a second press on a star takes it off, and the other stays");
    assert!(!seen(cx, handle).contains_key("chat-model-star-on-sonnet"));
    assert!(said_so().is_empty(), "no press on a star chose anything: {:?}", said_so());

    // The rest of the row still picks the model, as it always did.
    click(cx, handle, "chat-setting-model-opus");
    assert_eq!(said_so(), [chat::Input::Set { id: "model".into(), value: "opus".into() }]);
}

#[gpui_kit::test]
fn a_starred_model_stands_first_where_the_list_is_made_and_the_list_does_not_move_while_it_is_open(cx: &mut TestAppContext) {
    let items = three_models();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
    });
    let plain = open_list(cx, handle, &items);
    assert!(y_of(&plain, "chat-setting-model-opus") < y_of(&plain, "chat-setting-model-sonnet"), "the agent's own order, with no star");
    assert!(y_of(&plain, "chat-setting-model-sonnet") < y_of(&plain, "chat-setting-model-haiku"));
    click(cx, handle, "chat-model-star-haiku");
    let pressed = seen(cx, handle);
    assert!(y_of(&pressed, "chat-setting-model-opus") < y_of(&pressed, "chat-setting-model-haiku"), "the list does not move under the pointer that pressed a star");
    step(cx, handle, close_menu);
    step(cx, handle, close_menu);

    // The next time the list is made, the starred model is first. The same Thread says it from what it holds; another Thread is told by the window.
    let again = open_list(cx, handle, &items);
    assert!(again.contains_key("chat-model-star-on-haiku"), "it is still starred: {:?}", names_with(&again, "chat-model-star"));
    assert!(y_of(&again, "chat-setting-model-haiku") < y_of(&again, "chat-setting-model-opus"), "the starred model stands first now: {:?}", names_with(&again, "chat-setting-model-"));
    assert!(y_of(&again, "chat-setting-model-opus") < y_of(&again, "chat-setting-model-sonnet"), "the rest keep the agent's order");
}

#[gpui_kit::test]
fn the_window_tells_a_thread_what_the_config_says_and_a_star_taken_off_elsewhere_is_off_here(cx: &mut TestAppContext) {
    let items = three_models();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Claude", &items);
        let mut said = std::collections::BTreeMap::new();
        said.insert("claude".to_string(), vec!["sonnet".to_string()]);
        said.insert("codex".to_string(), vec!["gpt-5".to_string()]);
        view.update(cx, |view, _| view.set_model_stars(&said));
    });
    let open = open_list(cx, handle, &items);
    assert!(open.contains_key("chat-model-star-on-sonnet"), "what the window says is starred: {:?}", names_with(&open, "chat-model-star"));
    assert!(y_of(&open, "chat-setting-model-sonnet") < y_of(&open, "chat-setting-model-opus"), "and first");
    assert!(!open.contains_key("chat-model-star-on-gpt-5"), "another agent's stars are not this agent's");
    step(cx, handle, close_menu);
    step(cx, handle, close_menu);
    step(cx, handle, |_, cx| view.update(cx, |view, _| view.set_model_stars(&Default::default())));
    let after = open_list(cx, handle, &items);
    assert!(names_with(&after, "chat-model-star-on-").is_empty(), "the file says none now: {:?}", names_with(&after, "chat-model-star"));
}

#[gpui_kit::test]
fn an_agent_that_is_no_card_has_no_star_and_a_row_that_is_not_a_model_has_none(cx: &mut TestAppContext) {
    let items = three_models();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    step(cx, handle, |window, cx| {
        pane(window, cx, 860.0);
        tell(window, cx, &terminal, &view, "Some agent of my own", &items);
    });
    let open = open_list(cx, handle, &items);
    assert!(open.contains_key("chat-setting-model-opus"), "its models are listed: {:?}", names_with(&open, "chat-"));
    assert!(names_with(&open, "chat-model-star").is_empty(), "no key to keep stars under, so none is drawn: {:?}", names_with(&open, "chat-model-star"));
}

#[gpui_kit::test]
fn only_the_models_have_stars_and_a_narrow_pane_still_holds_the_menu_with_them(cx: &mut TestAppContext) {
    let items = fixtures::learned(&fixtures::claude_code());
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    for width in [300.0f32, 410.0] {
        let window_box = (0.0, 0.0, width, 760.0);
        step(cx, handle, close_menu);
        step(cx, handle, close_menu);
        let first = step(cx, handle, |window, cx| {
            pane(window, cx, width);
            tell(window, cx, &terminal, &view, "Claude", &items);
            window.click(("setting", chip_of(&items, "model")), cx);
            drawn_again(window, cx)
        });
        let menu = first["chat-model-menu"];
        assert!(within(menu, window_box), "{width}: the first menu is inside the pane: {menu:?}");
        assert!(names_with(&first, "chat-model-star").is_empty(), "{width}: the first menu has no star: it is no list of models: {:?}", names_with(&first, "chat-model-star"));
        click(cx, handle, "chat-model-row-model");
        let open = seen(cx, handle);
        let list = open["chat-model-side"];
        assert!(within(list, window_box), "{width}: so is the list with its stars: {list:?}");
        let models = names_with(&open, "chat-setting-model-");
        let stars = names_with(&open, "chat-model-star-");
        assert_eq!(stars.len(), models.len(), "{width}: a star for each model and for nothing else: {stars:?} {models:?}");
        for name in &stars {
            assert!(within(open[name.as_str()], list), "{width}: {name} is inside the list: {:?} {list:?}", open[name.as_str()]);
        }
    }
}

/// Whether `inner` is inside `outer`, to half a point.
fn within(inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> bool {
    inner.0 >= outer.0 - 0.5 && inner.1 >= outer.1 - 0.5 && inner.0 + inner.2 <= outer.0 + outer.2 + 0.5 && inner.1 + inner.3 <= outer.1 + outer.3 + 0.5
}
