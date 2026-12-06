//! What the notices of the window have in common: how a notice stands (`Level`, the one tone of every notice: the line at the foot, the pill of a tab that a program opened, the
//! messages of plugins and the note of a pane) and the mark that says it, the ONE card that they are all drawn as, and the column in which what the window says stands,
//! at the place the person chose (`notifications.position`), one card over the next and none over another.
//!
//! The card has small parts only: a mark (a tick for what was done, a triangle for what could not be done and for what failed), the words on one line with a quieter line under them
//! when there is one, at most one button, the words that open a message that is longer than its line and close it again, and a cross on what stays until it is put away. A message
//! that does not fit its line opens in the card, to be read, up to `OPEN_MOST` points high, and scrolls beyond that.

use super::plugins::Level;
use super::*;
use crate::config::NoticePosition;
use crate::design::{self, Surface as _, Tone};
use gpui_kit::component::scroll::ScrollableElement as _;

impl Level {
    /// The picture before the words and the ink it is drawn in: a tick for what was done, a triangle for what could not be done (the warm ink) and for what failed (the red); plain
    /// words have none. The inks are the pair that reads as text on every fill, `ok`, `warn` and `danger`: a mark is a thin stroke.
    pub(super) fn mark(self, theme: &Theme) -> Option<(&'static str, Hsla)> {
        match self {
            Level::Info => None,
            Level::Ok => Some((assets::CHECK, theme.ok)),
            Level::Warn => Some((assets::ALERT, theme.warn)),
            Level::Error => Some((assets::ALERT, theme.danger)),
        }
    }
}

/// How high a card of one line is.
pub(super) const HEIGHT: f32 = 28.0;
/// The most a card is wide: longer words are cut, with a mark where, and the words that open the message are beside them.
pub(super) const WIDTH_MOST: f32 = 640.0;
/// How high what an opened card holds is at the most before it scrolls.
pub(super) const OPEN_MOST: f32 = 300.0;
/// The size of the second line of a card and of the words that open it.
const SMALL: f32 = 11.5;
/// What stands on the line of a card beside its title, whatever the card is: the room at both ends, the mark, and the gap between the mark and the words. A cross (`CROSS`), a button
/// (`BUTTON_MOST`) and the name of a plugin before the title take more, and the caller adds them.
const BESIDE: f32 = 2.0 * design::MD + controls::ICON + design::SM;
/// What the cross of a card takes beside the title: the gap and the box it stands in.
pub(super) const CROSS: f32 = design::SM + controls::ICON_BUTTON_SMALL;
/// What the button of a card takes at the most, the gap before it included. Where the button is smaller the title has a little more room than is counted, so a title that is within this much
/// of its line is offered to be opened: the words that open it are never missing from a title that is cut, and rarely there for one that is not.
pub(super) const BUTTON_MOST: f32 = 120.0;
/// Room left over a title's own width, so that words that fit by a hair are not cut by their line with no way to read the rest.
const SLACK: f32 = 6.0;

/// How wide a card is in an area `area_width` wide: the most it is, and always `design::MD` from each edge of the panes.
pub(super) fn width_of(area_width: f32) -> f32 {
    WIDTH_MOST.min((area_width - 2.0 * design::MD).max(0.0))
}

/// How wide `text` stands on one line in a card at `size` points, in points of the design: set in the window's own font. The app is asked and not a window, so that a card that is made where
/// no window is at hand measures the same.
pub(super) fn measured(cx: &gpui_kit::App, text: &str, size: f32) -> f32 {
    let run = gpui_kit::TextStyle::default().to_run(text.len());
    let line = gpui_kit::WindowTextSystem::new(cx.text_system().clone()).shape_line(SharedString::from(text.to_string()), crate::scale::px(size), &[run], None);
    crate::scale::design(f32::from(line.width))
}

/// Whether words that are `words` wide on one line, or have a line break in them, are more than the line of a card that has `room` for its title takes.
fn is_cut(words: f32, has_break: bool, room: f32) -> bool {
    has_break || words + SLACK > room
}

