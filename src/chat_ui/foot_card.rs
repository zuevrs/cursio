//! The one card that stands between a Thread's last row and its field (`pack_thread_foot_states_seen_1128`, his A1149c). When something needs the person, ONE card of one
//! shape stands there: it says in its first line what it needs, offers one plain way on, and at rest nothing is there. Before this the cards of that place were six drawings
//! (a framed card with a white button for the switch of agent, the budget and the offer to compact; a line with a button for the restart and for the plan's limit; a bare
//! line for the branch and for the cache; a strip for the dictation; a banner for an edit; a hairline over rows for the programs left running), with three gaps to the field and
//! four ways to put a word.
//!
//! A card here is the field's own family (`thread_card::Seat::Field`: a panel's corner, the field's ground, its one edge), a head (a mark, the sentence that says what is needed in the text's
//! ink, a quiet note after it) with the card's ways at its right (quiet words, the main one last and in the text's ink: no card has a button of its own), and under the head a
//! sentence or rows where there is more to say. Its place is one place: the card with `GAP` of room under it, over the field, in the flow, so that it takes room from the list and
//! none from the field; where the Thread is too narrow for the head and the ways in one line the ways go under the head, at the right, and what is longer than a line is never cut
//! (`shape`: a quiet note and the code after the title go under the head, the code at the left of the ways or in a line of its own, and a title that is longer than the line by itself wraps).
//!
//! The kinds that may stand are `over_order`; the rest of the foot (the programs left running, the line of the cache, the banner of an edit, the strip of the dictation) are drawn
//! here too, in the same frame, and stand nearest the field as they did.

use super::thread_card::{self, Head, Row, Seat, ThreadCard};
use super::*;
use gpui_kit::component::Disableable as _;
use gpui_kit::{KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent, MouseUpEvent, deferred};
use std::cell::Cell;
use std::rc::Rc;

/// The room between a card and the field it docks over: one number for every card of the place, the card that asks (`ask_dock`), the band of a Thread that ended (`render`) and the
/// cards of the row of pills (here). Cursor's `--agent-conversation-composer-top-overlay-gap` is 6 (`var(--cursor-spacing-1-5, 6px)`, `tokens_decls.tsv:6`); what that token spaces
/// exactly is read from its NAME only, and ours was `S2`, 8.
pub(super) const GAP: f32 = 6.0;

/// How large the dot of a state is: a dot of a state, under eight points.
pub(super) const DOT: f32 = 6.0;

/// The widest a card of the foot is: the field's own width (`field::CARD_MAX` is the column's).
const AT_MOST: f32 = 780.0;

/// How wide a letter of the head's sentence is, on average, and how wide one of a way's words, of the quiet note and of the code after the title is: a guess that errs on the wide side,
/// so that what is said to fit does (`shape`). The code is as wide as it asked for at most (`branch_notice.rs` cuts it there).
const LETTER_TITLE: f32 = 7.4;
const LETTER_WAY: f32 = 6.5;
const LETTER_NOTE: f32 = 6.4;
const LETTER_CODE: f32 = 7.4;
const CODE_MOST: f32 = 260.0;

/// What stands at the head's left, in the rail the head keeps for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sign {
    /// The dot of a state that waits for the person (`waiting`).
    Dot,
    /// The warning, where something is in the way or was lost.
    Warn,
    /// A fact, where the card only tells.
    Info,
    /// What is being changed (the pencil of an edit).
    Edit,
    /// The microphone, while the person talks.
    Mic,
    /// The arc that turns while something is got ready for the person, who only waits (the mark of the quiet line of a start).
    Working,
    /// The wave of a spoken conversation, quiet while the microphone is shut.
    Wave,
    /// The same wave while the microphone is open, in the ink of what is at work.
    WaveLive,
}

/// The ink of a way: the others are dim, the main one is the text's, and one that throws something away is the danger's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ink {
    Dim,
    Text,
    Danger,
}

/// What a way does when it is pressed.
type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// What a way that is held does when it goes down and when it comes up.
type Edge = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// A way that is held and not pressed: what it asks while it is down and when it is let go of. `held` is kept by the Thread, so that it outlives the frame that made the way: the button that
/// goes down in one frame comes up in another.
struct Hold {
    held: Rc<Cell<bool>>,
    down: Edge,
    up: Edge,
}

/// One of a card's ways on: a quiet word that does something. The main one stands in the text's ink (and is the last of the ways, but for the card that offers a press of its own first); the others are dim.
pub(super) struct Way {
    probe: &'static str,
    label: SharedString,
    /// A picture and what it says when rested on, for a way that is a button with a picture on it (what the dictation ends with).
    icon: Option<(&'static str, &'static str)>,
    ink: Ink,
    waiting: bool,
    press: Press,
    hold: Option<Hold>,
    /// For a way that is a picture: the stop of the Tab key that it stands in, so that the keyboard reaches it and presses it (Enter and Space) as the words of the other ways are.
    stop: Option<FocusHandle>,
    /// For a way that is a picture: whether the list it opens is open now (`opens_list`).
    list: Option<bool>,
    /// For a way that is a picture: it is lit while what it stands for is on (`lit`).
    lit: bool,
}

