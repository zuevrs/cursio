//! The button that brings a pane that was scrolled up back to its live screen, drawn in a window of GPUI's test platform: it stands at the
//! lower right of the text, clear of the scroll lane, while the pane looks into its history; it is gone at the bottom and on the alternate
//! screen; it comes in over its time and not at once; and a press on it brings the live screen and begins no selection under it. Where it
//! stands and when it is there is data and is pinned in `jump_button::tests`; this is what the view does with it.
use super::*;
use crate::jump_button::{self, NAME};
use crate::session::Session;
use crate::theme::Appearance;
use crate::testkit::wire::pane_info_for_test;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, Entity, InputEvent as _, TestAppContext, point, px};

/// A window of one pane, the view being all of it.
struct Pane {
    handle: AnyWindowHandle,
    terminal: Entity<Terminal>,
    view: Entity<TerminalView>,
}

impl Pane {
    fn open(cx: &mut TestAppContext, id: u32) -> Pane {
        let session = Session::connect(false).expect("a server inside the test");
        session.close();
        let theme = Theme::new(Appearance::Dark);
        let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &pane_info_for_test(id), theme.term, cx)));
        session.unregister(id);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))
            })
            .expect("a window")
        });
        Pane { handle, terminal, view }
    }

    /// What a program prints, as the screen takes it.
    fn feed(&self, cx: &mut TestAppContext, bytes: &[u8]) {
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, _| Processor::<StdSyncHandler>::new().advance(&mut *terminal.term.lock(), bytes));
        });
    }

    /// Two frames are drawn, so that what the first one laid out is where the second finds it (the view reads the width of the pane
    /// from the frame before).
    fn draw(&self, cx: &mut TestAppContext) {
        cx.update_window(self.handle, |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
    }

    /// The pane looks `rows` into its history, and the view is told, as it is by a wheel.
    fn scroll_up(&self, cx: &mut TestAppContext, rows: i32) {
        cx.update(|cx| {
            self.terminal.read(cx).scroll(Scroll::Delta(rows));
            self.view.update(cx, |_, cx| cx.notify());
        });
        self.draw(cx);
    }

    /// How many rows above its live screen the pane looks.
    fn offset(&self, cx: &mut TestAppContext) -> usize {
        cx.update(|cx| self.terminal.read(cx).term.lock().grid().display_offset())
    }

    /// The box the text is drawn in, in the window's points: left, top, width, height.
    fn text(&self, cx: &mut TestAppContext) -> [f32; 4] {
        cx.update(|cx| {
            let bounds = self.view.read(cx).geometry.bounds;
            [f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height)]
        })
    }

    /// Where the last frame drew the button, and how clear it was: left, top, width, height and opacity; nothing if it was not drawn.
    fn button(&self) -> Option<[f32; 5]> {
        crate::probe::drawn_of(NAME).map(|(x, y, w, h, opacity, ..)| [x, y, w, h, opacity])
    }

    /// A press and its release at this point of the window, as a mouse makes them.
    fn press_at(&self, cx: &mut TestAppContext, (x, y): (f32, f32)) {
        let position = point(px(x), px(y));
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }
                    .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(),
                cx,
            );
        })
        .expect("the window is open");
        self.draw(cx);
    }
}

/// The edge of the round (`border_1`, in the fill's own colour, as the Thread's pill has it): the box that the probe reads is the one inside it.
const BORDER: f32 = 1.0;

/// What a program that counts prints: more rows than a screen holds, so that there is a history to look into.
fn counting(to: usize) -> Vec<u8> {
    (1..=to).map(|n| format!("row {n}\r\n")).collect::<String>().into_bytes()
}

