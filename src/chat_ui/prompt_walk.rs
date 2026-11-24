//! The keys that walk a Thread from one message of the person to the next: `⌘↑` goes to the message before the place that is read, `⌘↓` to the one after it, and
//! the `⌘↓` that has no message after it goes to the end of the Thread. They are the keys of a terminal's prompts (`previous-prompt` and `next-prompt`, for a shell
//! that says where its prompts are) in a Thread, and they work where the keyboard is on the Thread and not in its field: the field's own `⌘↑` and `⌘↓` (the start
//! and the end of the draft) are deeper in the key context and stay where they are.
//!
//! What is decided (where a key goes, how far a glide has come) is plain arithmetic of the rows that the last frame drew, and `tests/prompt_walk.rs` holds it;
//! what touches the list is at the end. The list goes to a message the way `reveal` takes it (the message at its place under the top, the rows that were left
//! out built first), by a short glide where motion is wanted and by a jump where it is not (`widgets::moves`: not for someone who asked for less, not in a
//! scripted run).

use super::history_rail::{SLACK, at_end};
use super::prompt_index::{Prompt, PromptIndex};
use super::*;
use widgets::Tempo;

/// Which way a key walks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Toward {
    Previous,
    Next,
}

/// Where a key takes the Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// To the message at this item.
    Message(usize),
    /// To the end of the Thread: there is no message after the place that is read.
    End,
    /// Nowhere: there is no message before it, or the Thread is at its end already.
    Stay,
}

/// Where the person is, as the last frame drew the list.
pub(super) struct Here {
    /// The rows that were drawn, each as its item and the heights it reaches from and to (`Spans::rows`).
    pub(super) rows: Vec<(usize, f32, f32)>,
    /// The height in the window at which the list stands a message that it goes to: the top of the list and its padding (`reveal` puts a row there).
    pub(super) landing: f32,
    /// The Thread is at its end (`history_rail::at_end`), or all of it is in view.
    pub(super) at_end: bool,
}

/// Where a message stands against the place that a message is gone to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// Over it by more than a row that has landed is off its place (`SLACK`), or older than the cut, or before the first row that was drawn.
    Above,
    /// At it: this is the message that was gone to, or the one that begins there.
    At,
    /// Under it.
    Below,
}

impl Here {
    fn place_of(&self, prompt: &Prompt) -> Place {
        // A message that has no row was left out of the Thread (it is older than the cut): it is above every row there is.
        if prompt.row.is_none() {
            return Place::Above;
        }
        let at = self.rows.partition_point(|&(item, ..)| item < prompt.item);
        match self.rows.get(at) {
            Some(&(item, top, _)) if item == prompt.item => {
                if top < self.landing - SLACK {
                    Place::Above
                } else if top <= self.landing + SLACK {
                    Place::At
                } else {
                    Place::Below
                }
            }
            // A message that has a row and was not drawn is before the first row that was drawn, or after the last. Where no row was drawn yet the Thread is
            // read from its end, as it grows, so every message is behind the reader.
            _ if at == 0 => Place::Above,
            _ => Place::Below,
        }
    }
}

/// Where `way` takes the Thread from the place that `here` says.
///
/// Back goes to the last message that is over the place where a message that is gone to stands: the one that is being answered, if its words have gone up out
/// of the list, and else the one before it. Forward goes to the first that is under that place, and to the end where there is none. A Thread that is at its end
/// has nothing under it to go to.
pub(super) fn step(index: &PromptIndex, way: Toward, here: &Here) -> Step {
    let prompts = index.all();
    match way {
        Toward::Previous => prompts.iter().rev().find(|prompt| here.place_of(prompt) == Place::Above).map_or(Step::Stay, |prompt| Step::Message(prompt.item)),
        Toward::Next if here.at_end => Step::Stay,
        Toward::Next => prompts.iter().find(|prompt| here.place_of(prompt) == Place::Below).map_or(Step::End, |prompt| Step::Message(prompt.item)),
    }
}

/// Where `way` takes the Thread from the message at `item`, which a key went to a moment ago and which no frame has shown there yet: a key that comes before
/// the list has been drawn walks on from the message the last one went to, and does not go to the same one twice.
pub(super) fn beside(index: &PromptIndex, way: Toward, item: usize) -> Step {
    let prompts = index.all();
    let at = prompts.partition_point(|prompt| prompt.item < item);
    match way {
        Toward::Previous => at.checked_sub(1).map_or(Step::Stay, |before| Step::Message(prompts[before].item)),
        Toward::Next => {
            let after = if prompts.get(at).is_some_and(|prompt| prompt.item == item) { at + 1 } else { at };
            prompts.get(after).map_or(Step::End, |prompt| Step::Message(prompt.item))
        }
    }
}

