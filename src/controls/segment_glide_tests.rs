//! The pill of a row of choices (`segment_glide`): where it is at any moment of its move, as data, and what a window draws of it. The numbers of the spring are pinned
//! in `design/springs_tests.rs`; here is only what the pill does with them.

use super::segment_glide::{Box4, Pill};
use crate::design::springs::{self, Glide};
use crate::widgets;
use std::time::{Duration, Instant};
use crate::testkit::small::after;

/// The first of two choices and the second, which is wider (`Chat` and `Terminal`), in points from the corner of the track.
const ONE: Box4 = [2.0, 2.0, 60.0, 24.0];
const TWO: Box4 = [64.0, 2.0, 90.0, 24.0];

/// How long the move from one choice to the other takes to be over.
fn run() -> Duration {
    Glide::between(springs::SOFT, ONE, TWO, Instant::now()).run()
}

fn near(a: Box4, b: Box4) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
}

#[test]
fn the_first_choice_of_a_track_is_where_it_stands_and_nothing_slides_in() {
    let start = Instant::now();
    let mut pill = Pill::default();
    assert_eq!(pill.follow(1, ONE, start), ONE);
    assert!(pill.at_rest(start), "a pill that has nowhere to go is at rest");
    assert!(!pill.wants_frame(start), "and asks for no frame");
}

#[test]
fn another_choice_sends_the_pill_from_where_it_is_to_the_new_choice_in_width_and_place_together_and_it_ends_on_it() {
    // The window lock first, where there are windows: a window test that holds it may have motion turned off for a while (`probe/motion_lock_order_tests.rs`).
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    // The frame in which the other is chosen draws the pill where it was.
    assert!(near(pill.follow(2, TWO, start), ONE));
    assert!(!pill.at_rest(start) && pill.wants_frame(start), "it is on its way and the window is drawn again for it");
    // On the way it is between the two, in its place and in its width.
    let middle = pill.follow(2, TWO, after(start, 70));
    assert!(middle[0] > ONE[0] + 1.0 && middle[0] < TWO[0] - 1.0, "between the places: {middle:?}");
    assert!(middle[2] > ONE[2] + 1.0 && middle[2] < TWO[2] - 1.0, "between the widths: {middle:?}");
    assert_eq!((middle[1], middle[3]), (ONE[1], ONE[3]), "and as tall as it was");
    // At the end of its time it is the new choice to the bit, and at rest.
    let end = start + run() + Duration::from_millis(1);
    assert_eq!(pill.follow(2, TWO, end), TWO);
    assert!(pill.at_rest(end) && !pill.wants_frame(end));
}

#[test]
fn the_move_has_the_spring_of_the_table_and_no_curve_of_its_own() {
    // The window lock first, as the test above does: a window test that holds it may have motion turned off or the clock stepped for a while, and a pill that is asked about
    // in the middle of its move would then be at its end (the two tests below take it for the same reason).
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    pill.follow(2, TWO, start);
    let table = Glide::between(springs::SOFT, ONE, TWO, start);
    for millis in [20, 60, 120, 200] {
        let at = after(start, millis);
        assert!(near(pill.follow(2, TWO, at), table.drawn(at)), "{millis} ms after it began");
    }
}

#[test]
fn where_motion_is_not_wanted_the_pill_is_on_the_new_choice_at_once() {
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    widgets::still(|| {
        assert_eq!(pill.follow(2, TWO, start), TWO, "at the very moment it is chosen");
        assert!(pill.at_rest(start), "and at rest, so that it is drawn as the choice itself");
        assert!(!pill.wants_frame(start), "and no frame is asked for");
    });
}

#[test]
fn a_choice_chosen_on_the_way_turns_the_pill_and_it_does_not_begin_again() {
    // The window lock first, for the reason that the test of the spring gives.
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    pill.follow(2, TWO, start);
    let turn = after(start, 60);
    let before = pill.follow(2, TWO, turn);
    assert!(before[0] > ONE[0] + 1.0, "it is on its way to the second: {before:?}");
    // At the moment of the turn it is where it was, and not at the first choice or at the second.
    assert!(near(pill.follow(1, ONE, turn), before), "the pill does not jump when the choice is put back");
    // And it comes to the first.
    let end = turn + run() + Duration::from_millis(400);
    assert_eq!(pill.follow(1, ONE, end), ONE);
}

#[test]
fn the_same_choice_at_another_place_is_a_track_laid_out_again_and_the_pill_stands_there_at_once() {
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    let moved = [10.0, 2.0, 60.0, 24.0];
    assert_eq!(pill.follow(1, moved, after(start, 5)), moved, "a window made wider moves nothing in slow motion");
    assert!(pill.at_rest(after(start, 5)));
}

