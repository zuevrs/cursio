//! The glow behind a cursor (`cursor_glow`, b2511) as a pane's window paints it. The test platform draws no picture and keeps no record of a shadow as it does
//! of a quad, so what is read is what `Drawn::paint_glow` was last given (`take_glowed`). The numbers of the glow are `glow.rs` and are pinned there as data;
//! what is held here is where the window paints it and in what colour, that the keyboard's coming brightens it and asks for a frame for as long as that is
//! seen, and that it is not painted where it must not be: a key that is off, a cursor that is an outline, hidden or at the dark of its blink, motion that
//! the system does not want.
use super::*;
use crate::cursor_kit::glow;

/// Keys of a cursor that has a glow.
fn glowing() -> Keys {
    Keys { glow: true, ..Keys::default() }
}

/// A pane that has been drawn once with the keyboard in it and no glow wanted, so that a glow that is asked for next finds the keyboard already here
/// (what the arrival of the keyboard does is another test's).
fn quiet_pane(cx: &mut TestAppContext) -> Pane {
    let pane = Pane::open(cx);
    pane.window_in_front(true);
    pane.draw(cx);
    pane
}

/// The glow that the frames now drawn gave the window, or none where they gave none.
fn glow_of(pane: &Pane, cx: &mut TestAppContext) -> Option<Glowed> {
    take_glowed();
    pane.draw(cx);
    take_glowed()
}

/// A box as (x, y, width, height) in points.
fn points(area: Bounds<Pixels>) -> (f32, f32, f32, f32) {
    (f32::from(area.origin.x), f32::from(area.origin.y), f32::from(area.size.width), f32::from(area.size.height))
}

fn is_box(got: Bounds<Pixels>, wanted: (f32, f32, f32, f32)) -> bool {
    let got = points(got);
    near(got.0, wanted.0) && near(got.1, wanted.1) && near(got.2, wanted.2) && near(got.3, wanted.3)
}

#[gpui_kit::test]
fn a_cursor_stands_in_a_glow_of_its_own_colour_only_where_the_key_is_on(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = quiet_pane(cx);
    assert_eq!(glow_of(&pane, cx), None, "the key is off: no glow");
    pane.keys(cx, glowing());
    let glowed = glow_of(&pane, cx).expect("the key is on: a glow");
    assert!(is_box(glowed.area, pane.cell(cx)), "the glow comes from the cell of the cursor: {glowed:?} for {:?}", pane.cell(cx));
    let accent = pane.accent();
    assert_eq!((glowed.color.h, glowed.color.s, glowed.color.l), (accent.h, accent.s, accent.l), "in the colour of the cursor: {glowed:?}");
    assert!(near(glowed.color.a, glow::STRENGTH) && near(glowed.blur, glow::BLUR) && near(glowed.spread, glow::SPREAD), "the plain glow, with no flash in it: {glowed:?}");
    assert!(f32::from(glowed.reach) >= glow::SPREAD + glow::REACH * glow::BLUR, "the layer that the glow is painted in holds the whole reach of its light, or what was drawn before in that light is over it: {glowed:?}");
    pane.keys(cx, Keys::default());
    assert_eq!(glow_of(&pane, cx), None, "and it goes with the key");
}

#[gpui_kit::test]
fn the_glow_comes_from_the_part_of_the_cell_that_the_form_covers(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = quiet_pane(cx);
    let (x, y, w, h) = pane.cell(cx);
    let cell = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
    for (form, shape) in [
        (Form::Block, CursorShapeSetting::Block),
        (Form::Rounded, CursorShapeSetting::Rounded),
        (Form::Bar, CursorShapeSetting::Bar),
        (Form::Underline, CursorShapeSetting::Underline),
    ] {
        pane.keys(cx, Keys { glow: true, shape, ..Keys::default() });
        let glowed = glow_of(&pane, cx).unwrap_or_else(|| panic!("{form:?}: a glow"));
        assert!(is_box(glowed.area, points(covers(form, cell))), "{form:?}: the glow is of the part that the form covers: {glowed:?}");
        let corner = if form == Form::Rounded { soft_radius(w, h) } else { 0.0 };
        assert!(near(f32::from(glowed.radius), corner), "{form:?}: the corner of the glow is the cursor's own: {glowed:?}");
    }
}

#[gpui_kit::test]
fn an_outline_a_hidden_cursor_and_the_dark_of_a_blink_have_no_glow(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = quiet_pane(cx);
    pane.keys(cx, glowing());
    assert!(glow_of(&pane, cx).is_some(), "the pane has the keyboard: a glow");
    pane.give_the_keyboard(cx, false);
    assert_eq!(glow_of(&pane, cx), None, "a pane that has lost the keyboard keeps an outline, which has no light");
    pane.give_the_keyboard(cx, true);
    pane.feed(cx, HIDES);
    assert_eq!(glow_of(&pane, cx), None, "a program that hides the cursor is believed");
    pane.feed(cx, "\x1b[?25h");
    assert!(glow_of(&pane, cx).is_some(), "and the glow is back with the cursor");
    // A cursor that blinks takes its glow with it: the shadow is as lit as the cursor is.
    pane.keys(cx, Keys { glow: true, blink: CursorBlink::On, fade: false, ..Keys::default() });
    pane.draw(cx);
    pass(cx, ms(1_100));
    assert_eq!(pane.cursor_alpha(cx), 0.0, "the blink is at its dark");
    assert_eq!(glow_of(&pane, cx), None, "and so is the glow");
    pass(cx, ms(500));
    assert_eq!(pane.cursor_alpha(cx), 1.0, "the blink is lit again");
    let lit = glow_of(&pane, cx).expect("and the glow is lit with it");
    assert!(near(lit.color.a, glow::STRENGTH), "{lit:?}");
}