impl Way {
    /// A way called `probe` (the name a script presses it by) that says `label` and does `press`.
    pub(super) fn new(probe: &'static str, label: impl Into<SharedString>, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Way { probe, label: label.into(), icon: None, ink: Ink::Dim, waiting: false, press: Box::new(press), hold: None, stop: None, list: None, lit: false }
    }

    /// A way that is held: `down` is asked when the pointer goes down on it, or Space or Return does while it has the keyboard, and `up` when it is let go of (the pointer comes up anywhere, or
    /// the key does), each once for a hold, whichever way it was made.
    pub(super) fn held(
        probe: &'static str,
        label: impl Into<SharedString>,
        held: Rc<Cell<bool>>,
        down: impl Fn(&mut Window, &mut App) + 'static,
        up: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        let hold = Hold { held, down: Rc::new(down), up: Rc::new(up) };
        Way { probe, label: label.into(), icon: None, ink: Ink::Dim, waiting: false, press: Box::new(|_, _, _| {}), hold: Some(hold), stop: None, list: None, lit: false }
    }

    /// A way that is a picture (a path of the assets) with `tip` said when it is rested on: for what is pressed while the person talks and has no eye for words.
    pub(super) fn icon(probe: &'static str, icon: &'static str, tip: &'static str, press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        Way { probe, label: SharedString::default(), icon: Some((icon, tip)), ink: Ink::Dim, waiting: false, press: Box::new(press), hold: None, stop: None, list: None, lit: false }
    }

    /// A picture that is held and not pressed, as the button that talks is (`held`): what it asks while it is down and when it is let go of is once for a hold, by the pointer or, where it is a stop
    /// (`stop`), by Space and Return. `tip` says what it is when it is rested on.
    pub(super) fn held_icon(
        probe: &'static str,
        icon: &'static str,
        tip: &'static str,
        held: Rc<Cell<bool>>,
        down: impl Fn(&mut Window, &mut App) + 'static,
        up: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        let hold = Hold { held, down: Rc::new(down), up: Rc::new(up) };
        Way { probe, label: SharedString::default(), icon: Some((icon, tip)), ink: Ink::Dim, waiting: false, press: Box::new(|_, _, _| {}), hold: Some(hold), stop: None, list: None, lit: false }
    }

    /// A picture that stays lit while what it stands for is on (the microphone while it listens, the text while the Thread is away from its latest).
    pub(super) fn lit(mut self, on: bool) -> Self {
        self.lit = on;
        self
    }

    /// A picture that is a stop of the Tab key (`handle` is kept from one frame to the next): the ring of a key is drawn round it and Enter and Space press it, as a click does.
    pub(super) fn stop(mut self, handle: FocusHandle) -> Self {
        self.stop = Some(handle);
        self
    }

    /// A picture that opens a list: it stays lit while the list is open (`open`), and its tip keeps out of the list's way.
    pub(super) fn opens_list(mut self, open: bool) -> Self {
        self.list = Some(open);
        self
    }

    /// How wide it is drawn: a word by its letters, a picture by its button.
    fn wide(&self) -> f32 {
        if self.icon.is_some() { crate::controls::ICON_BUTTON } else { word_width(&self.label) }
    }

    /// The way that goes on: in the text's ink, where the others are dim.
    pub(super) fn main(mut self) -> Self {
        self.ink = Ink::Text;
        self
    }

    /// The way that throws something away: in the ink of a danger.
    pub(super) fn danger(mut self) -> Self {
        self.ink = Ink::Danger;
        self
    }

    /// The way that was pressed and is at work: its word says so and it is not pressed twice.
    pub(super) fn waiting(mut self) -> Self {
        self.waiting = true;
        self
    }