/// The message that `Edit the nearest message` opens (b3594), as its item, and whether its words are in sight. The first message whose words reach under the place where a message lands
/// (`Here::landing`) is what stands at the top of the list, as Cursor takes the message at the top of what is visible. Where none of their words is in sight, an answer fills the list: the
/// message that answer belongs to is the last one before the row at the top, and the key takes the list to it; where that one cannot be opened, the one before it, and where there is none
/// before, the first after. A message that cannot be opened (`editable`) is passed over, and one that has no row (older than the cut) is not in the list to be opened. A Thread no frame has
/// drawn yet is read from its end, so the last message is the one that was answered.
pub(super) fn nearest(index: &PromptIndex, here: &Here, editable: impl Fn(usize) -> bool) -> Option<(usize, bool)> {
    let prompts: Vec<&Prompt> = index.all().iter().filter(|prompt| prompt.row.is_some() && editable(prompt.item)).collect();
    let reaches = |item: usize| here.rows.iter().any(|&(row, _, bottom)| row == item && bottom > here.landing);
    if let Some(prompt) = prompts.iter().find(|prompt| reaches(prompt.item)) {
        return Some((prompt.item, true));
    }
    let top = here.rows.iter().find(|&&(_, _, bottom)| bottom > here.landing).map_or(usize::MAX, |&(item, ..)| item);
    let answered = prompts.iter().rev().find(|prompt| prompt.item < top);
    answered.or_else(|| prompts.iter().find(|prompt| prompt.item >= top)).map(|prompt| (prompt.item, false))
}

/// The move of a glide: how long it takes and the curve it takes it on (the table's `FOLLOW_LONG`, the move of the rows that rise as an answer grows).
const MOVE: Tempo = Tempo::FOLLOW_LONG;

/// The farthest a glide goes, in heights of the list: a message that is further than that is gone to by a jump, since a glide over rows that have not been
/// measured has no length that is true.
const FARTHEST: f32 = 2.5;

/// How many of the points of a glide of `distance` have been gone when `done` of its time is gone: none at its start, and all of them at its end, to the last
/// bit.
pub(super) fn glided(distance: f32, done: f32) -> f32 {
    distance * MOVE.curve.at(done)
}

/// A glide of the list to a message, from where the row of the message was when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Glide {
    item: usize,
    began: Instant,
    /// How far the row of the message was from the place where it lands: positive when it was under it.
    distance: f32,
    /// How much of that was gone by the last frame.
    moved: f32,
}

/// The message that the last key went to, and at which frame of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Gone {
    item: usize,
    frames: u64,
}

/// What a Thread remembers of its walk between messages.
#[derive(Default)]
pub(super) struct Walk {
    gone: Option<Gone>,
    glide: Option<Glide>,
}

impl Walk {
    /// The message that the last key went to, while no frame has been drawn since and while the list is still gliding to it: where the next key starts from.
    /// Once the list is drawn at rest, the place that it shows is where the next key starts from.
    fn base(&self, frames: u64) -> Option<usize> {
        let gone = self.gone?;
        (self.glide.is_some() || gone.frames == frames).then_some(gone.item)
    }
}

impl ChatView {
    /// `⌘↑` and `⌘↓` with the keyboard on the Thread, and the commands of the palette that are the same: the list goes to the message of the person before the
    /// place that is read, or after it, and from the last message to the end. A sheet over the Thread has the keys for itself.
    pub(crate) fn walk_prompts(&mut self, way: Toward, cx: &mut Context<Self>) {
        self.take_the_step(way, cx);
    }

    /// The keys as the window hears them: the walk, and the keyboard goes along when it was on the words of a message (a press on the words puts it there). That row may
    /// be out of the list after the move, and a keyboard on a row that is not drawn has no keys, so the next key would be nobody's: it goes to the message that the list
    /// was taken to, and to the field when the list goes to the end, where the field is.
    pub(super) fn walk_by_key(&mut self, way: Toward, window: &mut Window, cx: &mut Context<Self>) {
        let on_words = self.keyboard_on_words(window, cx).is_some();
        let taken = self.take_the_step(way, cx);
        if !on_words {
            return;
        }
        match taken {
            Step::Message(item) => window.focus(&self.stop_handle(&format!("msg-row-{item}"), cx), cx),
            Step::End => {
                self.step_back_to_field(window, cx);
            }
            Step::Stay => {}
        }
    }

    /// Another move has the list (a page key, a jump to a row that is far): the walk's own glide, if it is on its way, is over, so that two moves do not give the list
    /// their steps and the one that ends does not put the list back where it was going.
    pub(super) fn walk_let_go(&mut self) {
        self.walk.glide = None;
    }