/// Whether `text` cannot be shown whole in the one line of a card `width` points wide that has `extra` points beside its title (`CROSS`, `BUTTON_MOST`, a plugin's name): it is more than one
/// line, or its letters, as the window sets them at `size`, take more than the room that the title has. The card then has the words that open it; a message that fits has none, which would open
/// nothing.
pub(super) fn is_long_at(cx: &gpui_kit::App, text: &str, size: f32, width: f32, extra: f32) -> bool {
    let text = text.trim();
    let has_break = text.contains('\n');
    is_cut(if has_break { 0.0 } else { measured(cx, text, size) }, has_break, width - BESIDE - extra)
}

/// `is_long_at` for the title of a card, which is set in `pill::WORDS`.
pub(super) fn is_long(cx: &gpui_kit::App, text: &str, width: f32, extra: f32) -> bool {
    is_long_at(cx, text, super::pill::WORDS, width, extra)
}

/// `is_long_at` for the quiet line under a title, which is set in `SMALL`.
pub(super) fn is_long_under(cx: &gpui_kit::App, text: &str, width: f32, extra: f32) -> bool {
    is_long_at(cx, text, SMALL, width, extra)
}

/// What a card says while it is shut. A message of several lines says its first line, which is the headline that the open card has over the rest, so that the headline stays where it is when the
/// card opens and the lines come under it; the lines run together read as one broken sentence. A message of one line says that line, with its runs of blanks as one.
pub(super) fn shut_words(whole: &str) -> String {
    super::notice::one_line(whole.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default())
}

/// What a click on a part of a card does.
pub(super) type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static>;

/// What a card says and has. The click on the card itself and the pointer that comes onto it are the caller's, given to what `card` makes.
pub(super) struct Face {
    pub level: Level,
    /// Who says it, in the quiet ink before the title: the name of a plugin. None for the words of the window's own.
    pub who: Option<SharedString>,
    pub title: SharedString,
    /// A line under the title, in the dim ink.
    pub more: Option<SharedString>,
    /// The whole message with its line breaks, when it is longer than the line it is drawn in (`is_long`): the card has the words that open it and close it again.
    pub full: Option<SharedString>,
    /// The message is open: its whole is drawn under the title.
    pub open: bool,
    /// The one button, made by the caller (a notice's has its own well, a pill's is a capsule).
    pub button: Option<gpui_kit::AnyElement>,
    /// What the words that open and close the message do.
    pub toggle: Option<Handler>,
    /// What the cross does, which the card has where the notice stays until it is put away.
    pub away: Option<Handler>,
}

/// How high the first line of an opened card is: the mark, the words that close the message and the cross stand in a box of this height, so that they sit at the middle of that line as they
/// sit at the middle of the card when it is shut.
const LINE: f32 = 20.0;
/// How high the veil is that hangs over the lower edge of the lines of an opened message while there are more of them under it: a line and the air after it, so that the line that the edge
/// meets is always seen to fade, whether the edge falls in it or just after it.
const VEIL: f32 = LINE + LINE_GAP;
/// The air between one line of an opened message and the next: where each of them takes several rows of the card, it is what shows where one ends and the next begins.
const LINE_GAP: f32 = 2.0;

/// What an opened card says under its first line: the rest of the message, in a room of `OPEN_MOST` points at the most, scrolling beyond that with the library's bar (it shows while the words move
/// or are pointed at). A click inside it is not a click on the card, which puts it away. The place the words have scrolled to is kept by the window, under the card's own name and key.
#[derive(IntoElement)]
struct Whole {
    name: &'static str,
    key: u64,
    text: SharedString,
    /// What the card is filled with: the veil fades into it.
    fill: Hsla,
}

