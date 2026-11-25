//! What moves while an agent works, and where (A829: the work of one agent was told by too many things that move, and the rail's own was a circle).
//!
//! One agent's work was told five times in one window, in three looks of motion: the dots that turned over the corner of the tab's mark, the same
//! dots on the mark in the pane's head, the shimmer of the live line at the end of the Thread, the pill over the field with dots and a shimmer of
//! its own, and, beside the window, the rail's ring. Now ONE thing moves for the Thread that is in front, the live line (`chat_ui::live_line`).
//! The marks of its tab and of its head and the dot of its pill stand as one still dot of the working colour in the box that the dots had, so that
//! nothing jumps when they stop. A tab that is not in front keeps its dots turning, for nothing else tells that it works; an agent in its own
//! screen and a turn that waits to be sent again have no live line, so what tells them goes on moving; and the rail, which has no other word
//! for it, turns the same dots as the tab's mark, so that the product has one kind of motion.
//!
//! The mark of a TAB at work is not the grid any more (b3316, his A1065a; Rex Beta tells the work of a tab by three small dots that light one after the other): `sign`, three dots of
//! 3.5 points in the box of the grid, a turn in 1.2 s, each dot 0.2 s behind the one before it, coming in over 0.18 s. The grid stays where it was for the head, the pill, the
//! rail and the marks of other agents. A tab's tile does not breathe either (`workspace::tab_pulse`): the sign is the one thing that moves for it.
//!
//! `moves_for` is the one rule, a plain function that a test reads; `dots` and `rail_dots` draw what it says. A thing that moves while an agent
//! works is a `Place` here and a row in the table of `look_rules/motion_tests.rs` with its reason.
//!
//! The live line has a mark of its own besides its swept verb (his A991e, the picture `W_A` of `design68_helpers_card_mark_and_work_look_pairs`): `line_mark`, six dots in two
//! columns and three rows that make one turn in 950 ms in six steps, in front of the words while the line speaks and on no other row. It is part of the line's own place,
//! so the Thread in front is still told by ONE thing that moves, and it asks `widgets::moves` and `moves_for(Place::Line, ..)` as the verb does.

use crate::scale::px;
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::{Animation, AnimationExt as _, AnyElement, Div, ElementId, Hsla, IntoElement, ParentElement, Styled, div};
use std::time::Duration;

/// How wide the box of the mark is that tells work, in points: the grid of dots, and the still dot that takes its place in the same box.
pub const MARK: f32 = 12.0;

/// How wide and tall the mark in front of the words of the live line is, in points: the three rows of dots and the two gaps between them fill it, and the two columns stand in
/// the middle of its width.
pub const LINE_MARK: f32 = 14.0;
/// One dot of the mark of the live line, in points: a third of what is left of the box once the two gaps between the three rows are taken out of it.
const LINE_MARK_DOT: f32 = 10.0 / 3.0;
/// The gap between the dots of the mark of the live line, in points.
const LINE_MARK_GAP: f32 = 2.0;
/// How long the mark of the live line takes for one turn: 950 ms, in as many steps as it has dots (Paseo's synced loader, `synced-loader-state.ts`).
pub const LINE_MARK_TURN: Duration = Duration::from_millis(950);
/// How much of each of the six dots (row by row, two to a row) is lit at each of the six steps of a turn: a head that goes round the ring of the dots with a tail of three that
/// fade behind it (1, 0.78, 0.56 and 0.34), the other dots dark. It is the table of Paseo's synced loader, which is the picture's.
pub const LINE_MARK_STEPS: [[f32; 6]; 6] = [
    [1.0, 0.0, 0.78, 0.0, 0.56, 0.34],
    [0.78, 1.0, 0.56, 0.0, 0.34, 0.0],
    [0.56, 0.78, 0.34, 1.0, 0.0, 0.0],
    [0.34, 0.56, 0.0, 0.78, 0.0, 1.0],
    [0.0, 0.34, 0.0, 0.56, 1.0, 0.78],
    [0.0, 0.0, 1.0, 0.34, 0.78, 0.56],
];