    fn element(self, theme: Theme) -> AnyElement {
        let ink = match self.ink {
            Ink::Dim => dim(theme),
            Ink::Text => theme.text,
            Ink::Danger => theme.danger,
        };
        let probe = self.probe;
        let press = self.press;
        if let Some((icon, tip)) = self.icon {
            let button = crate::controls::icon_button(probe, icon, theme).tip(tip, None);
            // A picture that throws something away (the end of a conversation) is drawn in the danger's ink, as the word of such a way is.
            let button = if self.ink == Ink::Danger { button.ink(theme.danger) } else { button };
            let button = match self.list {
                Some(open) => button.selected(open).opens_list(open),
                None => button,
            };
            let button = if self.lit { button.selected(true) } else { button };
            return match self.stop {
                None => named(button.on_click(move |event: &ClickEvent, window, cx| press(event, window, cx)), || probe.to_string()).into_any_element(),
                // The stop takes the press, from the pointer and from the keys, and the button in it only draws.
                Some(handle) => {
                    let stop = crate::controls::key_stop(div().id((probe, 1usize)).flex_none().shaped(Form::Chip), &handle, probe, &theme);
                    let stop = match self.hold {
                        None => stop.on_click(move |event: &ClickEvent, window, cx| press(event, window, cx)),
                        // A picture that is held goes down once and comes up once, as the held word does.
                        Some(Hold { held, down, up }) => {
                            let (pressed, let_go, outside, key_down, key_up) = (held.clone(), held.clone(), held.clone(), held.clone(), held);
                            let (go_down, key_goes_down) = (down.clone(), down);
                            let (go_up, outside_goes_up, key_goes_up) = (up.clone(), up.clone(), up);
                            stop.on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                                if !pressed.replace(true) {
                                    go_down(window, cx);
                                }
                            })
                            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
                                if let_go.replace(false) {
                                    go_up(window, cx);
                                }
                            })
                            .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
                                if outside.replace(false) {
                                    outside_goes_up(window, cx);
                                }
                            })
                            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                                if matches!(event.keystroke.key.as_str(), "space" | "enter") && !event.is_held && !key_down.replace(true) {
                                    key_goes_down(window, cx);
                                    cx.stop_propagation();
                                }
                            })
                            .on_key_up(move |event: &KeyUpEvent, window, cx| {
                                if matches!(event.keystroke.key.as_str(), "space" | "enter") && key_up.replace(false) {
                                    key_goes_up(window, cx);
                                }
                            })
                        }
                    };
                    named(stop.child(button), || probe.to_string()).into_any_element()
                }
            };
        }
        let button = thread_card::action((probe, 0), probe, self.label, ink).disabled(self.waiting);
        let button = match self.hold {
            None => button.on_click(move |event: &ClickEvent, window, cx| press(event, window, cx)),
            Some(Hold { held, down, up }) => {
                // The press goes down once and comes up once: the pointer's release is heard wherever it happens, and a key that is held sends its press again and again, of which the first is the one.
                let (pressed, let_go, outside, key_down, key_up) = (held.clone(), held.clone(), held.clone(), held.clone(), held);
                let (go_down, key_goes_down) = (down.clone(), down);
                let (go_up, outside_goes_up, key_goes_up) = (up.clone(), up.clone(), up);
                button
                    .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                        if !pressed.replace(true) {
                            go_down(window, cx);
                        }
                    })
                    .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
                        if let_go.replace(false) {
                            go_up(window, cx);
                        }
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, window, cx| {
                        if outside.replace(false) {
                            outside_goes_up(window, cx);
                        }
                    })
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter") && !event.is_held && !key_down.replace(true) {
                            key_goes_down(window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .on_key_up(move |event: &KeyUpEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "space" | "enter") && key_up.replace(false) {
                            key_goes_up(window, cx);
                        }
                    })
            }
        };
        named(button, || probe.to_string()).into_any_element()
    }
}

/// How wide a quiet word of a way is: its letters and the room round them.
pub(super) fn word_width(label: &str) -> f32 {
    label.chars().count() as f32 * LETTER_WAY + 2.0 * S2
}

/// How many letters of a sentence fit in `room` points, by the guess that `shape` makes: for a text that the caller cuts itself (the words that are heard).
pub(super) fn letters_in(room: f32) -> usize {
    (room.max(0.0) / LETTER_TITLE) as usize
}

/// Whether `line` points of words and these ways (each as wide as `Way::wide` says) fit in one line of a head `width` points wide: the head has `SIDE` at both ends, the rail of the mark and
/// the room after it, the words, the room, the ways, and the card's own room at both sides.
fn fits(width: f32, line: f32, ways: &[f32]) -> bool {
    let ways_wide: f32 = ways.iter().sum::<f32>() + ways.len().saturating_sub(1) as f32 * S1;
    let around = 2.0 * thread_card::SIDE + thread_card::SIGN + thread_card::GAP + 2.0 * thread_card::ROOM;
    around + line + if ways.is_empty() { 0.0 } else { thread_card::GAP + ways_wide } <= width
}

/// How a head is laid out where the Thread is `width` points wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    /// The sentence is longer than the line by itself: it wraps.
    wraps: bool,
    /// The quiet note has no room in the sentence's line (or the sentence wraps): it stands under the head, where the words of the head begin.
    note_under: bool,
    /// The code after the sentence has no room in its line: it stands under the head, at the left of the ways.
    code_under: bool,
    /// The ways have no room at the right of the head: they go under it, at the right.
    ways_under: bool,
    /// The code under the head and the ways have no room in one line: the code has a line of its own and the ways another.
    apart: bool,
}

