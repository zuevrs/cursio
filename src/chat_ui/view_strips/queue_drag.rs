//! The lines that wait, taken by hand (b2065, N09): a line of the queue is taken anywhere on it, where the grip shows in the place of the arrow while the pointer is on
//! the line, and is let go on another line, which it takes the place of; a line in the colour of a place that takes what is carried (`design::drop_colour`) over the edge of the line
//! that the pointer is over says where it would land, and what follows the pointer is the line's words in a small card. The engine's own lines move among themselves and so do those
//! that wait for the agent to come up (`held`): a line never crosses from one group to the other, as `Move up` and `Move down` of the menu never do. The move itself is the menu's own
//! (`ChatView::queue_move`), taken one place at a time for the engine's lines, which the program moves by swapping two (a line carried over two others would put the one it passed
//! out of its order); the lines that wait for the agent are moved whole (`hold_move`).

use super::*;
use crate::design::{Form, Shaped};

/// How tall the line that shows the landing is, and how wide the dot at its start: the weight of the drop line of the window's other lists.
const LANDING: f32 = 2.0;
const LANDING_DOT: f32 = 6.0;
/// The grip: two columns of three dots of this size, with this much between them.
const DOT: f32 = 2.0;
const DOT_GAP: f32 = 2.0;

/// The line that is carried.
#[derive(Clone)]
pub(in crate::chat_ui) struct Carried {
    pane: gpui_kit::EntityId,
    owner: crate::send_policy::Who,
    files: Vec<String>,
    name: Option<u64>,
    /// Its place among all that wait.
    place: usize,
    /// The places that it moves among, from the first to one past the last (`group`).
    group: (usize, usize),
    /// Compare the full payload after each acknowledged step.
    text: String,
    /// What the card that follows the pointer says: the line as the queue shows it, in one cut line.
    shown: SharedString,
}

/// Where the carried line would land: over the line at `place`, after it where the carried line comes from above and before it where it comes from below.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Landing {
    pub place: usize,
    pub after: bool,
}

/// The places that the line at `place` moves among, from the first to one past the last: the engine's lines come first, then those that wait for the agent to come up
/// (`first_held`, among `total`), and each group keeps to itself.
pub(super) fn group(place: usize, first_held: usize, total: usize) -> (usize, usize) {
    if place >= first_held { (first_held, total) } else { (0, first_held) }
}

/// Where a line carried from `from` would land if it were let go over the line at `over`: none over itself and none over a line of the other group.
pub(super) fn landing(from: usize, group: (usize, usize), over: usize) -> Option<Landing> {
    (over != from && (group.0..group.1).contains(&over)).then_some(Landing { place: over, after: from < over })
}

/// The moves of one place that take a line from `from` to `to`, each as the place that it leaves and the place that it takes: the lines it passes shift by one and keep their order.
pub(super) fn steps(from: usize, to: usize) -> Vec<(usize, usize)> {
    let mut moves = Vec::new();
    let mut at = from;
    while at != to {
        let next = if to > at { at + 1 } else { at - 1 };
        moves.push((at, next));
        at = next;
    }
    moves
}

/// The name that the lines of the row at `n` are one group of: the sign of a row shows its grip while the pointer is on the line that it stands in.
fn group_name(n: usize) -> SharedString {
    format!("queue-line-{n}").into()
}

/// The grip: six small dots in two columns, the sign of a thing that is taken by hand.
fn grip(ink: gpui_kit::Hsla) -> Div {
    // A dot is round whatever it is: the corner of the ladder is taken down to half of the box's side, as the pill's is.
    let dot = move || div().size(px(DOT)).shaped(Form::Chip).bg(ink);
    div().flex_none().flex().flex_col().gap(px(DOT_GAP)).children((0..3).map(move |_| div().flex().gap(px(DOT_GAP)).child(dot()).child(dot())))
}

/// The sign of a line that waits: the arrow of a message that steers, and in its place, while the pointer is on the line, the grip that says that the line is taken by hand.
pub(super) fn sign(n: usize, theme: Theme) -> AnyElement {
    let group = group_name(n);
    let arrow = div()
        .id(("queue-arrow", n))
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .group_hover(group.clone(), |style| style.opacity(0.0))
        .child(glyph(assets::STEER, crate::controls::ICON_SMALL, theme.text_faint));
    let grip = div()
        .id(("queue-grip", n))
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .opacity(0.0)
        .group_hover(group, |style| style.opacity(1.0))
        .child(grip(theme.text_faint));
    named(div().relative().flex().items_center().justify_center().size(px(thread_card::SIGN)).child(arrow).child(grip), move || format!("chat-queue-grip-{n}")).into_any_element()
}

