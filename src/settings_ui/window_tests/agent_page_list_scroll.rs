//! The list of agents on the Agents page in a window that is lower than its rows and the door under them (`agent_page_list`): it scrolls inside a box of its own that the window holds, so that
//! every row and the door can be reached; the row that a door of a Thread picks is brought into view, clear of the fade at the edge; and a window that holds all of it sees nothing change. The
//! layout hunt found the page at 800 x 290 with the rows from the fifth on, and the door, laid out under the foot of the card and of the window, out of reach: the list was a column that did not scroll.

use super::agent_page::the_page;
use super::welcome_settings::narrow;
use super::*;
use crate::welcome::Agent;

/// The probe of the row of an agent in the list.
fn row_of(agent: &Agent) -> String {
    format!("agent-page-row-{}", agent.spec().key)
}

/// Whether `inner` is whole inside `outer`, to the point that `probe::all` rounds the boxes to (it formats them with `{:.0}`, so two edges can differ by one).
fn within(inner: Spot, outer: Spot) -> bool {
    inner.y >= outer.y - 1.5 && inner.bottom() <= outer.bottom() + 1.5 && inner.x >= outer.x - 1.5 && inner.right() <= outer.right() + 1.5
}

/// The wheel over the middle of the list: `down` points towards the end of it.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, list: Spot, down: f32) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
            position: gpui_kit::point(px(list.x + list.w / 2.0), px(list.y + list.h / 2.0)),
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(-down))),
            modifiers: gpui_kit::Modifiers::none(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: gpui_kit::ScrollSource::Pointer,
        });
        window.dispatch_event(event, cx);
    })
    .expect("the window is open");
}

#[gpui_kit::test]
fn in_a_window_lower_than_its_rows_the_list_scrolls_in_its_own_box_and_the_last_agent_and_the_door_can_be_pressed(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-list-low", &[]);
    let opened = Rc::new(RefCell::new(0usize));
    let heard = opened.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::OpenCustomize) {
                *heard.borrow_mut() += 1;
            }
        })
    });
    let (first, last) = (Agent::all().first().expect("an agent"), Agent::all().last().expect("an agent"));
    let rest = narrow(cx, handle, 1000.0, 420.0);
    let list = rest.at("agent-page-list");
    assert!(list.y >= 0.0 && list.bottom() <= 420.0 + 0.5, "the box of the list is held by the window: {list:?}");
    assert!(within(rest.at(&row_of(first)), list), "the first row is in the box: {:?} {list:?}", rest.at(&row_of(first)));
    // The last row and the door go on below the foot of the box: a window that held them would prove nothing.
    let (row, door) = (rest.at(&row_of(last)), rest.at("agents-customize"));
    assert!(row.y >= list.bottom() - 0.5 && door.y >= list.bottom() - 0.5, "the last row {row:?} and the door {door:?} are under the foot of {list:?}");
    // The wheel over the list takes them in, and the first rows out above; the box stays where it is.
    wheel(cx, handle, list, 5000.0);
    let end = drawn(cx, handle);
    let after = end.at("agent-page-list");
    assert!(same(after.y, list.y) && same(after.h, list.h), "the box does not go up with what is scrolled in it: {after:?} {list:?}");
    assert!(within(end.at(&row_of(last)), after) && within(end.at("agents-customize"), after), "the last row {:?} and the door {:?} are in {after:?}", end.at(&row_of(last)), end.at("agents-customize"));
    assert!(end.at(&row_of(first)).bottom() <= after.y + 0.5, "the first row is gone above: {:?}", end.at(&row_of(first)));
    // Each of them can be pressed where it stands now.
    click(cx, handle, &row_of(last));
    drawn(cx, handle);
    let picked = said(cx, &view).lines().find(|line| line.trim_start().starts_with("picked: ")).map(|line| line.trim().to_string()).unwrap_or_default();
    assert!(picked.starts_with(&format!("picked: {} |", last.spec().key)), "the last agent is picked by a press on its row: {picked}");
    click(cx, handle, "agents-customize");
    assert_eq!(*opened.borrow(), 1, "a press on the door asks the window for the sheet of Customize");
}

#[gpui_kit::test]
fn in_a_window_that_holds_every_row_and_the_door_the_list_does_not_move_under_the_wheel(cx: &mut TestAppContext) {
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-list-high", &[]);
    let tall = narrow(cx, handle, 1000.0, 900.0);
    let list = tall.at("agent-page-list");
    let names: Vec<String> = Agent::all().iter().map(row_of).chain(["agents-customize".to_string()]).collect();
    for name in &names {
        assert!(within(tall.at(name), list), "{name} is in the box of the list: {:?} {list:?}", tall.at(name));
    }
    wheel(cx, handle, list, 5000.0);
    let after = drawn(cx, handle);
    for name in &names {
        assert!(same(after.at(name).y, tall.at(name).y), "{name} did not move: {:?} then {:?}", tall.at(name), after.at(name));
    }
}

#[gpui_kit::test]
fn the_row_of_the_agent_that_a_door_picks_is_brought_into_the_list_clear_of_its_foot_and_the_first_agent_takes_it_back_to_the_top(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-list-follow", &[]);
    narrow(cx, handle, 1000.0, 420.0);
    let (first, last) = (Agent::all().first().expect("an agent"), Agent::all().last().expect("an agent"));
    let door = |cx: &mut TestAppContext, agent: &Agent| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_agent(agent.id(), window, cx))).expect("the window is open");
        drawn(cx, handle);
        drawn(cx, handle)
    };
    let down = door(cx, last);
    let (list, row) = (down.at("agent-page-list"), down.at(&row_of(last)));
    assert!(within(row, list), "the row of the picked agent is in the list: {row:?} {list:?}");
    assert!(row.bottom() <= list.bottom() - 24.0, "and not under the fade at its foot (24 points): {row:?} {list:?}");
    let up = door(cx, first);
    let (list, row, everyone) = (up.at("agent-page-list"), up.at(&row_of(first)), up.at("agent-page-row-everyone"));
    // Mended to the new fact: the list begins with the row of the page for every agent, so a list that is back at its top has that row at the top and the first agent's row under it.
    assert!(same(everyone.y, list.y + crate::controls::MD) && within(row, list), "the first agent takes the list back to its top: {everyone:?} {row:?} {list:?}");
}
