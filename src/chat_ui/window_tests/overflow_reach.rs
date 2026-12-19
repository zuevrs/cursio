//! The list behind the overflow of the bar in a window that is short of room: every row of it, the last ones too (`Talk with ...`), stands INSIDE the window and is reached by a press at its very end and by the keys,
//! and the list goes away with Escape or with a press away from it and takes nothing with it: no conversation is begun, the words of the field are as they were and the keyboard is not lost.
//!
//! The library puts a popup that is wider or taller than the window leaves against the near edge and lets it run out of the far one. So a list of 260 points in a window of 240 was cut at its right end, with the end of
//! every row, and in the least window that the app opens (560 by 360 points) at the largest interface size a list of several settings was taller than the window and its last rows were under its foot, where the
//! keys lit them and nothing showed it (`slots::list_limits`). A window of 240 points is none that the app opens; a row is held to stand in it all the same, as the page of the settings is read at widths that nobody can
//! open (`theme_pair_fit.rs`): what holds there holds in every window the app has. No agent runs and nothing opens a microphone: the Thread is told by hand, and what it asks of the window is read from its events.

use super::composer_and_bar::{boxes_drawn, setting};
use super::field_glide::settle;
use super::menus_and_slash::{crowded_bar, drawn_again, names_with};
use super::mentions_and_drafts::click_on;
use super::voice_wave::{DRAFT, WaveOn, asked_for, hello, tab_until, write_draft};
use super::*;
use crate::config::{Density, UiScale};

type Boxes = std::collections::BTreeMap<String, (f32, f32, f32, f32)>;
/// A box of the window: its left, its top, its width and its height, in real points.
type Spot = (f32, f32, f32, f32);

/// How high the windows of the tests about width are: none of them is short.
const HIGH: f32 = 700.0;

/// The widths of the windows that the Thread works in, from where a list of the least width is cut by a window to the narrowest pane that does not give up (`narrow`), in real points.
const WIDTHS: [f32; 5] = [276.0, 260.0, 240.0, 220.0, 200.0];

/// The interface size of this thread is put back when the test that changed it ends, whether it ended well or not.
struct Scaled;

impl Scaled {
    fn at(percent: u32) -> Self {
        crate::scale::set(UiScale(percent), Density::Comfortable);
        Scaled
    }
}

impl Drop for Scaled {
    fn drop(&mut self) {
        crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
    }
}

/// The window `width` by `height` real points, drawn until it settles, and the boxes of what is named in it (`composer_axis::drawn_in` is 700 high).
fn drawn_at_size(window: &mut Window, cx: &mut App, width: f32, height: f32) -> Boxes {
    window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
    window.bounds_changed(cx);
    for _ in 0..4 {
        window.render_frame(cx);
    }
    settle(window, cx);
    crate::probe::forget();
    window.render_frame(cx);
    boxes_drawn()
}

fn spot(bounds: gpui_kit::Bounds<gpui_kit::Pixels>) -> Spot {
    (f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height))
}

/// Whether the box stands whole in a window `width` by `height`: the point that the boxes of the probes are rounded to (each of the left and the width is rounded to a whole point) is let go.
fn inside(at: Spot, width: f32, height: f32) -> bool {
    at.0 >= -1.0 && at.1 >= -1.0 && at.0 + at.2 <= width + 1.0 && at.1 + at.3 <= height + 1.0
}

fn middle(at: Spot) -> (f32, f32) {
    (at.0 + at.2 / 2.0, at.1 + at.3 / 2.0)
}

fn holds(at: Spot, point: (f32, f32)) -> bool {
    point.0 >= at.0 && point.0 <= at.0 + at.2 && point.1 >= at.1 && point.1 <= at.1 + at.3
}

/// The boxes of the menus that are open in the window, as the library says them: where a list stands as a whole.
fn menus(window: &Window) -> Vec<Spot> {
    gpui_kit::base::test_support::snapshots(window).iter().filter(|one| one.role() == Some(gpui_kit::Role::Menu)).map(|one| spot(one.bounds())).collect()
}

/// The box of the row of the open list that a key lit, if one is lit.
fn lit_box(window: &Window) -> Option<Spot> {
    let lit: Vec<Spot> = gpui_kit::base::test_support::snapshots(window)
        .iter()
        .filter(|row| row.role() == Some(gpui_kit::Role::MenuItem) && row.selected() == Some(true))
        .map(|row| spot(row.bounds()))
        .collect();
    assert!(lit.len() <= 1, "one row is lit at a time: {lit:?}");
    lit.first().copied()
}