/// What follows the pointer while a line is carried: its words in a small card, to the lower right of the pointer so that it never hides the line the pointer is over.
struct Ghost {
    words: SharedString,
    theme: Theme,
    /// Where in its line the line was taken.
    grab: (f32, f32),
}

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let card = div()
            .elevated(&theme, design::POP)
            .max_w(px(320.0))
            .h(px(thread_card::ROW))
            .relative()
            .left(px(self.grab.0 + 16.0))
            .top(px(self.grab.1 + 14.0))
            .px(px(thread_card::SIDE))
            .flex()
            .items_center()
            .gap(px(thread_card::GAP))
            .overflow_hidden()
            .whitespace_nowrap()
            .child(grip(theme.text_faint))
            .child(div().min_w_0().truncate().text_size(px(thread_card::NAME)).text_color(theme.text).child(self.words.clone()));
        named(card, || "chat-queue-ghost".to_string())
    }
}

/// The line that says where the carried line would land: over the edge of the line that the pointer is over, with a dot at its start.
fn landing_line(landing: Landing, theme: Theme) -> AnyElement {
    let colour = design::drop_colour(&theme);
    let line = div().absolute().left(px(0.0)).right(px(0.0)).h(px(LANDING)).bg(colour).child(div().absolute().left(px(0.0)).top(px((LANDING - LANDING_DOT) / 2.0)).size(px(LANDING_DOT)).shaped(Form::Chip).bg(colour));
    let line = if landing.after { line.bottom(px(-LANDING / 2.0)) } else { line.top(px(-LANDING / 2.0)) };
    named(line, || "chat-queue-landing".to_string()).into_any_element()
}

