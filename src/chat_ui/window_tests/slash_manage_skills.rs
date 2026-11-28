//! `Manage skills...` at the foot of the `/` menu of a Thread (`build172_customize_one_place`, C6): it opens Customize on the Skills pill for the Thread's agent, and the menu of
//! files has no such link. (The button of the same words in the head of an agent's sheet went with the sheet: the page of an agent in Settings has the one door to Customize.)

use super::menus_and_slash::{claude_settings, slash_window};
use super::omp_sheet_kit::click;
use super::*;
use crate::vendors::customize::Kind;
use std::cell::RefCell;
use std::rc::Rc;

type Asked = Rc<RefCell<Vec<(Option<Kind>, Option<crate::vendors::VendorId>)>>>;

/// What the Thread asks of the window for Customize: the pill and the agent, in the order they were asked.
fn asked_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> (Asked, gpui_kit::Subscription) {
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let kept = asked.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::Customize(sort, agent) = event {
                kept.borrow_mut().push((*sort, *agent));
            }
        })
    });
    (asked, listening)
}

/// The last drawn box `(x, y, width, height)` of a control, in points.
fn boxed(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32, f32, f32) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is not drawn in:\n{}", crate::probe::all()));
        (x, y, w, h)
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_slash_menu_has_manage_skills_at_its_foot_and_it_opens_customize_on_skills_for_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    let (asked, _listening) = asked_of(cx, &view);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("/mod", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert!(crate::probe::all().contains("chat-offers:") && crate::probe::all().contains("chat-offers-manage:"), "the foot of the list has the link");
    // The link is the last row of the list (Cursor's `Add Skills` is its last row too), inside it.
    let (list_x, list_y, list_w, list_h) = boxed(cx, handle, "chat-offers");
    let (x, y, width, height) = boxed(cx, handle, "chat-offers-manage");
    assert!(x >= list_x && x + width <= list_x + list_w + 0.5 && y > list_y && y + height <= list_y + list_h + 0.5, "{x} {y} {width} in {list_x} {list_y} {list_w} {list_h}");
    click(cx, handle, "chat-offers-manage");
    let who = cx.update(|cx| terminal.read(cx).chat().map(|chat| chat.who.clone()).unwrap_or_default());
    let agent = crate::vendors::by_name(&who);
    assert!(agent.is_some(), "the Thread's agent is one that the cards know: {who}");
    assert_eq!(*asked.borrow(), [(Some(Kind::Skills), agent)]);
    assert!(cx.update(|cx| view.read(cx).offers().is_none()), "the menu is done with");
}

#[gpui_kit::test]
fn the_menu_of_files_has_no_such_link(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.add_text("look at @", window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
    assert!(cx.update(|cx| view.read(cx).offers().is_some()), "the list of what can be mentioned is open");
    assert!(crate::probe::all().contains("chat-offers:") && !crate::probe::all().contains("chat-offers-manage:"), "only the `/` menu names skills");
}