/// The boxes of the rows of the open lists, as the library says them: each row as a whole, with the room that it keeps round its words (a rule between two groups is one of them).
fn rows_of(window: &Window) -> Vec<Spot> {
    gpui_kit::base::test_support::snapshots(window).iter().filter(|one| one.role() == Some(gpui_kit::Role::MenuItem)).map(|one| spot(one.bounds())).collect()
}

/// What the library says stands at a point of the window, for a message that has to tell what a press was on: each box that holds the point, as a list, a row or something else.
fn under(window: &Window, point: (f32, f32)) -> Vec<String> {
    gpui_kit::base::test_support::snapshots(window)
        .iter()
        .filter(|one| holds(spot(one.bounds()), point))
        .map(|one| {
            let kind = match one.role() {
                Some(gpui_kit::Role::Menu) => "list",
                Some(gpui_kit::Role::MenuItem) => "row",
                _ => "other",
            };
            format!("{kind} {:?} {:?}", spot(one.bounds()), one.label())
        })
        .collect()
}

/// A press and its release at a point of the window, through its real input path.
fn press_at(window: &mut Window, cx: &mut App, point: (f32, f32)) {
    let position = gpui_kit::point(gpui_kit::px(point.0), gpui_kit::px(point.1));
    let (button, modifiers) = (gpui_kit::MouseButton::Left, gpui_kit::Modifiers::none());
    window.dispatch_event(gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }), cx);
    window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
    window.render_frame(cx);
}

/// Where the keyboard is: the name of the stop of the Tab key that has it, `field` for the field to write in, or `nowhere`.
fn at(window: &Window, view: &Entity<ChatView>, cx: &App) -> String {
    if let Some(name) = crate::controls::stop_here(window) {
        return name;
    }
    if view.read(cx).focus.is_focused(window) { "field".to_string() } else { "nowhere".to_string() }
}

/// The keyboard put in the field to write in, as it is where a person has been typing before the dots are pressed.
fn to_the_field(window: &mut Window, cx: &mut App, view: &Entity<ChatView>) {
    let focus = view.read(cx).focus.clone();
    window.focus(&focus, cx);
    window.render_frame(cx);
}

/// The Thread of Claude Code with its model and one setting that is not the usual, the sandbox: the case of the list that was cut at 240 points.
fn sandbox_thread() -> Vec<Event> {
    let items = vec![setting("model", "Model", "model", "sonnet", "Claude Sonnet 4.5"), setting("sandbox", "Sandbox", "other", "ws", "workspace-write")];
    vec![hello("Claude Code"), Event::Settings { items }]
}

/// The setting with more choices than the one it is at, as an agent that offers several sends it.
fn offering(mut item: chat::Setting, more: &[(&str, &str)]) -> chat::Setting {
    item.choices.extend(more.iter().map(|(value, name)| chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }));
    item
}

/// A Thread whose bar is crowded and whose menus have several choices each, so that the list behind the overflow is a tall one.
fn crowded_thread() -> Vec<Event> {
    let mut said = vec![hello("Claude Code")];
    said.extend(crowded_bar());
    let Some(Event::Settings { items }) = said.iter_mut().find(|event| matches!(event, Event::Settings { .. })) else { unreachable!("the crowded bar has its settings") };
    for item in items.iter_mut() {
        let more: &[(&str, &str)] = match item.id.as_str() {
            "mode" => &[("plan", "Plan"), ("ask", "Ask")],
            "effort" => &[("low", "Low"), ("medium", "Medium")],
            "sandbox" => &[("ro", "read-only"), ("full", "danger-full-access")],
            "approval" => &[("never", "never"), ("untrusted", "untrusted"), ("failure", "on-failure")],
            _ => &[],
        };
        *item = offering(item.clone(), more);
    }
    said
}