impl gpui_kit::RenderOnce for Whole {
    fn render(self, window: &mut Window, cx: &mut gpui_kit::App) -> impl IntoElement {
        let Whole { name, key, text, fill } = self;
        let scrolled = window.use_keyed_state(SharedString::from(format!("{name}-scrolled-{key}")), cx, |_, _| gpui_kit::ScrollHandle::new()).read(cx).clone();
        let area = div()
            .id(("notice-full", key))
            .max_h(px(OPEN_MOST))
            .overflow_y_scroll()
            .track_scroll(&scrolled)
            .line_height(px(LINE))
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(div().flex().flex_col().gap(px(LINE_GAP)).children(text.split('\n').map(|line| div().min_h(px(LINE)).child(SharedString::from(line.to_string())))));
        // Where the lines go on under the lower edge, the edge fades into the card's fill: a line that the edge cuts then reads as one that goes on, and not as the tips of letters that are left over. It is
        // painted by what the area has been laid out as in this very frame, so that a picture taken at rest has it too.
        let veil = {
            let scrolled = scrolled.clone();
            gpui_kit::canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let (most, at) = (scrolled.max_offset().y, scrolled.offset().y);
                    if most > px(1.0) && at + most > px(1.0) {
                        let stops = gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(fill.opacity(0.0), 0.0), gpui_kit::linear_color_stop(fill, 1.0));
                        window.paint_quad(gpui_kit::fill(bounds, stops));
                    }
                },
            )
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(VEIL))
        };
        probe::named(div().relative().child(area).child(veil).vertical_scrollbar(&scrolled), move || format!("{name}-full"))
    }
}

/// An open message in its two parts: the first line, which stays at the head of the card where it wraps in the room that is left beside the mark and the words that close it, and the lines
/// under it, which have the card's width. A sentence has no more than its first line.
fn split_open(text: &str) -> (&str, Option<&str>) {
    let text = text.trim_end();
    match text.split_once('\n') {
        Some((first, rest)) => (first, Some(rest)),
        None => (text, None),
    }
}

/// The card: a floating frame of step 1 (`design::POP`: a popup's corner, which on 28 points is a capsule, the one ring and the tight shadow) that is `HEIGHT` high with one line, with the mark
/// of how it stands, the words, and what else the face has, in a row `design::MD` from each end (2 points where a button stands in a well of its own, at the end). `name` is what the probes
/// of its parts begin with, `id` its element's, and `key` the one of its parts. It takes the pointer where it is (what is under it is not clicked through it) and no keyboard: nothing in it
/// can be focused. The words are not selectable. Open, the message unfolds in the place of the title: its first line stays at the head, beside the mark and the words that close it, and the
/// lines under it stand in a body as wide as the card; none is said twice.
pub(super) fn card(theme: &Theme, name: &'static str, id: impl Into<ElementId>, key: u64, width: f32, face: Face) -> gpui_kit::Stateful<gpui_kit::Div> {
    let Face { level, who, title, more, full, open, button, toggle, away } = face;
    let theme = *theme;
    let whole = full.clone().filter(|_| open);
    let open = whole.is_some();
    let two = more.is_some() && !open;
    let (head_text, rest) = match whole.as_ref().map(|text| split_open(text)) {
        Some((first, rest)) => (Some(SharedString::from(first.to_string())), rest.map(|rest| SharedString::from(rest.to_string()))),
        None => (None, None),
    };
    let has_body = rest.is_some();
    let has_mark = level.mark(&theme).is_some();
    // What stands at the side of the words stands at the middle of the first line: of the card when it is shut, of the line's own box when it is open and the lines below it go on.
    let part = move |el: gpui_kit::AnyElement| -> gpui_kit::AnyElement {
        if open { div().flex_none().h(px(LINE)).flex().items_center().child(el).into_any_element() } else { el }
    };
    let mark = level.mark(&theme).map(|(picture, ink)| part(glyph(picture, controls::ICON, ink).into_any_element()));
    let who = who.map(|who| part(div().flex_none().text_color(theme.text_faint).child(who).into_any_element()));
    let words = match head_text {
        Some(text) => {
            let text = div().flex_1().min_w_0().line_height(px(LINE)).child(text);
            // `full` is where the open message stands: the body where it has one, and its one line where it has not.
            let text = if has_body { text } else { probe::named(text, move || format!("{name}-full")) };
            div().flex().items_start().gap(px(design::SM)).flex_1().min_w_0().children(who).child(text)
        }
        None => {
            let first = div().flex().items_center().gap(px(design::SM)).min_w_0().children(who).child(div().min_w_0().truncate().child(title));
            div().flex().flex_col().min_w_0().child(first).children(
                more.map(|more| div().min_w_0().truncate().text_size(px(SMALL)).text_color(theme.text_dim).child(more)),
            )
        }
    };
    // The words that open the message and close it: quiet words and not a second button. A click on them is not also a click on the card, which puts it away.
    let disclosure = full.as_ref().zip(toggle).map(|(_, toggle)| {
        let words = if open { tr!("Collapse message") } else { tr!("Show full message") };
        part(
            probe::named(
                div()
                    .id(("notice-disclosure", key))
                    .flex_none()
                    .cursor_pointer()
                    .text_size(px(SMALL))
                    .text_color(theme.text_dim)
                    .hover(move |style| style.text_color(theme.text))
                    .child(words)
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        toggle(event, window, cx);
                    }),
                move || format!("{name}-disclosure"),
            )
            .into_any_element(),
        )
    });
    let shows_cross = away.is_some();
    let cross = away.map(|away| {
        part(
            probe::named(
                controls::small_button(("notice-away", key), assets::CLOSE, theme)
                    .on(Tone::Floating)
                    .tip(tr!("Dismiss notice"), None)
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        away(event, window, cx);
                    }),
                move || format!("{name}-away"),
            )
            .into_any_element(),
        )
    });
    let head = div()
        .flex()
        .gap(px(design::SM))
        .min_h(px(HEIGHT))
        .pl(px(design::MD))
        .pr(px(if button.is_some() && !shows_cross { 2.0 } else { design::MD }))
        .when(open, |head| head.items_start().pt(px((HEIGHT - LINE) / 2.0)).pb(px(if has_body { 0.0 } else { (HEIGHT - LINE) / 2.0 })))
        .when(!open, |head| head.items_center())
        .when(two, |head| head.py(px(design::HALF)))
        .children(mark)
        .child(words)
        .children(disclosure)
        .children(button.map(part))
        .children(cross);
    // The lines under the first, from where the first begins and to the card's edge.
    let indent = if has_mark { design::MD + controls::ICON + design::SM } else { design::MD };
    let fill = design::fill(&theme, Tone::Floating);
    let body = rest.map(|text| div().pl(px(indent)).pr(px(design::MD)).pt(px(LINE_GAP)).pb(px((HEIGHT - LINE) / 2.0)).child(Whole { name, key, text, fill }));
    div()
        .elevated(&theme, design::POP)
        .p_0()
        .max_w(px(width))
        .flex()
        .flex_col()
        .text_size(px(super::pill::WORDS))
        .text_color(theme.text)
        .id(id)
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(head)
        .children(body)
}

