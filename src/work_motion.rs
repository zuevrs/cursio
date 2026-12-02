//! What moves while an agent works, and where (A829: the work of one agent was told by too many things that move, and the rail's own was a circle).
//!
//! One agent's work was told five times in one window, in three looks of motion: the dots that turned over the corner of the tab's mark, the same
//! dots on the mark in the pane's head, the shimmer of the live line at the end of the Thread, the pill over the field with dots and a shimmer of
//! its own, and, beside the window, the rail's ring. Now ONE thing moves for the Thread that is in front, the live line (`chat_ui::live_line`).
//! The marks of its tab and of its head and the dot of its pill stand still in the box that the mark had, so that nothing jumps when it stops. A tab
//! that is not in front keeps its sign turning, for nothing else tells that it works; an agent in its own screen and a turn that waits to be sent again
//! have no live line, so what tells them goes on moving; and the rail, which has no other word for it, moves the same mark as the others, so that the
//! product has one kind of motion.
//!
//! The mark is the creature of the app's own mark (`pebble`: its outline with the two eyes cut out of it), in the ink of work, and it is ONE: the same creature on the live line,
//! in the head of a pane, in the pill, in the rail, on the card of a review and on the eye under a turn that is reviewed. It is alive in one loop of less than two seconds
//! (`CREATURE_LOOP`): its eyes look to one side and then to the other and shut for a blink, and its body never changes. Where motion is not wanted it stands still in the same box,
//! looking ahead (`Eyes::AHEAD`); where the system asks for less motion it stands so and its ink pulses slowly (`widgets::quiet`), as the dot that it took the place of did.
//!
//! The mark of a TAB at work is not the creature (b3316, his A1065a; Rex Beta tells the work of a tab by three small dots that light one after the other): `sign`, three dots of
//! 3.5 points in the box of the mark, a turn in 1.2 s, each dot 0.2 s behind the one before it, coming in over 0.18 s. A tab's tile does not breathe either (`workspace::tab_pulse`):
//! the sign is the one thing that moves for it.
//!
//! `moves_for` is the one rule, a plain function that a test reads; `dots` and `rail_dots` draw what it says. A thing that moves while an agent
//! works is a `Place` here and a row in the table of `look_rules/motion_tests.rs` with its reason.
//!
//! The live line has a mark of its own besides its swept verb: `line_mark`, the creature at `LINE_MARK` in front of the words while the line speaks and on no other row. It is part of the
//! line's own place, so the Thread in front is still told by ONE thing that moves, and it asks `widgets::moves` and `moves_for(Place::Line, ..)` as the verb does.

use crate::pebble;
use crate::scale::px;
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::{Animation, AnimationExt as _, AnyElement, Bounds, Div, ElementId, FillOptions, Hsla, IntoElement, ParentElement, PathBuilder, PathStyle, Pixels, Point, Styled, Window, div, point};
use std::time::Duration;

/// How wide the box of the mark that tells work is, in points: the creature, the sign of a tab and the creature that stands still in their place.
pub const MARK: f32 = 12.0;

/// How wide and tall the mark in front of the words of the live line is, in points: the creature stands in it, as tall as it, and a little wider than it is across.
pub const LINE_MARK: f32 = 14.0;

/// How long one loop of the creature takes, the most that a loop may take: the eyes look to the left, then to the right, and shut for a blink, and the loop begins again.
pub const CREATURE_LOOP: Duration = Duration::from_millis(1900);

/// How far the eyes go to a side, in the points of the pebble's canvas: the pebble is about twelve across, and an eye is 1.8 across, so that an eye that looks to a side is still well inside it.
const LOOK_REACH: f64 = 1.6;

/// How much of their length the eyes keep when they are shut: a blink leaves a line, so that the creature does not lose its face.
const SHUT: f32 = 0.08;