#[gpui_kit::test]
fn a_pane_that_looks_into_its_history_has_the_button_at_its_corner_clear_of_the_lane_and_a_press_brings_the_live_screen(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 88);
    pane.feed(cx, &counting(300));
    pane.draw(cx);
    assert_eq!(pane.offset(cx), 0, "a pane that has been printed to is at its live screen");
    assert!(pane.button().is_none(), "and has no button: there is nowhere to jump to");
    let text = pane.text(cx);
    assert!(text[2] >= jump_button::NARROWEST && text[3] > 100.0, "the test pane is a pane: {text:?}");

    // Scrolled up, it has one, and it begins to come in: not whole yet.
    pane.scroll_up(cx, 40);
    assert!(pane.offset(cx) > 0);
    let coming = pane.button().expect("a pane that looks into its history has the button");
    assert!(coming[4] < 1.0, "it comes in and does not appear: opacity {}", coming[4]);

    // Over its time it is whole and where it stands: the size of the Thread's pill, `BOTTOM` over the foot of the text, and `RIGHT` in from its
    // edge, which is the width of the scroll lane and the room kept clear of it. The probe's box is the one inside the edge of the round.
    crate::widgets::advance_clock(jump_button::ARRIVE.time);
    pane.draw(cx);
    let [x, y, w, h, clear] = pane.button().expect("the button is still there");
    let (edge, inside) = (BORDER, jump_button::SIZE - 2.0 * BORDER);
    assert_eq!((w, h, clear), (inside, inside, 1.0), "whole, in its size, at the end of its time");
    let (right, foot) = (text[0] + text[2], text[1] + text[3]);
    assert!((foot - jump_button::BOTTOM - (y + h + edge)).abs() < 0.5, "{} points over the foot: top {y}, foot {foot}", jump_button::BOTTOM);
    assert!((right - jump_button::RIGHT - (x + w + edge)).abs() < 0.5, "in from the right edge: left {x}, edge {right}");
    assert!(x + w + edge <= right - jump_button::LANE, "clear of the lane that the scroll thumb is in: {x} {w} {right}");

    // A press on it is the way back, and the pane under it is not pressed: nothing is selected, and no drag has begun.
    pane.press_at(cx, (x + w / 2.0, y + h / 2.0));
    assert_eq!(pane.offset(cx), 0, "the live screen");
    cx.update(|cx| {
        assert!(pane.terminal.read(cx).term.lock().selection.is_none(), "the press did not reach the pane");
        assert!(!pane.view.read(cx).selecting);
    });
    assert!(pane.button().is_none(), "and there is no button at the bottom");

    // The same pane scrolled again has one again, and it comes in again from the start.
    pane.scroll_up(cx, 10);
    let again = pane.button().expect("it is there again");
    assert!(again[4] < 1.0, "it comes in each time: opacity {}", again[4]);
}

#[gpui_kit::test]
fn on_the_alternate_screen_there_is_no_button_and_it_is_back_with_the_screen_that_has_the_history(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let pane = Pane::open(cx, 89);
    pane.feed(cx, &counting(300));
    pane.scroll_up(cx, 30);
    crate::widgets::advance_clock(jump_button::ARRIVE.time);
    pane.draw(cx);
    assert!(pane.button().is_some(), "scrolled up: the button");

    // A full-screen program takes the screen: it has no history to come back from.
    pane.feed(cx, b"\x1b[?1049h");
    pane.draw(cx);
    let in_view = cx.update(|cx| pane.view.read(cx).mode(cx).contains(TermMode::ALT_SCREEN));
    assert!(in_view, "the program is on the alternate screen");
    assert!(pane.button().is_none(), "no button there");

    // It ends, and the history that was looked into is as it was left.
    pane.feed(cx, b"\x1b[?1049l");
    pane.draw(cx);
    assert!(pane.offset(cx) > 0, "the main screen is where it was scrolled to");
    assert!(pane.button().is_some(), "and has its button");
}