/// The shape of a head of a sentence of `title` letters, a quiet note of `note` letters and a code of `code` letters (each 0 where there is none), with these ways, at `width`: the sentence is
/// the part that gives way, so the ways stay at the right while it has the room for its words, and go under it when it has not. The note and the code go under before the sentence is cut and
/// before the ways go under (a note that is a count grows as it counts, and a Stop that moved from the head to under it and back as the words lengthened would be a button that is not where
/// the hand left it), and a sentence that is longer than the line wraps, so that nothing the card says is cut at its end (`one_line` is the card whose sentence grows while it stands and is the
/// one that is). A guess from the number of letters, which is the point: it is the same for every card and a test can hold it.
fn shape(width: f32, title: usize, note: usize, code: usize, ways: &[f32], one_line: bool) -> Shape {
    if one_line {
        return Shape { wraps: false, note_under: false, code_under: false, ways_under: false, apart: false };
    }
    let title_wide = title as f32 * LETTER_TITLE;
    let note_wide = if note == 0 { 0.0 } else { thread_card::GAP + note as f32 * LETTER_NOTE };
    let code_alone = if code == 0 { 0.0 } else { (code as f32 * LETTER_CODE).min(CODE_MOST) };
    let code_wide = if code == 0 { 0.0 } else { thread_card::GAP + code_alone };
    let wraps = !fits(width, title_wide, &[]);
    let note_under = note > 0 && (wraps || !fits(width, title_wide + note_wide, ways));
    let beside = title_wide + if note_under { 0.0 } else { note_wide };
    // The code goes under the head before the ways do: the ways are what is pressed and stay at the right of the head for as long as the sentence and they have the room.
    let code_under = code > 0 && !fits(width, beside + code_wide, ways);
    let line = beside + if code_under { 0.0 } else { code_wide };
    let ways_under = wraps || !fits(width, line, ways);
    // The code under the head shares its line with the ways where both fit; where they do not, each has a line.
    let apart = code_under && ways_under && !fits(width, code_alone, ways);
    Shape { wraps, note_under, code_under, ways_under, apart }
}

/// A card of the foot, as it is asked for.
pub(super) struct FootCard {
    theme: Theme,
    name: &'static str,
    sign: Sign,
    title: SharedString,
    note: Option<SharedString>,
    before: Option<AnyElement>,
    chip: Option<(AnyElement, usize)>,
    said: Option<SharedString>,
    said_warns: bool,
    said_most: Option<f32>,
    field: Option<AnyElement>,
    lines: Option<AnyElement>,
    rows: Vec<Row>,
    ways: Vec<Way>,
    width: f32,
    one_line: bool,
    quiet: bool,
    frame: Option<&'static str>,
    also: Vec<String>,
    title_also: Vec<String>,
    note_also: Vec<String>,
    /// Cards that stand in this one's frame, after its own parts (`then`).
    then: Vec<FootCard>,
}

impl FootCard {
    /// A card called `name` (the name a script knows its box by; `NAME-strip` is its box with the room under it, `NAME-title` its sentence, `NAME-body` the sentence under it) that says `title`.
    pub(super) fn new(theme: Theme, name: &'static str, sign: Sign, title: impl Into<SharedString>) -> Self {
        FootCard {
            theme,
            name,
            sign,
            title: title.into(),
            note: None,
            before: None,
            chip: None,
            said: None,
            said_warns: false,
            said_most: None,
            field: None,
            lines: None,
            rows: Vec::new(),
            ways: Vec::new(),
            width: AT_MOST,
            one_line: false,
            quiet: false,
            frame: None,
            also: Vec::new(),
            title_also: Vec::new(),
            note_also: Vec::new(),
            then: Vec::new(),
        }
    }

    /// The ways stay at the right of the head however long the sentence grows, which is cut at the end of its line: for a sentence that is not the card's to choose (the words that a person
    /// speaks, which grow while the card stands), where the ways going under the head in mid-talk would make the card jump.
    pub(super) fn one_line(mut self) -> Self {
        self.one_line = true;
        self
    }

    /// The sentence in the quiet ink: for a card that only tells and asks nothing (the line of the cache), so that it is not as loud as the cards that need the person.
    pub(super) fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// The name of the card's frame where `name` is a way's too (a script knows the way by the name, and the frame must not answer to it).
    pub(super) fn frame_named(mut self, frame: &'static str) -> Self {
        self.frame = Some(frame);
        self
    }

    /// Another name that a script knows the frame by (a name that says what the card holds, as the banner of an edit says what is edited).
    pub(super) fn also_named(mut self, name: impl Into<String>) -> Self {
        self.also.push(name.into());
        self
    }

