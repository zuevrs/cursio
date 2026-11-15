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
//! `moves_for` is the one rule, a plain function that a test reads; `dots` and `rail_dots` draw what it says. A thing that moves while an agent
//! works is a `Place` here and a row in the table of `look_rules/motion_tests.rs` with its reason.

use crate::theme::Theme;
use crate::widgets;
use gpui_kit::{AnyElement, ElementId, IntoElement, ParentElement, Styled, div};
use std::time::Duration;

/// How wide the box of the mark is that tells work, in points: the grid of dots, and the still dot that takes its place in the same box.
pub const MARK: f32 = 12.0;

/// Where the window tells that an agent works by something that can move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The mark of a tab: the card in the strip, the row of the list, the line of a tab's busy pane and the chip of folded tabs.
    Tab,
    /// The mark in the head of a pane, and of a floating pane.
    Head,
    /// The dot of the pill on the top edge of the field.
    Pill,
    /// The word of the live line at the end of the Thread: the one thing that moves for the Thread in front.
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

/// The mark that stands at the corner of a tile, or beside a name, while its agent works: the grid of dots that turn where `moves_for` says so and motion is
/// wanted (`widgets::moves`), else one still dot of the same colour in the same box (`widgets::still_dot`). Its probe name is `work-turning-ID` or
/// `work-still-ID` (`work-still-tab-mark-3`), so that a script and a window test read which of the two is drawn; every name of a mark begins with `work-`
/// and is a picture of 12 points, which the walks of the hit areas (`chat_ui::hit_tests`, `workspace::rules_tests::hit_tests`) list as not pressed.
pub fn dots(place: Place, in_front: bool, theme: Theme, id: impl Into<ElementId>) -> AnyElement {
    let id = id.into();
    let turns = widgets::moves() && moves_for(place, in_front);
    let label = id.clone();
    let mark = if turns { widgets::dot_grid(MARK, theme.working(), id) } else { widgets::still_dot(MARK, theme.working()) };
    crate::probe::named(div().flex_none().child(mark), move || format!("work-{}-{label}", look_of(turns))).into_any_element()
}

/// The same for the rail, which redraws itself at its own beats (a grid that asked its window for every frame would cost the app more than the rest of
/// the rail): the grid as it stands at `clock`. Its probe name is `work-turning-rail` or `work-still-rail`.
pub fn rail_dots(theme: Theme, clock: Duration) -> AnyElement {
    let turns = widgets::moves() && moves_for(Place::Rail, false);
    let mark = if turns { widgets::dot_grid_at(MARK, theme.working(), clock) } else { widgets::still_dot(MARK, theme.working()) };
    crate::probe::named(div().flex_none().child(mark), move || format!("work-{}-rail", look_of(turns))).into_any_element()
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
    fn each_place_has_its_own_word_and_it_is_plain_lower_case() {
        let mut words: Vec<&str> = Place::ALL.iter().map(|place| place.slug()).collect();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), Place::ALL.len());
        assert!(words.iter().all(|word| word.chars().all(|c| c.is_ascii_lowercase())));
    }
}