/// A card as it comes and goes: it comes in over `widgets::FADE`, and one that goes by itself (`lasts`) fades out over `Motion::SLOW` before it does, where motion is wanted (`on`); one that stays
/// comes in and does not go. `held` is a card that the pointer is on or that is open: it is clear whatever its time says, and is not faded from under the hand. It is drawn so that the
/// element keeps its place on GPUI's stack (`widgets::eased`, which puts no id of its own on it), and a pointer that is on the card when it comes or goes is not lost to its hover.
pub(super) fn come(on: bool, card: gpui_kit::Stateful<gpui_kit::Div>, key: impl Into<ElementId>, lasts: Option<Duration>, held: bool) -> gpui_kit::AnyElement {
    match lasts {
        Some(lasts) => widgets::eased(on, card, key, lasts, move |card, done| {
            card.opacity(if held { 1.0 } else { widgets::Motion::clear(done, lasts, widgets::FADE, widgets::Motion::SLOW) })
        }),
        None => widgets::eased(on, card, key, widgets::FADE, |card, done| card.opacity(widgets::settle(done))),
    }
}

/// Where the cards stand: the panes they are over, how much higher than their own `FOOT` they are raised at the foot, and the place in the panes that the person asked for.
#[derive(Clone, Copy)]
pub(super) struct Stand {
    pub area: Rect,
    pub rise: f32,
    pub place: NoticePosition,
}

/// How far over the foot of the window the lowest card stands, before the room that the panes leave there (`rise`).
pub(super) const FOOT: f32 = 2.0;
/// How far under the top of the panes the highest card stands where the person has put the notices at the top: clear of the pane's own edge.
pub(super) const TOP: f32 = design::MD;
/// The room between one card and the next.
pub(super) const BETWEEN: f32 = design::SM;

