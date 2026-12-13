//! The mark of an agent at work: ONE sign, the same wherever the window tells that an agent works (his A1395: the creature of the app's mark was drawn as a status, and drawn differently in
//! every place: a small dark one on the corner of a tab's head, a round dot on a tab in front, a large one on the rail's tile).
//!
//! The sign is three small dots that light one after the other, as Rex Beta tells the work of a tab (b3316, his A1065a): in the box of the mark, a turn in 1.2 s, each dot 0.2 s behind the one
//! before it, coming in over 0.18 s. It is told by shape and by motion and not by a colour, so it is in the ink of work (`Theme::working`) everywhere, and every other state keeps its steady
//! dot (`mark::Status`). It has two sizes that follow what it stands beside (`Size`): at the corner of a tile of 20 points and more, or before a line of words, it is Rex's own; at the corner of a
//! small tile, or beside the word of a row, it is a little smaller. The creature of the app's mark (`pebble`) is the app's own mark, in the menu bar and in the launch, and is never a status.
//!
//! What moves is one rule, `moves_for`, a plain function that a test reads. One thing moves for the Thread that is in front: its live line (`chat_ui::live_line`, the swept word, which is words and
//! not an icon), so the marks of its tab, its head and its pill stand still in the same box (A829); a tab that is not in front, an agent in its own screen, a helper, the rail and the card of a
//! review have no live line to lean on, and their mark moves. Where motion is not wanted (`widgets::moves`) the mark stands in the same box with its dots lit alike, so that nothing jumps when it
//! stops, and where the system asked for less motion it pulses slowly in its opacity (`widgets::quiet_together`), as a busy mark does everywhere else, and every sign of the window in one step.
//!
//! `mark` is the one function that draws it, for every `Place` and `Size`. The rail redraws itself at its own beats (a mark that asked its window for every frame would cost the app more than the
//! rest of the rail) and tells the time to it (`Beat::Rail`); every other place asks its window for the frames by a timer (`Beat::Own`). The live line has no mark: it is its own place, so the
//! Thread in front is still told by ONE thing that moves, and the verb asks `widgets::moves` and `moves_for(Place::Line, ..)`.

use crate::scale::px;
use crate::widgets;
use gpui_kit::{Animation, AnimationExt as _, AnyElement, Div, ElementId, Hsla, IntoElement, ParentElement, Styled, div};
use std::time::Duration;

/// How wide the box of the mark that tells work is at its larger size, in points (`Size::Tile`): the dots of the sign, and the pie of a program's number that takes its place.
pub const MARK: f32 = 12.0;

/// How many dots the sign has.
pub const SIGN_DOTS: usize = 3;
/// How wide each dot is at the larger size, in points. Three of 3.5 and the gap of 1.25 make 13 points in a box of 12: the half point at each end is only air.
pub const SIGN_DOT: f32 = 3.5;
/// How far apart the dots stand at the larger size, in points.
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
/// How clear every dot is where the sign stands still: as clear as a dot at its height, so that the mark that stopped is read as work and not as a faint dot of an idle agent.
const SIGN_STILL: f32 = SIGN_HIGH;

/// How big the sign is: two sizes, which follow what it stands beside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// At the corner of a small tile (under `TILE_LEAST` points: an agent's tile in a row) and beside the words of a card's note or of a folded tab's chip: dots of 2.5 points in a box of 10.
    Row,
    /// At the corner of a tile of `TILE_LEAST` points and more (a tab, a head, the chip of a floating pane, the rail's tile) and before a line of words that has room for it (the pill, the head of a
    /// review's card, a row of the palette): Rex Beta's own, dots of 3.5 points in a box of 12.
    Tile,
}

/// The smallest tile whose corner has the larger sign (the chip of a floating pane is the smallest of them): a smaller one, the 16 points of an agent's tile in a row, would be half covered by it.
pub const TILE_LEAST: f32 = 18.0;

impl Size {
    /// Every size, so that a test can ask each of them.
    #[cfg(test)]
    pub const ALL: [Size; 2] = [Size::Row, Size::Tile];

    /// The size that a corner of a tile `host` points across has: the one rule, so that two tiles of one size never carry two signs.
    pub fn of_tile(host: f32) -> Size {
        if host < TILE_LEAST { Size::Row } else { Size::Tile }
    }

    /// How wide and how high the box of the sign is, in points: the same whether the sign moves or stands still.
    pub const fn across(self) -> f32 {
        match self {
            Size::Row => 10.0,
            Size::Tile => MARK,
        }
    }

    /// How far the box stands out of the corner of its tile, at the top and at the right, in points (`mark::tile_at`): its middle a point in from the corner, where the dot of every other state of a
    /// tile has its own. The pie of a program's number fills the box and reaches this far; the dots of the sign (in the middle of the box) reach less than a point past the card. A chip or a row that
    /// holds a card must leave that much room round it, or the mark is cut.
    pub fn out(self) -> f32 {
        self.across() / 2.0 - 1.0
    }

