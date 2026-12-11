//! The way back to the live end of a Terminal pane that was scrolled up into its history: a small round button with a down arrow at the
//! lower right of the text, which comes in while the pane looks into its history and goes when the pane is at the bottom again. It is the
//! Terminal's own; the Thread's way back is the pill of its list (`chat_ui::render`), which has words and is left as it is.
//!
//! Whether it is there (`shows`), where it stands (`RIGHT`, `BOTTOM`, `SIZE`) and how it arrives (`arrival`) are data, pinned below. The
//! pane's view draws it (`TerminalView::jump_button`), and a press asks the terminal for the live screen as typing does
//! (`Terminal::show_live_screen`). It has no key of its own, and it takes no room from the text: it lies over it.

use crate::design::motion::{self, Curve, Move};
use crate::theme::Theme;
use crate::{probe, widgets};
use gpui_kit::{
    AnyElement, App, InteractiveElement, MouseButton, MouseDownEvent, ParentElement, StatefulInteractiveElement as _, Styled, Window, div, px,
    svg,
};
use crate::design::{Form, Shaped};
use gpui_kit::prelude::FluentBuilder as _;

/// What the button is called to a script (`ctl pane-jump-bottom`) and to the tests.
pub const NAME: &str = "pane-jump-bottom";

/// What a rest of the pointer on it says. A control that is a picture says what it does and nothing more, and this one has no key.
const WORDS: &str = tr_const!("Jump to Bottom");

/// The down arrow of the icon set that every control of the window draws from.
const ARROW: &str = crate::assets::ARROW_DOWN;

/// Its size, as the Thread's way back copies it: a round of the height of that pill (`PILL` 24 and 2, `chat_ui::render`), with the arrow of a
/// button in it (`controls::ICON`).
pub const SIZE: f32 = 26.0;

/// How far from the foot of the text it stands, and how far from the scroll lane at the right. The lane that the kit lays over the text is
/// 16 points wide (`gpui_base::Scrollbar::width`) and its thumb, at its widest, is 8 wide and 4 from the edge: the button stands `EDGE`
/// clear of the lane, so that it is never under the thumb nor against it.
pub const EDGE: f32 = 12.0;
pub const LANE: f32 = 16.0;
pub const BOTTOM: f32 = EDGE;
pub const RIGHT: f32 = LANE + EDGE;

#[cfg(test)]
thread_local! {
    static RIGHT_IN_TEST: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}

/// How far from the right edge the button stands: `RIGHT`, except where a test has moved it (`stand_at_in_test`).
fn right() -> f32 {
    #[cfg(test)]
    if let Some(right) = RIGHT_IN_TEST.with(std::cell::Cell::get) {
        return right;
    }
    RIGHT
}

/// What puts the button back where it stands when it is dropped.
#[cfg(test)]
pub(crate) struct Moved;

#[cfg(test)]
impl Drop for Moved {
    fn drop(&mut self) {
        RIGHT_IN_TEST.with(|cell| cell.set(None));
    }
}

/// Puts the button `right` points from the right edge of the pane, for the test that holds the returned guard: the way for a hostile test to
/// make a button that sits on the scroll lane, which the real one never does.
#[cfg(test)]
pub(crate) fn stand_at_in_test(right: f32) -> Moved {
    RIGHT_IN_TEST.with(|cell| cell.set(Some(right)));
    Moved
}

/// The least width of a pane that has it: in a narrower one the button, the lane and the text would crowd one another.
pub const NARROWEST: f32 = 200.0;

/// Whether the pane has the button: it looks into its history (`display_offset` rows above its live screen), it is on the ordinary screen
/// (a program on the alternate one, an editor or a pager, has no history of its own to come back from) and it is at least `NARROWEST`
/// points wide.
pub fn shows(display_offset: usize, alt_screen: bool, width: f32) -> bool {
    display_offset > 0 && !alt_screen && width >= NARROWEST
}

/// The move that it comes in on: three tenths of a second, the slow step of `design.rs`, on the curve of what comes up from a little below
/// (the curve that Tern's page gives its own button).
pub const ARRIVE: Move = Move { time: motion::SLOWER, curve: Curve::OUT_QUINT };

/// How far below its place it starts, in points, and how big it is then, of its size.
const RISE: f32 = 6.0;
const FROM: f32 = 0.96;

/// Where the button is when `done` (0 to 1) of its arrival is done: how clear, how far below its place, and how big of its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    pub clear: f32,
    pub below: f32,
    pub scale: f32,
}