#[gpui_kit::test]
fn the_keyboard_that_comes_brightens_the_glow_and_each_frame_it_asks_for_is_its_own(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = quiet_pane(cx);
    pane.keys(cx, glowing());
    pane.give_the_keyboard(cx, false);
    assert_eq!(glow_of(&pane, cx), None);
    pane.give_the_keyboard(cx, true);
    let first = glow_of(&pane, cx).expect("a glow at the arrival");
    let begins = glow::shine(Some(Duration::ZERO));
    assert!(
        near(first.color.a, begins.strength) && near(first.blur, begins.blur) && near(first.spread, begins.spread),
        "the first frame of the keyboard is the first of the flash: {first:?} for {begins:?}"
    );
    assert!(first.blur > glow::BLUR && first.spread > glow::SPREAD, "and the flash is wider than the plain glow: {first:?}");
    assert!(pane.asleep(cx), "a task waits for the first step of the flash");
    let mut at = Duration::ZERO;
    let mut frames = Vec::new();
    let mut was = first;
    while at < ms(2_000) {
        let wakes = pane.wakes(cx);
        pass(cx, ms(1));
        at += ms(1);
        if pane.wakes(cx) == wakes {
            continue;
        }
        let now = glow_of(&pane, cx).expect("a glow in each frame of the flash");
        let due = glow::shine(Some(at));
        assert!(near(now.blur, due.blur) && near(now.spread, due.spread) && near(now.color.a, due.strength), "{at:?}: the frame is given {now:?}, the flash says {due:?}");
        assert!(now.blur <= was.blur + 1e-3 && now.spread <= was.spread + 1e-3, "{at:?}: the flash only goes down: {now:?} after {was:?}");
        was = now;
        frames.push(at);
    }
    let mut steps: Vec<Duration> = (1..=(glow::FLASH.as_millis() as u64 / 16)).map(|step| ms(step * 16)).collect();
    steps.push(glow::FLASH);
    assert_eq!(frames, steps, "a frame at each step of the flash and the last at its end, and nothing in the rest of two seconds");
    assert!(!pane.asleep(cx), "no task sleeps once the flash is over");
    let rest = glow_of(&pane, cx).expect("the glow stays");
    assert!(near(rest.blur, glow::BLUR) && near(rest.spread, glow::SPREAD) && near(rest.color.a, glow::STRENGTH), "the plain glow again: {rest:?}");
}

#[gpui_kit::test]
fn a_pane_with_a_glow_at_rest_asks_for_no_frame(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = quiet_pane(cx);
    pane.keys(cx, glowing());
    assert!(glow_of(&pane, cx).is_some());
    let before = pane.wakes(cx);
    for _ in 0..300 {
        pass(cx, ms(10));
    }
    assert_eq!(pane.wakes(cx), before, "nothing asked for a frame in three seconds");
    assert!(!pane.asleep(cx), "and no task sleeps: the glow that stands still is no motion");
}

#[gpui_kit::test]
fn where_motion_is_not_wanted_the_plain_glow_stays_and_the_flash_is_left_out(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = quiet_pane(cx);
    pane.keys(cx, glowing());
    pane.give_the_keyboard(cx, false);
    assert_eq!(glow_of(&pane, cx), None);
    without_motion(cx, |cx| {
        pane.give_the_keyboard(cx, true);
        let shown = glow_of(&pane, cx).expect("the plain glow stays");
        assert!(near(shown.blur, glow::BLUR) && near(shown.spread, glow::SPREAD) && near(shown.color.a, glow::STRENGTH), "no flash in it: {shown:?}");
        assert!(!pane.asleep(cx), "and no frame is asked for");
    });
}

#[gpui_kit::test]
fn the_window_that_comes_to_the_front_flashes_the_glow_as_the_keyboard_that_comes_does(cx: &mut TestAppContext) {
    let _guard = crate::probe::lock_window();
    let pane = quiet_pane(cx);
    pane.keys(cx, glowing());
    pane.window_in_front(false);
    assert_eq!(glow_of(&pane, cx), None, "a window that is away has an outline");
    pane.window_in_front(true);
    let shown = glow_of(&pane, cx).expect("a glow");
    assert!(shown.blur > glow::BLUR && shown.spread > glow::SPREAD, "the keyboard is back in the pane: the flash: {shown:?}");
}