impl ChatView {
    /// The row `row` of the line at `n`, which waits at `place` among `group`, made a thing to take by hand and a place to let go on. The line that the carried one would
    /// land by has the blue line (`chat-queue-landing` to a script) for as long as the pointer is over it and a line is carried.
    ///
    /// `name` is the name that the program gave the line, where it gave one (`queue_join`): a press on the line with Shift, or with Command (Control on a PC), picks it to be combined with the lines next to it,
    /// and a line that is `picked` has a wash under it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn queue_line(&self, n: usize, place: usize, group: (usize, usize), text: &str, files: Vec<String>, shown: &str, name: Option<u64>, picked: bool, row: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let carried = Carried { pane: cx.entity_id(), owner: self.who_now(cx), files, name, place, group, text: text.to_string(), shown: SharedString::from(shown.to_string()) };
        // Lit only while something is carried: a line that was let go outside every row leaves nothing lit behind.
        let landing = self.queue_over.filter(|landing| landing.place == place && cx.has_active_drag());
        let line = div()
            .id(("queue-line", n))
            .group(group_name(n))
            .relative()
            .w_full()
            .cursor_grab()
            .on_drag(carried, move |carried, grab, _, cx| {
                let (words, grab) = (carried.shown.clone(), (f32::from(grab.x), f32::from(grab.y)));
                cx.new(|_| Ghost { words, theme, grab })
            })
            // Every line hears every move of the drag: the one that has the pointer is lit and the one that had it is not.
            .on_drag_move::<Carried>(cx.listener(move |this, event: &gpui_kit::DragMoveEvent<Carried>, _, cx| {
                let inside = event.bounds.contains(&event.event.position);
                let carried = event.drag(cx).clone();
                this.queue_over_moved(place, &carried, inside, cx);
            }))
            .on_drop(cx.listener(move |this, carried: &Carried, _, cx| {
                cx.stop_propagation();
                this.queue_dropped(carried, place, cx);
            }))
            .when(picked, |line| line.bg(thread_card::Seat::Field.hover(theme)).shaped(Form::Chip))
            .when_some(name, |line, id| {
                line.on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                    let modifiers = event.modifiers();
                    if modifiers.shift {
                        this.queue_pick_id(id, super::queue_join::How::Range, cx);
                    } else if modifiers.secondary(cx) {
                        this.queue_pick_id(id, super::queue_join::How::Toggle, cx);
                    }
                }))
            })
            .child(row)
            .children(landing.map(|landing| landing_line(landing, theme)));
        line.into_any_element()
    }

    fn queue_source_matches(&self, carried: &Carried, cx: &Context<Self>) -> bool {
        if carried.pane != cx.entity_id() || carried.owner != self.who_now(cx) {
            return false;
        }
        let (rows, first) = self.queued_lines(cx);
        let at = carried.place;
        if group(at, first, rows.len()) != carried.group {
            return false;
        }
        let id = if at < first { self.queue_names(cx).get(at).and_then(|fact| fact.as_ref().map(|fact| fact.id)) } else { None };
        id == carried.name && rows.get(at).is_some_and(|(_, text, files)| text == &carried.text && files == &carried.files)
    }

    /// The pointer moved while the line `carried` is carried, and `inside` says whether it is on the line at `place`: that line has the blue line, and the one that had it
    /// has not. A line is never lit over itself or over a line of the other group.
    fn queue_over_moved(&mut self, place: usize, carried: &Carried, inside: bool, cx: &mut Context<Self>) {
        // A line that is not at the place the hand took it from any more (the program moved it, the agent took it to run) is let go nowhere (`queue_dropped`), so no blue line promises it a move.
        let here = inside.then(|| landing(carried.place, carried.group, place)).flatten().filter(|_| self.queue_source_matches(carried, cx));
        match here {
            Some(here) if self.queue_over != Some(here) => {
                self.queue_over = Some(here);
                cx.notify();
            }
            None if self.queue_over.is_some_and(|over| over.place == place) => {
                self.queue_over = None;
                cx.notify();
            }
            _ => {}
        }
    }

    /// The line `carried` was let go on the line at `onto`: it takes that place and the lines between shift by one. The place that the hand took it from was said some time ago, and the
    /// queue goes on while the line is carried: a line that is not at that place any more is not moved, for a move told from it would carry the line that stands there, or none.
    fn queue_dropped(&mut self, carried: &Carried, onto: usize, cx: &mut Context<Self>) {
        self.queue_over = None;
        if landing(carried.place, carried.group, onto).is_some() && self.queue_source_matches(carried, cx) {
            self.queue_carry(carried.place, onto, carried, cx);
        }
        cx.notify();
    }

    /// The line at `from` is put at `to`. The lines that wait for the agent are moved whole; the engine's are moved one place at a time, and the moves stop at the first that
    /// did not take (the link to the program is down), so that no line is put out of its order: the words of the line are looked for at each place it should have come to.
    fn queue_carry(&mut self, from: usize, to: usize, carried: &Carried, cx: &mut Context<Self>) {
        if self.first_held(cx).is_some_and(|first| from >= first) {
            self.queue_move(from, to, cx);
            return;
        }
        for (at, next) in steps(from, to) {
            self.queue_move(at, next, cx);
            // A refused swap can leave another message with the same
            // caption at next. Never continue the drag with its attachments.
            let arrived = self.terminal.read(cx).chat().is_some_and(|log| {
                log.items.iter().filter_map(|item| match item {
                    Item::User { text, files, queued: true } => Some((text, files)),
                    _ => None,
                }).nth(next) == Some((&carried.text, &carried.files))
            });
            if !arrived {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_let_go_on_another_of_its_own_group_and_never_on_itself_or_on_the_other_group() {
        // Two engine lines, places 0 and 1, and two that wait for the agent, places 2 and 3.
        assert_eq!(group(0, 2, 4), (0, 2));
        assert_eq!(group(1, 2, 4), (0, 2));
        assert_eq!(group(2, 2, 4), (2, 4));
        assert_eq!(group(3, 2, 4), (2, 4));
        assert_eq!(landing(1, (0, 2), 0), Some(Landing { place: 0, after: false }), "from below: before it");
        assert_eq!(landing(0, (0, 2), 1), Some(Landing { place: 1, after: true }), "from above: after it");
        assert_eq!(landing(1, (0, 2), 1), None, "not over itself");
        assert_eq!(landing(1, (0, 2), 2), None, "not into the group of the lines that wait for the agent");
        assert_eq!(landing(2, (2, 4), 1), None, "nor out of it");
        assert_eq!(landing(0, (0, 0), 0), None, "an empty group takes nothing");
    }

    #[test]
    fn a_move_is_one_place_at_a_time_in_either_direction() {
        assert_eq!(steps(0, 3), [(0, 1), (1, 2), (2, 3)]);
        assert_eq!(steps(3, 1), [(3, 2), (2, 1)]);
        assert_eq!(steps(2, 2), []);
    }
}