    /// Another name for the title (a script that reads the sentence of a card by what it holds).
    pub(super) fn title_also_named(mut self, name: impl Into<String>) -> Self {
        self.title_also.push(name.into());
        self
    }

    /// A name for the quiet line after the title.
    pub(super) fn note_named(mut self, name: impl Into<String>) -> Self {
        self.note_also.push(name.into());
        self
    }

    /// A quiet line after the title, in the same line where the line has the room for it and under the head where not.
    pub(super) fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// A thing before the title, in the same line, that keeps its place while the title grows (the chart of the dictation, before the words that are heard).
    pub(super) fn before(mut self, piece: impl IntoElement) -> Self {
        self.before = Some(piece.into_any_element());
        self
    }

    /// A small thing of `letters` letters after the title, in the same line (the two names of a branch as code): where the line has no room for it, it stands under the head, at the left of the ways.
    pub(super) fn chip(mut self, chip: impl IntoElement, letters: usize) -> Self {
        self.chip = Some((chip.into_any_element(), letters));
        self
    }

    /// A sentence under the head, which wraps: for what there is more to say than a head holds.
    pub(super) fn said(mut self, said: impl Into<SharedString>) -> Self {
        self.said = Some(said.into());
        self
    }

    /// The sentence under the head in the ink of a warning: for what did not go, or what the person has to know before anything else.
    pub(super) fn said_warns(mut self, warns: bool) -> Self {
        self.said_warns = warns;
        self
    }

    /// The most points of height that the sentence under the head takes: what is longer is scrolled, so that the head and its ways stay in view where the window is low or its text is large.
    pub(super) fn said_most(mut self, height: f32) -> Self {
        self.said_most = Some(height);
        self
    }

    /// A field to write in, under the head and before the sentence under it, where the words of the head begin (the message of a spoken conversation).
    pub(super) fn field(mut self, field: impl IntoElement) -> Self {
        self.field = Some(field.into_any_element());
        self
    }

    /// What was said in a spoken conversation and what the agent answered, a row for each, under the head and before the field and the sentence: it begins where the head's mark does, so that the
    /// mark of who said it stands in the rail of the head's own.
    pub(super) fn lines(mut self, lines: impl IntoElement) -> Self {
        self.lines = Some(lines.into_any_element());
        self
    }

    /// Another card that stands in this one's frame, after all of its own parts, with a head of its own: a card of a conversation and a card of a share that are up at once are one panel, and no band
    /// is drawn twice (`render`). The other card's own frame and name are not drawn; the names of what is in it (its sentence, its ways) are.
    pub(super) fn then(mut self, other: FootCard) -> Self {
        self.then.push(other);
        self
    }