/// How many dots the sign of a tab at work has, how wide each is and how far apart they stand, in points. Three of 3.5 and the gap of 1.25 make 13 points in a box of 12: the half
/// point at each end is only air.
pub const SIGN_DOTS: usize = 3;
pub const SIGN_DOT: f32 = 3.5;
const SIGN_GAP: f32 = 1.25;
/// How long the sign takes for one turn, how long a dot is behind the one before it, and how long the sign takes to come in when it first appears (Rex Beta's own numbers).
pub const SIGN_TURN: Duration = Duration::from_millis(1200);
const SIGN_LATE: Duration = Duration::from_millis(200);
pub const SIGN_IN: Duration = Duration::from_millis(180);
/// How clear a dot is at rest and at its height: it rises to the height by a quarter of the turn, falls back by the half, and rests for the other half.
const SIGN_LOW: f32 = 0.3;
const SIGN_HIGH: f32 = 0.85;
const SIGN_UP: f32 = 0.25;
const SIGN_DOWN: f32 = 0.5;

/// Where the window tells that an agent works by something that can move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The mark of a tab: the card in the strip, the row of the list, the line of a tab's busy pane and the chip of folded tabs.
    Tab,
    /// The mark in the head of a pane, and of a floating pane.
    Head,
    /// The dot of the pill on the top edge of the field.
    Pill,
    /// The word of the live line at the end of the Thread, and the mark of six dots in front of it (`line_mark`): the one thing that moves for the Thread in front.
    Line,
    /// The tile of an agent in the rail beside the window. The sliver the rail rests as has no mark of an agent and draws nothing that moves.
    Rail,
    /// The mark of an agent that is not the Thread in front: a helper in the family bar, a card of the pile of parked panes, the chip of a floating pane.
    Elsewhere,
}

impl Place {
    /// Every place, so that a test can ask each of them and the table of `look_rules` can say each.
    #[cfg(test)]
    pub const ALL: [Place; 6] = [Place::Tab, Place::Head, Place::Pill, Place::Line, Place::Rail, Place::Elsewhere];

    /// The word the table of `look_rules/motion_tests.rs` says it by.
    #[cfg(test)]
    pub fn slug(self) -> &'static str {
        match self {
            Place::Tab => "tab",
            Place::Head => "head",
            Place::Pill => "pill",
            Place::Line => "line",
            Place::Rail => "rail",
            Place::Elsewhere => "elsewhere",
        }
    }
}

/// Whether the work told at `place` moves. `in_front` says that the Thread it belongs to is in front with its live line up: the line is then the one
/// thing that moves for it, and the marks of its tab and head and the dot of its pill stand still. Where it is not (a tab at the back, an agent in its
/// own screen, a Thread whose line does not stand because the provider is asked again), the mark is the only thing that tells the work, and it moves.
/// The rail and the marks of other agents have no live line to lean on, and move.
pub fn moves_for(place: Place, in_front: bool) -> bool {
    #[cfg(feature = "offscreen")]
    match drawn_way() {
        DrawnWay::Today => return true,
        DrawnWay::B => return matches!(place, Place::Line | Place::Rail | Place::Elsewhere),
        DrawnWay::A => {}
    }
    match place {
        Place::Line | Place::Rail | Place::Elsewhere => true,
        Place::Tab | Place::Head | Place::Pill => !in_front,
    }
}

/// Which of the three looks that were drawn for the owner a picture takes: `a` is the one built above, `b` leaves every mark of a tab and of a head and the pill
/// still, in front or not, so that only the live line and the rail move, and `today` is what the window did before, every mark moving. Only the build that
/// draws pictures reads it (`CURSIO_WORK_WAY`, `offscreen`), so that the three pictures of one scene come from one program; the app has the one way.
#[cfg(feature = "offscreen")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum DrawnWay {
    A,
    B,
    Today,
}

#[cfg(feature = "offscreen")]
fn drawn_way() -> DrawnWay {
    static WAY: std::sync::OnceLock<DrawnWay> = std::sync::OnceLock::new();
    *WAY.get_or_init(|| match std::env::var("CURSIO_WORK_WAY").as_deref() {
        Ok("b") => DrawnWay::B,
        Ok("today") => DrawnWay::Today,
        _ => DrawnWay::A,
    })
}