    /// How wide each dot is, in points.
    const fn dot(self) -> f32 {
        match self {
            Size::Row => 2.5,
            Size::Tile => SIGN_DOT,
        }
    }

    /// How far apart the dots stand, in points.
    const fn gap(self) -> f32 {
        match self {
            Size::Row => 1.0,
            Size::Tile => SIGN_GAP,
        }
    }
}

/// Where the window tells that an agent works by something that can move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The mark of a tab: the card in the strip, the row of the list, the line of a tab's busy pane and the chip of folded tabs.
    Tab,
    /// The mark in the head of a pane, and of a floating pane.
    Head,
    /// The mark of the pill on the top edge of the field.
    Pill,
    /// The word of the live line at the end of the Thread: the one thing that moves for the Thread in front.
    Line,
    /// The tile of an agent in the rail beside the window. The sliver the rail rests as has no mark of an agent and draws nothing that moves.
    Rail,
    /// The mark of an agent that is not the Thread in front: a helper in the family bar, a card of the pile of parked panes, the chip of a floating pane.
    Elsewhere,
    /// The head of the card of a review that reads, and the eye under the turn that is reviewed: the reviewer is another agent at work, whom no live line of the Thread tells, so the
    /// mark moves there wherever the Thread stands.
    Review,
}

impl Place {
    /// Every place, so that a test can ask each of them.
    #[cfg(test)]
    pub const ALL: [Place; 7] = [Place::Tab, Place::Head, Place::Pill, Place::Line, Place::Rail, Place::Elsewhere, Place::Review];

    /// The word a test names the place by.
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
/// thing that moves for it, and the marks of its tab and head and the mark of its pill stand still. Where it is not (a tab at the back, an agent in its
/// own screen, a Thread whose line does not stand because the provider is asked again), the mark is the only thing that tells the work, and it moves.
/// The rail, the marks of other agents and the card of a review have no live line to lean on, and move.
pub fn moves_for(place: Place, in_front: bool) -> bool {
    match place {
        Place::Line | Place::Rail | Place::Elsewhere | Place::Review => true,
        Place::Tab | Place::Head | Place::Pill => !in_front,
    }
}

/// Where a mark gets the time of its loop from.
#[derive(Clone, Debug)]
pub enum Beat {
    /// The mark asks its window for the frames it needs, by a timer (`Motion::PULSE_FPS` a second, never at every refresh of the display) for as long as it is drawn; `id` tells it from the
    /// others of the window and is the end of its probe name. A run that steps motion by hand asks for none and draws the step of its own clock.
    Own(ElementId),
    /// The host redraws itself at its own beats and says what time of the loop it is: the rail's, which keeps one timer for all its tiles. Its probe name ends in `rail`.
    Rail(Duration),
}

impl Beat {
    /// A mark that asks its window for its own frames, told from the others of the window by `id`.
    pub fn own(id: impl Into<ElementId>) -> Beat {
        Beat::Own(id.into())
    }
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

/// The word that a box says of its mark, in the probe name: the sign moves, or it stands still.
fn look_of(turns: bool) -> &'static str {
    if turns { "turning" } else { "still" }
}

/// The three dots as they are lit, in `ink`, in the box of `size`: `level` says how clear dot 0, 1 and 2 are. The box is as it is whether the sign moves or not.
fn row(size: Size, ink: Hsla, level: impl Fn(usize) -> f32) -> Div {
    div()
        .flex_none()
        .size(px(size.across()))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(size.gap()))
        .children((0..SIGN_DOTS).map(|dot| widgets::dot(ink.opacity(level(dot)), size.dot())))
}

/// The sign that turns by its window's own frames: a frame is asked for by a timer, `Motion::PULSE_FPS` a second, for as long as it is drawn (the light goes along the row in 1.2 s, and a slower
/// pace would show it in steps), and not in a run that steps motion by hand, which draws the step of its own clock. It comes in over `SIGN_IN` when it first appears, so that an agent that begins
/// to work does not flash.
fn turning(size: Size, ink: Hsla, id: ElementId) -> AnyElement {
    let elapsed = widgets::clock_elapsed();
    let drawn = row(size, ink, move |dot| sign_level(dot, elapsed));
    let alive = if widgets::step_mode() {
        drawn.into_any_element()
    } else {
        let ask = Animation::new(SIGN_TURN).repeat().with_max_fps(widgets::Motion::paced(widgets::Motion::PULSE_FPS));
        drawn.with_animation(ElementId::NamedChild(std::sync::Arc::new(id.clone()), "sign".into()), ask, |drawn, _| drawn).into_any_element()
    };
    widgets::eased(widgets::moves(), div().flex_none().child(alive), ElementId::NamedChild(std::sync::Arc::new(id), "sign-in".into()), SIGN_IN, |sign: Div, done| sign.opacity(done))
}