    /// Rows under the head (the programs of a switch or of the tray).
    pub(super) fn rows(mut self, rows: impl IntoIterator<Item = Row>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// The ways on, the main one last.
    pub(super) fn ways(mut self, ways: impl IntoIterator<Item = Way>) -> Self {
        self.ways.extend(ways);
        self
    }

    /// How wide the Thread's field is in points, so that the ways go under the head where the head has no room for them.
    pub(super) fn width(mut self, width: f32) -> Self {
        self.width = width.min(AT_MOST);
        self
    }

    /// What the card is made of before it stands in a frame: its head and what is under it, as the parts of a card, with the name of the frame and the other names that a script knows it by.
    fn made(self) -> (ThreadCard, &'static str, Vec<String>) {
        let FootCard { theme, name, sign, title, note, before, chip, said, said_warns, said_most, field, lines, rows, ways, width, one_line, quiet, frame, also, title_also, note_also, then: _ } = self;
        let sign = match sign {
            Sign::Dot => widgets::dot(theme.waiting, DOT).into_any_element(),
            Sign::Warn => glyph(assets::ALERT, crate::controls::ICON_SMALL, theme.warn).into_any_element(),
            Sign::Info => glyph(assets::INFORMATION_CIRCLE, crate::controls::ICON_SMALL, theme.text_faint).into_any_element(),
            Sign::Edit => glyph(assets::PENCIL, crate::controls::ICON_SMALL, theme.text_faint).into_any_element(),
            Sign::Mic => glyph(assets::MIC, crate::controls::ICON_SMALL, theme.text_faint).into_any_element(),
            Sign::Working => widgets::spinner(crate::controls::ICON_SMALL, theme.working(), (name, 1usize)),
            Sign::Wave => glyph(assets::AUDIO_LINES, crate::controls::ICON_SMALL, theme.text_faint).into_any_element(),
            Sign::WaveLive => glyph(assets::AUDIO_LINES, crate::controls::ICON_SMALL, theme.working()).into_any_element(),
        };
        let wide: Vec<f32> = ways.iter().map(Way::wide).collect();
        let laid = shape(width, title.chars().count(), note.as_ref().map_or(0, |note| note.chars().count()), chip.as_ref().map_or(0, |(_, letters)| *letters), &wide, one_line);
        let ways: Vec<AnyElement> = ways.into_iter().map(|way| way.element(theme)).collect();
        let mut head = Head::new((name, 0), title).title_ink(if quiet { dim(theme) } else { theme.text }).sign(sign).mark(format!("{name}-head")).title_mark(format!("{name}-title"));
        if laid.wraps {
            head = head.wraps();
        }
        if let Some(piece) = before {
            head = head.before(piece);
        }
        // The code after the title stands in its line where there is room for it, and under the head, at the left of the ways, where there is none.
        let mut code_under = None;
        if let Some((chip, _)) = chip {
            if laid.code_under {
                code_under = Some(chip);
            } else {
                head = head.chip(chip);
            }
        }
        for mark in title_also {
            head = head.title_mark(mark);
        }
        // The quiet note stands after the title, in its line; where the line has no room for it (a title that wraps has none) the note goes under the title with what else is said, a quiet dot
        // between the two (two sentences that ran into one another read as one).
        let mut said = said;
        if let Some(note) = note {
            if laid.note_under {
                said = Some(match said {
                    Some(said) => SharedString::from(format!("{note} \u{b7} {said}")),
                    None => note,
                });
            } else {
                head = head.note(note);
                for mark in note_also {
                    head = head.note_mark(mark);
                }
            }
        }
        let (head_ways, under_ways) = if laid.ways_under { (Vec::new(), ways) } else { (ways, Vec::new()) };
        let head = head.actions(head_ways);
        let mut card = ThreadCard::new(Seat::Field, theme).named(frame.unwrap_or(name)).head(head);
        if let Some(lines) = lines {
            // The mark of who said it stands in the rail of the head's own mark, and the words after it, so that the rows read as the head does.
            card = card.parts([div().w_full().min_w_0().pl(px(thread_card::SIDE)).pr(px(thread_card::SIDE)).pb(px(S1)).child(lines).into_any_element()]);
        }
        if let Some(field) = field {
            // Under the title, where the words of the head begin, as the sentence under it is.
            card = card.parts([div().w_full().min_w_0().pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP)).pr(px(thread_card::SIDE)).pb(px(S1)).child(field).into_any_element()]);
        }
        if let Some(said) = said {
            // Under the title: where the words of the head begin (`SIDE`, the rail of the mark and the room after it).
            let ink = if said_warns { theme.warn } else { dim(theme) };
            let body = div().w_full().min_w_0().pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP)).pr(px(thread_card::SIDE)).pb(px(S1)).text_size(px(thread_card::FIGURE)).text_color(ink).child(said);
            let body = named(body, move || format!("{name}-body"));
            card = card.parts([match said_most {
                Some(most) => div().id((name, 2usize)).w_full().min_w_0().max_h(px(most)).overflow_y_scroll().child(body).into_any_element(),
                None => body.into_any_element(),
            }]);
        }
        card = card.rows(rows);
        if !under_ways.is_empty() || code_under.is_some() {
            // The ways go under the head at the right; the code that had no room in the head's line stands at their left, where the words of the head begin, or in a line of its own where the two
            // do not fit one.
            let line = || div().w_full().min_w_0().pr(px(S1)).flex().items_center().gap(px(thread_card::CLOSE));
            // The ways of a line of their own wrap where they are wider than the card by themselves (two long words in a pane of 360), so that none is cut at its left.
            let ways_line = || line().flex_wrap().justify_end();
            let at_words = px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP);
            match code_under {
                Some(code) if laid.apart => {
                    card = card.parts([line().pl(at_words).child(div().flex_1().min_w_0().child(code))]);
                    if !under_ways.is_empty() {
                        card = card.parts([ways_line().children(under_ways)]);
                    }
                }
                Some(code) => card = card.parts([line().pl(at_words).child(div().flex_1().min_w_0().child(code)).children(under_ways)]),
                None => card = card.parts([ways_line().children(under_ways)]),
            }
        }
        (card, name, also)
    }

    /// The card, in its place: the box with the room under it that is the one gap to the field.
    pub(super) fn element(mut self) -> AnyElement {
        let then = std::mem::take(&mut self.then);
        let (mut card, name, also) = self.made();
        for other in then {
            card = card.with(other.made().0);
        }
        let mut card = card.frame().occlude();
        for also in also {
            card = named(card, move || also);
        }
        let strip = named(div().w_full().min_w_0().pb(px(GAP)).child(card), move || format!("{name}-strip"));
        // It docks as the card of a question does (`design::motion::TRAY_IN`: a short rise and a fade, once, where motion is wanted and never in a test), so that the list that gives it its room
        // does not step alone when it comes.
        let docked = super::motion::tray_in(super::motion::tray_moves(), strip, (name, 0usize), super::motion::lowered);
        // Laid after the tree, the card stands over a plain card that lies on it (the card of a failed turn); but a card laid after the tree stands over a sheet as well, and takes the presses
        // meant for it. While a sheet covers the Thread the card stays in its place in the tree instead, and the sheet, which comes after it there, is over it.
        if a_sheet_covers_the_cards() {
            docked.into_any_element()
        } else {
            deferred(docked).with_priority(crate::layers::Layer::Window.level()).into_any_element()
        }
    }
}