/// The loop of the eyes, as the stops it passes: when (in milliseconds into the loop), where the eyes look then (-1 is all the way to the left, 1 all the way to the right) and how much of
/// their length is open (1 is open, `SHUT` is a blink). Between two stops the eyes are eased from the one to the next; the last stop is the first again, `CREATURE_LOOP` later.
const LOOP: [(u64, f32, f32); 11] = [
    (0, 0.0, 1.0),
    (300, 0.0, 1.0),
    (450, -1.0, 1.0),
    (850, -1.0, 1.0),
    (1100, 1.0, 1.0),
    (1450, 1.0, 1.0),
    (1550, 0.0, 1.0),
    (1650, 0.0, 1.0),
    (1710, 0.0, SHUT),
    (1810, 0.0, SHUT),
    (1900, 0.0, 1.0),
];

/// How the eyes of the creature stand at a moment: which way they look (-1 to the left, 1 to the right, 0 ahead) and how much of their length is open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eyes {
    pub look: f32,
    pub open: f32,
}

impl Eyes {
    /// Looking ahead and open: how the creature stands where it does not move, and where its loop begins.
    pub const AHEAD: Eyes = Eyes { look: 0.0, open: 1.0 };

    /// The word that a probe says of the eyes, so that a script and a window test read how they stand: `shut` while they blink, `left` and `right` while they look to a side, `ahead` else.
    pub fn word(self) -> &'static str {
        if self.open < 0.5 {
            "shut"
        } else if self.look <= -0.5 {
            "left"
        } else if self.look >= 0.5 {
            "right"
        } else {
            "ahead"
        }
    }
}

/// How the eyes stand `elapsed` into the motion clock (`widgets::clock_elapsed`): the loop goes round every `CREATURE_LOOP`, and between two of its stops the eyes ease from the one to the next.
pub fn eyes_at(elapsed: Duration) -> Eyes {
    let at = (elapsed.as_nanos() % CREATURE_LOOP.as_nanos()) as f64 / 1_000_000.0;
    let next = LOOP.iter().position(|(time, ..)| *time as f64 > at).unwrap_or(LOOP.len() - 1).max(1);
    let (from, to) = (LOOP[next - 1], LOOP[next]);
    let share = ((at - from.0 as f64) / (to.0 - from.0) as f64).clamp(0.0, 1.0) as f32;
    let eased = share * share * (3.0 - 2.0 * share);
    Eyes { look: from.1 + (to.1 - from.1) * eased, open: from.2 + (to.2 - from.2) * eased }
}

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
    /// The word of the live line at the end of the Thread, and the creature in front of it (`line_mark`): the one thing that moves for the Thread in front.
    Line,
    /// The tile of an agent in the rail beside the window. The sliver the rail rests as has no mark of an agent and draws nothing that moves.
    Rail,
    /// The mark of an agent that is not the Thread in front: a helper in the family bar, a card of the pile of parked panes, the chip of a floating pane.
    Elsewhere,
    /// The head of the card of a review that reads, and the eye under the turn that is reviewed: the reviewer is another agent at work, whom no live line of the Thread tells, so the
    /// creature moves there wherever the Thread stands.
    Review,
}

impl Place {
    /// Every place, so that a test can ask each of them and the table of `look_rules` can say each.
    #[cfg(test)]
    pub const ALL: [Place; 7] = [Place::Tab, Place::Head, Place::Pill, Place::Line, Place::Rail, Place::Elsewhere, Place::Review];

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
            Place::Review => "review",
        }
    }
}

/// Whether the work told at `place` moves. `in_front` says that the Thread it belongs to is in front with its live line up: the line is then the one
/// thing that moves for it, and the marks of its tab and head and the dot of its pill stand still. Where it is not (a tab at the back, an agent in its
/// own screen, a Thread whose line does not stand because the provider is asked again), the mark is the only thing that tells the work, and it moves.
/// The rail, the marks of other agents and the card of a review have no live line to lean on, and move.
pub fn moves_for(place: Place, in_front: bool) -> bool {
    #[cfg(feature = "offscreen")]
    match drawn_way() {
        DrawnWay::Today => return true,
        DrawnWay::B => return matches!(place, Place::Line | Place::Rail | Place::Elsewhere | Place::Review),
        DrawnWay::A => {}
    }
    match place {
        Place::Line | Place::Rail | Place::Elsewhere | Place::Review => true,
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

/// The word that a box says of its mark, in the probe name: the creature moves, or it stands still.
fn look_of(turns: bool) -> &'static str {
    if turns { "turning" } else { "still" }
}

/// The creature's body, as one closed line of the pebble's canvas, made once: the outline that the menu bar and the launch reveal draw is the same.
fn body() -> &'static [(f32, f32)] {
    static BODY: std::sync::OnceLock<Vec<(f32, f32)>> = std::sync::OnceLock::new();
    BODY.get_or_init(pebble::outline)
}