/// The mark that tells an agent at work, in `ink` (`Theme::working`, or the ink of the row it stands on): the sign of three dots, drawn where `moves_for(place, in_front)` says it moves and
/// motion is wanted (`widgets::moves`), else standing still in the same box with its dots lit alike, pulsing slowly where the system asked for less motion (`widgets::quiet_together`: all the signs of the window in one step). Its probe name is
/// `work-turning-ID` or `work-still-ID` (`work-still-tab-mark-3`), so that a script and a window test read which of the two is drawn; every name of a mark begins with `work-` and is a picture
/// of the box of its size, which the walks of the hit areas (`chat_ui::hit_tests`, `workspace::rules_tests::hit_tests`) list as not pressed.
pub fn mark(place: Place, size: Size, in_front: bool, ink: Hsla, beat: Beat) -> AnyElement {
    let moves = moves_for(place, in_front);
    let turns = widgets::moves() && moves;
    // Less motion keeps a slow pulse of the sign's opacity where it would have been alive (b3406); the name still says `still`, since nothing steps.
    let pulses = !widgets::moves() && moves;
    let (label, id) = match &beat {
        Beat::Own(id) => (id.to_string(), id.clone()),
        Beat::Rail(_) => ("rail".to_string(), ElementId::from("work-rail")),
    };
    let drawn = if turns {
        match beat {
            Beat::Own(id) => turning(size, ink, id),
            Beat::Rail(clock) => row(size, ink, |dot| sign_level(dot, clock)).into_any_element(),
        }
    } else if pulses {
        widgets::quiet_together(row(size, ink, |_| SIGN_STILL), id)
    } else {
        row(size, ink, |_| SIGN_STILL).into_any_element()
    };
    crate::probe::named(div().flex_none().child(drawn), move || format!("work-{}-{label}", look_of(turns))).into_any_element()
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

    /// The marks side by side in one window: the sign that moves, the one that stands still in its place, the rail's, and each of them at the smaller size.
    #[cfg(feature = "offscreen")]
    struct Side;

    #[cfg(feature = "offscreen")]
    impl Render for Side {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            let ink = Theme::new(Appearance::Dark).working();
            let own = |place, size, in_front, id: &'static str| mark(place, size, in_front, ink, Beat::Own(id.into()));
            div()
                .flex()
                .items_center()
                .gap(gpui_kit::px(8.0))
                .child(own(Place::Tab, Size::Tile, false, "side-back"))
                .child(own(Place::Tab, Size::Tile, true, "side-front"))
                .child(own(Place::Head, Size::Tile, false, "side-head"))
                .child(own(Place::Elsewhere, Size::Row, false, "side-row-back"))
                .child(own(Place::Pill, Size::Row, true, "side-row-front"))
                .child(mark(Place::Rail, Size::Tile, false, ink, Beat::Rail(Duration::from_millis(350))))
        }
    }

    /// Nothing jumps when a mark stops: the sign that stands still is in the box of the one that moves, whichever of the places draws it and at whichever size.
    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_sign_that_stands_still_takes_the_box_of_the_one_that_moves(cx: &mut TestAppContext) {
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
        let boxes = [
            ("work-turning-side-back", Size::Tile),
            ("work-still-side-front", Size::Tile),
            ("work-turning-side-head", Size::Tile),
            ("work-turning-side-row-back", Size::Row),
            ("work-still-side-row-front", Size::Row),
            ("work-turning-rail", Size::Tile),
        ];
        for (name, size) in boxes {
            let (_, _, width, height, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn: {}", crate::probe::all()));
            assert_eq!((width, height), (size.across(), size.across()), "{name} has the box of its size");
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
    fn a_tile_that_is_larger_never_gets_the_smaller_sign_and_the_dots_always_fit_their_box() {
        let hosts = [8.0_f32, 12.0, 16.0, TILE_LEAST - 0.5, TILE_LEAST, 24.0, 32.0, 64.0];
        let across: Vec<f32> = hosts.iter().map(|host| Size::of_tile(*host).across()).collect();
        assert!(across.windows(2).all(|pair| pair[0] <= pair[1]), "the sign grows with the tile and never shrinks: {across:?}");
        for size in Size::ALL {
            let dots = SIGN_DOTS as f32 * size.dot() + (SIGN_DOTS - 1) as f32 * size.gap();
            assert!(dots <= size.across() + 1.0, "{size:?}: the dots take {dots} of a box of {}", size.across());
        }
    }

    fn turn(share: f32) -> Duration {
        SIGN_TURN.mul_f32(share)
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