/// The box that the kit's scroll lane is painted in (left, top, width, height, in points), read from what the last frame painted and not from
/// the numbers that `jump_button` keeps: the strip at the pane's right edge that has the height of the whole pane and is under 40 points wide
/// (the kit makes it 16). `None` when the frame has no such strip, so that a kit that stops painting its lane is told by a red test and is
/// not passed over.
fn lane_painted(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<[f32; 4]> {
    cx.update_window(handle, |_, window, _| {
        let (scale, size) = (window.scale_factor(), window.viewport_size());
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        window
            .painted_quads()
            .iter()
            .map(|quad| {
                let at = quad.bounds;
                [at.origin.x.0 / scale, at.origin.y.0 / scale, at.size.width.0 / scale, at.size.height.0 / scale]
            })
            .find(|&[x, y, w, h]| (x + w - width).abs() < 0.01 && y.abs() < 0.01 && (h - height).abs() < 0.01 && w < 40.0)
    })
    .expect("the window is open")
}

/// Whether the round, with the edge it draws round the box that the probe reads, is clear of the lane the way `jump_button` promises: no point
/// of the two is the same, and the room between them is `EDGE`, so that the thumb (8 wide and 4 from the edge at its widest) is never under the
/// button nor against it. The words say what is wrong, for a red test to show.
fn clear_of_the_lane(button: [f32; 5], lane: [f32; 4]) -> Result<(), String> {
    let [x, y, w, h, _] = button;
    let (left, right, top, bottom) = (x - BORDER, x + w + BORDER, y - BORDER, y + h + BORDER);
    if right > lane[0] && left < lane[0] + lane[2] && bottom > lane[1] && top < lane[1] + lane[3] {
        return Err(format!("the button ({left}..{right} across, {top}..{bottom} down) is over the lane {lane:?}"));
    }
    let room = lane[0] - right;
    if room < jump_button::EDGE - 0.5 {
        return Err(format!("the button is {room} points from the lane and has to be {} clear of it", jump_button::EDGE));
    }
    Ok(())
}

/// A window of one pane at this scale (1 is a screen of the Mac mini, 2 a Retina one), scrolled up into its history and let come in: the
/// button's box and the lane's, as the frame drew them. Both are in points, so the scale must not move either.
fn boxes_at(cx: &mut TestAppContext, id: u32, scale: f32) -> ([f32; 5], [f32; 4]) {
    boxes_in(cx, id, scale, None)
}

/// How tall the window is when a test says how wide it is.
const HEIGHT: f32 = 600.0;

/// `boxes_at` in a window that is `width` points wide (and `HEIGHT` tall), or in the one the test platform opens when no width is said.
fn boxes_in(cx: &mut TestAppContext, id: u32, scale: f32, width: Option<f32>) -> ([f32; 5], [f32; 4]) {
    let pane = Pane::open(cx, id);
    cx.simulate_window_scale_factor_change(pane.handle, scale);
    if let Some(width) = width {
        cx.simulate_window_resize(pane.handle, gpui_kit::size(px(width), px(HEIGHT)));
    }
    pane.feed(cx, &counting(300));
    pane.draw(cx);
    pane.scroll_up(cx, 40);
    crate::widgets::advance_clock(jump_button::ARRIVE.time);
    pane.draw(cx);
    let (seen_scale, window) = cx.update_window(pane.handle, |_, window, _| (window.scale_factor(), window.viewport_size())).expect("the window is open");
    assert_eq!(seen_scale, scale, "the window is at the scale that the test asked for");
    let text = pane.text(cx);
    assert_eq!(text, [0.0, 0.0, f32::from(window.width), f32::from(window.height)], "the pane's view is all of the window, so the lane is at the window's edge");
    let lane = lane_painted(cx, pane.handle).expect("the kit paints the lane of its scrollbar over the right edge of a pane that has a history");
    (pane.button().expect("a pane that looks into its history has the button"), lane)
}

#[gpui_kit::test]
fn the_button_stands_clear_of_the_scroll_lane_that_the_kit_paints_at_scale_1_and_at_scale_2(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    for (scale, id) in [(1.0, 90), (2.0, 91)] {
        let (button, lane) = boxes_at(cx, id, scale);
        // The lane is as wide as the kit makes it, and as wide as `jump_button` thinks: a kit that widens it fails here and not in a picture.
        assert_eq!(lane[2], f32::from(gpui_kit::base::Scrollbar::width()), "scale {scale}: the lane is as wide as the kit's own number");
        assert_eq!(lane[2], jump_button::LANE, "scale {scale}: and as wide as the room that the button keeps for it");
        assert_eq!(clear_of_the_lane(button, lane), Ok(()), "scale {scale}: button {button:?}, lane {lane:?}");
    }
}

#[gpui_kit::test]
fn a_button_that_sits_on_the_lane_or_against_it_is_found_by_the_same_check(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    // Where a button must never stand: over the thumb, against the lane with no room, and a point short of the room that it keeps.
    let wrong = [("over the thumb", jump_button::LANE / 2.0), ("against the lane", jump_button::LANE), ("a point short of its room", jump_button::RIGHT - 1.0)];
    for (scale, id) in [(1.0, 92), (2.0, 93)] {
        for (at, (what, right)) in wrong.iter().enumerate() {
            let moved = jump_button::stand_at_in_test(*right);
            let (button, lane) = boxes_at(cx, id + 10 * (at as u32 + 1), scale);
            drop(moved);
            let seen = clear_of_the_lane(button, lane);
            assert!(seen.is_err(), "scale {scale}: a button {what} ({right} points from the edge) was let through: {button:?}, lane {lane:?}");
        }
    }
    // And the place that it has is the one that passes, with the same code at the same scales.
    for (scale, id) in [(1.0, 94), (2.0, 95)] {
        let (button, lane) = boxes_at(cx, id, scale);
        assert_eq!(clear_of_the_lane(button, lane), Ok(()), "scale {scale}: its own place passes the check that the others fail");
    }
}

/// The three widths of a pane that a window has in the work of a day: a narrow one beside a panel (410), the middle one, and a wide one (1200).
const WIDTHS: [f32; 3] = [410.0, 700.0, 1200.0];

#[gpui_kit::test]
fn the_button_stands_clear_of_the_scroll_lane_in_a_pane_that_is_410_700_and_1200_points_wide_at_both_scales(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    let mut id = 100;
    for width in WIDTHS {
        for scale in [1.0, 2.0] {
            id += 1;
            let (button, lane) = boxes_in(cx, id, scale, Some(width));
            let said = format!("{width} points wide at scale {scale}: button {button:?}, lane {lane:?}");
            // The lane is the kit's strip at the pane's right edge, whatever the width, and the button is the room `jump_button` keeps from that edge.
            assert_eq!(lane[0] + lane[2], width, "the lane ends at the window's right edge, {said}");
            assert_eq!(lane[2], jump_button::LANE, "the lane is as wide as the room the button keeps for it, {said}");
            assert_eq!(lane[3], HEIGHT, "the lane has the height of the pane, {said}");
            assert_eq!(clear_of_the_lane(button, lane), Ok(()), "{said}");
            let from_edge = width - (button[0] + button[2] + BORDER);
            assert!((from_edge - jump_button::RIGHT).abs() < 0.5, "the button stands RIGHT from the pane's edge, {from_edge} instead of {}: {said}", jump_button::RIGHT);
            assert!(button[0] > 0.0 && button[1] > 0.0, "and it is inside the pane, {said}");
        }
    }
}

#[gpui_kit::test]
fn a_button_over_the_lane_in_a_pane_410_points_wide_is_found_by_the_same_check(cx: &mut TestAppContext) {
    let _window = crate::probe::lock_window();
    let _clock = crate::widgets::step_clock_in_test();
    // The same three wrong places as in the window of the platform's own size, in the narrowest pane that is looked at: the check does not let them through there either.
    let wrong = [("over the thumb", jump_button::LANE / 2.0), ("against the lane", jump_button::LANE), ("a point short of its room", jump_button::RIGHT - 1.0)];
    for (at, (what, right)) in wrong.iter().enumerate() {
        let moved = jump_button::stand_at_in_test(*right);
        let (button, lane) = boxes_in(cx, 120 + at as u32, 1.0, Some(WIDTHS[0]));
        drop(moved);
        assert!(clear_of_the_lane(button, lane).is_err(), "a button {what} ({right} points from the edge) was let through at {} points: {button:?}, lane {lane:?}", WIDTHS[0]);
    }
}