/// The creature drawn in `bounds`, in `colour`, with its eyes as `eyes` say: the outline of the pebble and the two eyes cut out of it (filled by the rule of odd and even, as the launch reveal
/// fills it), as tall as the box and in the middle of it. The outline is the same at every moment; only the eyes are not.
fn paint_creature(bounds: Bounds<Pixels>, colour: Hsla, eyes: Eyes, window: &mut Window) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if width < 1.0 || height < 1.0 {
        return;
    }
    let unit = width.min(height) / pebble::HEIGHT;
    let (middle_x, middle_y) = (f32::from(bounds.origin.x) + width / 2.0, f32::from(bounds.origin.y) + height / 2.0);
    let put = |line: &[(f32, f32)]| -> Vec<Point<Pixels>> {
        line.iter().map(|&(x, y)| point(gpui_kit::px(middle_x + (x - pebble::MIDDLE.0) * unit), gpui_kit::px(middle_y + (pebble::MIDDLE.1 - y) * unit))).collect()
    };
    let mut path = PathBuilder::fill().with_style(PathStyle::Fill(FillOptions::even_odd()));
    path.add_polygon(&put(body()), true);
    for (x, y, length, across, lean) in pebble::MARK_EYES {
        let eye = (x + f64::from(eyes.look) * LOOK_REACH, y, length, across, lean);
        path.add_polygon(&put(&pebble::pill(eye, eyes.open)), true);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// The creature in a box of `size` points, with its eyes as they are told: the box is as it is whether the creature moves or not.
fn creature(size: f32, colour: Hsla, eyes: Eyes) -> Div {
    div().relative().flex_none().size(px(size)).child(gpui_kit::canvas(|_, _, _| {}, move |bounds, (), window, _| paint_creature(bounds, colour, eyes, window)).absolute().size_full())
}

/// The creature that is alive: its eyes as `eyes` say, which the caller took from the motion clock for this frame (`eyes_at`), and the frames that come after asked for by a timer,
/// `Motion::PULSE_FPS` a second, for as long as it is drawn (the eyes go from one side to the other in a quarter of a second, and a display's refresh is more than that is worth). A run that
/// steps motion by hand asks for none and draws the pose of its own clock in each frame it draws.
fn alive(size: f32, colour: Hsla, eyes: Eyes, id: ElementId) -> AnyElement {
    let creature = creature(size, colour, eyes);
    if widgets::step_mode() {
        return creature.into_any_element();
    }
    let ask = Animation::new(CREATURE_LOOP).repeat().with_max_fps(widgets::Motion::paced(widgets::Motion::PULSE_FPS));
    creature.with_animation(ElementId::NamedChild(std::sync::Arc::new(id), "creature".into()), ask, |creature, _| creature).into_any_element()
}

/// The mark that stands at the corner of a tile, or beside a name, while its agent works: the creature, alive, (for a tab, the sign of three dots, `sign`) where `moves_for` says so and
/// motion is wanted (`widgets::moves`), else the creature standing still in the same box (`creature`), pulsing slowly where the system asked for less motion (`widgets::quiet`). Its probe
/// name is `work-turning-ID` or `work-still-ID` (`work-still-tab-mark-3`), so that a script and a window test read which of the two is drawn; every name of a mark begins with `work-`
/// and is a picture of 12 points, which the walks of the hit areas (`chat_ui::hit_tests`, `workspace::rules_tests::hit_tests`) list as not pressed.
pub fn dots(place: Place, in_front: bool, theme: Theme, id: impl Into<ElementId>) -> AnyElement {
    let id = id.into();
    let turns = widgets::moves() && moves_for(place, in_front);
    // Less motion keeps a slow pulse of the creature's opacity where it would have been alive (b3406); the name still says `still`, since nothing steps.
    let pulses = !widgets::moves() && moves_for(place, in_front);
    let label = id.clone();
    let mark = match (turns, place) {
        (true, Place::Tab) => sign(theme.working(), id),
        // The sign of a tab that does not move (a run with no motion, a tab in front whose live line tells the work) is ONE dot, as every other state at the corner of a tile is, and not the creature
        // standing still: that was ten points of grey that touched the rays of the logo under it (the judge's row 9 of `pack_heads_cards_and_overlays_1201`, `list_badges`).
        (false, Place::Tab) if pulses => widgets::quiet(still_sign(theme.working()), id),
        (false, Place::Tab) => still_sign(theme.working()).into_any_element(),
        (true, _) => alive(MARK, theme.working(), eyes_at(widgets::clock_elapsed()), id),
        (false, _) if pulses => widgets::quiet(creature(MARK, theme.working(), Eyes::AHEAD), id),
        (false, _) => creature(MARK, theme.working(), Eyes::AHEAD).into_any_element(),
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

/// The sign of a tab at work where nothing moves: the one dot that every state of a tile's corner is (`widgets::STATUS_DOT`), in the box of the mark (`MARK`), so that what stands beside it
/// does not move when the sign begins to turn.
fn still_sign(colour: Hsla) -> Div {
    div().flex_none().size(px(MARK)).flex().items_center().justify_center().child(widgets::dot(colour, widgets::STATUS_DOT))
}

/// The three dots of the sign as they stand at `elapsed`, in `colour`, in the box of the mark (`MARK`).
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
/// the row in 1.2 s, and a slower pace would show it in steps), and not in a run that steps motion by hand, which draws the step of its own clock. It comes in over `SIGN_IN`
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

/// The same for the rail, which redraws itself at its own beats (a creature that asked its window for every frame would cost the app more than the rest of
/// the rail): the creature as the loop stands at `clock`. Less motion keeps the slow pulse here as it does in `dots` (b3891), which asks for its own few frames a second. Its probe name is
/// `work-turning-rail` or `work-still-rail`.
pub fn rail_dots(theme: Theme, clock: Duration) -> AnyElement {
    let turns = widgets::moves() && moves_for(Place::Rail, false);
    let pulses = !widgets::moves() && moves_for(Place::Rail, false);
    let mark = if turns {
        creature(MARK, theme.working(), eyes_at(clock)).into_any_element()
    } else if pulses {
        widgets::quiet(creature(MARK, theme.working(), Eyes::AHEAD), "work-rail")
    } else {
        creature(MARK, theme.working(), Eyes::AHEAD).into_any_element()
    };
    crate::probe::named(div().flex_none().child(mark), move || format!("work-{}-rail", look_of(turns))).into_any_element()
}

/// The mark in front of the words of the live line, drawn by the line while it speaks and on no other row: the creature at `LINE_MARK`, in `colour` (the line's own ink), alive in its
/// loop where `moves_for(Place::Line, ..)` says so and motion is wanted (`widgets::moves`); everywhere else, in reduced motion and in a scripted run, it stands still, looking ahead,
/// in the same box, so that nothing beside it moves when it stops. A run that steps motion by hand draws the pose of its own clock in each frame it draws. Its probe names are
/// `chat-live-mark-turning` or `chat-live-mark-still`, and `chat-live-mark-eyes-WORD` for how its eyes stand (`Eyes::word`), which a script and a window test read.
pub fn line_mark(colour: Hsla) -> AnyElement {
    let turns = widgets::moves() && moves_for(Place::Line, true);
    let eyes = if turns { eyes_at(widgets::clock_elapsed()) } else { Eyes::AHEAD };
    let mark = if turns { alive(LINE_MARK, colour, eyes, ElementId::from("chat-live-mark-turn")) } else { creature(LINE_MARK, colour, eyes).into_any_element() };
    let named = crate::probe::named(div().flex_none().child(mark), move || format!("chat-live-mark-{}", look_of(turns)));
    crate::probe::named(named, move || format!("chat-live-mark-eyes-{}", eyes.word())).into_any_element()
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

    /// The marks side by side in one window: the creature that moves, the one that stands still in its place, and the rail's.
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
                .child(dots(Place::Head, false, theme, "side-head"))
                .child(rail_dots(theme, Duration::from_millis(350)))
        }
    }

    /// Nothing jumps when a mark stops: the creature that stands still is in the box of the one that moves, whichever of the places draws it.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_creature_that_stands_still_takes_the_box_of_the_one_that_moves(cx: &mut TestAppContext) {
        let _guard = crate::probe::lock_window();
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(false);
            widgets::follow_the_system(cx);
        });
        if !widgets::moves() {
            eprintln!("work_motion: this run does not show motion (a scripted run); the box of the mark that moves is not drawn");
            return;
        }
        let (handle, _view) = cx.update(|cx| gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Side)).expect("a window"));
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        for name in ["work-turning-side-back", "work-still-side-front", "work-turning-side-head", "work-turning-rail"] {
            let (_, _, width, height, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
            assert_eq!((width, height), (MARK, MARK), "{name} has the box of a mark");
        }
        let (back, front) = (crate::probe::drawn_of("work-turning-side-back"), crate::probe::drawn_of("work-still-side-front"));
        assert_eq!(back.map(|(_, y, _, h, ..)| (y, h)), front.map(|(_, y, _, h, ..)| (y, h)), "on one line, the same height");
    }

    #[test]
    fn for_the_thread_in_front_one_thing_moves_and_it_is_the_live_line() {
        let moving: Vec<&str> = Place::ALL.iter().filter(|place| moves_for(**place, true)).map(|place| place.slug()).collect();
        assert_eq!(moving, ["line", "rail", "elsewhere", "review"], "in front: the line, and what has no line to lean on (the rail, the marks of other agents, the card of a review)");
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
    fn the_loop_of_the_eyes_is_two_seconds_at_the_most_and_its_last_stop_is_its_first() {
        assert!(CREATURE_LOOP <= Duration::from_secs(2), "one loop, and not more than two seconds: {CREATURE_LOOP:?}");
        assert_eq!(LOOP[0].0, 0, "it begins at its beginning");
        assert_eq!(u128::from(LOOP[LOOP.len() - 1].0), CREATURE_LOOP.as_millis(), "and ends at the end of the loop");
        assert_eq!((LOOP[0].1, LOOP[0].2), (LOOP[LOOP.len() - 1].1, LOOP[LOOP.len() - 1].2), "where the eyes are when it ends is where they were when it began");
        assert!(LOOP.windows(2).all(|pair| pair[0].0 < pair[1].0), "the stops come one after the other");
    }

    /// The words of the eyes in the order they come in one loop, each once while it lasts, sampled every 10 ms.
    fn words_of_one_loop() -> Vec<&'static str> {
        let mut words: Vec<&'static str> = Vec::new();
        for millis in (0..1900).step_by(10) {
            let word = eyes_at(Duration::from_millis(millis)).word();
            if words.last() != Some(&word) {
                words.push(word);
            }
        }
        words
    }

    #[test]
    fn in_a_loop_the_eyes_look_ahead_then_to_the_left_then_to_the_right_and_shut_once() {
        assert_eq!(words_of_one_loop(), ["ahead", "left", "ahead", "right", "ahead", "shut", "ahead"], "a look to each side and one blink, ahead between them");
    }

    #[test]
    fn the_loop_comes_round_and_is_the_same_each_time() {
        for millis in (0..1900).step_by(37) {
            let (first, later) = (eyes_at(Duration::from_millis(millis)), eyes_at(Duration::from_millis(millis + 1900 * 3)));
            assert_eq!(first, later, "{millis} ms into the first loop and into the fourth");
        }
        assert_eq!(eyes_at(Duration::ZERO), Eyes::AHEAD, "the loop begins looking ahead, as the creature stands where it does not move");
    }

    #[test]
    fn the_eyes_keep_to_their_range_whatever_the_time() {
        for millis in (0..4000).step_by(3) {
            let eyes = eyes_at(Duration::from_millis(millis));
            assert!((-1.0..=1.0).contains(&eyes.look) && (SHUT - 1e-5..=1.0 + 1e-5).contains(&eyes.open), "{millis} ms: {eyes:?}");
        }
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