/// The word that a box says of its mark, in the probe name: the dots turn, or one dot stands.
fn look_of(turns: bool) -> &'static str {
    if turns { "turning" } else { "still" }
}

/// The mark that stands at the corner of a tile, or beside a name, while its agent works: the grid of dots that turn (for a tab, the sign of three dots, `sign`) where `moves_for` says so and
/// motion is wanted (`widgets::moves`), else one still dot of the same colour in the same box (`widgets::still_dot`). Its probe name is `work-turning-ID` or
/// `work-still-ID` (`work-still-tab-mark-3`), so that a script and a window test read which of the two is drawn; every name of a mark begins with `work-`
/// and is a picture of 12 points, which the walks of the hit areas (`chat_ui::hit_tests`, `workspace::rules_tests::hit_tests`) list as not pressed.
pub fn dots(place: Place, in_front: bool, theme: Theme, id: impl Into<ElementId>) -> AnyElement {
    let id = id.into();
    let turns = widgets::moves() && moves_for(place, in_front);
    // Less motion keeps a slow pulse of the dot's opacity where the grid would have turned (b3406); the name still says `still`, since nothing steps.
    let pulses = !widgets::moves() && moves_for(place, in_front);
    let label = id.clone();
    let mark = match (turns, place) {
        (true, Place::Tab) => sign(theme.working(), id),
        (true, _) => widgets::dot_grid(MARK, theme.working(), id),
        (false, _) if pulses => widgets::quiet(widgets::still_dot_in(MARK, theme.working()), id),
        (false, _) => widgets::still_dot(MARK, theme.working()),
    };
    crate::probe::named(div().flex_none().child(mark), move || format!("work-{}-{label}", look_of(turns))).into_any_element()
}

/// How clear dot `dot` (0 to 2, from the left) of the sign is `elapsed` into the motion clock: it rises from `SIGN_LOW` to `SIGN_HIGH` in the first quarter of its turn, falls back in the
/// second and rests for the other half, each stage eased at both ends; and dot `n` is `n` times `SIGN_LATE` behind the first, so that the light goes along the row.
pub fn sign_level(dot: usize, elapsed: Duration) -> f32 {
    let turn = SIGN_TURN.as_nanos();
    let late = SIGN_LATE.as_nanos() * dot as u128 % turn;
    // A dot whose turn has not begun yet is in the end of the one before it, which is its rest.
    let at = (elapsed.as_nanos() + turn - late) % turn;
    let part = at as f32 / turn as f32;
    let (from, to, share) = if part < SIGN_UP {
        (SIGN_LOW, SIGN_HIGH, part / SIGN_UP)
    } else if part < SIGN_DOWN {
        (SIGN_HIGH, SIGN_LOW, (part - SIGN_UP) / (SIGN_DOWN - SIGN_UP))
    } else {
        (SIGN_LOW, SIGN_LOW, 0.0)
    };
    from + (to - from) * share * share * (3.0 - 2.0 * share)
}

/// The three dots of the sign as they stand at `elapsed`, in `colour`, in the box of the grid (`MARK`).
fn sign_row(colour: Hsla, elapsed: Duration) -> Div {
    div()
        .flex_none()
        .size(px(MARK))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(SIGN_GAP))
        .children((0..SIGN_DOTS).map(|dot| widgets::dot(colour.opacity(sign_level(dot, elapsed)), SIGN_DOT)))
}

/// The sign of a tab at work, drawn where `moves_for` says it moves: a frame is asked for by a timer, `Motion::PULSE_FPS` a second, for as long as it is drawn (the light goes along
/// the row in 1.2 s, and the grid's 12 a second would show it in steps), and not in a run that steps motion by hand, which draws the step of its own clock. It comes in over `SIGN_IN`
/// when it first appears, so that a tab that begins to work does not flash.
pub fn sign(colour: Hsla, id: ElementId) -> AnyElement {
    let row = sign_row(colour, widgets::clock_elapsed());
    let alive = if widgets::step_mode() {
        row.into_any_element()
    } else {
        let ask = Animation::new(SIGN_TURN).repeat().with_max_fps(widgets::Motion::paced(widgets::Motion::PULSE_FPS));
        row.with_animation(ElementId::NamedChild(std::sync::Arc::new(id.clone()), "sign".into()), ask, |row, _| row).into_any_element()
    };
    widgets::eased(widgets::moves(), div().flex_none().child(alive), ElementId::NamedChild(std::sync::Arc::new(id), "sign-in".into()), SIGN_IN, |sign: Div, done| sign.opacity(done))
}