#[gpui_kit::test]
fn every_row_of_the_list_is_inside_a_narrow_window_and_a_press_at_the_very_end_of_the_wave_row_begins_the_conversation(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, sandbox_thread());
    let asked = asked_for(cx, &view);
    // What each width did, as the list that a width that fails stands in is told with the others beside it: the width, how many conversations the press began, and what stood where it was made.
    let mut told: Vec<(f32, usize, String)> = Vec::new();
    // Each width is a turn of its own, as every press of a person is: what a press raises (the list that a press on a row puts away says so by an event) reaches its listeners when the turn ends.
    for width in WIDTHS {
        let before = asked.borrow().len();
        let pressed = cx
            .update_window(handle, |_, window, cx| {
                let boxes = drawn_at_size(window, cx, width, HIGH);
                // Where the wave is in the bar there is no row of it to reach, and where nothing is behind the overflow there is no list.
                if boxes.contains_key("chat-voice-call") || boxes.contains_key("chat-give-up") || !boxes.contains_key("chat-more") {
                    return None;
                }
                click_on(window, cx, "chat-more");
                let open = drawn_again(window, cx);
                assert!(open.contains_key("chat-more-wave"), "{width}: the wave is left out of the bar, so it is a row of the list: {:?}", names_with(&open, "chat-"));
                // The list as a whole stands in the window, and so does each of its rows: nothing of it runs out past an edge.
                let lists = menus(window);
                assert!(!lists.is_empty(), "{width}: the list is a menu of the window");
                for list in lists {
                    assert!(inside(list, width, HIGH), "{width}: the list {list:?} runs out of a window of {width} by {HIGH}");
                }
                let mut rows = names_with(&open, "chat-more-");
                rows.extend(names_with(&open, "chat-setting-sandbox-"));
                assert!(rows.len() >= 2, "{width}: the list has the rows of what is behind the overflow: {:?}", names_with(&open, "chat-"));
                for row in &rows {
                    assert!(inside(open[row], width, HIGH), "{width}: the row {row} {:?} runs out of the window", open[row]);
                }
                // The row of the wave as the library says it, the one that holds the first point of its words: a press at the very end of it, two points in from its edge, is a press on it.
                let wave = open["chat-more-wave"];
                let row = rows_of(window).into_iter().find(|row| holds(*row, (wave.0 + 2.0, wave.1 + 2.0))).unwrap_or_else(|| panic!("{width}: the words of the wave {wave:?} stand in a row of the list"));
                assert!(inside(row, width, HIGH), "{width}: the row of the wave {row:?} runs out of the window");
                let point = (row.0 + row.2 - 2.0, row.1 + row.3 / 2.0);
                let stands = under(window, point);
                press_at(window, cx, point);
                Some(format!("pressed at {point:?} on the row {row:?}, where stands {stands:?}"))
            })
            .unwrap();
        cx.run_until_parked();
        if let Some(said) = pressed {
            told.push((width, asked.borrow().len() - before, said));
        }
    }
    let widths: Vec<f32> = told.iter().map(|(width, ..)| *width).collect();
    assert!(widths.contains(&240.0) && widths.contains(&200.0), "the windows of 240 and of 200 points have the wave behind their overflow: {told:#?}");
    assert!(told.iter().all(|(_, began, _)| *began == 1), "a press at the end of the row begins one conversation and no more, at every width: {told:#?}");
    // Mended to the new fact: the way that the person has not chosen is hands-free (`CallMode`), and the row begins the conversation as the button does.
    assert!(asked.borrow().iter().all(|hands_free| *hands_free), "the row does what the button does: hands-free, as the person has not chosen otherwise");
}