    /// Where the key goes and the list on its way there; what it was.
    fn take_the_step(&mut self, way: Toward, cx: &mut Context<Self>) -> Step {
        if self.omp_sheet.is_some() || self.picker_sheet.is_some() {
            return Step::Stay;
        }
        let next = self.next_step(way, cx);
        match next {
            Step::Message(item) => self.go_to_message(item, cx),
            Step::End => {
                self.walk = Walk::default();
                self.list.update(cx, |list, cx| list.glide_to_end(cx));
                cx.notify();
            }
            Step::Stay => {}
        }
        next
    }

    /// Where the key `way` goes from here: from the message that was gone to last while the list stands where that took it, else from the place that is read.
    fn next_step(&self, way: Toward, cx: &App) -> Step {
        let index = self.prompts(cx);
        let frames = self.spans.borrow().frames();
        match self.walk.base(frames) {
            Some(item) => beside(&index, way, item),
            None => step(&index, way, &self.here(cx)),
        }
    }

    /// What the two keys would do from here, told to a scripted run as two boxes: `chat-prompt-prev` and `chat-prompt-next` are the row of the message that each key
    /// goes to, where that row is in sight. A key that goes to the end or nowhere has no box, nor has one whose message is out of sight. A person sees nothing of it.
    #[cfg(feature = "offscreen")]
    pub(super) fn say_the_ways(&self, cx: &App) {
        let Some((left, right)) = self.spans.borrow().sides() else { return };
        for (name, way) in [("chat-prompt-prev", Toward::Previous), ("chat-prompt-next", Toward::Next)] {
            let Step::Message(item) = self.next_step(way, cx) else { continue };
            let row = self.spans.borrow().rows().iter().copied().find(|row| row.0 == item);
            if let Some((_, top, bottom)) = row {
                let (at, size) = (gpui_kit::point(px(left), px(top)), gpui_kit::size(px(right - left), px(bottom - top)));
                crate::probe::note(name, gpui_kit::Bounds::new(at, size));
            }
        }
    }

    /// Whether a Thread has a message of the person to walk to: the palette lists its two commands only then.
    pub(crate) fn has_prompts(&self, cx: &App) -> bool {
        !self.prompts(cx).all().is_empty()
    }

    /// Where the person is, as the last frame drew the list.
    pub(super) fn here(&self, cx: &App) -> Here {
        let spans = self.spans.borrow();
        let scrolled_up = self.list.read(cx).is_scrolled_up();
        let below = last_drawn(&self.slots).and_then(|last| spans.end_of(last)).map(|(below, _)| below);
        Here { rows: spans.rows().to_vec(), landing: spans.top() + self.landing_inset(cx), at_end: at_end(scrolled_up, below) }
    }

    /// How far under the top of the list `reveal` stands a row: the list's padding, and the room of the drawer of to-dos where it is open.
    fn landing_inset(&self, cx: &App) -> f32 {
        S4 + if self.todos_at(cx) == strip::TodosAt::Drawer { TODOS_ROOM } else { 0.0 }
    }

    /// The list goes to the message at `item`, and the strip at the side marks it as it marks a message that was pressed.
    pub(super) fn go_to_message(&mut self, item: usize, cx: &mut Context<Self>) {
        let (frames, glide) = {
            let spans = self.spans.borrow();
            let landing = spans.top() + self.landing_inset(cx);
            let height = spans.height();
            let distance = spans.rows().iter().find(|(ix, ..)| *ix == item).map(|&(_, top, _)| top - landing);
            (spans.frames(), distance.filter(|distance| widgets::moves() && distance.abs() > 1.0 && distance.abs() <= FARTHEST * height))
        };
        self.walk.gone = Some(Gone { item, frames });
        self.rail.update(cx, |rail, cx| rail.went_to(item, cx));
        match glide {
            Some(distance) => {
                // A jump that is on its way to somewhere else is let go of: two moves would give the list their steps both.
                self.list.update(cx, |list, _| list.let_go());
                self.walk.glide = Some(Glide { item, began: widgets::now(), distance, moved: 0.0 });
                cx.notify();
            }
            None => {
                self.walk.glide = None;
                self.glide_to(item, cx);
            }
        }
    }

    /// A frame of the glide, if there is one: the list is taken the part of the way that the time says, and a frame is asked for again until it has come, when
    /// the message is put at its place as `reveal` puts it, to the last bit.
    pub(super) fn glide_walk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(glide) = self.walk.glide else { return };
        let done = widgets::now().saturating_duration_since(glide.began).as_secs_f32() / MOVE.time.as_secs_f32();
        if done >= 1.0 || !widgets::moves() {
            self.walk.glide = None;
            self.reveal(glide.item, cx);
            return;
        }
        let moved = glided(glide.distance, done);
        self.list.read(cx).scroll_by(moved - glide.moved);
        self.walk.glide = Some(Glide { moved, ..glide });
        if !widgets::step_mode() {
            window.request_animation_frame();
        }
    }
}