/// The cards, nearest the edge first, in one column at the place that `stand` says: at the foot, `FOOT` and `rise` points over the foot of the window, or at the top, `TOP` under the
/// top of the panes; in the middle, or `design::MD` from the left or the right edge of the panes. What is nearest the edge is what answers the person's own act, so the cards that
/// came before stand farther in, and the newest does not move when an older one goes. The column takes no pointer where it is empty: only the cards occlude.
pub(super) fn stack(stand: Stand, cards: Vec<gpui_kit::AnyElement>) -> gpui_kit::AnyElement {
    let Stand { area, rise, place } = stand;
    let holder = div().absolute().left(px(area.x)).w(px(area.w)).flex();
    let holder = if place.at_top() { holder.top(px(area.y + TOP)) } else { holder.bottom(px(FOOT + rise)) };
    // The edge that the cards lean on is kept clear by `design::MD`, which is also what the width of a card leaves free (`width_of`).
    let (holder, column) = match (place.at_left(), place.at_right()) {
        (true, _) => (holder.justify_start().pl(px(design::MD)), div().flex().items_start()),
        (_, true) => (holder.justify_end().pr(px(design::MD)), div().flex().items_end()),
        _ => (holder.justify_center(), div().flex().items_center()),
    };
    let column = if place.at_top() { column.flex_col() } else { column.flex_col_reverse() };
    holder.child(column.gap(px(BETWEEN)).children(cards)).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_message_is_its_first_line_and_the_lines_under_it_and_a_sentence_is_only_the_first() {
        assert_eq!(split_open("Push failed"), ("Push failed", None));
        assert_eq!(split_open("Push failed\n"), ("Push failed", None), "a break at the end says nothing");
        assert_eq!(split_open("Push failed:\nthe remote said no\nnot today"), ("Push failed:", Some("the remote said no\nnot today")));
        assert_eq!(split_open("a\n\nb"), ("a", Some("\nb")), "a blank line inside is kept as the program said it");
    }

    #[test]
    fn a_shut_card_says_the_first_line_of_a_message_and_a_sentence_says_all_of_itself() {
        assert_eq!(shut_words("Push failed:\nremote: error: one\nremote: error: two"), "Push failed:");
        assert_eq!(shut_words("\n  Push   failed  \nthe rest"), "Push failed", "blank lines before it are no headline and its runs of blanks are one");
        assert_eq!(shut_words("Worktree removed"), "Worktree removed");
        assert_eq!(shut_words(""), "");
    }

    #[test]
    fn words_are_cut_when_they_have_a_break_or_take_more_than_the_room_of_the_title_and_not_when_they_fit() {
        assert!(!is_cut(300.0, false, 400.0), "300 points in a room of 400 are one line");
        assert!(is_cut(300.0, false, 250.0), "300 points in a room of 250 are cut by their line");
        assert!(is_cut(1.0, true, 4000.0), "a message of two lines is long, however short its lines are and however wide the card");
        assert!(!is_cut(400.0 - SLACK, false, 400.0), "words that take all but the hair of room that is left fit");
        assert!(is_cut(400.0 - SLACK + 1.0, false, 400.0), "words that would fit by less than the hair are offered to be opened: a cut with no way to read the rest is the worse fault");
        assert!(is_cut(10.0, false, 0.0), "a card with no room at all cuts what it is given");
    }

    #[test]
    fn a_card_is_never_wider_than_the_area_leaves_it_and_never_wider_than_the_most() {
        assert_eq!(width_of(2000.0), WIDTH_MOST);
        assert_eq!(width_of(500.0), 500.0 - 2.0 * design::MD);
        assert_eq!(width_of(10.0), 0.0, "an area that is narrower than its two edges has no room: the card is no wider than that");
    }

    #[test]
    fn plain_words_have_no_mark_and_every_other_level_has_one() {
        for (name, theme) in crate::design::frame_check::themes() {
            assert!(Level::Info.mark(&theme).is_none(), "{name}: plain words have none");
            for level in [Level::Ok, Level::Warn, Level::Error] {
                assert!(level.mark(&theme).is_some(), "{name}: {level:?} has a mark");
            }
        }
    }
}