pub fn arrival(done: f32) -> Arrival {
    let way = ARRIVE.curve.at(done);
    Arrival { clear: way, below: (1.0 - way) * RISE, scale: FROM + (1.0 - FROM) * way }
}

/// The button, to be a child of the pane's view (which is `relative`: it stands in the pane's corner). `on_press` is what a press on it does;
/// it takes the press for itself, so that the pane under it does not begin a selection. Where motion is wanted it comes in as `arrival` says
/// and, where it is not, it is whole in its place.
pub fn button(theme: &Theme, on_press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    // accent: press — the fill of the round button that jumps to the bottom of the history, as the Thread's own pill is filled
    let accent = theme.accent;
    // The one recipe of the window's hover and press for a fill that is given; the border does not change when it is pointed at.
    let (hover, pressed) = (crate::design::hover_over(theme, accent), crate::design::pressed_over(theme, accent));
    let right = right();
    let face = div()
        .id(NAME)
        .absolute()
        .size(px(SIZE))
        .right(px(right))
        .bottom(px(BOTTOM))
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Press)
        .border_1()
        .border_color(accent)
        .bg(accent)
        .cursor_pointer()
        .map(|button| crate::controls::fade_fill_with_press(button, hover))
        .active(move |style| style.bg(pressed))
        .on_mouse_down(MouseButton::Left, on_press)
        .tooltip(widgets::tip_for_icon(tr!(WORDS), None, *theme))
        .child(svg().path(ARROW).size(px(crate::controls::ICON)).flex_none().text_color(theme.on_fill));
    let face = probe::named(face, || NAME.to_string());
    widgets::eased(widgets::moves(), face, "pane-jump-bottom-arrival", ARRIVE.time, move |face, done| {
        let at = arrival(done);
        let size = SIZE * at.scale;
        // It grows from its own middle: what it has not yet of its size is left at its edges.
        let left_out = (SIZE - size) / 2.0;
        face.size(px(size)).right(px(right + left_out)).bottom(px(BOTTOM - at.below + left_out)).opacity(at.clear)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn it_is_there_while_the_pane_looks_into_its_history_on_the_ordinary_screen_and_is_wide_enough() {
        // What the pane scrolled: its offset, whether it is on the alternate screen, its width, and whether it has the button.
        let cases = [
            (0, false, 800.0, false),
            (1, false, 800.0, true),
            (4000, false, 800.0, true),
            (5, true, 800.0, false),
            (0, true, 800.0, false),
            (5, false, 199.9, false),
            (5, false, 200.0, true),
            (5, false, 0.0, false),
            (5, false, f32::NAN, false),
        ];
        for (offset, alt, width, has) in cases {
            assert_eq!(shows(offset, alt, width), has, "offset {offset}, alternate screen {alt}, {width} points wide");
        }
    }

    #[test]
    fn it_stands_twelve_points_from_the_foot_and_twelve_clear_of_the_scroll_lane() {
        assert_eq!(BOTTOM, 12.0);
        assert_eq!(RIGHT - LANE, 12.0);
        // The thumb is 8 wide and 4 from the edge at its widest: the button's right edge is further from the edge than the thumb's left one.
        const { assert!(RIGHT > 4.0 + 8.0) }
        // The smallest pane that has it still has the text to its left: the button and its margins are less than the width.
        const { assert!(RIGHT + SIZE + EDGE < NARROWEST) }
    }

    #[test]
    fn it_arrives_in_three_tenths_of_a_second_rising_six_points_from_96_per_cent_and_ends_whole() {
        assert_eq!(ARRIVE.time, Duration::from_millis(300));
        assert_eq!(ARRIVE.curve, Curve::OUT_QUINT);
        assert_eq!(arrival(0.0), Arrival { clear: 0.0, below: 6.0, scale: 0.96 });
        assert_eq!(arrival(1.0), Arrival { clear: 1.0, below: 0.0, scale: 1.0 }, "whole, to the last bit, in its place");
        assert_eq!(arrival(3.0), arrival(1.0), "and a time past the end is the end");
        let steps: Vec<Arrival> = (0..=40).map(|n| arrival(n as f32 / 40.0)).collect();
        for pair in steps.windows(2) {
            assert!(pair[1].clear >= pair[0].clear && pair[1].below <= pair[0].below && pair[1].scale >= pair[0].scale, "it only comes on: {pair:?}");
        }
        // The curve is outQuint: most of the way is done early.
        assert!(arrival(0.2).clear > 0.6 && arrival(0.2).below < 2.4, "{:?}", arrival(0.2));
    }
}