/// The same for the rail, which redraws itself at its own beats (a grid that asked its window for every frame would cost the app more than the rest of
/// the rail): the grid as it stands at `clock`. Less motion keeps the slow pulse of the dot's opacity here as it does in `dots` (b3891), which asks for its own few frames a second. Its probe name is
/// `work-turning-rail` or `work-still-rail`.
pub fn rail_dots(theme: Theme, clock: Duration) -> AnyElement {
    let turns = widgets::moves() && moves_for(Place::Rail, false);
    let pulses = !widgets::moves() && moves_for(Place::Rail, false);
    let mark = if turns {
        widgets::dot_grid_at(MARK, theme.working(), clock)
    } else if pulses {
        widgets::quiet(widgets::still_dot_in(MARK, theme.working()), "work-rail")
    } else {
        widgets::still_dot(MARK, theme.working())
    };
    crate::probe::named(div().flex_none().child(mark), move || format!("work-{}-rail", look_of(turns))).into_any_element()
}

/// Which of the six steps of a turn the mark of the live line is at, when `elapsed` has gone by on the motion clock (`widgets::clock_elapsed`).
pub fn line_mark_step(elapsed: Duration) -> usize {
    let turn = LINE_MARK_TURN.as_millis();
    (elapsed.as_millis() % turn * LINE_MARK_STEPS.len() as u128 / turn) as usize
}

/// The six dots of the mark of the live line as they stand at `step`: each in `colour`, at the share of it that the step lights.
fn line_mark_grid(colour: Hsla, step: usize) -> Div {
    let lit = &LINE_MARK_STEPS[step % LINE_MARK_STEPS.len()];
    let across = 2.0 * LINE_MARK_DOT + LINE_MARK_GAP;
    div().relative().flex_none().size(px(LINE_MARK)).children(lit.iter().enumerate().map(|(dot, share)| {
        let (row, column) = ((dot / 2) as f32, (dot % 2) as f32);
        div()
            .absolute()
            .left(px((LINE_MARK - across) / 2.0 + column * (LINE_MARK_DOT + LINE_MARK_GAP)))
            .top(px(row * (LINE_MARK_DOT + LINE_MARK_GAP)))
            .size(px(LINE_MARK_DOT))
            .rounded_full()
            .bg(colour.opacity(*share))
    }))
}

