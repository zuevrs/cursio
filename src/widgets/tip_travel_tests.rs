//! A tooltip that follows another is the same card, moved on (`tip_travel`, design42 item 4): it begins where the last card was drawn, at the size that card had, and goes
//! to its own place and size on the Soft spring, with no overshoot; one that was not built in a run, or is drawn in another window, or comes after a pause, is a new card
//! and fades in as it always did; where motion is not wanted none of it is made. The numbers of the spring are pinned in `design/springs_tests.rs`.

use super::*;
use tip_travel::{Frame, Voyage};

/// A place and size of a card at `x`, `w` wide.
fn rect(x: f32, w: f32) -> [f32; 4] {
    [x, 40.0, w, 28.0]
}

// The three that take the window lock (`probe::lock_window`) have it in the `offscreen` build only (b2247). Each takes it before it asks `moves()`: a window test that holds it may have motion turned off
// for a while (`tip_travel_lock_tests.rs`).
#[cfg(feature = "offscreen")]
#[test]
fn a_card_takes_the_place_of_the_one_before_it_once_and_only_in_its_window_and_inside_the_warm_window() {
    let _guard = crate::probe::lock_window();
    assert!(moves(), "the test binary wants motion");
    let now = Instant::now();
    // A card that does not follow another takes nothing, and leaves the place as it was for the one that does.
    tip_travel::forget();
    tip_travel::leave(7, rect(100.0, 90.0), now);
    let mut alone = Voyage::default();
    alone.begin(false, 7, now);
    assert!(!alone.travelling(), "a card that was not built in a run is a new card");
    // One that follows takes it, once: the one after it begins from where this one is.
    let (mut first, mut second) = (Voyage::default(), Voyage::default());
    first.begin(true, 7, now + ms(100));
    assert!(first.travelling(), "it follows the card that went 100 ms ago, in its own window");
    second.begin(true, 7, now + ms(100));
    assert!(!second.travelling(), "the place was taken, and it is not the place of a card that is not there");
    // It asks once: a second frame of the same card does not take what a card after it has left.
    tip_travel::leave(7, rect(300.0, 60.0), now);
    first.begin(true, 7, now + ms(110));
    assert!(first.travelling());
    assert!(tip_travel::leave_is_there(), "and what it did not take is still there for the next card");
    // Another window's card is not the card of this one.
    tip_travel::forget();
    tip_travel::leave(7, rect(100.0, 90.0), now);
    let mut elsewhere = Voyage::default();
    elsewhere.begin(true, 8, now + ms(10));
    assert!(!elsewhere.travelling(), "the pointer left one window and came to another: nothing travels between them");
    // The last card went just inside the warm window, and just at the end of it.
    tip_travel::leave(7, rect(100.0, 90.0), now);
    let mut inside = Voyage::default();
    inside.begin(true, 7, now + TIP_WARM - ms(1));
    assert!(inside.travelling(), "a hair inside the warm window it is the same run");
    tip_travel::leave(7, rect(100.0, 90.0), now);
    let mut after = Voyage::default();
    after.begin(true, 7, now + TIP_WARM);
    assert!(!after.travelling(), "at the end of the warm window it is a new card");
    tip_travel::forget();
}