/// Who has a sheet over the Thread: the Thread itself (the table, a helper's panel, the question about a link, the settings of an agent), the window (a picture, the question about
/// a task) or the shell (the settings and the other sheets over the whole window).
#[derive(Clone, Copy)]
pub(crate) enum SheetOf {
    Thread,
    Window,
    Shell,
}

thread_local! {
    /// Which of them have one, for the frame that is being drawn: a bit for each (`SheetOf`).
    static SHEETS_OVER: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Says whether `by` has a sheet over the Thread now. Each says it every time it is drawn, before the cards of the foot are made: a frame draws the shell, then the window under it, then
/// the Threads in that, one after the other.
pub(crate) fn sheet_over_cards(by: SheetOf, up: bool) {
    let bit = 1u8 << by as u8;
    SHEETS_OVER.with(|bits| bits.set(if up { bits.get() | bit } else { bits.get() & !bit }));
}

fn a_sheet_covers_the_cards() -> bool {
    SHEETS_OVER.with(|bits| bits.get() != 0)
}

impl ChatView {
    /// How wide a card of the foot is in this Thread, in points: the Thread's width as the last frame measured it, less the margin of its column at both sides, and no wider than the field.
    /// A Thread that no frame has measured yet is as wide as the field.
    pub(super) fn foot_width(&self) -> f32 {
        self.thread_width().map_or(AT_MOST, |width| (width - 2.0 * self.column_margin()).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters(text: &str) -> usize {
        text.chars().count()
    }

    fn words(labels: &[&str]) -> Vec<f32> {
        labels.iter().map(|label| word_width(label)).collect()
    }

    /// A card as the shape sees it: its name, the letters of its sentence, of its quiet note and of its code, and the width of each way.
    type Said = (&'static str, usize, usize, usize, Vec<f32>);

    /// What the cards say, the longest of each. A card has a note or a code, never both.
    fn cards() -> Vec<Said> {
        vec![
            ("leaving", letters("Switching to Codex ends what Claude Code left running"), 0, 0, words(&["Keep Claude Code", "Switch anyway"])),
            ("budget", letters("Budget used"), 0, 0, words(&["Add $5"])),
            ("compact", letters("Compact this Thread?"), 0, 0, words(&["Not now", "Compact now"])),
            ("lost", letters("Question gone, answer kept"), 0, 0, words(&["Dismiss", "Restore answer"])),
            ("notice", letters("Branch changed"), 0, letters("main -> other-work"), words(&["Check out main"])),
            ("asking", letters("3 changed files in the way"), 0, 0, words(&["Stash", "Commit", "Discard", "Cancel"])),
            ("cache", letters("Cache expired, about 42k tokens to re-read"), 0, 0, Vec::new()),
            ("fetch", letters("Claude Code on a Computer with a long name"), letters("Still getting it ready… 1m 12s, 8.0 MB"), 0, words(&["Stop"])),
        ]
    }

    /// A note that counts, and so grows, goes under the head before the ways do: the way stays where the hand found it for as long as the title has the room beside it, and is not moved
    /// into the line and out of it again as the count gets longer or the pane narrower.
    #[test]
    fn a_note_goes_under_the_head_before_the_ways_do() {
        let ways = words(&["Stop"]);
        let (title, note) = (letters("Claude Code on macmini"), letters("Still getting it ready… 1m 12s, 8.0 MB"));
        let mut width = 900.0;
        while width > 120.0 {
            let laid = shape(width, title, note, 0, &ways, false);
            assert!(!laid.ways_under || laid.note_under, "at {width}: the ways went under the head while the note stood beside the title");
            width -= 1.0;
        }
        // And the note is under the head at a width where the title and the way have the room and the count has none.
        let narrow = shape(thread_card::SIDE * 2.0 + thread_card::SIGN + thread_card::GAP + 2.0 * thread_card::ROOM + title as f32 * LETTER_TITLE + thread_card::GAP + ways[0] + 4.0, title, note, 0, &ways, false);
        assert!(narrow.note_under && !narrow.ways_under && !narrow.wraps, "{narrow:?}");
    }

    /// A card that gets narrower keeps no more in its line than it did: nothing that went under the head or wrapped comes back into the line at a smaller width, so the head never flickers
    /// between two layouts as a pane is pulled.
    #[test]
    fn a_head_that_gets_narrower_keeps_no_more_in_its_line_than_it_did() {
        for (name, title, note, code, ways) in cards() {
            let mut wider = shape(900.0, title, note, code, &ways, false);
            let mut width = 899.0;
            while width > 120.0 {
                let now = shape(width, title, note, code, &ways, false);
                for (what, was, is) in [
                    ("wraps", wider.wraps, now.wraps),
                    ("note under", wider.note_under, now.note_under),
                    ("code under", wider.code_under, now.code_under),
                    ("ways under", wider.ways_under, now.ways_under),
                    ("apart", wider.apart, now.apart),
                ] {
                    assert!(!was || is, "{name}: `{what}` was so at {} and is not at {width}", width + 1.0);
                }
                wider = now;
                width -= 1.0;
            }
        }
    }

    /// Nothing that a card says is cut at its end, whatever the width: what does not fit its line wraps or goes under the head, and what stands in the line is what `fits` said has the room.
    #[test]
    fn nothing_a_card_says_is_cut_at_its_end_at_any_width() {
        for (name, title, note, code, ways) in cards() {
            let mut width = 120.0;
            while width <= 900.0 {
                let laid = shape(width, title, note, code, &ways, false);
                let title_wide = title as f32 * LETTER_TITLE;
                assert!(laid.wraps || fits(width, title_wide, &[]), "{name} at {width}: a sentence that is not said to wrap has its line");
                assert!(!laid.wraps || laid.ways_under, "{name} at {width}: a sentence that wraps leaves nothing at its right");
                assert!(!laid.apart || (laid.code_under && laid.ways_under), "{name} at {width}: a line of its own for the code is for a code that is under the head, with its ways");
                assert!(!laid.note_under || note > 0, "{name} at {width}: no note, none under the head");
                assert!(!laid.code_under || code > 0, "{name} at {width}: no code, none under the head");
                if !laid.wraps && !laid.note_under && !laid.code_under {
                    let note_wide = if note == 0 { 0.0 } else { thread_card::GAP + note as f32 * LETTER_NOTE };
                    let code_wide = if code == 0 { 0.0 } else { thread_card::GAP + (code as f32 * LETTER_CODE).min(CODE_MOST) };
                    assert!(fits(width, title_wide + note_wide + code_wide, &[]), "{name} at {width}: the sentence, the note and the code that stand in one line have the room for all of it");
                    assert!(laid.ways_under || fits(width, title_wide + note_wide + code_wide, &ways), "{name} at {width}: ways at the right of a line have the room for it");
                }
                width += 1.0;
            }
        }
    }

    /// The card of the words that are heard grows its sentence while it stands, so it is laid out one way at every width: the ways never go under the head in the middle of a talk.
    #[test]
    fn the_words_that_are_heard_are_laid_out_one_way_at_every_width() {
        let ways = words(&["Cancel recording", "Stop recording", "Send"]);
        let none = Shape { wraps: false, note_under: false, code_under: false, ways_under: false, apart: false };
        for width in [120.0, 262.0, 478.0, 780.0] {
            for talk in [0, 12, 500] {
                assert_eq!(shape(width, talk, 0, 0, &ways, true), none, "at {width} with {talk} letters");
            }
        }
    }

    /// The cards stand in their place in the tree, under a sheet, while any one of the three that can have a sheet over the Thread has one, and are laid after the tree otherwise; and one of
    /// them putting its sheet away does not take another's with it.
    #[test]
    fn the_cards_stand_under_a_sheet_while_any_of_the_three_has_one_over_the_thread() {
        for by in [SheetOf::Thread, SheetOf::Window, SheetOf::Shell] {
            sheet_over_cards(by, false);
        }
        assert!(!a_sheet_covers_the_cards(), "none has a sheet over the Thread: the cards are laid after the tree");
        sheet_over_cards(SheetOf::Window, true);
        assert!(a_sheet_covers_the_cards(), "a picture is over the panes");
        sheet_over_cards(SheetOf::Shell, true);
        sheet_over_cards(SheetOf::Window, false);
        assert!(a_sheet_covers_the_cards(), "the picture is put away, and the shell's sheet is over the window still");
        sheet_over_cards(SheetOf::Shell, false);
        assert!(!a_sheet_covers_the_cards(), "nothing is over the Thread any more");
        sheet_over_cards(SheetOf::Thread, true);
        assert!(a_sheet_covers_the_cards(), "the Thread's own sheet");
        sheet_over_cards(SheetOf::Thread, false);
        assert!(!a_sheet_covers_the_cards());
    }
}