#[test]
fn a_choice_that_is_laid_out_again_while_the_pill_is_on_its_way_is_where_the_move_ends() {
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    pill.follow(2, TWO, start);
    let wider = [64.0, 2.0, 110.0, 24.0];
    pill.follow(2, wider, after(start, 40));
    let end = start + run() + Duration::from_millis(400);
    assert_eq!(pill.follow(2, wider, end), wider);
}

#[test]
fn a_track_with_no_choice_chosen_forgets_the_pill_and_the_next_choice_is_where_it_stands() {
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    pill.forget();
    assert_eq!(pill.follow(2, TWO, start), TWO, "nothing slides from a pill that was gone");
    assert!(pill.at_rest(start));
}

#[test]
fn a_pill_asks_for_frames_only_while_it_is_on_its_way() {
    // The window lock first, for the reason that the test of the spring gives.
    #[cfg(feature = "offscreen")]
    let _guard = crate::probe::lock_window();
    assert!(widgets::moves(), "the test binary wants motion");
    let start = Instant::now();
    let mut pill = Pill::default();
    pill.follow(1, ONE, start);
    pill.follow(2, TWO, start);
    assert!(pill.wants_frame(after(start, 10)));
    assert!(pill.wants_frame(after(start, 100)));
    assert!(!pill.wants_frame(start + run() + Duration::from_millis(50)), "at the end it asks for nothing");
}

/// The pictures of a window: the pill under the choices of a row, drawn from the choice's own pill (its box with `SEGMENT_INSET` less above and below) when it is at rest and in between while it moves.
#[cfg(feature = "offscreen")]
mod window {
    use super::super::segment_glide::take_painted;
    use super::super::{SEGMENT_INSET, segment, segmented};
    use crate::gpui::AppContext as _;
    use crate::theme::Theme;
    use crate::widgets::{advance_clock, step_clock_in_test};
    use gpui_kit::{AnyElement, AvailableSpace, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px};
    use std::time::Duration;

    fn dark() -> Theme {
        Theme::new(crate::theme::Appearance::Dark)
    }

    struct Blank;

    impl Render for Blank {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    const LABELS: [&str; 3] = ["Chat", "Terminal", "Split"];

    /// A track of three choices with `chosen` chosen, the choices named `{tag}-N`.
    fn row(theme: Theme, tag: &'static str, chosen: usize) -> gpui_kit::Div {
        let mut track = segmented(theme);
        for (ix, label) in LABELS.into_iter().enumerate() {
            track = track.child(crate::probe::named(segment((tag, ix), label, ix == chosen, theme), move || format!("{tag}-{ix}")));
        }
        track
    }