#[cfg(feature = "offscreen")]
#[test]
fn the_card_begins_where_the_last_one_was_at_its_size_and_ends_at_its_own_with_no_overshoot() {
    let _guard = crate::probe::lock_window();
    assert!(moves(), "the test binary wants motion");
    let t0 = Instant::now();
    let (was, here) = (rect(100.0, 90.0), rect(400.0, 150.0));
    tip_travel::forget();
    tip_travel::leave(1, was, t0);
    let mut voyage = Voyage::default();
    voyage.begin(true, 1, t0 + ms(30));
    assert!(voyage.travelling());
    assert_eq!(voyage.size(t0 + ms(30)), None, "its own size is not known before its first frame: it is laid out as it is");
    // The first frame knows where the card is laid out and how big it is: it is not painted, and stands where the other was.
    let first = voyage.frame(here, t0 + ms(30));
    assert_eq!(first, Frame { drawn: was, shown: false, moving: true });
    // The next frames are as big as the glide says, and start at the size of the card that was there.
    let (wide, high) = voyage.size(t0 + ms(31)).expect("it is on its way");
    assert!((wide - 90.0).abs() < 3.0 && (high - 28.0).abs() < 1.0, "at the start it is the old card's size: {wide} x {high}");
    // The place only goes forward and never past its end, and the size goes from one to the other the same way.
    let (mut last, mut peak) = (was[0], was[0]);
    for step in 1..=300u64 {
        let at = t0 + ms(30) + ms(2 * step);
        let frame = voyage.frame(here, at);
        assert!(frame.drawn[0] >= last - 1e-3, "it does not go back: {last} then {}", frame.drawn[0]);
        (last, peak) = (frame.drawn[0], peak.max(frame.drawn[0]));
        if let Some((wide, _)) = voyage.size(at) {
            assert!((90.0 - 0.01..=150.0 + 0.01).contains(&wide), "the width stays between the two: {wide}");
        }
    }
    assert!(peak <= here[0] + 0.01, "it never goes past the control it is for: {peak} of {}", here[0]);
    // After 600 ms it is over: the card is where it is laid out, at the size it has, with no size given to it, and asks for no frame.
    let end = voyage.frame(here, t0 + ms(30) + ms(700));
    assert_eq!(end, Frame { drawn: here, shown: true, moving: false });
    assert!(!voyage.travelling() && voyage.size(t0 + ms(800)).is_none(), "it is a card like any other again");
    // And it is nearly there in a fifth of a second: the glide is the Soft spring, 99 per cent of the way in about 200 ms.
    tip_travel::leave(1, was, t0);
    let mut again = Voyage::default();
    again.begin(true, 1, t0);
    again.frame(here, t0);
    let at_a_fifth = again.frame(here, t0 + ms(240)).drawn[0];
    assert!((here[0] - at_a_fifth).abs() < 0.01 * (here[0] - was[0]) + 0.5, "at 240 ms it is there: {at_a_fifth} of {}", here[0]);
    let at_a_tenth = again.frame(here, t0 + ms(60)).drawn[0];
    assert!(at_a_tenth > was[0] + 0.3 * (here[0] - was[0]), "and well on its way at 60 ms: {at_a_tenth}");
    tip_travel::forget();
}

#[cfg(feature = "offscreen")]
#[test]
fn a_card_that_comes_back_to_where_the_last_one_was_has_nothing_to_travel_and_is_a_new_card() {
    let _guard = crate::probe::lock_window();
    assert!(moves(), "the test binary wants motion");
    let t0 = Instant::now();
    let here = rect(100.0, 90.0);
    tip_travel::forget();
    tip_travel::leave(1, [here[0] + 0.2, here[1], here[2], here[3] - 0.3], t0);
    let mut voyage = Voyage::default();
    voyage.begin(true, 1, t0 + ms(50));
    assert!(voyage.travelling(), "it is asked to follow");
    let frame = voyage.frame(here, t0 + ms(50));
    assert_eq!(frame, Frame { drawn: here, shown: true, moving: false }, "the first frame is the card, painted: it is where the other was");
    assert!(!voyage.travelling(), "so it is a new card and fades in, as it always did");
    tip_travel::forget();
}

#[test]
fn a_card_that_was_never_on_a_voyage_is_drawn_where_it_is_laid_out() {
    let mut voyage = Voyage::default();
    let here = rect(10.0, 50.0);
    assert_eq!(voyage.frame(here, Instant::now()), Frame { drawn: here, shown: true, moving: false });
    assert_eq!(voyage.size(Instant::now()), None);
    assert!(!voyage.travelling());
}

#[cfg(feature = "offscreen")]
mod drawn {
    use super::*;
    use gpui_kit::{AvailableSpace, Bounds, Context, Entity, Render, TestAppContext, point, size};