/// The mark in front of the words of the live line, drawn by the line while it speaks and on no other row (his A991e): six dots, two by three, that make a turn in 950 ms in six
/// steps, in `colour` (the line's own ink). It turns where `moves_for(Place::Line, ..)` says so and motion is wanted (`widgets::moves`); everywhere else, in reduced motion and in
/// a scripted run, it stands at its first step in the same box, so that nothing beside it moves when it stops. A run that steps motion by hand draws the step of its own clock in
/// each frame it draws. Its probe names are `chat-live-mark-turning` or `chat-live-mark-still`, and `chat-live-mark-step-N` for the step it stands at, which a script and a
/// window test read.
pub fn line_mark(colour: Hsla) -> AnyElement {
    let turns = widgets::moves() && moves_for(Place::Line, true);
    let step = if turns { line_mark_step(widgets::clock_elapsed()) } else { 0 };
    let grid = line_mark_grid(colour, step);
    let mark = if turns && !widgets::step_mode() {
        // The mark changes about six times in 950 ms and a display refreshes 60 or 120: a timer asks for the next frame (`Motion::DOT_FPS`) and not the refresh, for as long as it is drawn.
        let ask = Animation::new(LINE_MARK_TURN).repeat().with_max_fps(widgets::Motion::paced(widgets::Motion::DOT_FPS));
        grid.with_animation("chat-live-mark-turn", ask, |grid, _| grid).into_any_element()
    } else {
        grid.into_any_element()
    };
    let named = crate::probe::named(div().flex_none().child(mark), move || format!("chat-live-mark-{}", look_of(turns)));
    crate::probe::named(named, move || format!("chat-live-mark-step-{step}")).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "offscreen")]
    use crate::theme::{Appearance, Theme};
    #[cfg(feature = "offscreen")]
    use gpui_kit::test::TestWindowExt as _;
    #[cfg(feature = "offscreen")]
    use gpui_kit::{AppContext as _, Context, Render, TestAppContext, Window, WindowOptions};

    /// The marks side by side in one window: the dots that turn, the dot that stands in their place, and the rail's.
    #[cfg(feature = "offscreen")]
    struct Side;

    #[cfg(feature = "offscreen")]
    impl Render for Side {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let theme = Theme::new(Appearance::Dark);
            div()
                .flex()
                .items_center()
                .gap(gpui_kit::px(8.0))
                .child(dots(Place::Tab, false, theme, "side-back"))
                .child(dots(Place::Tab, true, theme, "side-front"))
                .child(rail_dots(theme, Duration::from_millis(350)))
        }
    }

    /// Nothing jumps when a mark stops: the dot that stands still is in the box of the dots that turn, whichever of the three draws it.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_dot_that_stands_still_takes_the_box_of_the_dots_that_turn(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(false);
            widgets::follow_the_system(cx);
        });
        if !widgets::moves() {
            eprintln!("work_motion: this run does not show motion (a scripted run); the box of the dots that turn is not drawn");
            return;
        }
        let (handle, _view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Side)).expect("a window"));
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        for name in ["work-turning-side-back", "work-still-side-front", "work-turning-rail"] {
            let (_, _, width, height, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
            assert_eq!((width, height), (MARK, MARK), "{name} has the box of a mark");
        }
        let (back, front) = (crate::probe::drawn_of("work-turning-side-back"), crate::probe::drawn_of("work-still-side-front"));
        assert_eq!(back.map(|(_, y, _, h, ..)| (y, h)), front.map(|(_, y, _, h, ..)| (y, h)), "on one line, the same height");
    }

    #[test]
    fn for_the_thread_in_front_one_thing_moves_and_it_is_the_live_line() {
        let moving: Vec<&str> = Place::ALL.iter().filter(|place| moves_for(**place, true)).map(|place| place.slug()).collect();
        assert_eq!(moving, ["line", "rail", "elsewhere"], "in front: the line, and what has no line to lean on (the rail, the marks of other agents)");
    }

    #[test]
    fn where_the_thread_is_not_in_front_every_place_that_tells_its_work_moves() {
        for place in Place::ALL {
            assert!(moves_for(place, false), "{} moves where no live line is up for the Thread", place.slug());
        }
    }

    #[test]
    fn the_places_that_stop_for_the_front_thread_are_the_tab_the_head_and_the_pill_and_no_others() {
        let stops: Vec<&str> = Place::ALL.iter().filter(|place| moves_for(**place, false) && !moves_for(**place, true)).map(|place| place.slug()).collect();
        assert_eq!(stops, ["tab", "head", "pill"]);
    }

    #[test]
    fn the_mark_of_the_line_is_fourteen_points_of_two_columns_and_three_rows_that_turn_once_in_950_milliseconds() {
        assert_eq!((LINE_MARK, LINE_MARK_GAP, LINE_MARK_TURN), (14.0, 2.0, Duration::from_millis(950)), "his A991e: 14 points in all, gap 2, a turn per 950 ms");
        assert!((3.0 * LINE_MARK_DOT + 2.0 * LINE_MARK_GAP - LINE_MARK).abs() < 1e-4, "three rows of dots and the two gaps between them fill the box: the dot is {LINE_MARK_DOT}");
        assert!((LINE_MARK_DOT - 3.33).abs() < 0.01, "the dot is 3.33 points");
        assert_eq!(LINE_MARK_STEPS.len(), 6, "six steps, one for each dot");
    }

    #[test]
    fn the_head_of_the_mark_goes_once_round_the_ring_of_its_six_dots_and_fades_behind_it() {
        // The dots are counted row by row, two to a row: 0 1 / 2 3 / 4 5. A head that goes round the ring is at 0, 1, 3, 5, 4, 2 in turn.
        let heads: Vec<usize> = LINE_MARK_STEPS.iter().map(|lit| lit.iter().position(|share| *share == 1.0).expect("each step has a head")).collect();
        assert_eq!(heads, [0, 1, 3, 5, 4, 2], "the head goes round the ring and every dot is the head once");
        for (step, lit) in LINE_MARK_STEPS.iter().enumerate() {
            assert_eq!(lit.iter().filter(|share| **share == 1.0).count(), 1, "step {step}: one head");
            let mut tail: Vec<f32> = lit.iter().copied().filter(|share| *share > 0.0 && *share < 1.0).collect();
            tail.sort_by(|a, b| b.total_cmp(a));
            assert_eq!(tail, [0.78, 0.56, 0.34], "step {step}: a tail of three that fades behind the head");
        }
    }

    #[test]
    fn the_mark_takes_the_next_step_every_158_milliseconds_and_the_first_again_after_950() {
        let at = |ms: u64| line_mark_step(Duration::from_millis(ms));
        assert_eq!((at(0), at(158)), (0, 0), "a step is 950 / 6 = 158.33 ms long");
        assert_eq!((at(159), at(316)), (1, 1));
        assert_eq!((at(317), at(474)), (2, 2));
        assert_eq!((at(475), at(633)), (3, 3));
        assert_eq!((at(634), at(791)), (4, 4));
        assert_eq!((at(792), at(949)), (5, 5));
        assert_eq!((at(950), at(1900), at(1900 + 159)), (0, 0, 1), "and it goes on, turn after turn");
    }

    fn turn(share: f32) -> Duration {
        SIGN_TURN.mul_f32(share)
    }

    #[test]
    fn a_dot_of_the_sign_rises_in_the_first_quarter_of_the_turn_falls_in_the_second_and_rests_for_the_other_half() {
        assert_eq!(sign_level(0, turn(0.0)), SIGN_LOW);
        assert!((sign_level(0, turn(0.25)) - SIGN_HIGH).abs() < 1e-5, "a quarter of the turn is the top: {}", sign_level(0, turn(0.25)));
        assert!((sign_level(0, turn(0.5)) - SIGN_LOW).abs() < 1e-5, "and half of it is back at rest");
        for share in [0.55, 0.6, 0.7, 0.8, 0.9, 0.99] {
            assert_eq!(sign_level(0, turn(share)), SIGN_LOW, "at {share} of the turn the dot rests");
        }
        assert_eq!(sign_level(0, SIGN_TURN), sign_level(0, Duration::ZERO), "the turn comes round");
    }

    #[test]
    fn each_dot_of_the_sign_is_behind_the_one_before_it_by_the_same_time() {
        for millis in (0..2500).step_by(11) {
            let at = Duration::from_millis(millis);
            assert_eq!(sign_level(1, at + SIGN_LATE), sign_level(0, at), "{millis}");
            assert_eq!(sign_level(2, at + SIGN_LATE * 2), sign_level(0, at), "{millis}");
        }
    }

    #[test]
    fn the_light_goes_along_the_row_from_the_first_dot_to_the_last_and_no_dot_leaves_its_range() {
        let top = |at: Duration| (0..SIGN_DOTS).max_by(|a, b| sign_level(*a, at).total_cmp(&sign_level(*b, at))).expect("the sign has dots");
        let peak = turn(0.25);
        assert_eq!((top(peak), top(peak + SIGN_LATE), top(peak + SIGN_LATE * 2)), (0, 1, 2), "the brightest dot is the first, then the second, then the third");
        for dot in 0..SIGN_DOTS {
            for millis in (0..3000).step_by(7) {
                let level = sign_level(dot, Duration::from_millis(millis));
                assert!((SIGN_LOW - 1e-6..=SIGN_HIGH + 1e-6).contains(&level), "dot {dot} at {millis} ms is {level}");
            }
        }
    }

    #[test]
    fn each_place_has_its_own_word_and_it_is_plain_lower_case() {
        let mut words: Vec<&str> = Place::ALL.iter().map(|place| place.slug()).collect();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), Place::ALL.len());
        assert!(words.iter().all(|word| word.chars().all(|c| c.is_ascii_lowercase())));
    }
}