    /// A view that holds the rows to draw. A track keeps its place in the state of the window, under the view that draws it, so a test draws the
    /// one view again and again, as the app's window does, and never a new one for each frame.
    struct Stage {
        rows: Box<dyn Fn() -> Vec<gpui_kit::Div>>,
    }

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().p(px(20.0)).flex().flex_col().gap(px(30.0)).children((self.rows)())
        }
    }

    /// A window with its one view of rows.
    struct Screen<'a> {
        cx: &'a mut VisualTestContext,
        stage: Entity<Stage>,
    }

    impl Screen<'_> {
        /// One frame with these rows (a column, as many as are given), drawn after the fills that the last frame painted were taken.
        fn frame(&mut self, rows: impl Fn() -> Vec<gpui_kit::Div> + 'static) -> Vec<(bool, Bounds<Pixels>)> {
            take_painted();
            self.stage.update(self.cx, |stage, _| stage.rows = Box::new(rows));
            let stage = self.stage.clone();
            self.cx.draw(point(px(0.0), px(0.0)), AvailableSpace::min_size(), move |_, _| -> AnyElement { stage.into_any_element() });
            take_painted()
        }
    }

    /// The box that a named choice was drawn in.
    fn box_of(name: &str) -> [f32; 4] {
        let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
        [x, y, w, h]
    }

    fn of(at: Bounds<Pixels>) -> [f32; 4] {
        [f32::from(at.origin.x), f32::from(at.origin.y), f32::from(at.size.width), f32::from(at.size.height)]
    }

    /// The pill of a choice drawn in `choice`: its width and place along the track, and the track's inset less above and below.
    fn pill_of(choice: [f32; 4]) -> [f32; 4] {
        [choice[0], choice[1] + SEGMENT_INSET, choice[2], choice[3] - 2.0 * SEGMENT_INSET]
    }

    fn same(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
    }

    fn open(cx: &mut TestAppContext) -> Screen<'_> {
        cx.update(gpui_kit::init);
        let (_, cx) = cx.add_window_view(|_, _| Blank);
        let stage = cx.new(|_| Stage { rows: Box::new(Vec::new) });
        Screen { cx, stage }
    }

    #[gpui_kit::test]
    fn the_pill_stands_on_the_chosen_choice_slides_to_the_next_one_and_is_the_choice_itself_where_motion_is_not_wanted(cx: &mut TestAppContext) {
        // The window lock first: a window test that holds it may have motion turned off for a while (`probe/motion_lock_order_tests.rs`).
        let _guard = crate::probe::lock_window();
        assert!(crate::widgets::moves(), "the test binary wants motion");
        let _clock = step_clock_in_test();
        let theme = dark();
        let mut screen = open(cx);
        // At rest it is the pill of the chosen choice, painted once by the track and by no choice.
        screen.frame(move || vec![row(theme, "glide-a", 0)]);
        let rest = screen.frame(move || vec![row(theme, "glide-a", 0)]);
        assert_eq!(rest.len(), 1, "one fill: {rest:?}");
        let one = pill_of(box_of("glide-a-0"));
        assert!(rest[0].0 && same(of(rest[0].1), one), "the track's pill is the pill of the choice: {:?} and {one:?}", rest[0]);
        // The frame in which the second is chosen draws the pill where it was, and a little later it is between the two.
        let began = screen.frame(move || vec![row(theme, "glide-a", 1)]);
        assert!(began[0].0 && same(of(began[0].1), one), "it has not moved yet: {:?} and {one:?}", began[0]);
        advance_clock(Duration::from_millis(70));
        let middle = of(screen.frame(move || vec![row(theme, "glide-a", 1)])[0].1);
        let two = pill_of(box_of("glide-a-1"));
        assert!(middle[0] > one[0] + 1.0 && middle[0] < two[0] - 1.0, "on its way: {one:?} .. {middle:?} .. {two:?}");
        assert!(middle[2] > one[2].min(two[2]) && middle[2] < one[2].max(two[2]), "the width goes with the place: {middle:?}");
        // At the end it is the pill of the second choice, as the layout gave it.
        advance_clock(Duration::from_millis(900));
        screen.frame(move || vec![row(theme, "glide-a", 1)]);
        let end = screen.frame(move || vec![row(theme, "glide-a", 1)]);
        assert!(same(of(end[0].1), two), "it ends on the second: {:?} and {two:?}", end[0]);
        // Where motion is not wanted it is on the third at once.
        let still = crate::widgets::still(|| screen.frame(move || vec![row(theme, "glide-a", 2)]));
        assert!(still[0].0 && same(of(still[0].1), pill_of(box_of("glide-a-2"))), "at once: {:?} and {:?}", still[0], box_of("glide-a-2"));
    }

    #[gpui_kit::test]
    fn two_tracks_made_by_one_line_are_two_and_each_is_at_rest_on_its_own_choice(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let _clock = step_clock_in_test();
        let theme = dark();
        let mut screen = open(cx);
        let two = move || vec![row(theme, "glide-b", 0), row(theme, "glide-c", 2)];
        screen.frame(two);
        for _ in 0..3 {
            advance_clock(Duration::from_millis(50));
            let painted = screen.frame(two);
            assert_eq!(painted.len(), 2, "a pill for each track: {painted:?}");
            assert!(
                same(of(painted[0].1), pill_of(box_of("glide-b-0"))) && same(of(painted[1].1), pill_of(box_of("glide-c-2"))),
                "each on its own choice, at rest, however often it is drawn: {painted:?}"
            );
        }
    }

    #[gpui_kit::test]
    fn a_chosen_choice_that_stands_in_no_track_fills_itself_and_two_chosen_in_one_track_fill_themselves(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        let theme = dark();
        let mut screen = open(cx);
        let alone = screen.frame(move || vec![div().child(crate::probe::named(segment(("glide-d", 0usize), "Alone", true, theme), || "glide-d-0".to_string()))]);
        assert_eq!(alone.len(), 1, "{alone:?}");
        assert!(!alone[0].0 && same(of(alone[0].1), pill_of(box_of("glide-d-0"))), "it is its own fill: {:?} and {:?}", alone[0], box_of("glide-d-0"));
        let both = screen.frame(move || {
            vec![div().child(
                segmented(theme)
                    .child(crate::probe::named(segment(("glide-e", 0usize), "One", true, theme), || "glide-e-0".to_string()))
                    .child(crate::probe::named(segment(("glide-e", 1usize), "Two", true, theme), || "glide-e-1".to_string())),
            )]
        });
        assert_eq!(both.len(), 2, "{both:?}");
        assert!(both.iter().all(|(pill, _)| !pill), "no pill carries two choices: {both:?}");
    }
}