    /// What the window holds while a tooltip is drawn on its own: its own root is drawn again and again, at the size of the window.
    struct Blank;
    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    /// Whether two boxes are one to the eye.
    fn same(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0)
    }

    /// A tooltip for the control at `on` (left, top, width, height), as an element that hangs its tooltip on itself builds it (`Anchor::hang`).
    fn tip_for(label: &str, on: [f32; 4], cx: &mut gpui_kit::VisualTestContext) -> Entity<Tip> {
        let mut tip = Tip::new(label.to_string().into(), None, None, Theme::new(crate::theme::Appearance::Dark), false);
        let on_bounds = Bounds::new(point(px(on[0]), px(on[1])), size(px(on[2]), px(on[3])));
        tip.beside = Some(Beside { on: on_bounds, corner: point(px(on[0] + on[2] / 2.0), px(on[1] + on[3] / 2.0)), prefer: None });
        let tip = cx.new(|_| tip);
        tip.update(cx, |tip, _| tip_arrives(tip));
        tip
    }

    /// One frame of the window with this tooltip in it, and the box (left, top, width, height) of its card when it was drawn.
    fn frame(cx: &mut gpui_kit::VisualTestContext, tip: &Entity<Tip>) -> Option<[f32; 4]> {
        crate::probe::forget_named("tooltip");
        let view = tip.clone();
        cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), move |_, _| view.into_any_element());
        crate::probe::all().lines().find_map(|line| {
            let (name, rest) = line.split_once(": ")?;
            let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
            (name == "tooltip" && at.len() >= 4).then(|| [at[0], at[1], at[2], at[3]])
        })
    }

    /// The pointer leaves: the card is let go of, and what the window draws is something else.
    fn leave(cx: &mut gpui_kit::VisualTestContext, tip: Entity<Tip>) {
        drop(tip);
        cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), |_, _| div().into_any_element());
        cx.run_until_parked();
    }

    /// A card that is cold (nothing before it) drawn to rest: where it stands and how big it is.
    fn at_rest(cx: &mut gpui_kit::VisualTestContext, label: &str, on: [f32; 4]) -> [f32; 4] {
        advance_clock(TIP_DELAY + ms(900));
        let tip = tip_for(label, on, cx);
        advance_clock(TIP_DELAY + ms(50));
        let mut seen = None;
        for _ in 0..4 {
            seen = frame(cx, &tip).or(seen);
        }
        leave(cx, tip);
        seen.expect("the card was drawn")
    }

    #[gpui_kit::test]
    fn a_tooltip_that_follows_another_glides_from_its_place_and_size_to_its_own_and_one_after_a_pause_comes_where_it_is(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        assert!(moves(), "the test binary wants motion");
        let _clock = step_clock_in_test();
        cx.update(gpui_kit::init);
        let (_, cx) = cx.add_window_view(|_, _| Blank);
        tip_travel::forget();
        // What each card is when it comes alone: two controls along the bar, and words of two lengths.
        let (first_on, second_on) = ([100.0, 20.0, 32.0, 32.0], [520.0, 20.0, 32.0, 32.0]);
        let (one, two) = ("New tab", "Open the files and the changes of the folder");
        let (rest_one, rest_two) = (at_rest(cx, one, first_on), at_rest(cx, two, second_on));
        assert!(rest_two[2] > rest_one[2] + 40.0, "the second says more, so it is wider: {rest_one:?} then {rest_two:?}");
        // The pointer reads the bar: the first card is up, and the second is built as the pointer comes onto its control.
        advance_clock(TIP_DELAY + ms(900));
        let a = tip_for(one, first_on, cx);
        advance_clock(TIP_DELAY + ms(50));
        let mut up = None;
        for _ in 0..4 {
            up = frame(cx, &a).or(up);
        }
        assert!(up.is_some_and(|up| same(up, rest_one)), "the first of a run is where it is, at its size: {up:?}, not {rest_one:?}");
        let b = tip_for(two, second_on, cx);
        assert!(b.read_with(cx, |tip, _| tip.follows && tip.held == Duration::ZERO), "it follows the card that is up, and shows at once");
        leave(cx, a);
        // Its first frame only learns where it is to be and how big; then it is at the old card's place and size, and it is already the new words.
        frame(cx, &b);
        let start = frame(cx, &b).expect("the second frame is drawn");
        assert!((start[0] - rest_one[0]).abs() < 4.0 && (start[2] - rest_one[2]).abs() < 4.0, "at the start it is the old card: {start:?}, it was {rest_one:?}");
        // On the way it is between the two, in place and in size.
        advance_clock(ms(90));
        let middle = frame(cx, &b).expect("drawn on its way");
        // How far of the way from one to the other a number is (the way a card goes depends on where the test's pointer is, so a test does not say which way).
        let along = |from: f32, to: f32, at: f32| (at - from) / (to - from);
        let (place, width) = (along(start[0], rest_two[0], middle[0]), along(rest_one[2], rest_two[2], middle[2]));
        assert!(place > 0.1 && place < 0.97, "half way it is on its way: {start:?} .. {middle:?} .. {rest_two:?}");
        assert!(width > 0.1 && width < 0.97, "and it is between the two sizes: {middle:?}");
        // And in the end it is the card that comes alone to that control.
        advance_clock(ms(700));
        let mut end = None;
        for _ in 0..3 {
            end = frame(cx, &b).or(end);
        }
        let end = end.expect("drawn in the end");
        assert!(same(end, rest_two), "it ends where the card of that control stands: {end:?}, not {rest_two:?}");
        // A card that comes after a pause is a new card, where it is, from its first frame.
        leave(cx, b);
        advance_clock(TIP_WARM + ms(300));
        let c = tip_for(one, first_on, cx);
        advance_clock(TIP_DELAY + ms(50));
        assert!(!c.read_with(cx, |tip, _| tip.follows), "it does not follow a card that went long ago");
        let mut seen = None;
        for _ in 0..4 {
            seen = frame(cx, &c).or(seen);
        }
        assert!(seen.is_some_and(|seen| same(seen, rest_one)), "it is where the card of that control stands, at its size: {seen:?}, not {rest_one:?}");
        leave(cx, c);
        tip_travel::forget();
    }
}