#[gpui_kit::test]
fn the_keys_open_the_list_in_a_narrow_window_light_the_wave_row_inside_it_and_enter_begins_the_conversation_and_leaves_the_draft(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    for width in [240.0, 200.0] {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, sandbox_thread());
        let asked = asked_for(cx, &view);
        write_draft(cx, handle, &view, DRAFT);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at_size(window, cx, width, HIGH);
            assert!(boxes.contains_key("chat-more") && !boxes.contains_key("chat-voice-call"), "{width}: the wave is behind the overflow: {:?}", names_with(&boxes, "chat-"));
            tab_until(window, cx, &view, "chat-more");
            window.press("enter", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let open = drawn_again(window, cx);
            assert!(open.contains_key("chat-more-wave"), "{width}: Enter opened the list, and the wave is a row of it: {:?}", names_with(&open, "chat-"));
            // Up goes round from the first row to the last that can be pressed and on from there, row by row: the wave's row is reached in as many presses as the list has rows (a rule between two
            // groups counts as one), whatever stands before it or after it. A row that is lit is the one that Enter takes, so it is the wave's that has to be lit.
            let wave = open["chat-more-wave"];
            let rows = rows_of(window).len();
            let mut lit = None;
            for _ in 0..rows {
                window.press("up", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                lit = lit_box(window).filter(|lit| holds(*lit, middle(wave)));
                if lit.is_some() {
                    break;
                }
            }
            let lit = lit.unwrap_or_else(|| panic!("{width}: the keys light the wave's row {wave:?} within {rows} presses, and the row that is lit now is {:?}", lit_box(window)));
            assert!(inside(lit, width, HIGH), "{width}: the wave's row stands in the window where the keys lit it: {lit:?}");
            window.press("enter", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            // Mended to the new fact, as above.
            assert_eq!(*asked.borrow(), [true], "{width}: Enter on the row begins one conversation, hands-free, and no more");
            let shut = drawn_again(window, cx);
            assert!(names_with(&shut, "chat-more-").is_empty(), "{width}: the pick puts the list away: {:?}", names_with(&shut, "chat-"));
            assert_ne!(at(window, &view, cx), "nowhere", "{width}: and the keyboard is not lost");
            assert_eq!(view.read(cx).draft(cx), DRAFT, "{width}: the words of the field are as the person left them");
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn escape_and_a_press_away_put_the_list_away_in_a_narrow_window_and_take_nothing_with_them(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, sandbox_thread());
    let asked = asked_for(cx, &view);
    write_draft(cx, handle, &view, DRAFT);
    for (width, how) in [(240.0, "Escape"), (240.0, "a press away"), (200.0, "Escape"), (200.0, "a press away")] {
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn_at_size(window, cx, width, HIGH);
            assert!(boxes.contains_key("chat-more"), "{width}: the overflow is in the bar: {:?}", names_with(&boxes, "chat-"));
            to_the_field(window, cx, &view);
            click_on(window, cx, "chat-more");
            let open = drawn_again(window, cx);
            assert!(open.contains_key("chat-more-wave"), "{width}, {how}: the list is open before it is put away: {:?}", names_with(&open, "chat-"));
            if how == "Escape" {
                window.press("escape", cx);
            } else {
                // The corner of the window: what is there is no part of the list, and no control.
                press_at(window, cx, (2.0, 2.0));
            }
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let shut = drawn_again(window, cx);
            assert!(names_with(&shut, "chat-more-").is_empty(), "{width}: {how} puts the list away: {:?}", names_with(&shut, "chat-"));
            assert_ne!(at(window, &view, cx), "nowhere", "{width}: after {how} the keyboard is not lost");
            assert_eq!(view.read(cx).draft(cx), DRAFT, "{width}: {how} leaves the words of the field as they were");
        })
        .unwrap();
    }
    assert!(asked.borrow().is_empty(), "no conversation was begun by putting the list away: {:?}", asked.borrow());
}

#[gpui_kit::test]
fn in_the_least_window_at_the_largest_interface_size_the_list_of_a_crowded_bar_is_inside_the_window_and_the_keys_bring_its_last_row_into_it(cx: &mut TestAppContext) {
    let _wave = WaveOn::held();
    let _scaled = Scaled::at(UiScale::MOST);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, crowded_thread());
    // The least window that the app opens is 560 by 360 real points (`window_min_size`). The Thread here has the whole window and not what the rail leaves of it, so the widest pane in which the crowded
    // bar has the dots is found by looking (`menus_and_slash::crowded_pane` does the same): the height is the window's own.
    let height = 360.0;
    let width = cx
        .update_window(handle, |_, window, cx| {
            crate::scale::apply(window);
            let found = [560.0f32, 520.0, 480.0, 440.0, 400.0, 360.0, 330.0, 300.0].into_iter().find(|width| drawn_at_size(window, cx, *width, height).contains_key("chat-more"));
            let width = found.expect("the crowded bar has its dots in a pane that the least window leaves");
            tab_until(window, cx, &view, "chat-more");
            window.press("enter", cx);
            window.render_frame(cx);
            width
        })
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let open = drawn_again(window, cx);
        let lists = menus(window);
        assert!(!lists.is_empty(), "Enter opened the list: {:?}", names_with(&open, "chat-"));
        for list in lists {
            assert!(inside(list, width, height), "the list {list:?} runs out of the window of {width} by {height}: its last rows cannot be seen");
        }
        // Up goes round from the first row to the last that can be pressed, and the list brings it into view.
        window.press("up", cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        let lit = lit_box(window).unwrap_or_else(|| panic!("a row is lit: {:?}", names_with(&open, "chat-")));
        assert!(inside(lit, width, height), "the last row of the list is in the window where the keys lit it: {lit:?}");
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let shut = drawn_again(window, cx);
        assert!(names_with(&shut, "chat-more-").is_empty() && !shut.contains_key("chat-setting-approval-ask"), "Escape puts the list away: {:?}", names_with(&shut, "chat-"));
        assert_ne!(at(window, &view, cx), "nowhere", "and the keyboard is not lost");
    })
    .unwrap();
}
