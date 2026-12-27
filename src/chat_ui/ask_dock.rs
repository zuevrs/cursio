//! The card that asks, as the chat holds it: docked over the field, with its own place for the keyboard and its own field for words of the
//! user's own, and the one line it leaves once it is answered.
//!
//! The card itself (`ask_card`) knows nothing of the window. What is here is the glue: what the window keeps of it between frames
//! (`AskState`), what a press, a key or a new message of the user does to it and to the agent, and the row of the conversation that stands
//! for an ask (nothing while it waits, a quiet line once it is answered).
//!
//! The keyboard. A card that appears while the field has the keyboard and nothing is written in it takes the keyboard, so that the keys
//! `A` to `Z` and `1` to `9` pick a row (a card that is one line to write and no row takes it into that line); one that appears while
//! something is written, or while the keyboard is anywhere else, does not take it (a half-typed message, or a terminal in another pane,
//! is never taken). It is reached by a click, or by Tab. A character that the card has
//! no use for, typed while the card has the keyboard, is the start of a message: the keyboard goes to the field of the message and the
//! character is written there (`ask_key_target` says which keys those are), and so does a paste. The card stays up, with what was picked
//! kept, until the message is sent; sending it lets the question go and the words go on as a steer (`ask_gives_way`).

use crate::controls::card_keys::{Keyboard, Moment, card_takes};
use crate::whole_letters::WholeLetters as _;
use super::ask_card::{self, Act, Always, Draft, Foot, Look, On, Press, Reply, Spec};
use super::*;
use crate::reasons::{Reason, Spot};
use gpui_kit::component::input::{Input as MaskedLine, InputState};
use gpui_kit::{KeyDownEvent, Keystroke};
use std::rc::Rc;

mod lost_answer;
mod permit_words;

/// The card that asks with the room round it, as the list gives it up: where the card comes (`comes`) and motion is wanted (`motion::room_moves`) it grows from no height to its
/// own over `Tempo::LEAVE`, the time in which the rows go to where the end is to be (`rest::Room`). It has no height in the frame in which it comes (the kit measures a body once it has drawn
/// it), so no row moves then, and each frame after that takes a part of the room and the rows go up with it, together; before, the whole height of the card was taken from the list in
/// that one frame and every row of a tall pane was lifted at once. A card that does not come (the next question of a set, and where motion is not wanted) is as it is. While it grows it
/// tells the room under the last row (`marks`) that the foot goes by degrees, so that the room does not give up each part of it as it gives up a bar that comes at once.
fn room_comes(card: AnyElement, ask: usize, comes: bool, marks: &Rc<super::rest::Marks>) -> AnyElement {
    let moving = (comes && super::motion::room_moves()).then_some(super::motion::Moving { epoch: 0, from: 0.0, open: true });
    let marks = marks.clone();
    super::motion::reveal_telling(card, ("ask-dock-room", ask), moving, crate::widgets::Tempo::LEAVE, move |done| {
        if done < 1.0 {
            marks.foot_goes_by_degrees();
        }
    })
}

/// How long a card whose answer went waits for the agent to take it before it can be pressed again (an agent that does not take what it was
/// sent would otherwise leave a card that nothing can be done with).
const SENT_WAIT: Duration = Duration::from_millis(2500);

/// How long the card of a question that is not in the Thread for the moment is kept as it is while the program tells the Thread again after the link was mended (`ask_on_its_way`): a Thread that
/// is told again from its first row is applied a part at a time with frames between the parts, and the question is among the last things told. A question that does not come back goes when this is over.
pub(super) const RETELL_WAIT: Duration = Duration::from_secs(15);

/// How long the card of a pick that answered it is kept lit, counted from the press, before it folds into its line: long enough to see which
/// row was taken, short enough not to be waited for. An agent that is slower than that has the card fold when it takes the answer, as any
/// card does. Where motion is not wanted (`widgets::moves`) it folds at once.
const LIT_FOR: Duration = Duration::from_millis(900);

/// Which question of which ask a card is of: the ask's number, its place in its set (0 for one that is asked alone) and what it says (`card_key`). The pager moves a
/// card from a question to another of one ask, and each question is a card of its own; so is the card of an ask that the program put in the place of another with the
/// same number and the same place (it was run again and counts from 1), which is not the card that went and starts from nothing (b4023).
type Place = (u64, usize, u64);

fn place_of(ask: &Ask) -> Place {
    (ask.id, ask.shape.step.map_or(0, |(at, _)| at), card_key(ask))
}

/// What an ask IS, as one number: its kind, its words and its offers. A question of a set that is told again at its own place says the same.
fn card_key(ask: &Ask) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (ask.what as u8).hash(&mut hasher);
    ask.title.hash(&mut hasher);
    ask.offers.hash(&mut hasher);
    hasher.finish()
}

/// How many rows a card of the rail is given: the digits that pick by place (`rail_ui::keycaps`). A question with more is answered in its Thread.
const RAIL_ROWS: usize = 9;

/// What a card of the rail draws of a question that a Thread asks (`ChatView::rail_offers`): the question and the rows of the Thread's own card, in the
/// agent's words and order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RailOffers {
    pub question: String,
    pub rows: Vec<String>,
    /// The Thread's card takes words of the person's own as an answer as well, in a row that is none of `rows`: the card of the rail has its field for them.
    pub words: bool,
}

/// What came of a press on an offer of a card of the Board (`ChatView::answer_from_board`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BoardAnswer {
    /// The offer was told to the agent, as a press on the Thread's own button tells it.
    Told,
    /// Nothing was told: the card was drawn for an ask that is not asked now, or for other words, or an answer is begun or on its way. The card says why.
    Declined(crate::workspace::notify_actions::Declined),
    /// The ask is the card's, and a press cannot answer it alone (several picks, a set, words to write): the person goes to the Thread.
    NotHere,
}

/// The rows that a card of the rail may draw of this ask, when a press on one of them is the whole answer (`Spec::answers_by_pick`). None for every other
/// ask: a permission, a plan and a sign-in have buttons of their own, a secret is written and never pressed, a set of questions and a choice of several are
/// paged through and sent together, and more rows than a card has keys for are answered in the Thread. The select of an extension is asked as a permission
/// (`ask_card::spec_of`) and keeps its own flow too. What a person reads is read from the left (`wire::is_turning`), as the banner of a permission is.
fn rail_offers_of(ask: &Ask, spec: &Spec) -> Option<RailOffers> {
    if ask.what != AskKind::Question || spec.sign_in || spec.secret || !spec.answers_by_pick() || spec.pager().is_some() || spec.rows.len() > RAIL_ROWS {
        return None;
    }
    let words = |text: &str| crate::wire::without_turning(text).trim().to_string();
    let rows: Vec<String> = spec.rows.iter().map(|row| words(&row.label)).collect();
    if rows.iter().any(String::is_empty) {
        return None;
    }
    Some(RailOffers { question: words(&spec.question), rows, words: spec.other.is_some() })
}

/// What the fold of the plan of this ask is called to the moves of the Thread (`motion::Disclosures`): one fold for each ask.
fn plan_key(ask: &Ask) -> String {
    format!("ask-plan-{}", ask.id)
}

/// What the window keeps of the card between frames.
pub(super) struct AskState {
    /// The question that `draft` is of: a new one starts from what the program kept of it, or from nothing.
    pub of: Option<Place>,
    pub draft: Draft,
    /// Where the keyboard is when it is in the card.
    pub focus: FocusHandle,
    /// The field that words of the user's own are written in: inside the last row of the card.
    pub field: Entity<AskField>,
    /// A permission waits (its card is up and not shut to its pill): Tab brings the keyboard into the card from anywhere in the chat.
    pub permit: bool,
    /// The card of a question that a pick answered (`Spec::answers_by_pick`), as it went, while it is kept lit (`LIT_FOR` from the press):
    /// the dock draws it where the ask no longer is (`ask_lit_card`), and it folds into the line of the answer when its time is up.
    pub lit: Option<Lit>,
    /// The files that go with the answer of the question that is asked (`ask_files`): they are let go of with it.
    pub files: super::ask_files::AskFiles,
    /// The words of an answer that a question took with it when it went (`lost_answer`): one quiet line over the field gives them back.
    pub lost: Option<lost_answer::Lost>,
    /// The questions of the sets that the program keeps, as they were asked (`ask_card::record::note_name`): the program keeps the answers of a set as one label, so the record
    /// names each row from these.
    pub names: std::collections::BTreeMap<u64, Vec<String>>,
    /// The card is kept while its question is not in the Thread and the program tells the Thread again (`ask_on_its_way`).
    pub held: Option<Held>,
    /// How many times a card was kept so, to tell the end of one wait from the end of an earlier one.
    pub holds: u32,
    /// A test says whether motion is wanted in its window alone: the answer of `widgets::moves` is every test's.
    #[cfg(test)]
    pub motion: Option<bool>,
}

/// A card whose question is told again and not told yet: which wait it is in, and where the keyboard was in it when the card went (the card, or its line for words).
pub(super) struct Held {
    nth: u32,
    keyboard: Option<FocusHandle>,
}

/// A card that a pick answered, as it was when the answer went: the question, what was picked (`draft.sent`), and when.
#[derive(Clone)]
pub(super) struct Lit {
    pub spec: Spec,
    pub draft: Draft,
    pub since: Instant,
}

impl AskState {
    pub(super) fn new(_theme: Theme, window: &mut Window, cx: &mut Context<ChatView>) -> (AskState, Subscription) {
        let field = cx.new(|cx| AskField::new(window, cx));
        let typing = cx.subscribe_in(&field, window, |this, _, event: &AskFieldEvent, window, cx| match event {
            AskFieldEvent::Changed => this.ask_typed(false, cx),
            AskFieldEvent::Focused => this.ask_typed(true, cx),
            AskFieldEvent::Entered => this.ask_entered(window, cx),
        });
        (
            AskState {
                of: None,
                draft: Draft::default(),
                focus: cx.focus_handle(),
                field,
                permit: false,
                lit: None,
                files: super::ask_files::AskFiles::default(),
                lost: None,
                names: std::collections::BTreeMap::new(),
                held: None,
                holds: 0,
                #[cfg(test)]
                motion: None,
            },
            typing,
        )
    }
}

/// What the field of the last row tells the window.
pub(super) enum AskFieldEvent {
    /// The words are different.
    Changed,
    /// The keyboard came into the field: the row it is in is the one that is picked now.
    Focused,
    /// Return: what is picked and written is for sending (Shift and Return begin another line).
    Entered,
}

/// The words of the user's own that a card takes as the answer, or as part of it. They are written in place, inside the last row of the
/// list: a text area with no frame and no fill (the row has the tone), one line high until the words need more, and a few lines at the most.
pub(super) struct AskField {
    input: Entity<TextareaState>,
    /// The line that takes a secret (`build151` t2, b871): one line whose letters are drawn as dots, with no copy and no cut, and whose value the screen
    /// reader is never told (`InputState::masked`). It is the field instead of `input` while the card asks for a secret (`set_secret`); what is written in
    /// the one that is not the field is wiped, never carried over to the other.
    line: Entity<InputState>,
    secret: bool,
    /// Where the keyboard is when it is in the field: the focus of whichever of the two is the field now.
    pub focus: FocusHandle,
    /// The words as the last change left them, so that they can be read as a slice and without a window.
    text: String,
    /// What the field says while it is empty (the text area does not give it back).
    placeholder: String,
    _listening: Subscription,
    _listening_line: Subscription,
}

impl EventEmitter<AskFieldEvent> for AskField {}

impl AskField {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, ask_card::FIELD_LINES).submit_on_enter(true).placeholder(tr!("Type your answer\u{2026}")));
        let focus = gpui_kit::Focusable::focus_handle(&input, cx);
        let listening = cx.subscribe_in(&input, window, |this, input, event: &InputEvent, _, cx| {
            // What the line that is not the field says is not heard.
            if this.secret {
                return;
            }
            match event {
                InputEvent::Change => {
                    this.read_words(input.read(cx).value().as_ref(), cx);
                    cx.notify();
                }
                // Return sends; Shift and Return begin another line.
                InputEvent::PressEnter { shift: false, .. } => cx.emit(AskFieldEvent::Entered),
                InputEvent::Focus => cx.emit(AskFieldEvent::Focused),
                _ => {}
            }
        });
        let line = cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(tr!("Type your answer\u{2026}")));
        let listening_line = cx.subscribe_in(&line, window, |this, line, event: &InputEvent, _, cx| {
            if !this.secret {
                return;
            }
            match event {
                InputEvent::Change => {
                    this.read_words(line.read(cx).value().as_ref(), cx);
                    cx.notify();
                }
                // One line: Return sends.
                InputEvent::PressEnter { .. } => cx.emit(AskFieldEvent::Entered),
                InputEvent::Focus => cx.emit(AskFieldEvent::Focused),
                _ => {}
            }
        });
        AskField {
            input,
            line,
            secret: false,
            focus,
            text: String::new(),
            placeholder: tr!("Type your answer\u{2026}").to_string(),
            _listening: listening,
            _listening_line: listening_line,
        }
    }

    /// Makes the field the line that takes a secret, or the plain one again, as the card that asks needs. What was written in the one that goes is wiped and
    /// is not carried over to the other, and the keyboard goes with the field if it was in it.
    pub(super) fn set_secret(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.secret == on {
            return;
        }
        let had_the_keyboard = self.focus.is_focused(window);
        self.secret = on;
        self.text.clear();
        if on {
            self.input.update(cx, |input, cx| input.set_value(String::new(), window, cx));
            self.focus = gpui_kit::Focusable::focus_handle(&self.line, cx);
        } else {
            self.line.update(cx, |line, cx| line.set_value(String::new(), window, cx));
            self.focus = gpui_kit::Focusable::focus_handle(&self.input, cx);
        }
        if had_the_keyboard {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The words that are written.
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// Whether the field is the line that hides what is typed (the tests ask; the window draws what `ask_sync` set).
    #[cfg(test)]
    pub(super) fn is_secret(&self) -> bool {
        self.secret
    }

    /// Takes the words as they are now, and says so when they are different.
    fn read_words(&mut self, now: &str, cx: &mut Context<Self>) {
        if now != self.text {
            self.text = now.to_string();
            cx.emit(AskFieldEvent::Changed);
        }
    }

    /// Puts these words in the field in place of what is there, saying so to whoever listens: what a question that was gone back to was
    /// given, or none at all for a question that comes new.
    pub(super) fn fill(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.text != words {
            let words_now = words.to_string();
            if self.secret {
                self.line.update(cx, |line, cx| line.set_value(words_now, window, cx));
            } else {
                self.input.update(cx, |input, cx| input.set_value(words_now, window, cx));
            }
            self.read_words(words, cx);
        }
        cx.notify();
    }

    /// Types text, as the input method would deliver it: where the caret is, or over what is selected.
    pub(super) fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let now = if self.secret {
            // A secret is one line: the break that a copy brings at its end is not part of it.
            let text = text.trim_end_matches(['\n', '\r']).to_string();
            self.line.update(cx, |line, cx| line.replace(text, window, cx));
            self.line.read(cx).value()
        } else {
            let text = text.to_string();
            self.input.update(cx, |input, cx| input.replace(text, window, cx));
            self.input.read(cx).value()
        };
        self.read_words(now.as_ref(), cx);
        cx.notify();
    }

    /// A paste into the line that takes a secret: it is one line, so the breaks of the words that were copied are not part of it (`field::pasted`: the line end of a Windows file is two of them, and the
    /// library takes out only one). Whether this key was this one's: any other paste is the library's own.
    pub(super) fn paste_secret(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.secret {
            return false;
        }
        let line = crate::field::pasted(words, true);
        if line == words {
            return false;
        }
        self.type_text(&line, window, cx);
        true
    }

    /// What the field says while it is empty: the agent's own words for the row. Nothing is redrawn when they are the same as they were.
    pub(super) fn set_placeholder(&mut self, words: &str, window: &mut Window, cx: &mut Context<Self>) {
        if words.is_empty() || self.placeholder == words {
            return;
        }
        self.placeholder = words.to_string();
        let words = words.to_string();
        self.line.update(cx, |line, cx| line.set_placeholder(words.clone(), window, cx));
        self.input.update(cx, |input, cx| input.set_placeholder(words, window, cx));
        cx.notify();
    }
}

impl Render for AskField {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if self.secret {
            // The line is as high as one line of the text area, so that the row is the height of any other row for words; it has no padding of its own, so
            // its dots begin where a label begins.
            return div()
                .w_full()
                .min_w_0()
                .h(px(ask_card::LINE_HEIGHT))
                .flex()
                .items_center()
                .overflow_hidden()
                .child(MaskedLine::new(&self.line).id("chat-ask-secret").appearance(false).bordered(false).focus_bordered(false).px_0().py_0().text_size(px(ask_card::ROW_TEXT)))
                .into_any_element();
        }
        // The text area keeps a padding of its own at the left and the right of its words (`Size::XSmall`: 4 points, and none above and below);
        // it is let out over the row's padding by as much, so that the words begin where a label begins.
        div()
            .w_full()
            .min_w_0()
            .child(
                div().mx(px(-ask_card::FIELD_PAD)).whole_letters_of(&self.input).child(
                    Textarea::new(&self.input).xsmall().appearance(false).bordered(false).text_size(px(ask_card::ROW_TEXT)).line_height(px(ask_card::LINE_HEIGHT)),
                ),
            )
            .into_any_element()
    }
}

/// The row of the conversation that an ask is: nothing while it waits (the card over the field is where it is), and once it was answered
/// one line, the question quiet and the answer plain.
pub(super) fn row(ask: &Ask, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let Some(answer) = &ask.answer else {
        return div().into_any_element();
    };
    let (kind, deed) = view
        .read_with(cx, |this, cx| {
            let tool = this.terminal.read(cx).chat().and_then(|log| govern::call_of(&log.items, ix, &ask.title));
            (tool.map(|tool| tool.kind.clone()), ask_card::deed_title(ask, tool))
        })
        .ok()
        .unwrap_or_default();
    let kind = kind.unwrap_or_default();
    // What was asked is said as the card said it: a call of one agent to another as the deed it is (`deed_voice`).
    let voiced;
    let ask = match deed {
        Some(title) => {
            voiced = Ask { title, ..ask.clone() };
            &voiced
        }
        None => ask,
    };
    let from = view.read_with(cx, |this, cx| this.answered_from(ask.id, cx)).ok().flatten();
    let names = view.read_with(cx, |this, _| this.ask.names.get(&ask.id).cloned()).ok().flatten();
    let line = ask_card::line(ask, answer, &kind, from, names.as_deref(), theme);
    // The approval of a plan has the door to the work under its line (`plan_door`): `Copy plan` and `Implement in a new Thread`.
    match plan_door::under(format!("ask-{}", ask.id), ix, 0.0, theme, view, cx) {
        Some(door) => div().w_full().flex().flex_col().gap(px(S1)).child(line).child(door).into_any_element(),
        None => line,
    }
}

/// Where a key goes when the keyboard is in the card that asks and not in the field of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Keyed {
    /// A key of the card's: Escape, Enter, the arrows, Home, End and Space where a row is picked from, and the letter or digit of a row.
    Card,
    /// A character the card has no use for: it begins a message to the agent, and goes to the field of the message with the keyboard.
    Message(String),
    /// Command-V: what is on the clipboard goes to the field of the message as well.
    Paste,
    /// A key that is nobody's here: a command key, a key that writes nothing (Tab, Backspace, a function key), an arrow where there are no
    /// rows, a space that would only begin a message with a blank.
    Past,
}

/// The row that a key is the own shortcut of: `1` to `9` and `a` to `z`, with no Shift (a capital is a letter to write), among the `reach`
/// rows that the keys can reach.
fn row_of(keys: &Keystroke, reach: usize) -> Option<usize> {
    if keys.modifiers.shift {
        return None;
    }
    Draft::row_of_key(&keys.key).filter(|at| *at < reach)
}

/// What a key writes, when it writes something: what the keyboard made of it (a capital, a symbol, a letter of another script), and else
/// the key itself where it is one character (a key that was pressed by a script has no more than that). Blanks alone, control characters
/// and the private-use characters that the keys of a Mac's keyboard are named by do not write anything.
fn written(keys: &Keystroke) -> Option<String> {
    let text = match &keys.key_char {
        Some(text) => text.clone(),
        None if keys.key.chars().count() == 1 && keys.modifiers.shift => keys.key.to_uppercase(),
        None if keys.key.chars().count() == 1 => keys.key.clone(),
        None => return None,
    };
    let writes = !text.trim().is_empty() && !text.chars().any(|ch| ch.is_control() || ('\u{e000}'..='\u{f8ff}').contains(&ch));
    writes.then_some(text)
}

/// What Escape does on a card that asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Escaped {
    /// The bar of the find is open over the plan or the question: Escape shuts it and the card keeps its question.
    CloseFind,
    /// Words stand in the field of the answer: a question that is skipped takes them with it, so Escape only lets go of the field, and the next one skips.
    LeaveField,
    /// The question is let go of: a permission is refused when the agent offers a refusal, and else it is left unanswered.
    Skip,
}

/// What Escape does, from what the card shows: whether the find is open, whether the keyboard is in the field of the answer, and what stands in that field.
pub(super) fn escape_does(find_open: bool, in_field: bool, words: &str) -> Escaped {
    if find_open {
        Escaped::CloseFind
    } else if in_field && !words.trim().is_empty() {
        Escaped::LeaveField
    } else {
        Escaped::Skip
    }
}

/// Where a key goes while a question waits and the keyboard is in the card (not in its field): what the card uses is its own (`reach` rows
/// can be keyed; `permits` is a permission, which has buttons and no rows to step through; `pages` is a card with a pager, whose arrow
/// keys go back and on), a character it has no use for begins a message in the field of the message, Command-V pastes there, and any other
/// key is nobody's. This is the one place that says which keys are the card's, so a key that the card gets is never taken for a message,
/// and one that it does not get is never lost.
pub(super) fn ask_key_target(keys: &Keystroke, reach: usize, permits: bool, pages: bool) -> Keyed {
    let modifiers = &keys.modifiers;
    // Command-V, and on a PC Control-V: the paste of the system (`windows::secondary_alone`).
    if crate::keymap::windows::secondary_alone(modifiers) && keys.key == "v" {
        return Keyed::Paste;
    }
    // The AltGr key of a PC keyboard types a character: whatever Control and Alt it says, it is text, and the digit or the letter of its key is no row's.
    if super::field_keys::altgr_types(crate::keymap::windows::windows_keys(), keys) {
        return written(keys).map_or(Keyed::Past, Keyed::Message);
    }
    // Every other key with Control, Command, Option or Fn is a command, and not text.
    if modifiers.control || modifiers.platform || modifiers.alt || modifiers.function {
        return Keyed::Past;
    }
    match keys.key.as_str() {
        "escape" | "enter" => return Keyed::Card,
        // Space presses what the keyboard is on: the row of a card that has rows, the button of a permission (as Return does).
        "space" => return Keyed::Card,
        "up" | "down" | "home" | "end" if !permits => return Keyed::Card,
        "left" | "right" if pages => return Keyed::Card,
        // The buttons of a permission are walked with these.
        "tab" | "left" | "right" if permits => return Keyed::Card,
        _ => {}
    }
    if row_of(keys, reach).is_some() {
        return Keyed::Card;
    }
    written(keys).map_or(Keyed::Past, Keyed::Message)
}

/// Whether a press is the key between the plan of a card as it is set and the Markdown it was written in (b3657): V with Shift and the secondary modifier of the system, and no other (Command on a Mac,
/// Control on a PC).
fn toggles_the_plan_source(keys: &Keystroke) -> bool {
    toggles_the_plan_source_as(crate::keymap::windows::windows_keys(), keys)
}

/// `toggles_the_plan_source` for a window of a PC (`pc`) or not, so that one test says both.
fn toggles_the_plan_source_as(pc: bool, keys: &Keystroke) -> bool {
    use crate::keymap::windows::{other_than_secondary_as, secondary_as};
    let held = &keys.modifiers;
    keys.key == "v" && held.shift && secondary_as(pc, held) && !other_than_secondary_as(pc, held) && !held.alt && !held.function
}

/// Where a key moves the keyboard among the buttons of a permission, which are `count` and in the order they are drawn, the primary one
/// last (`Spec::permit_acts`): Tab and Right go to the next, Shift-Tab and Left to the one before, round the ends; from no button at
/// all they begin at the primary one (Tab, Right) or at the first (Shift-Tab, Left). A key that is not for the buttons is nothing.
pub(super) fn permit_key(keys: &Keystroke, at: Option<usize>, count: usize) -> Option<usize> {
    let modifiers = &keys.modifiers;
    if count == 0 || modifiers.control || modifiers.platform || modifiers.alt || modifiers.function {
        return None;
    }
    let back = match keys.key.as_str() {
        "tab" => modifiers.shift,
        "left" if !modifiers.shift => true,
        "right" if !modifiers.shift => false,
        _ => return None,
    };
    Some(match (at, back) {
        (None, false) => count - 1,
        (None, true) => 0,
        (Some(at), true) => (at.min(count - 1) + count - 1) % count,
        (Some(at), false) => (at.min(count - 1) + 1) % count,
    })
}

impl ChatView {
    /// Opening a question from the rail may fill its own answer field. Never confirm a choice or replace work already there.
    pub(crate) fn keep_card_answer(&mut self, number: u64, words: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        if ask.id != number || ask.what != AskKind::Question || words.trim().is_empty() {
            return false;
        }
        let spec = self.ask_spec(&ask, ix, cx);
        if spec.sign_in || spec.secret || spec.other.is_none() || spec.pager().is_some() {
            return false;
        }
        self.ask_sync(window, cx);
        if self.ask.of != Some(place_of(&ask)) || self.ask.draft.sent || !self.ask.field.read(cx).text().is_empty() {
            return false;
        }
        self.ask.draft.shut = false;
        self.ask.field.update(cx, |field, cx| field.fill(words, window, cx));
        self.ask_typed(false, cx);
        cx.notify();
        true
    }

    /// The ask that waits, and its place in the conversation.
    pub(super) fn ask_now(&self, cx: &App) -> Option<(Ask, usize)> {
        let log = self.terminal.read(cx).chat()?;
        let ask = log.asked()?;
        let ix = log.items.iter().rposition(|item| matches!(item, Item::Ask(other) if other.id == ask.id))?;
        Some((ask.clone(), ix))
    }

    /// What the card for this ask draws: what the call is (a permission for a command has its words, and one `Always allow`), and whether
    /// a child agent asks.
    pub(super) fn ask_spec(&self, ask: &Ask, ix: usize, cx: &App) -> Spec {
        let log = self.terminal.read(cx).chat();
        let tool = log.and_then(|log| govern::call_of(&log.items, ix, &ask.title));
        let kind = tool.map(|tool| tool.kind.clone()).unwrap_or_default();
        let child = log.zip(tool).is_some_and(|(log, tool)| {
            let at = log.items.iter().rposition(|item| matches!(item, Item::Tool(other) if other.id == tool.id));
            tool.parent.is_some() || at.is_some_and(|at| self.tree.parent(at).is_some())
        });
        // Cursio's own `Always allow` (for a call that is safe to give for a session) is the one that is shown: the agent's own is not
        // drawn beside it (`ask_card::spec_of` takes the agent's when Cursio has none).
        let always = (ask.what == AskKind::Permission)
            .then(|| self.allowance(ix, cx))
            .flatten()
            .map(|(key, _)| Always {
                scope: tr_f!("Allow this and every later {} for this session, without asking", govern::words_of_key(&key)),
                offer: None,
                covers: Some(govern::words_of_key(&key)),
            });
        // A permission for a call of one agent to another is asked as the deed it is (`deed_voice`), as every other place says the call.
        let voiced = ask_card::in_the_voice(ask, tool);
        let mut spec = ask_card::spec_of(&voiced, &kind, child.then(|| tr!("Subagent").to_string()), always);
        // The file that the block names is said from the Thread's folder, as its rows say it; the title keeps the agent's words (b818).
        ask_card::files_from_folder(&mut spec.code, &self.folder_forms);
        // A plan that the agent said just before it asked is in the Thread as an answer already: the card does not set it a second time.
        if let Some((plan, log)) = spec.plan.as_deref().zip(log)
            && ask_card::plan_said_above(&log.items, ix, plan)
        {
            spec.plan = None;
        }
        // The approval of a plan is answered in the field (b2058): the card says the plan, and has `Keep planning` and `Implement` with its arrow (`ask_card::plan_ready`).
        if ask_card::plan_ready::applies(ask, &spec.foot) {
            ask_card::plan_ready::dress(&mut spec, ask, ix);
        }
        spec
    }

    /// How wide the inside of the card that asks is in the last frame, in points: the Thread's width less the margin of its column at each side, no more than the
    /// column holds (`column_cap`), less the card's own padding at each side. None before a frame has measured the Thread. What the buttons of a permission fit their
    /// words to (`ask_card::always_words`).
    pub(super) fn ask_across(&self) -> Option<f32> {
        let thread = self.thread_width()?;
        let column = (thread - 2.0 * self.column_margin()).min(column_cap());
        Some((column - 2.0 * crate::design::card::PAD).max(0.0))
    }

    /// Whether the card that asks has a row `at` (what the keys `⌃1` to `⌃9` of the field reach).
    pub(super) fn ask_reaches(&self, at: usize, cx: &App) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        at < self.ask_spec(&ask, ix, cx).reach()
    }

    /// The conversation changed: the card of an ask that is new starts from nothing, and takes the keyboard when the user is in the field
    /// and has written nothing, or was in the card before it (the next question of a set that was answered with Return in the row for
    /// words: the letters of the new card pick its rows, they do not go into the field). A card that is gone gives the keyboard back to the
    /// field, when it had it.
    pub(super) fn ask_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_sync_with(true, window, cx);
    }

    /// The window made this Thread over a conversation that may ask already (a pane taken in over an agent that waits for leave, or a session that the program tells again from its first
    /// row): the card is looked at once, as `ask_sync` looks at it, so that it starts from what the program kept of it and has room for the keyboard (Tab, the Answer of the Board). The
    /// Thread is made while the notice that ends the batch is queued, and an observer that is made then is put in place one step later, after that notice: no look would come to a Thread whose
    /// agent waits for an answer and tells nothing more. The keyboard stays where it is: a card that was asked before this window looked is no card that comes up under a person's hands.
    pub(crate) fn ask_first_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_sync(window, cx);
    }

    /// `ask_sync`, where `patient` says whether a card whose question is not in the Thread for the moment is kept as it is while the program tells the Thread again (`ask_on_its_way`). The end of
    /// that wait is the one look that is not patient: the question did not come back, and the card goes as any card that is gone does.
    fn ask_sync_with(&mut self, patient: bool, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.terminal.read(cx).chat().and_then(|log| log.asked().map(place_of));
        if place == self.ask.of {
            self.ask_is_back(window, cx);
            return;
        }
        if patient && place.is_none() && self.ask_on_its_way(window, cx) {
            return;
        }
        self.ask.held = None;
        let now = self.ask_now(cx);
        if let Some((ask, _)) = &now {
            ask_card::record::note_name(&mut self.ask.names, ask);
        }
        let asked = now.map(|(ask, ix)| self.ask_spec(&ask, ix, cx));
        let had_the_keyboard = self.ask.focus.contains_focused(window, cx);
        // The pager moved the card from a question of the ask to another: it is a card of its own, and counts the moves (what its fade is
        // keyed by).
        // (An ask put in the place of another of the same number and the same place of its set is a card of its own, and moves nothing: `Place`.)
        let moved = match (self.ask.of, place) {
            (Some((was, was_at, was_key)), Some((now, now_at, now_key))) if was == now && (was_at != now_at || was_key == now_key) => self.ask.draft.moved + 1,
            _ => 0,
        };
        // A question that went away while its answer was being written leaves the words in a line over the field (`lost_answer`), before the field is wiped for the next card.
        self.lost_keep(self.ask.of, place, cx);
        self.ask.of = place;
        // A card that asks gives the place to the one that was kept lit.
        if place.is_some() {
            self.ask.lit = None;
        }
        // A question that was answered before comes with its pick and its words; a new one with nothing.
        self.ask.draft = asked.as_ref().map_or_else(Draft::default, |spec| Draft::seeded(spec, moved));
        // ... and with the files that went with it, which the program kept for that question (a new one has none).
        self.ask.files = asked.as_ref().map_or_else(super::ask_files::AskFiles::default, |spec| super::ask_files::AskFiles::seeded(&spec.files));
        let words = asked.as_ref().and_then(|spec| spec.typed.clone()).unwrap_or_default();
        // A card that asks for a secret has the line that hides it, and a card that is gone, or another, has the plain one: what was typed in the line is wiped.
        let secret = asked.as_ref().is_some_and(|spec| spec.secret);
        self.ask.field.update(cx, |field, cx| {
            field.set_secret(secret, window, cx);
            field.fill(&words, window, cx);
        });
        // Where the keyboard is as the card comes: in the card (the next question of a set), in the field with nothing or with words in it, or somewhere else (`card_keys`).
        let keyboard = match (had_the_keyboard, self.focus.is_focused(window), self.empty) {
            (true, ..) => Keyboard::Card { used: false },
            (false, false, _) => Keyboard::Elsewhere,
            (false, true, true) => Keyboard::EmptyField,
            (false, true, false) => Keyboard::Writing,
        };
        match asked {
            Some(spec) if card_takes(keyboard, Moment::Arrives { modal: false }) => {
                let focus = self.ask_keyboard_place(&spec, cx);
                window.focus(&focus, cx);
            }
            None if had_the_keyboard => window.focus(&self.focus, cx),
            _ => {}
        }
        cx.notify();
    }

    /// The card that stands has no question in the Thread for the moment, and none that was answered: the program tells the Thread again from its first row after the link was mended, and what the
    /// agent asks is among the last things told. The card is not let go of for that gap (a pump that applies a burst a part at a time draws between the parts): what was picked and written in it
    /// waits for the question, and the keyboard goes to the field as it goes from a card that is gone, to be given back (`ask_is_back`). A question that is not told when `RETELL_WAIT` is over is
    /// gone. Whether the card is kept.
    fn ask_on_its_way(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((id, ..)) = self.ask.of else { return false };
        // Only a Thread that was asked for again lately comes back with its question: a card that is gone for any other reason is gone.
        if !self.terminal.read(cx).mended_within(RETELL_WAIT) {
            return false;
        }
        let told = self.terminal.read(cx).chat().is_some_and(|log| log.items.iter().any(|item| matches!(item, Item::Ask(ask) if ask.id == id)));
        if told {
            return false;
        }
        if self.ask.held.is_some() {
            return true;
        }
        let keyboard = if self.ask.field.read(cx).focus.is_focused(window) {
            Some(self.ask.field.read(cx).focus.clone())
        } else if self.ask.focus.contains_focused(window, cx) {
            Some(self.ask.focus.clone())
        } else {
            None
        };
        if keyboard.is_some() {
            window.focus(&self.focus, cx);
        }
        self.ask.holds = self.ask.holds.wrapping_add(1);
        let nth = self.ask.holds;
        self.ask.held = Some(Held { nth, keyboard });
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(RETELL_WAIT).await;
            this.update_in(cx, |this, window, cx| {
                if this.ask.held.as_ref().is_some_and(|held| held.nth == nth) {
                    this.ask_sync_with(false, window, cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
        true
    }

    /// The question of a card that was kept is in the Thread again, as it was: the card is as the person left it, and the keyboard goes back to where the card had it when it is where the card let go
    /// of it (the person who went to the field since has the keyboard there).
    fn ask_is_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.ask.held.take() else { return };
        if let Some(focus) = held.keyboard.filter(|_| self.focus.is_focused(window)) {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Where the keyboard goes when the card takes it: into the card, where its keys pick the rows; but a line to write and nothing else
    /// takes the keyboard into itself: what is typed next is the answer, and the keys of the card have no row to pick there.
    fn ask_keyboard_place(&self, spec: &Spec, cx: &App) -> FocusHandle {
        let alone = spec.rows.is_empty() && spec.other.is_some() && !spec.permits();
        if alone { self.ask.field.read(cx).focus.clone() } else { self.ask.focus.clone() }
    }

    /// The thread was opened to answer what it asks (the Answer of a card of the Board; the Open of a card that
    /// asks): the keyboard goes to the card at once, so that Enter or Tab works with no click and no Tab before. A permission takes it as
    /// the first Tab does, on its first button with the ring there (and an Enter that is still held down from the press that opened the thread
    /// answers nothing: `permit_press`); a question takes it as it does when it comes up over an empty field, and not over words that were
    /// written. Whether the card has it now: false for a thread that asks nothing, or whose card is shut, which keeps the keyboard in the
    /// field as before.
    pub fn ask_answer_here(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask_take_keyboard(false, window, cx) {
            return true;
        }
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        if self.ask.draft.shut || self.ask.of != Some(place_of(&ask)) || !self.empty {
            return false;
        }
        let spec = self.ask_spec(&ask, ix, cx);
        let focus = self.ask_keyboard_place(&spec, cx);
        window.focus(&focus, cx);
        cx.notify();
        true
    }

    /// Whether `place`, where the keyboard was before a sheet over the window took it, is still in this Thread's card that asks: a question waits, its card is up (not shut to its pill)
    /// and `place` is the card or the line for words drawn inside it. The handle of the card lives as long as the Thread, so it says nothing of whether the card is still there: a
    /// question that went while the sheet was open leaves a handle that no element holds, and a keyboard given to it is dead.
    pub(crate) fn card_keeps_the_place(&self, place: &FocusHandle, window: &Window, cx: &App) -> bool {
        let Some((ask, _)) = self.ask_now(cx) else { return false };
        !self.ask.draft.shut && self.ask.of == Some(place_of(&ask)) && self.ask.focus.contains(place, window)
    }

    /// Words were written in the field of the last row, or the keyboard came into it: the row is the one that is picked now (and where one
    /// is to be chosen, what was picked before it is let go of). Words that were taken away, or a field that was emptied by the card
    /// itself, pick nothing.
    fn ask_typed(&mut self, focused: bool, cx: &mut Context<Self>) {
        let Some((ask, ix)) = self.ask_now(cx) else { return };
        let spec = self.ask_spec(&ask, ix, cx);
        let written = focused || !self.ask.field.read(cx).text().trim().is_empty();
        if written && spec.other.is_some() && !self.ask.draft.other && !self.ask.draft.sent {
            // A pick stays beside the words where the answer is kept.
            if !spec.multi && !spec.kept {
                self.ask.draft.picks.clear();
            }
            self.ask.draft.other = true;
            self.ask.draft.cursor = Some(spec.rows.len());
        }
        cx.notify();
    }

    /// Return in the field of the last row: what is picked and written is sent, when there is something to send.
    fn ask_entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ask, ix)) = self.ask_now(cx) else { return };
        let spec = self.ask_spec(&ask, ix, cx);
        let words = self.ask.field.read(cx).text().to_string();
        if self.ask.of == Some(place_of(&ask)) && self.ask.draft.has_answer(&spec, &words) {
            self.ask_act(Act::Send, window, cx);
        }
    }

    /// The card over the field, or the pill it is shut to. `None` while nothing asks.
    pub(super) fn ask_dock(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some((ask, ix)) = self.ask_now(cx) else {
            self.ask.permit = false;
            return self.ask_lit_card(window, cx);
        };
        // The card that was kept lit is of the ask that was answered: another ask is a card of its own.
        if self.ask.lit.as_ref().is_some_and(|lit| lit.spec.id != ask.id) {
            self.ask.lit = None;
        }
        let mut spec = self.ask_spec(&ask, ix, cx);
        // A card that asks to sign in has the limit line's way on with the agent that is ready, a chevron for the others where more than one is, and a line that says so where none
        // is (`sign_in_way_on`, never the agent that asks). It is filled here, where the card is drawn: the keys read `ask_spec` too, and they have no button of it to count.
        if spec.sign_in {
            spec.way_on = self.sign_in_way_on(cx);
            // And, under a way that the card of its agent sends to the terminal of the pane, the line that says what happens there (`sign_in_way`).
            self.sign_in_opens(&ask, &mut spec, cx);
            // And, where the agent's own screen refused the account and the person is back from it, what it said and what is left to do (`sign_in_refused`).
            self.sign_in_refused_notes(&mut spec, cx);
            if self.login_pending(cx) {
                spec.notes.push(tr!("Sign-in recovery pending").to_owned());
            }
        }
        self.ask.permit = spec.permits() && !self.ask.draft.shut;
        let theme = self.theme;
        // A card whose conversation was changed before `ask_sync` came to it is drawn from nothing.
        let draft = if self.ask.of == Some(place_of(&ask)) { self.ask.draft.clone() } else { Draft::default() };
        let view = cx.entity().downgrade();
        // A press can arrive after the next permission replaced the one
        // drawn, even with the same number, title and offers.
        let id = ask.id;
        let sign_in = ask.shape.sign_in;
        let plan_moving = self.plan_moving(&ask, &spec, &draft);
        let terminal = self.terminal.read(cx);
        let session = terminal.session().map(str::to_owned);
        let replays = terminal.chat()?.replays;
        let drawn = ask;
        let on: On = Rc::new(move |act, window, cx| {
            view.update(cx, |this, cx| {
                let terminal = this.terminal.read(cx);
                if terminal.session() == session.as_deref()
                    && terminal.chat().is_some_and(|log| log.replays == replays && log.asked() == Some(&drawn)
                        && matches!(log.items.get(ix), Some(Item::Ask(live)) if live.as_ref() == &drawn))
                {
                    this.ask_act(act, window, cx);
                }
            }).ok();
        });
        let words = self.ask.field.read(cx).text().to_string();
        // The rings of the rows are the keyboard's: they show while the card has it, not while it is on a button, and not while it is in the
        // row for words, where the caret says it (a picked row is a tone, and the accent is the one button's).
        let focused = self.ask.focus.is_focused(window);
        // The row for words has its field in it from the start: the agent's own words for the row are what it says until something is written.
        if spec.other.is_some() {
            let words = ask_card::field_words(&spec);
            let secret = spec.secret;
            self.ask.field.update(cx, |field, cx| {
                field.set_secret(secret, window, cx);
                field.set_placeholder(&words, window, cx);
            });
        }
        let field = spec.other.is_some().then(|| self.ask.field.clone().into_any_element());
        let height = f32::from(crate::scale::viewport(window).height);
        let (attach, files) = self.ask_files_look(cx);
        let takes_files = attach.is_some();
        let wide = f32::from(crate::scale::viewport(window).width);
        let below = self.field_at_rest();
        let across = self.ask_across();
        let look = Look {
            theme,
            mono: &self.mono,
            field,
            attach,
            files,
            focused,
            on,
            room: ask_card::room_of(height, below),
            cap: ask_card::cap_of(height, below),
            wide,
            across,
            door: cx.entity().downgrade(),
            plan_moving,
        };
        if draft.shut {
            return Some(div().w_full().pb(px(super::foot_card::GAP)).child(ask_card::pill(&spec, &look)).into_any_element());
        }
        let card = ask_card::card(&spec, &draft, look, &words, cx);
        let comes = ask_card::comes_up(&spec, &draft);
        // The card with the room under it that it keeps from the field. Where it comes, it takes that room from the list by degrees, over the time that the rows take to go to their
        // place (`room_comes`): all of it in the frame in which it came lifted every row of a tall pane at once.
        let card = room_comes(div().w_full().pb(px(super::foot_card::GAP)).child(card).into_any_element(), id as usize, comes, &self.rest.marks);
        let dock = div()
            .id(("ask-dock", id as usize))
            .w_full()
            .track_focus(&self.ask.focus)
            .key_context("Ask")
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.ask_key(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            // A picture that is pasted in the field of a card that takes files is a file of the answer; words are the field's own, but for the hidden characters that they carry.
            .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                if this.ask_paste_picture(window, cx) || this.ask_paste_cleaned(window, cx) || this.ask_paste_secret(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // Files that are put on the card go with the answer.
            .when(takes_files, |dock| {
                dock.drag_over::<ExternalPaths>(move |style, _, _, _| ask_card::dropping(style, theme))
                    .on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| this.ask_attach(dropped.paths(), cx)))
            })
            .child(card)
            .when(sign_in, |dock| dock.children(self.reconnect_button(cx)));
        // The next question of a set is the same tray, which the pager goes on in: it does not come up again, its rows clear in (`ask_card::comes_up`, `ask_pager_motion_gui.sh`).
        if !comes {
            return Some(dock.into_any_element());
        }
        // It comes up from a little below, as Cursor's approval tray does (`design::motion::TRAY_IN`), once, when the question is asked.
        Some(super::motion::tray_in(super::motion::tray_moves(), dock, ("ask-dock-in", id as usize), super::motion::lowered))
    }

    /// The card of a pick that answered it, as it was when the answer went, for as long as it is kept lit (`ask_lights`). Nothing in it can
    /// be pressed (it was sent), the keyboard is back in the field since the agent took the answer, and nothing else stacks over the field
    /// until it folds, as nothing does while a card asks.
    fn ask_lit_card(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Lit { spec, draft, .. } = self.ask_lit()?.clone();
        let on: On = Rc::new(|_, _, _| {});
        let height = f32::from(crate::scale::viewport(window).height);
        let wide = f32::from(crate::scale::viewport(window).width);
        let below = self.field_at_rest();
        let look = Look {
            theme: self.theme,
            mono: &self.mono,
            field: None,
            attach: None,
            files: None,
            focused: false,
            on,
            room: ask_card::room_of(height, below),
            cap: ask_card::cap_of(height, below),
            wide,
            across: self.ask_across(),
            door: cx.entity().downgrade(),
            plan_moving: None,
        };
        let card = ask_card::card(&spec, &draft, look, "", cx);
        Some(div().id(("ask-dock", spec.id as usize)).w_full().pb(px(super::foot_card::GAP)).child(card).into_any_element())
    }

    /// The card that is kept lit, while it is: the timer of `ask_lights` says when it is over, and in a run that steps the motion clock by
    /// hand (`CURSIO_MOTION=step`) that clock does, since a timer of the wall is no time of that run.
    fn ask_lit(&self) -> Option<&Lit> {
        self.ask.lit.as_ref().filter(|lit| !widgets::step_mode() || widgets::now().saturating_duration_since(lit.since) < LIT_FOR)
    }

    /// The move that the fold of the plan of the card is in (b3411), when it is in one: `show all` or `show less` was pressed a moment ago (`Act::WholePlan`) and motion is wanted (`ask_moves`). Only a card that
    /// has a plan looks: the others have no fold.
    fn plan_moving(&self, ask: &Ask, spec: &Spec, draft: &Draft) -> Option<super::motion::Moving> {
        spec.plan.as_ref()?;
        self.moves.borrow_mut().look(&plan_key(ask), draft.whole_plan, widgets::Tempo::OPEN, widgets::now(), self.ask_moves())
    }

    /// Whether motion is wanted: what `widgets::moves` says, and in a test what the test says of its own window.
    fn ask_moves(&self) -> bool {
        #[cfg(test)]
        {
            if let Some(wanted) = self.ask.motion {
                return wanted;
            }
        }
        widgets::moves()
    }

    /// A pick answered the question, and the answer went: the card is kept as it is, with the row that was taken lit and the others quiet,
    /// for `LIT_FOR` from the press, and then it folds into the line that the answer leaves. Where motion is not wanted nothing is kept and
    /// the card folds as soon as the agent has taken the answer. Words that were open beside the pick are no part of what was sent, so
    /// their row is shut in the card that is kept.
    fn ask_lights(&mut self, spec: &Spec, cx: &mut Context<Self>) {
        if !self.ask_moves() {
            return;
        }
        let since = widgets::now();
        self.ask.lit = Some(Lit { spec: spec.clone(), draft: Draft { other: false, keys: false, ..self.ask.draft.clone() }, since });
        if widgets::step_mode() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LIT_FOR).await;
            this.update(cx, |this, cx| {
                if this.ask.lit.as_ref().is_some_and(|lit| lit.since == since) {
                    this.ask.lit = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// What the card says was done.
    pub(super) fn ask_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ask, ix)) = self.ask_now(cx) else { return };
        let place = place_of(&ask);
        if self.ask.draft.sent || self.ask.of != Some(place) {
            return;
        }
        let spec = self.ask_spec(&ask, ix, cx);
        match act {
            Act::Row(at) => match self.ask.draft.press(&spec, at) {
                Press::Send => self.ask_send(&ask, &spec, cx),
                Press::Typing => {
                    let focus = self.ask.field.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                Press::Picked | Press::Nothing => {}
            },
            Act::Send => self.ask_send(&ask, &spec, cx),
            // Let go of: a permission is refused when the agent offers a refusal, and else it is left unanswered.
            Act::Skip | Act::Reject => {
                // Leaving a sign-in (Escape: the card has no button for it) chooses no way, and the engine ends the sign-in on none.
                let offer = match &spec.foot {
                    Foot::Permit { reject, .. } if !spec.sign_in => reject.as_ref().map(|reject| reject.offer),
                    Foot::Permit { .. } | Foot::Pick => None,
                };
                self.ask_tell(place, chat::Input::Answer { ask: ask.id, choice: offer }, cx);
            }
            Act::Allow => {
                if let Foot::Permit { allow, .. } = &spec.foot {
                    self.ask_tell(place, chat::Input::Answer { ask: ask.id, choice: Some(allow.offer) }, cx);
                }
            }
            Act::Always => {
                if let Foot::Permit { always: Some(always), .. } = &spec.foot {
                    match always.offer {
                        Some(offer) => self.ask_tell(place, chat::Input::Answer { ask: ask.id, choice: Some(offer) }, cx),
                        None => {
                            self.allow_always(ix, cx);
                            if self.govern.answered.contains(&ask.id) {
                                self.ask_waits(place, cx);
                            }
                        }
                    }
                }
            }
            Act::Shut(shut) => {
                self.ask.draft.shut = shut;
                // A card that is shut is not drawn, and the keyboard cannot stay in what is not drawn (a key that is pressed then reaches nothing, and
                // Option-H could not bring the card back): it goes to the field of the message, whichever way the card was shut (`build156`, D6).
                if shut && self.ask.focus.contains_focused(window, cx) {
                    window.focus(&self.focus, cx);
                }
                if !shut && self.empty && self.focus.is_focused(window) {
                    window.focus(&self.ask.focus, cx);
                }
            }
            Act::WholeQuestion(whole) => self.ask.draft.whole_question = whole,
            Act::WholeCode(whole) => self.ask.draft.whole_code = whole,
            Act::WholePlan(whole) => {
                // The press is what the change of the fold is a move of, whatever the time since the card was drawn last (`Disclosures::touched`).
                self.moves.borrow_mut().touched(&plan_key(&ask), widgets::now());
                self.ask.draft.whole_plan = whole;
            }
            Act::PlanSource(source) => self.ask.draft.plan_source = source,
            Act::Step(to) => self.ask_page(&ask, &spec, to, cx),
            // Looked at as large as the window goes. Nothing is answered; a picture that is only bytes is looked at too.
            Act::OpenPicture(at) => {
                if let Some(picture) = spec.pictures.get(at).and_then(pictures::viewable) {
                    self.view_picture(picture, cx);
                }
            }
            // The menu of the picture, where the right button was let go.
            Act::PictureMenu(at, x, y) => {
                if let Some(picture) = spec.pictures.get(at).and_then(pictures::viewable) {
                    self.open_picture_menu(picture, gpui_kit::point(px(x as f32), px(y as f32)), window, cx);
                }
            }
        }
        cx.notify();
    }

    /// What is picked (and what is written) is sent.
    fn ask_send(&mut self, ask: &Ask, spec: &Spec, cx: &mut Context<Self>) {
        let words = self.ask.field.read(cx).text().to_string();
        let Some(reply) = self.ask.draft.reply(spec, &words) else { return };
        // A pick that answers by itself keeps its card lit for a moment once the answer went; words, with a pick or without, do not.
        let lights = spec.answers_by_pick() && matches!(reply, Reply::One(_));
        let input = match reply {
            // A row sends the offer it stands for (the select of an extension leaves its cancelling offer out of the rows).
            Reply::One(at) => chat::Input::Answer { ask: ask.id, choice: Some(spec.rows.get(at).map_or(at, |row| row.offer)) },
            Reply::Words(text) => chat::Input::Reply { ask: ask.id, text },
            Reply::Many(chosen, text) => chat::Input::Pick { ask: ask.id, chosen, text },
        };
        // A card that pages (a set of questions, a form that is paged through) says which question the answer is for: a second window on the same set may be at
        // another question by now, and what is said for one that is not asked any more is no answer to the one that is (`Input::Placed`).
        let input = match spec.pager() {
            Some((at, _)) => chat::Input::Placed { at, input: Box::new(input) },
            None => input,
        };
        // The files go first, so that the program has them when it takes the answer; an answer that could not take them does not go without.
        if !self.ask_files_told(ask, spec, cx) {
            return;
        }
        self.ask_tell(place_of(ask), input, cx);
        if lights && self.ask.draft.sent {
            self.ask_lights(spec, cx);
        }
    }

    /// The pager goes to question `to` of the set. What is picked and written in this one goes to the program, which keeps it and tells the
    /// question that is gone to (with what it kept of that one); nothing goes to the agent. Only where there is a way: not back from the first,
    /// not on from a question that has no answer yet, and not from a card whose answer went.
    fn ask_page(&mut self, ask: &Ask, spec: &Spec, to: usize, cx: &mut Context<Self>) {
        let Some((at, of)) = spec.pager() else { return };
        let words = self.ask.field.read(cx).text().to_string();
        let Some(pages) = self.ask.draft.pages(spec, &words) else { return };
        let way = if to < at { pages.back } else { to > at && pages.on };
        if !way || to >= of {
            return;
        }
        let (chosen, text) = self.ask.draft.given(spec, &words);
        // The files of this question are said first, as they are before an answer: the program keeps them with what is picked and written,
        // and says them back with the question when it is come back to (`Shape::files`).
        if !self.ask_files_told(ask, spec, cx) {
            return;
        }
        // The step says which question it leaves, as an answer does (`ask_send`): a second window on the same set may be at another question by now, and a step
        // from one that is not asked any more keeps nothing and moves nothing (`Input::Placed`).
        let step = chat::Input::Step { ask: ask.id, to, chosen, text };
        self.ask_tell(place_of(ask), chat::Input::Placed { at, input: Box::new(step) }, cx);
    }

    /// The card is of this ask and question: one that the conversation changed before `ask_sync` came to it starts from what the program
    /// kept of it.
    fn ask_is_here(&mut self, ask: &Ask, spec: &Spec) {
        if self.ask.of != Some(place_of(ask)) {
            self.ask.of = Some(place_of(ask));
            self.ask.draft = Draft::seeded(spec, 0);
            self.ask.files = super::ask_files::AskFiles::seeded(&spec.files);
        }
    }

    /// Says it to the agent. The card stays until the agent says it took it, with nothing in it to press; where the answer could not go
    /// it stays as it was and says why, once, and what was picked is still picked.
    fn ask_tell(&mut self, place: Place, input: chat::Input, cx: &mut Context<Self>) {
        if self.tell(&input, cx) {
            self.ask_waits(place, cx);
            return;
        }
        self.ask.draft.failed = Some(self.ask_not_sent_why(&input, cx));
    }

    /// Why what was said could not go: it is too long, the agent is signing in, or the link is down.
    pub(super) fn ask_not_sent_why(&self, input: &chat::Input, cx: &App) -> &'static str {
        if self.blocked_answer(input, cx) {
            tr!("Blocked in assistant settings")
        } else if chat::too_long_to_say(input) {
            Reason::NotSentTooLong.at(Spot::Card)
        } else if self.terminal.read(cx).signing_in() {
            tr!("Not sent: signing in")
        } else {
            tr!("Not sent: reconnecting")
        }
    }

    /// The answer went: the card is shut to presses until the agent says it took it, and for no longer than `SENT_WAIT` (an agent that does
    /// not take it leaves a card that can be pressed again).
    fn ask_waits(&mut self, place: Place, cx: &mut Context<Self>) {
        self.ask.draft.sent = true;
        self.ask.draft.failed = None;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SENT_WAIT).await;
            this.update(cx, |this, cx| {
                if this.ask.of == Some(place) && this.ask.draft.sent {
                    this.ask.draft.sent = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// A message of the user's own, sent while a question waits, lets the question go (`Skipped`) and goes on as a steer: the agent is not
    /// left waiting for an answer that the user has moved past. Whether the message may go on.
    pub(super) fn ask_gives_way(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((ask, _)) = self.ask_now(cx) else { return true };
        if self.ask.draft.sent || self.ask.of != Some(place_of(&ask)) {
            return false;
        }
        if !self.tell(&chat::Input::Answer { ask: ask.id, choice: None }, cx) {
            return false;
        }
        self.ask_waits(place_of(&ask), cx);
        true
    }

    /// Option-H (`build156_when_things_go_away`, D6): the card of the question that waits shuts to its pill, or opens again, from wherever the keyboard is in the
    /// Thread; what the chevron of its head and the pill do with a press (`Act::Shut`, which also takes the keyboard out of a card that is shut, so that the next
    /// press of the key is still heard). Whether a question waits, and the key was therefore taken.
    pub(super) fn ask_toggle_shut(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask_now(cx).is_none() {
            return false;
        }
        let shut = !self.ask.draft.shut;
        self.ask_act(Act::Shut(shut), window, cx);
        true
    }

    /// A key, with the keyboard in the card or in its field. Whether it was the card's.
    pub(super) fn ask_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        let spec = self.ask_spec(&ask, ix, cx);
        self.ask_is_here(&ask, &spec);
        let keys = &event.keystroke;
        let in_field = self.ask.field.read(cx).focus.is_focused(window);
        // The card is no place for words of the user's own: a character it has no use for, and a paste, are the start of a message.
        if !in_field {
            match ask_key_target(keys, spec.reach(), spec.permits(), spec.pager().is_some()) {
                Keyed::Message(text) => return self.ask_to_message(Some(&text), window, cx),
                // A picture on the clipboard is a file of the answer where the card takes files; words, and a picture where it does not, are a message's.
                Keyed::Paste => return self.ask_paste_picture(window, cx) || self.ask_to_message(None, window, cx),
                Keyed::Card | Keyed::Past => {}
            }
        }
        // Shift-Command-V with the keyboard on the card goes from the plan's steps (or words) to the Markdown it was written in, and back, as Cursor's plan editor has it (`planEditor.toggleMode`, b3657). In the field
        // of the message the same chord is the paste of the words as they are (`PasteAsText`, which the field has first), so the card takes it only where the keyboard is not in the field.
        if !in_field && spec.plan.is_some() && toggles_the_plan_source(keys) {
            let source = !self.ask.draft.plan_source;
            self.ask_act(Act::PlanSource(source), window, cx);
            return true;
        }
        let modifiers = &keys.modifiers;
        let plain = !modifiers.control && !modifiers.platform && !modifiers.alt;
        if !plain {
            return false;
        }
        let on_card = self.ask.focus.is_focused(window);
        let words = self.ask.field.read(cx).text().to_string();
        match keys.key.as_str() {
            "escape" => {
                // The bar of the find is open over the plan or the question: Escape shuts it first and the card keeps its question; the next Escape lets go of it.
                match escape_does(self.find.is_open(), in_field, &words) {
                    Escaped::CloseFind => self.close_find(window, cx),
                    Escaped::LeaveField => {
                        window.focus(&self.ask.focus, cx);
                        cx.notify();
                    }
                    Escaped::Skip => self.ask_act(Act::Skip, window, cx),
                }
                true
            }
            "enter" if in_field && !modifiers.shift => {
                if self.ask.draft.has_answer(&spec, &words) {
                    self.ask_act(Act::Send, window, cx);
                }
                true
            }
            _ if !on_card => false,
            // The buttons of a permission: Tab and the side arrows move the keyboard from one to the next, and Enter and Space press the one
            // it is on.
            "tab" | "left" | "right" if spec.permits() => {
                if let Some(to) = permit_key(keys, self.ask.draft.cursor, spec.permit_acts().len()) {
                    self.ask.draft.cursor = Some(to);
                    self.ask.draft.keys = true;
                    cx.notify();
                }
                true
            }
            "space" if spec.permits() => {
                self.permit_press(&spec, event.is_held, window, cx);
                true
            }
            // Shift and Return on a permission that has `Always allow` is that button, wherever the ring is: the command runs and its kind stays allowed (b3605).
            "enter" if modifiers.shift && spec.permit_acts().contains(&Act::Always) => {
                self.permit_always(event.is_held, window, cx);
                true
            }
            "enter" => {
                match &spec.foot {
                    Foot::Permit { .. } => self.permit_press(&spec, event.is_held, window, cx),
                    Foot::Pick => {
                        if !self.ask.draft.has_answer(&spec, &words) && !spec.multi {
                            // The keyboard is on a row and none is picked: Enter picks it.
                            if let Some(at) = self.ask.draft.cursor {
                                self.ask.draft.press(&spec, at);
                            }
                        }
                        if self.ask.draft.has_answer(&spec, &words) {
                            self.ask_act(Act::Send, window, cx);
                        }
                    }
                }
                true
            }
            "up" | "down" if !spec.permits() => {
                self.ask.draft.step(&spec, keys.key == "down");
                cx.notify();
                true
            }
            // Home and End: the first row and the last, which the keyboard goes to (and picks, where one is to be chosen) as an arrow does.
            "home" | "end" if !spec.permits() => {
                self.ask.draft.edge(&spec, keys.key == "end");
                cx.notify();
                true
            }
            // The arrows of the pager: back and on, where the card has one and the keyboard is not in the field (there they move the caret).
            "left" | "right" if spec.pager().is_some() => {
                if let Some((at, _)) = spec.pager() {
                    let to = if keys.key == "left" { at.checked_sub(1) } else { Some(at + 1) };
                    if let Some(to) = to {
                        self.ask_act(Act::Step(to), window, cx);
                    }
                }
                true
            }
            "space" if !spec.permits() => {
                if self.ask.draft.toggle(&spec) == Press::Typing {
                    let focus = self.ask.field.read(cx).focus.clone();
                    window.focus(&focus, cx);
                }
                cx.notify();
                true
            }
            _ => match row_of(keys, spec.reach()) {
                Some(at) => {
                    self.ask.draft.keys = true;
                    self.ask_act(Act::Row(at), window, cx);
                    true
                }
                None => false,
            },
        }
    }

    /// Enter or Space on a permission presses the button the keyboard is on, and `Allow once` when it is on none. A permission is answered
    /// so only once the keyboard has been used in the card (an Enter that was meant for the field, pressed as the card came up, never lets a
    /// command run), and never by a key that is held down: the Enter that opened this thread from the Board goes on repeating while the card
    /// comes up under it, and must not run a command that nobody has read.
    fn permit_press(&mut self, spec: &Spec, held: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.return_answers(held) {
            return;
        }
        let acts = spec.permit_acts();
        let act = self.ask.draft.cursor.and_then(|at| acts.get(at).copied()).unwrap_or(Act::Allow);
        self.ask_act(act, window, cx)
    }

    /// Shift and Return on a permission: `Always allow`, whatever button the keyboard is on, under the same two guards as `permit_press` (a key that was meant for something else
    /// as the card came up, and one that is held down, never let a command run, and never for good).
    fn permit_always(&mut self, held: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.return_answers(held) {
            return;
        }
        self.ask_act(Act::Always, window, cx)
    }

    /// Whether a Return (or a Space) that reaches the card answers it: the keyboard was used in the card, and the key is not held down (`card_keys`).
    fn return_answers(&self, held: bool) -> bool {
        card_takes(Keyboard::Card { used: self.ask.draft.keys }, Moment::Return { held })
    }

    /// Whether the ask that waits is a permission that is drawn open and was made for this conversation: the card that Tab brings the keyboard to (`ask_take_keyboard`).
    fn card_has_room_for_the_keyboard(&self, ask: &Ask, spec: &Spec) -> bool {
        spec.permits() && !self.ask.draft.shut && self.ask.of == Some(place_of(ask))
    }

    /// Whether Tab would bring the keyboard into the card that asks, as `ask_take_keyboard` would, with nothing done: for `Explain a shortcut`.
    pub(super) fn ask_would_take_keyboard(&self, cx: &App) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        self.card_has_room_for_the_keyboard(&ask, &self.ask_spec(&ask, ix, cx))
    }

    /// Tab (or Shift-Tab) with a permission waiting and the keyboard elsewhere in the chat: the keyboard goes into the card, to the
    /// primary button, or to the first when it was Shift-Tab, and the ring is drawn there. Whether the card took it.
    pub(super) fn ask_take_keyboard(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((ask, ix)) = self.ask_now(cx) else { return false };
        let spec = self.ask_spec(&ask, ix, cx);
        if !self.card_has_room_for_the_keyboard(&ask, &spec) {
            return false;
        }
        let count = spec.permit_acts().len();
        self.ask.draft.cursor = Some(if back { 0 } else { count - 1 });
        self.ask.draft.keys = true;
        window.focus(&self.ask.focus, cx);
        cx.notify();
        true
    }

    /// A card of the Board answers this Thread's ask in place: the card draws the offers that the queue has of the ask (`waiting::choices`, in
    /// the agent's order, each with what it costs to say yes) and a press comes here with the number of the ask it was drawn for, the offer's
    /// place, its cost and its words. It does what the buttons of this Thread's own card do (`ask_act`), so that the Thread says the answer
    /// itself, as it does for a press of its own: a permission is let once, let for good or refused, and a row of a question is pressed,
    /// which sends when one pick is all the question takes.
    ///
    /// It is given only to the ask that the card was drawn for, with that offer in those words at that place, as the rail's press is
    /// (`answer_from_rail`): a card that is a frame old when the agent has asked the next thing would otherwise let the new call with the
    /// cost of the old one. Nothing is told to the agent for a press that is declined, and what the person began in the Thread's card (words,
    /// the row for words, files) is not answered over. A question that a press cannot answer alone (several picks, a set, words to write)
    /// is `NotHere`: the card then takes the person to the Thread.
    pub fn answer_from_board(&mut self, number: u64, option: usize, risk: crate::waiting::Risk, label: &str, window: &mut Window, cx: &mut Context<Self>) -> BoardAnswer {
        use crate::waiting::Risk;
        use crate::workspace::notify_actions::Declined;
        let Some((ask, ix)) = self.ask_now(cx) else { return BoardAnswer::Declined(Declined::Gone) };
        if ask.id != number {
            return BoardAnswer::Declined(Declined::Gone);
        }
        let spec = self.ask_spec(&ask, ix, cx);
        self.ask_is_here(&ask, &spec);
        if self.ask.draft.sent {
            return BoardAnswer::Declined(Declined::Answered);
        }
        let drawn = crate::waiting::choices(&ask.offers).get(option).is_some_and(|offer| offer.label == label && offer.risk == risk);
        if !drawn {
            return BoardAnswer::Declined(Declined::Changed);
        }
        if !self.ask.field.read(cx).text().is_empty() || self.ask.draft.other || !self.ask.files.paths().is_empty() {
            return BoardAnswer::Declined(Declined::Begun);
        }
        let act = if spec.permits() {
            match risk {
                Risk::Allow => Act::Allow,
                Risk::Always => Act::Always,
                Risk::Deny => Act::Reject,
                Risk::Neutral => return BoardAnswer::NotHere,
            }
        } else if spec.answers_by_pick() {
            match spec.rows.iter().position(|row| row.offer == option) {
                Some(at) => Act::Row(at),
                None => return BoardAnswer::NotHere,
            }
        } else {
            return BoardAnswer::NotHere;
        };
        if spec.permits() && !spec.permit_acts().contains(&act) {
            return BoardAnswer::NotHere;
        }
        self.ask_act(act, window, cx);
        match self.ask.draft.failed {
            Some(why) => BoardAnswer::Declined(Declined::NotSent(why)),
            None => BoardAnswer::Told,
        }
    }

    /// What a card of the rail draws of the question that this Thread asks, when it is ask `number` and a press on one of its rows is the whole answer: the
    /// choices of its own card in the agent's words and order, and whether words are an answer too (`rail_offers_of`). Nothing is made up: a row of the rail
    /// is a row that this card has, and an ask that this card answers by buttons, by a field or by steps has none.
    pub(crate) fn rail_offers(&self, number: u64, cx: &App) -> Option<RailOffers> {
        let (ask, ix) = self.ask_now(cx)?;
        if ask.id != number {
            return None;
        }
        rail_offers_of(&ask, &self.ask_spec(&ask, ix, cx))
    }

    /// A press on the row at `at` of a card of the rail (`rail_offers`) for ask `number`, which said `label` when the card was drawn. It does what a press on
    /// that row of this Thread's own card does (`ask_act`): the one offer is told to the agent, and the card is shut to presses until the agent says it took
    /// it. It is given only if the Thread asks that very ask now, with that row at that place in those words, and nothing of an answer is begun in the card
    /// here (words in its field, the row for words picked, files put on it): what the person wrote is not answered over. A second press while the first is on
    /// its way is not sent, and nothing is told to the agent for a press that is declined. What comes back is the offer that was told (the select of an
    /// extension leaves one out of its rows), or why not.
    pub(crate) fn answer_from_rail(&mut self, number: u64, at: usize, label: &str, cx: &mut Context<Self>) -> Result<usize, crate::workspace::notify_actions::Declined> {
        use crate::workspace::notify_actions::Declined;
        let Some((ask, ix)) = self.ask_now(cx) else {
            return Err(Declined::Gone);
        };
        if ask.id != number {
            return Err(Declined::Gone);
        }
        let spec = self.ask_spec(&ask, ix, cx);
        self.ask_is_here(&ask, &spec);
        if self.ask.draft.sent {
            return Err(Declined::Answered);
        }
        let drawn = rail_offers_of(&ask, &spec).filter(|drawn| drawn.rows.get(at).is_some_and(|row| row.as_str() == label));
        let Some(offer) = drawn.and_then(|_| spec.rows.get(at)).map(|row| row.offer) else {
            return Err(Declined::Changed);
        };
        if !self.ask.field.read(cx).text().is_empty() || self.ask.draft.other || !self.ask.files.paths().is_empty() {
            return Err(Declined::Begun);
        }
        // The press of the Thread's own card on that row, which sends the offer and lights the row for a moment.
        self.ask.draft.press(&spec, at);
        self.ask_send(&ask, &spec, cx);
        cx.notify();
        if self.ask.draft.sent { Ok(offer) } else { Err(self.ask.draft.failed.map_or(Declined::Changed, Declined::NotSent)) }
    }

    /// What a banner of the system may say whole of the ask that waits, when it is ask number `number` and a permission that a banner can be
    /// answered for: the one line of what a yes would allow (`notify_actions::allows_line`). None for another ask, for none, for one whose
    /// answer went a moment ago, and for every ask that has more to it than a line (a change to read, pictures, a plan, a question).
    pub fn banner_line(&self, number: u64, cx: &App) -> Option<String> {
        use crate::workspace::notify_actions::{Permission, allows_line};
        let (ask, ix) = self.ask_now(cx)?;
        if ask.id != number || self.ask.draft.sent {
            return None;
        }
        let spec = self.ask_spec(&ask, ix, cx);
        // A call whose file only the dim line of the card names (`Read File`, `Shape::path`) is not one that a banner can say: it has no such line.
        let buttons = ask.what == AskKind::Permission
            && ask.shape.head.is_none()
            && ask.shape.path.is_none()
            && !spec.permission_list
            && matches!(spec.foot, Foot::Permit { reject: Some(_), .. });
        // A banner has no block under its words, so it says the command in its question as the line that is left after an answer does: the
        // card's own question is the short one where its block has the command (`ask_card::permission_head`, b718).
        let tool = self.terminal.read(cx).chat().and_then(|log| govern::call_of(&log.items, ix, &ask.title));
        let kind = tool.map(|tool| tool.kind.clone()).unwrap_or_default();
        let question = ask_card::line_question(&ask_card::in_the_voice(&ask, tool), &kind);
        // The command and the files that the line adds to the question are read from the left as the card's are: no character that turns a
        // line round (`wire::is_turning`, `ask_card::bidi_doors_tests`) stands in the line that a yes is pressed for.
        let details: Vec<crate::acp::Detail> = ask
            .details
            .iter()
            .map(|detail| match detail {
                crate::acp::Detail::Output(text) => crate::acp::Detail::Output(crate::wire::without_turning(text).into_owned()),
                crate::acp::Detail::File(path) => crate::acp::Detail::File(crate::wire::without_turning(path).into_owned()),
                other => other.clone(),
            })
            .collect();
        allows_line(&Permission { question: &question, details: &details, pictures: spec.pictures.len(), buttons })
    }

    /// A yes or a no that was pressed on a banner of the system, for ask `number`, which said `said` of what it would allow. It is what the
    /// buttons of this Thread's own card do (`ask_act`: `Allow` once, never `Always`, or `Reject`), so the card goes as if it had been pressed
    /// here, and it is given only if the Thread asks that very ask in those very words now: another ask, or the same one in other words, is
    /// not answered, and nothing is said to the agent. A second press while the first is on its way is not sent.
    pub fn answer_from_banner(
        &mut self,
        number: u64,
        said: &str,
        allow: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), crate::workspace::notify_actions::Declined> {
        use crate::workspace::notify_actions::Declined;
        match self.ask_now(cx) {
            Some((ask, _)) if ask.id == number => {}
            _ => return Err(Declined::Gone),
        }
        if self.ask.draft.sent {
            return Err(Declined::Answered);
        }
        if self.banner_line(number, cx).as_deref() != Some(said) {
            return Err(Declined::Changed);
        }
        self.ask_act(if allow { Act::Allow } else { Act::Reject }, window, cx);
        match self.ask.draft.failed {
            Some(why) => Err(Declined::NotSent(why)),
            None => Ok(()),
        }
    }

    /// `Continue` on the banner of a limit's reset: the word `continue` goes to the agent as a message of the person's own does (the way
    /// Retry says a turn again), and nothing takes the keyboard. It is said only if this Thread is still the conversation the banner was told
    /// for (`thread` is its session) and still stands where the limit left it: its last turn ended in the failure, and nothing is at work,
    /// asked of the person or waiting. A Thread that has gone on since, or that holds another conversation now, is told nothing and the
    /// window says so.
    pub fn continue_from_banner(&mut self, thread: &str, cx: &mut Context<Self>) -> Result<(), crate::workspace::notify_actions::Declined> {
        use crate::workspace::{limit_resume, notify_actions::Declined};
        let ready = self
            .terminal
            .read(cx)
            .chat()
            .is_some_and(|log| log.session.as_deref() == Some(thread) && limit_resume::stands_at(log, None));
        if !ready {
            return Err(Declined::Moved);
        }
        if self.say_again(limit_resume::CONTINUE.to_string(), Vec::new(), cx) {
            return Ok(());
        }
        Err(Declined::NotSent(if self.terminal.read(cx).signing_in() { tr!("Not sent: signing in") } else { tr!("Not sent: reconnecting") }))
    }

    /// Where the keyboard is, for a test of the window that holds the thread: on the card, whether the keyboard has been used in the card (the
    /// ring is on a button then), and in the field of the message.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn keyboard_place(&self, window: &Window) -> (bool, bool, bool) {
        (self.ask.focus.is_focused(window), self.ask.draft.keys, self.focus.is_focused(window))
    }

    /// What the thread said to its agent since `forget_told`, for a test of the window that holds it.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn said_so() -> Vec<chat::Input> {
        super::window_tests::said_so()
    }

    /// The same, with the id of the conversation of the Thread that said each (none for a Thread that has no id yet).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn said_by_threads() -> Vec<(Option<String>, chat::Input)> {
        super::window_tests::said_by_threads()
    }

    #[cfg(all(test, feature = "offscreen"))]
    pub fn forget_told() {
        super::window_tests::forget_told()
    }

    /// A key that the card has no use for goes to the field of the message as if the field had been clicked first: the keyboard moves there
    /// and the character is written, or the clipboard is pasted (the paste of a picture or a file too: it is the field's own). The card stays
    /// as it is, with what was picked kept, until the message is sent. Written into the field here, and not left to the platform's text input
    /// after a change of focus, because the platform's input handler is the one of the last frame, and the first character would be lost.
    /// Whether the key was taken: not while the agent cannot be written to (the field is shut then), where it is nobody's, as it was.
    fn ask_to_message(&mut self, text: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over) {
            return false;
        }
        window.focus(&self.focus, cx);
        match text {
            Some(text) => self.type_text(text, window, cx),
            None => window.dispatch_action(Box::new(Paste), cx),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Keystroke {
        crate::testkit::keys::parse(text).unwrap()
    }

    /// Where `text` (a keystroke, as `Keystroke::parse` has it: `shift-a->A` is a capital A) goes, on a card with `reach` rows.
    fn goes(text: &str, reach: usize) -> Keyed {
        ask_key_target(&key(text), reach, false, false)
    }

    fn message(text: &str) -> Keyed {
        Keyed::Message(text.to_string())
    }

    #[test]
    fn shift_with_the_secondary_key_and_v_is_the_key_of_the_plan_source_and_no_other_chord_is() {
        let toggles = |pc: bool, text: &str| toggles_the_plan_source_as(pc, &key(text));
        assert!(toggles(false, "cmd-shift-v"), "Shift-Command-V on a Mac");
        assert!(toggles(true, "ctrl-shift-v"), "and Shift-Control-V on a PC");
        for other in ["cmd-v", "shift-v", "v", "ctrl-cmd-shift-v", "alt-cmd-shift-v", "cmd-shift-c", "cmd-shift-enter"] {
            assert!(!toggles(false, other), "{other} is no key of the plan on a Mac");
        }
        assert!(!toggles(true, "cmd-shift-v"), "on a PC the Windows key is the system's and no part of it");
        assert!(!toggles(true, "ctrl-v"), "and Control-V alone is the paste");
    }

    #[test]
    fn a_letter_that_no_row_has_begins_a_message() {
        // Three rows are A, B and C: D and the rest write.
        assert_eq!(goes("d->d", 3), message("d"));
        assert_eq!(goes("h->h", 3), message("h"));
        assert_eq!(goes("z->z", 3), message("z"));
        // A key that a script pressed has no more than the key: it is written as it is, and a capital with Shift.
        assert_eq!(goes("h", 3), message("h"));
        assert_eq!(goes("shift-h", 3), message("H"));
    }

    #[test]
    fn the_letter_and_the_digit_of_a_row_are_the_cards_and_no_others() {
        for row in ["a->a", "b->b", "c->c", "1->1", "2->2", "3->3"] {
            assert_eq!(goes(row, 3), Keyed::Card, "{row}");
        }
        // The fourth row is not there: its letter and its digit are words.
        assert_eq!(goes("d->d", 3), message("d"));
        assert_eq!(goes("4->4", 3), message("4"));
        // A card with no rows to key (a permission, a line to write) leaves every letter and digit to the message.
        assert_eq!(goes("a->a", 0), message("a"));
        assert_eq!(goes("1->1", 0), message("1"));
        // `0` is no row's, whatever the number of rows.
        assert_eq!(goes("0->0", 9), message("0"));
        // A capital is not the key of a row: it is a letter that is written.
        assert_eq!(goes("shift-a->A", 3), message("A"));
    }

    #[test]
    fn enter_escape_the_arrows_and_space_are_the_cards_where_a_row_is_picked() {
        for key in ["enter", "escape", "up", "down", "space", "shift-enter", "shift-space"] {
            assert_eq!(goes(key, 3), Keyed::Card, "{key}");
        }
        // Enter and Escape are the card's on a permission too (allow, let go of); the arrows and Space have nothing to move there.
        assert_eq!(ask_key_target(&key("enter"), 0, true, false), Keyed::Card);
        assert_eq!(ask_key_target(&key("escape"), 0, true, false), Keyed::Card);
        assert_eq!(ask_key_target(&key("up"), 0, true, false), Keyed::Past);
        assert_eq!(ask_key_target(&key("down"), 0, true, false), Keyed::Past);
    }

    #[test]
    fn escape_in_a_field_with_words_lets_go_of_the_field_and_does_not_skip_the_question() {
        // Words typed for an answer are not thrown away by a key that is pressed to leave the field: the next Escape, on the card, skips.
        assert_eq!(escape_does(false, true, "the second one, because it is cheaper"), Escaped::LeaveField);
        assert_eq!(escape_does(false, false, "the second one"), Escaped::Skip, "on the card there is no field to leave");
        // An empty field, or one with blanks only, has nothing to lose.
        assert_eq!(escape_does(false, true, ""), Escaped::Skip);
        assert_eq!(escape_does(false, true, " \n "), Escaped::Skip);
        // The find that is open is shut first, whatever stands in the field.
        assert_eq!(escape_does(true, true, "words"), Escaped::CloseFind);
        assert_eq!(escape_does(true, false, ""), Escaped::CloseFind);
    }

    #[test]
    fn tab_and_the_side_arrows_walk_the_buttons_of_a_permission_and_no_other_key_does() {
        // Three buttons: Always allow, Reject, Allow once. The last is the primary one.
        let at = |text: &str, from: Option<usize>| permit_key(&key(text), from, 3);
        // From no button at all, forwards begin at the primary one and backwards at the first.
        for forwards in ["tab", "right"] {
            assert_eq!(at(forwards, None), Some(2), "{forwards}");
        }
        for backwards in ["shift-tab", "left"] {
            assert_eq!(at(backwards, None), Some(0), "{backwards}");
        }
        // From a button, to the next or the one before, and round at the ends.
        assert_eq!((at("tab", Some(0)), at("tab", Some(1)), at("tab", Some(2))), (Some(1), Some(2), Some(0)));
        assert_eq!((at("shift-tab", Some(2)), at("shift-tab", Some(1)), at("shift-tab", Some(0))), (Some(1), Some(0), Some(2)));
        assert_eq!((at("right", Some(1)), at("left", Some(1))), (Some(2), Some(0)));
        // A button that is not there (the card had one more) is taken as the last.
        assert_eq!(at("tab", Some(7)), Some(0));
        // Nothing else moves it, and a chord is a command.
        for other in ["enter", "escape", "up", "down", "space", "a->a", "1->1", "ctrl-tab", "cmd-right", "alt-left", "shift-left", "shift-right"] {
            assert_eq!(at(other, Some(1)), None, "{other}");
        }
        assert_eq!(permit_key(&key("tab"), None, 0), None, "no buttons to walk");
        // On a permission these keys are the card's, and never the start of a message; on a card of rows with no pager they are not.
        for walks in ["tab", "shift-tab", "left", "right"] {
            assert_eq!(ask_key_target(&key(walks), 0, true, false), Keyed::Card, "{walks}");
        }
        assert_eq!(ask_key_target(&key("left"), 3, false, false), Keyed::Past);
        assert_eq!(ask_key_target(&key("tab"), 3, false, false), Keyed::Past);
    }

    #[test]
    fn a_space_never_begins_a_message() {
        // On a permission a space presses the button the keyboard is on, as Return does: it is the card's, and a blank is never a word that
        // moves the keyboard to the field.
        assert_eq!(ask_key_target(&key("space->\u{20}"), 0, true, false), Keyed::Card);
        assert_eq!(ask_key_target(&key("space"), 0, true, false), Keyed::Card);
        // A card with rows keeps it for the row the keyboard is on.
        assert_eq!(ask_key_target(&key("space"), 3, false, false), Keyed::Card);
    }

    #[test]
    fn a_key_with_control_command_or_option_is_a_command_and_no_text() {
        for chord in ["ctrl-a->a", "ctrl-c", "cmd-a->a", "cmd-c->c", "cmd-shift-p->P", "alt-d->d", "alt-shift-d->D", "ctrl-1->1", "fn-h"] {
            assert_eq!(goes(chord, 3), Keyed::Past, "{chord}");
        }
        // Not even where it would be a row's key.
        assert_eq!(goes("cmd-a->a", 3), Keyed::Past);
    }

    #[test]
    fn command_v_is_a_paste_and_only_it() {
        assert_eq!(goes("cmd-v", 3), Keyed::Paste);
        assert_eq!(goes("cmd-v->v", 0), Keyed::Paste);
        assert_eq!(ask_key_target(&key("cmd-v"), 0, true, false), Keyed::Paste);
        // With another modifier it is another command; without Command it is the letter V.
        assert_eq!(goes("cmd-shift-v", 3), Keyed::Past);
        assert_eq!(goes("ctrl-cmd-v", 3), Keyed::Past);
        assert_eq!(goes("alt-cmd-v", 3), Keyed::Past);
        assert_eq!(goes("ctrl-v", 3), Keyed::Past);
        assert_eq!(goes("v->v", 3), message("v"));
    }

    #[test]
    fn a_key_that_writes_nothing_is_nobodys() {
        // Home and End were in this list; they are the card's now (`home_and_end_are_the_cards_where_a_row_is_picked_and_nobodys_on_a_permission`).
        for named in ["tab", "shift-tab", "backspace", "delete", "left", "right", "pageup", "pagedown", "f1", "f12", "insert"] {
            assert_eq!(goes(named, 3), Keyed::Past, "{named}");
        }
        // What the keyboard made of a key is a control character, or a private-use one (a Mac names its function keys by them).
        assert_eq!(goes("tab->\t", 3), Keyed::Past);
        assert_eq!(goes("backspace->\u{7f}", 3), Keyed::Past);
        assert_eq!(goes("left->\u{f702}", 3), Keyed::Past);
    }

    #[test]
    fn capitals_symbols_and_the_letters_of_other_scripts_are_written() {
        assert_eq!(goes("shift-1->!", 3), message("!"));
        assert_eq!(goes("/->/", 3), message("/"));
        assert_eq!(goes("@->@", 3), message("@"));
        assert_eq!(goes("?->?", 3), message("?"));
        assert_eq!(goes("я->я", 3), message("я"));
        assert_eq!(goes("é->é", 3), message("é"));
        assert_eq!(goes("5->5", 3), message("5"));
    }

    #[test]
    fn left_and_right_are_the_cards_where_it_has_a_pager_and_nobodys_where_it_has_none() {
        for named in ["left", "right"] {
            assert_eq!(ask_key_target(&key(named), 3, false, true), Keyed::Card, "{named}");
            assert_eq!(ask_key_target(&key(named), 3, false, false), Keyed::Past, "{named}");
        }
        // With Command, Control or Option they are commands whatever the card has.
        for chord in ["cmd-left", "ctrl-right", "alt-left"] {
            assert_eq!(ask_key_target(&key(chord), 3, false, true), Keyed::Past, "{chord}");
        }
        // The other keys are what they were: a letter that no row has still begins a message.
        assert_eq!(ask_key_target(&key("d->d"), 3, false, true), message("d"));
        assert_eq!(ask_key_target(&key("up"), 3, false, true), Keyed::Card);
        // Mended to the new fact: `home` was nobody's here, and is the card's now (a row key), so `pageup` stands for the keys that are still nobody's.
        assert_eq!(ask_key_target(&key("home"), 3, false, true), Keyed::Card);
        assert_eq!(ask_key_target(&key("pageup"), 3, false, true), Keyed::Past);
    }

    #[test]
    fn home_and_end_are_the_cards_where_a_row_is_picked_and_nobodys_on_a_permission() {
        for edge in ["home", "end", "shift-home"] {
            assert_eq!(goes(edge, 3), Keyed::Card, "{edge}");
            assert_eq!(ask_key_target(&key(edge), 3, false, true), Keyed::Card, "{edge}: a card with a pager as well");
            assert_eq!(ask_key_target(&key(edge), 0, true, false), Keyed::Past, "{edge}: a permission has buttons and no rows to go to the ends of");
        }
        // With Command, Control or Option they are commands.
        for chord in ["cmd-home", "ctrl-end", "alt-home"] {
            assert_eq!(goes(chord, 3), Keyed::Past, "{chord}");
        }
    }
}

/// The keys of the card in a window of GPUI's test context, through the path the platform's keyboard takes: a key that nothing took is text
/// for the input handler of the last frame.
#[cfg(all(test, feature = "offscreen"))]
mod in_a_window {
    use super::super::window_tests::{chat_window, forget_told, said_so};
    use crate::probe::WindowGuard;
    use super::*;
    use crate::chat::Event;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{ClipboardItem, InputEvent as _, TestAppContext};
    use std::collections::BTreeMap;

    /// A question with three rows to pick from, any of them.
    fn which_parts() -> Event {
        Event::Ask {
            id: 7,
            what: AskKind::Question,
            title: "Which parts?".into(),
            details: vec![],
            offers: vec!["Docs".into(), "Tests".into(), "Lint".into()],
            shape: chat::Shape { multi: true, ..chat::Shape::default() },
        }
    }

    fn at_work() -> Event {
        Event::Working { doing: Some("thinking".into()), secs: 0 }
    }

    #[gpui_kit::test]
    fn typing_while_a_question_waits_leaves_every_letter_in_the_field_and_the_card_keeps_its_pick(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_parts()]);
        cx.update_window(handle, |_, window, cx| {
            // The card came up while the field had the keyboard and nothing was written in it: the card has the keyboard.
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
                assert!(view.ask.focus.is_focused(window), "the card has the keyboard");
                view.ask_act(Act::Row(1), window, cx);
            });
            // `hello` as a person types it: h is the first key and moves the keyboard, and the four others go where the keyboard is.
            for key in ["h", "e", "l", "l", "o"] {
                window.press(key, cx);
            }
            let view = view.read(cx);
            assert_eq!(view.draft(cx), "hello", "all five letters are in the field, the first one too");
            assert!(view.focus.is_focused(window), "the keyboard is in the field of the message");
            assert!(!view.ask.focus.is_focused(window));
            assert_eq!(view.ask.draft.picks, [1], "the card keeps what was picked");
            assert!(view.ask_now(cx).is_some(), "and stays up until the message is sent");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn the_keys_of_the_card_are_still_its_own_and_write_nothing_in_the_field(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_parts()]);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            // A and 3 are rows of the card, and Down moves the keyboard in it: the keyboard stays there and the field stays empty.
            for key in ["a", "3", "down", "space"] {
                window.press(key, cx);
            }
            assert_eq!(view.read(cx).draft(cx), "", "what the card uses is not written");
            assert!(view.read(cx).ask.focus.is_focused(window), "the keyboard stays in the card");
            assert!(!view.read(cx).ask.draft.picks.is_empty(), "the keys picked rows");
            // Keys with Command or Control are commands, not letters: nothing is written, and the keyboard stays.
            for key in ["cmd-d", "ctrl-d", "alt-d"] {
                window.press(key, cx);
            }
            assert_eq!(view.read(cx).draft(cx), "");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_paste_with_the_card_focused_goes_to_the_field_and_the_card_stays_up(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_parts()]);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
                view.ask_act(Act::Row(0), window, cx);
            });
            cx.write_to_clipboard(ClipboardItem::new_string("pasted words".to_string()));
            window.press("cmd-v", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            let view = view.read(cx);
            assert_eq!(view.draft(cx), "pasted words", "the clipboard is in the field of the message");
            assert!(view.focus.is_focused(window), "and the keyboard is there");
            assert_eq!(view.ask.draft.picks, [0], "the pick is kept");
            assert!(view.ask_now(cx).is_some());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn the_message_that_was_begun_by_a_letter_is_sent_as_a_steer_and_lets_the_question_go(cx: &mut TestAppContext) {
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), which_parts()]);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            for key in ["x", "y", "z"] {
                window.press(key, cx);
            }
            assert_eq!(view.read(cx).draft(cx), "xyz");
            view.update(cx, |view, cx| view.send(window, cx));
            let view = view.read(cx);
            assert_eq!(view.draft(cx), "", "the message left the field");
            assert_eq!(view.recall.said, ["xyz"], "as a message of the user's own");
            // The question was let go of before the words went (the program ends the ask when it hears it; here nothing runs).
            assert!(terminal.read(cx).chat().is_some_and(|log| log.items.iter().any(|item| matches!(item, Item::Ask(_)))));
        })
        .unwrap();
    }

    /// A question of four rows (the second has a note long enough to wrap under its label) and the row for words of the user's own, which an
    /// agent that asks one question of a set tells as it tells the others.
    fn four_ways() -> Event {
        Event::Ask {
            id: 9,
            what: AskKind::Question,
            title: "What should this folder become?".into(),
            details: vec![],
            offers: vec!["A resume site".into(), "A PDF resume".into(), "Both".into(), "Neither".into()],
            shape: chat::Shape {
                head: Some("Goal".into()),
                notes: vec![
                    String::new(),
                    "A typeset PDF that applicant tracking systems read well, with a note under it that is long enough to wrap under its label.".into(),
                    String::new(),
                    String::new(),
                ],
                pick: Some(0),
                free: Some("Other (type your own)".into()),
                ..chat::Shape::default()
            },
        }
    }

    /// Several may be picked, and one row is for words.
    fn which_parts_or_more() -> Event {
        Event::Ask {
            id: 8,
            what: AskKind::Question,
            title: "Which parts?".into(),
            details: vec![],
            offers: vec!["Docs".into(), "Tests".into(), "Lint".into()],
            shape: chat::Shape { multi: true, free: Some("Anything else".into()), ..chat::Shape::default() },
        }
    }

    /// The boxes that the window drew, by the name a script knows them by: x, y, width, height. A text area knows its height a frame after
    /// its words, so the window is drawn twice before what it named is forgotten, and once after.
    fn drawn(window: &mut Window, cx: &mut App) -> BTreeMap<String, [f32; 4]> {
        window.render_frame(cx);
        window.render_frame(cx);
        crate::probe::forget();
        window.render_frame(cx);
        crate::probe::all()
            .lines()
            .filter_map(|line| {
                let (name, rest) = line.split_once(": ")?;
                let numbers: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
                Some((name.to_string(), <[f32; 4]>::try_from(numbers).ok()?))
            })
            .collect()
    }

    /// A press and a release at the middle of what was drawn under `name`.
    fn click(window: &mut Window, cx: &mut App, name: &str) {
        let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} is not drawn"));
        let position = gpui_kit::point(px(x), px(y));
        let down = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(down.to_platform_input(), cx);
        let up = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(up.to_platform_input(), cx);
        window.render_frame(cx);
    }

    #[gpui_kit::test]
    fn the_row_for_words_is_a_row_of_the_list_with_the_height_the_place_and_the_letter_of_the_rows_beside_it_at_every_width(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), four_ways()]);
        for width in [900.0f32, 560.0, 380.0] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(760.0)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    window.focus(&view.focus, cx);
                    view.ask_sync(window, cx);
                });
                let boxes = drawn(window, cx);
                let at = |name: &str| *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn at {width}: {boxes:?}"));
                // The rows that have no note are of one height from one side of the list to the other, and the row for words is one of them.
                let (first, last, other) = (at("chat-ask-9-0"), at("chat-ask-9-3"), at("chat-ask-9-other"));
                for (name, row) in [("last", last), ("other", other)] {
                    assert!((row[3] - first[3]).abs() <= 0.5, "the {name} row is {} high and the first {} at {width}", row[3], first[3]);
                    assert!((row[0] - first[0]).abs() <= 0.5 && (row[2] - first[2]).abs() <= 0.5, "the {name} row is as wide as the first at {width}: {row:?} {first:?}");
                }
                assert!(at("chat-ask-9-1")[3] > first[3] + 8.0, "a long note wraps under its label and makes its row taller at {width}");
                // The letter is the same size and in the same place of its row, in the row for words too.
                let (badge, badge_other) = (at("chat-ask-9-0-badge"), at("chat-ask-9-other-badge"));
                assert!((badge[2] - badge_other[2]).abs() <= 0.5 && (badge[3] - badge_other[3]).abs() <= 0.5, "one size of letter: {badge:?} {badge_other:?}");
                assert!(((badge[0] - first[0]) - (badge_other[0] - other[0])).abs() <= 0.5, "one place across at {width}");
                // Told to a point and not to half of one (mended to the glass numbers, `build15_thread_type_b`): the small print is 12.5 on a
                // line of 1.4, so a note of three lines is 52.5 high and the rows under it stand on a half point. The dump prints whole points,
                // half to even, and two of its numbers then differ by one where the true ones do not (395.5 prints as 396 and 400.5 as 400).
                assert!(((badge[1] - first[1]) - (badge_other[1] - other[1])).abs() <= 1.0, "one place down at {width}: {first:?} {badge:?} {other:?} {badge_other:?}");
                // The field stands in the row, after its letter, with room on each side and as tall as a line: no box of its own.
                let field = at("chat-ask-9-field");
                assert!(field[0] >= badge_other[0] + badge_other[2] + 4.0, "the field is after the letter at {width}: {field:?} {badge_other:?}");
                assert!(field[0] + field[2] <= other[0] + other[2] - 4.0, "the field is inside the row at {width}: {field:?} {other:?}");
                assert!(field[1] >= other[1] && field[1] + field[3] <= other[1] + other[3] + 0.5, "and inside it down: {field:?} {other:?}");
                // It is the same row after it was picked: nothing in the list moves when the field takes the keyboard.
                view.update(cx, |view, cx| view.ask_act(Act::Row(4), window, cx));
                let typing = drawn(window, cx);
                for name in ["chat-ask-9-0", "chat-ask-9-1", "chat-ask-9-3", "chat-ask-9-other"] {
                    let (before, now) = (boxes[name], typing[name]);
                    assert!((before[1] - now[1]).abs() <= 0.5 && (before[3] - now[3]).abs() <= 0.5, "{name} moved when the row for words was picked at {width}: {before:?} {now:?}");
                }
                assert!((typing["chat-ask-9-field"][3] - field[3]).abs() <= 0.5, "the field is as tall picked as it was at rest at {width}");
                view.update(cx, |view, cx| view.ask_act(Act::Row(0), window, cx));
            })
            .unwrap();
        }
    }

    #[gpui_kit::test]
    fn the_field_of_the_row_grows_with_its_words_to_a_few_lines_and_the_rows_beside_it_stay_as_they_were(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), four_ways()]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
                view.ask_act(Act::Row(4), window, cx);
            });
            let rest = drawn(window, cx);
            let write = |window: &mut Window, cx: &mut App, words: &str| {
                view.update(cx, |view, cx| {
                    view.ask.field.update(cx, |field, cx| {
                        field.fill("", window, cx);
                        field.type_text(words, window, cx);
                    })
                });
                drawn(window, cx)
            };
            let one = write(window, cx, "short");
            assert!((one["chat-ask-9-other"][3] - rest["chat-ask-9-0"][3]).abs() <= 0.5, "a line of words is the height of a row: {:?}", one["chat-ask-9-other"]);
            let wraps = write(window, cx, &"word ".repeat(70));
            assert!(wraps["chat-ask-9-other"][3] > one["chat-ask-9-other"][3] + 12.0, "words that do not fit in a line make another: {:?}", wraps["chat-ask-9-other"]);
            let lines = write(window, cx, "line\n".repeat(4).trim_end());
            assert!(lines["chat-ask-9-other"][3] > one["chat-ask-9-other"][3] + 30.0, "four lines are taller than one: {:?}", lines["chat-ask-9-other"]);
            // A few lines and no more: a long text scrolls in the row.
            let many = write(window, cx, "line\n".repeat(12).trim_end());
            let most = write(window, cx, "line\n".repeat(40).trim_end());
            assert!(many["chat-ask-9-other"][3] >= lines["chat-ask-9-other"][3], "more lines are not shorter");
            assert!((most["chat-ask-9-other"][3] - many["chat-ask-9-other"][3]).abs() <= 0.5, "past a few lines it stays: {:?} {:?}", many["chat-ask-9-other"], most["chat-ask-9-other"]);
            assert!(most["chat-ask-9-other"][3] <= 6.0 * 20.0 + 16.0, "it is a few lines, not the card's height: {:?}", most["chat-ask-9-other"]);
            // The rows above it are as they were, and its own box is not larger than the card.
            for name in ["chat-ask-9-0", "chat-ask-9-1", "chat-ask-9-3"] {
                assert!((most[name][3] - rest[name][3]).abs() <= 0.5, "{name} stays as high as it was");
            }
            assert!(most["chat-ask-9-other"][1] + most["chat-ask-9-other"][3] <= most["chat-ask-9"][1] + most["chat-ask-9"][3], "the row is in the card");
            // Emptied, it is one line again.
            let again = write(window, cx, "");
            assert!((again["chat-ask-9-other"][3] - rest["chat-ask-9-0"][3]).abs() <= 0.5, "{:?}", again["chat-ask-9-other"]);
        })
        .unwrap();
    }

    /// What the field and the text area tell of what was done reaches the window when the update that did it is over, so a test that
    /// looks at what they told does it in the next one.
    #[gpui_kit::test]
    fn enter_in_the_row_for_words_sends_them_and_shift_enter_begins_another_line(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), four_ways()]);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
                view.ask_act(Act::Row(4), window, cx);
            });
            drawn(window, cx);
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "picking the row put the keyboard in its field");
            // Nothing is written yet: Enter has nothing to send.
            window.press("enter", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            assert!(!view.read(cx).ask.draft.sent, "an empty field sends nothing");
            window.input("hi", cx);
            window.press("shift-enter", cx);
            window.input("y", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            assert_eq!(view.read(cx).ask.field.read(cx).text(), "hi\ny", "shift-enter begins a line and does not send");
            assert!(!view.read(cx).ask.draft.sent);
            assert!(view.read(cx).ask.draft.other, "writing is the row for words, picked");
            window.press("enter", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, _, cx| {
            assert!(view.read(cx).ask.draft.sent, "enter sends what was written");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn several_rows_are_picked_with_a_click_and_a_key_and_a_click_in_the_field_of_a_picked_row_does_not_put_it_back(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_parts_or_more()]);
        let picks = |view: &Entity<ChatView>, cx: &App| view.read(cx).ask.draft.picks.clone();
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(700.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            drawn(window, cx);
            click(window, cx, "chat-ask-8-0");
            click(window, cx, "chat-ask-8-2");
            assert_eq!(picks(&view, cx), [0, 2], "a click picks a row, and several may be picked");
            click(window, cx, "chat-ask-8-0");
            assert_eq!(picks(&view, cx), [2], "a second click on a picked row puts it back");
            // A key does the same on the row it names.
            view.update(cx, |view, cx| window.focus(&view.ask.focus, cx));
            window.press("b", cx);
            assert_eq!(picks(&view, cx), [2, 1], "the key of a row picks it");
            // The row for words is one more of them: a click on it puts the keyboard in its field, which is where the middle of the row is.
            click(window, cx, "chat-ask-8-other");
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "a click on the row for words puts the keyboard in its field");
            // The field tells the window that it has the keyboard when a frame shows it to an active window (a test window is not one until
            // its executor runs), and the window then takes the row as picked, with what was picked before it left as it was: said here
            // as the field says it.
            view.update(cx, |view, cx| view.ask_typed(true, cx));
            assert!(view.read(cx).ask.draft.other, "the row for words is picked");
            assert_eq!(picks(&view, cx), [2, 1], "and several may be picked");
            drawn(window, cx);
            // A click in the field, to move the caret, is no second click on the row: it stays picked.
            click(window, cx, "chat-ask-8-field");
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            assert!(view.read(cx).ask.draft.other, "a click in the field does not put its row back");
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "and the field keeps the keyboard");
            window.input("ok", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, _, cx| {
            let (spec, draft, words) = {
                let view = view.read(cx);
                let (ask, ix) = view.ask_now(cx).expect("the card is up");
                (view.ask_spec(&ask, ix, cx), view.ask.draft.clone(), view.ask.field.read(cx).text().to_string())
            };
            assert_eq!(draft.reply(&spec, &words), Some(Reply::Many(vec![1, 2], Some("ok".to_string()))), "the rows picked and the words with them");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_question_with_no_rows_is_a_row_for_words_alone_that_has_the_keyboard_and_enter_sends(cx: &mut TestAppContext) {
        let event = Event::Ask {
            id: 5,
            what: AskKind::Question,
            title: "What is the name of the project?".into(),
            details: vec![],
            offers: vec![],
            shape: chat::Shape { free: Some("Type the name".into()), ..chat::Shape::default() },
        };
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), event]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(700.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            let boxes = drawn(window, cx);
            assert!(boxes.contains_key("chat-ask-5-field") && boxes.contains_key("chat-ask-5-other"), "the field is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
            assert!(!boxes.contains_key("chat-ask-5-other-badge"), "a line to write has no letter to pick it by");
            assert!(!boxes.contains_key("chat-ask-5-0"), "and no rows");
            // The card came up while the message field had the keyboard and nothing was written: a line to write alone takes it, so that what
            // is typed next is the answer (the letters of the card's keys have no row to pick here).
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "the keyboard is in the line to write");
            window.input("ab", cx);
            window.press("enter", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, _, cx| {
            assert_eq!(view.read(cx).ask.field.read(cx).text(), "ab");
            assert!(view.read(cx).ask.draft.sent, "enter sends the words");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn the_next_question_of_a_set_takes_the_keyboard_from_the_row_for_words_of_the_one_that_was_answered(cx: &mut TestAppContext) {
        let (_guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), four_ways()]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(700.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
                view.ask_act(Act::Row(4), window, cx);
            });
            drawn(window, cx);
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "the keyboard is in the row for words of the first question");
            // The first question is answered (Return in that row does it) and the next of the set is asked.
            terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Answered { id: 9, label: Some("x".into()), ok: true }, which_parts_or_more()], cx));
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            drawn(window, cx);
            assert!(view.read(cx).ask.focus.is_focused(window), "the keyboard is in the card of the next question");
            assert!(!view.read(cx).ask.field.read(cx).focus.is_focused(window), "and not in its row for words: letters would be written there");
            window.press("a", cx);
            assert_eq!(view.read(cx).ask.draft.picks, [0], "the letter of a row picks it");
        })
        .unwrap();
    }

    /// A picture of this size, a real PNG on a disk of the test's own, as an agent's ask gives it: its address, and its bytes for a window
    /// that is not on the computer that has the file.
    fn picture_of(name: &str, width: u32, height: u32) -> chat::AskPicture {
        let dir = crate::testkit::scratch::dir("ask-pictures");
        let pixels: Vec<u8> = (0..width * height).flat_map(|at| [(at % width * 255 / width) as u8, (at / width * 255 / height) as u8, 90, 255]).collect();
        let png = crate::term_images::encode_uncompressed_png(width, height, 6, &pixels).unwrap();
        let path = dir.join(format!("{name}.png"));
        std::fs::write(&path, &png).unwrap();
        chat::AskPicture {
            alt: format!("The {name} picture"),
            uri: format!("file://{}", path.display()),
            data_uri: Some(format!("data:image/png;base64,{}", crate::mcp::base64(&png))),
        }
    }

    /// A question of three rows that came with pictures.
    fn which_looks_right(pictures: Vec<chat::AskPicture>) -> Event {
        Event::Ask {
            id: 12,
            what: AskKind::Question,
            title: "Which of these looks right?\n\nThe login page, as it is now.".into(),
            details: vec![],
            offers: vec!["The first".into(), "The second".into(), "Neither".into()],
            shape: chat::Shape { pictures, ..chat::Shape::default() },
        }
    }

    /// The box of a name that a window drew, or what it did draw.
    fn boxed(boxes: &BTreeMap<String, [f32; 4]>, name: &str) -> [f32; 4] {
        *boxes.get(name).unwrap_or_else(|| panic!("{name} is not drawn: {:?}", boxes.keys().collect::<Vec<_>>()))
    }

    #[gpui_kit::test]
    fn the_picture_of_a_question_stands_in_a_well_of_the_card_between_its_words_and_its_rows(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_looks_right(vec![picture_of("login", 160, 100)])]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            let boxes = drawn(window, cx);
            let (card, well, picture, first) = (boxed(&boxes, "chat-ask-12"), boxed(&boxes, "chat-ask-12-pictures"), boxed(&boxes, "chat-ask-12-pic-0"), boxed(&boxes, "chat-ask-12-0"));
            // The well is in the card, under the words of the question and over its rows.
            assert!(well[1] >= card[1] + 40.0, "the words of the question come first: {well:?} in {card:?}");
            assert!(well[1] + well[3] <= first[1], "the rows are under the well: {well:?} over {first:?}");
            assert!(well[0] >= card[0] && well[0] + well[2] <= card[0] + card[2], "the well is inside the card");
            // The picture is one box as wide as the inside of the well (8 points of room round it) and 180 high.
            assert!((picture[2] - (well[2] - 16.0)).abs() <= 0.5, "as wide as the well's inside: {picture:?} in {well:?}");
            assert!((picture[3] - 180.0).abs() <= 0.5, "a box of 180 points: {picture:?}");
            assert!(picture[0] >= well[0] + 7.5 && picture[1] >= well[1] + 7.5, "with room round it: {picture:?} in {well:?}");
            assert!(!boxes.contains_key("chat-ask-12-pic-1"), "one picture is one box");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn an_ask_without_pictures_draws_no_well_and_no_picture(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_looks_right(vec![])]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            let boxes = drawn(window, cx);
            assert!(boxes.contains_key("chat-ask-12-0"), "the card is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
            let strays: Vec<_> = boxes.keys().filter(|name| name.contains("-pic-") || name.ends_with("-pictures")).collect();
            assert!(strays.is_empty(), "nothing of a strip is drawn: {strays:?}");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn the_picture_of_a_permission_is_over_the_command_it_asks_to_run(cx: &mut TestAppContext) {
        let event = Event::Ask {
            id: 13,
            what: AskKind::Permission,
            title: "Run cargo test".into(),
            details: vec![crate::acp::Detail::Output("$ cargo test --release".into())],
            offers: vec!["Allow once".into(), "Reject".into()],
            shape: chat::Shape { ways: vec!["allow_once".into(), "reject_once".into()], pictures: vec![picture_of("screen", 160, 100)], ..chat::Shape::default() },
        };
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), event]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            let boxes = drawn(window, cx);
            let (picture, code, allow) = (boxed(&boxes, "chat-ask-13-pic-0"), boxed(&boxes, "chat-ask-13-code"), boxed(&boxes, "chat-ask-13-0"));
            assert!(picture[1] + picture[3] <= code[1], "the picture is over the command: {picture:?} over {code:?}");
            assert!(code[1] + code[3] <= allow[1], "and the buttons are under it: {code:?} over {allow:?}");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_press_on_a_picture_whose_file_is_on_another_computer_does_nothing_and_leaves_the_question_as_it_was(cx: &mut TestAppContext) {
        // Its file is not on this computer: only the bytes that came with it draw it, and there is nothing here to open.
        let far = chat::AskPicture { uri: "file://another-computer.example/tmp/shot.png".into(), ..picture_of("far", 160, 100) };
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_looks_right(vec![far])]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            drawn(window, cx);
            click(window, cx, "chat-ask-12-pic-0");
            view.update(cx, |view, cx| view.ask_act(Act::OpenPicture(0), window, cx));
            let view = view.read(cx);
            assert!(view.ask_now(cx).is_some(), "the question is still asked");
            // A deliberate change: a press on a row of a question that is asked alone answers it (`window_tests/ask_one.rs`), so no row is
            // picked here beforehand to be kept; what the press on the picture must leave is that nothing was answered or picked.
            assert_eq!((view.ask.draft.picks.clone(), view.ask.draft.sent), (vec![], false), "nothing was answered or picked");
        })
        .unwrap();
        assert_eq!(cx.opened_url(), None, "and nothing was opened");
    }

    #[gpui_kit::test]
    fn five_rows_and_a_picture_keep_the_buttons_and_the_field_in_view_at_the_sizes_of_a_dock(cx: &mut TestAppContext) {
        let event = Event::Ask {
            id: 14,
            what: AskKind::Question,
            title: "Which of these looks right?\n\nThe login page, as it is now.".into(),
            details: vec![],
            offers: ["The first", "The second", "The third", "The fourth", "The fifth"].map(String::from).to_vec(),
            shape: chat::Shape { pictures: vec![picture_of("wide", 320, 180)], free: Some("Other (type your own)".into()), ..chat::Shape::default() },
        };
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), event]);
        let mut heights = Vec::new();
        for (width, height) in [(1100.0f32, 700.0f32), (900.0, 600.0)] {
            cx.update_window(handle, |_, window, cx| {
                window.resize(gpui_kit::size(px(width), px(height)));
                window.bounds_changed(cx);
                view.update(cx, |view, cx| {
                    window.focus(&view.focus, cx);
                    view.ask_sync(window, cx);
                    // A deliberate change: a question asked alone has no `Continue` until its row for words is open (a press on any other
                    // row answers it), so the row for words is opened here, which is where the button is drawn.
                    view.ask_act(Act::Row(5), window, cx);
                });
                let boxes = drawn(window, cx);
                for name in ["chat-ask-14-send", "chat-ask-14-skip", "chat-field"] {
                    let b = boxed(&boxes, name);
                    assert!(b[1] >= 0.0 && b[1] + b[3] <= height + 0.5, "{name} is in the window at {width}x{height}: {b:?}");
                }
                // The card is no taller than the window has room for, and the picture gave way to the rows: the first two are in the
                // card's view, above its buttons, and the rest scroll.
                let (card, picture, send) = (boxed(&boxes, "chat-ask-14"), boxed(&boxes, "chat-ask-14-pic-0"), boxed(&boxes, "chat-ask-14-send"));
                assert!(card[3] <= ask_card::room_of(height, boxed(&boxes, "chat-field")[3]) + 0.5, "the card keeps to its room at {width}x{height}: {card:?}");
                assert!(picture[3] >= 72.0 && picture[3] <= 180.5, "a picture between a thumbnail and its box at {width}x{height}: {picture:?}");
                for at in 0..2 {
                    let row = boxed(&boxes, &format!("chat-ask-14-{at}"));
                    assert!(row[1] >= picture[1] + picture[3] && row[1] + row[3] <= send[1], "row {at} is in view under the picture and over the buttons at {width}x{height}: {row:?}");
                }
                heights.push(picture[3]);
            })
            .unwrap();
        }
        assert!(heights[0] > heights[1], "the picture is smaller in the shorter window: {heights:?}");
    }

    /// A picture whose file is gone, and whose bytes did not come.
    fn gone_picture() -> chat::AskPicture {
        chat::AskPicture { alt: "The gone picture".into(), uri: "file:///no/such/place/gone.png".into(), data_uri: None }
    }

    /// The boxes that a question with these pictures is drawn in, in a window of 900 x 760.
    fn boxes_with(pictures: Vec<chat::AskPicture>, cx: &mut TestAppContext) -> BTreeMap<String, [f32; 4]> {
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), which_looks_right(pictures)]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            drawn(window, cx)
        })
        .unwrap()
    }

    #[gpui_kit::test]
    fn a_picture_that_is_gone_is_quiet_words_in_a_low_box_and_the_rows_stay_close_under_it(cx: &mut TestAppContext) {
        let boxes = boxes_with(vec![gone_picture()], cx);
        let (well, picture, first) = (boxed(&boxes, "chat-ask-12-pictures"), boxed(&boxes, "chat-ask-12-pic-0"), boxed(&boxes, "chat-ask-12-0"));
        assert!((picture[3] - 48.0).abs() <= 0.5, "the words need a line, not the room of a picture: {picture:?}");
        assert!(boxes.contains_key("chat-ask-12-pic-0-unavailable"), "the words stand in its place: {:?}", boxes.keys().collect::<Vec<_>>());
        assert!(well[3] < 100.0, "a well that is not the size of a picture: {well:?}");
        assert!(well[1] + well[3] <= first[1], "the rows are under the well: {well:?} over {first:?}");
    }

    #[gpui_kit::test]
    fn a_row_with_one_picture_that_is_gone_keeps_its_tiles_equal(cx: &mut TestAppContext) {
        let boxes = boxes_with(vec![picture_of("here", 160, 100), gone_picture()], cx);
        let (first, second) = (boxed(&boxes, "chat-ask-12-pic-0"), boxed(&boxes, "chat-ask-12-pic-1"));
        assert!((first[3] - 140.0).abs() <= 0.5 && (second[3] - 140.0).abs() <= 0.5, "tiles of one height: {first:?} {second:?}");
        assert!(boxes.contains_key("chat-ask-12-pic-1-unavailable"), "the words are in the box of the one that is gone");
    }

    /// Question `at` of a set of three, as the program tells it when it comes to it, with what it kept of that question. One id stands for
    /// the whole set.
    fn of_three(at: usize, picked: &[usize], typed: Option<&str>) -> Event {
        Event::Ask {
            id: 11,
            what: AskKind::Question,
            title: format!("Question {}?", at + 1),
            details: vec![],
            offers: vec!["Alpha".into(), "Beta".into(), "Gamma".into()],
            shape: chat::Shape {
                free: Some("Other (type your own)".into()),
                step: Some((at, 3)),
                kept: true,
                picked: picked.to_vec(),
                typed: typed.map(str::to_string),
                ..chat::Shape::default()
            },
        }
    }

    /// A window over question `at` of the set of three, wide enough for a dock, with the card up and drawn.
    fn at_question(cx: &mut TestAppContext, at: usize, picked: &[usize], typed: Option<&str>) -> (WindowGuard, gpui_kit::AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
        let (guard, handle, terminal, view) = chat_window(cx, true, vec![at_work(), of_three(at, picked, typed)]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
            });
            drawn(window, cx);
        })
        .unwrap();
        (guard, handle, terminal, view)
    }

    /// The program tells question `at` of the set (what it does after a `Step`, or after the answer of the question before), and the window
    /// takes it up.
    fn goes_to(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, at: usize, picked: &[usize], typed: Option<&str>) {
        cx.update_window(handle, |_, window, cx| {
            terminal.update(cx, |terminal, cx| terminal.hears(&[of_three(at, picked, typed)], cx));
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            drawn(window, cx);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_set_has_an_arrow_back_and_an_arrow_on_with_its_place_between_them_at_the_left_of_the_foot_and_its_buttons_at_the_right(cx: &mut TestAppContext) {
        let (_guard, handle, _terminal, _view) = at_question(cx, 1, &[], None);
        cx.update_window(handle, |_, window, cx| {
            let boxes = drawn(window, cx);
            let (prev, steps, next) = (boxed(&boxes, "chat-ask-11-prev"), boxed(&boxes, "chat-ask-11-steps"), boxed(&boxes, "chat-ask-11-next"));
            let (skip, send) = (boxed(&boxes, "chat-ask-11-skip"), boxed(&boxes, "chat-ask-11-send"));
            // `<  2 of 3  >` in that order, then the buttons, all in one line.
            assert!(prev[0] + prev[2] <= steps[0] + 0.5 && steps[0] + steps[2] <= next[0] + 0.5, "back, the place, on: {prev:?} {steps:?} {next:?}");
            assert!(next[0] + next[2] <= skip[0] && skip[0] + skip[2] <= send[0], "and the buttons after them: {next:?} {skip:?} {send:?}");
            let middle = |b: [f32; 4]| b[1] + b[3] / 2.0;
            for (name, part) in [("prev", prev), ("steps", steps), ("next", next), ("skip", skip)] {
                assert!((middle(part) - middle(send)).abs() <= 2.0, "{name} is on the line of the buttons: {part:?} {send:?}");
            }
            // The arrows are as big as the card's other small buttons, and a person can hit them.
            assert!(prev[2] >= 20.0 && prev[3] >= 20.0 && (prev[2] - next[2]).abs() <= 0.5, "{prev:?} {next:?}");
            let card = boxed(&boxes, "chat-ask-11");
            assert!(prev[0] >= card[0] && next[0] + next[2] <= card[0] + card[2], "inside the card");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_question_that_is_alone_and_a_field_of_a_form_have_no_arrows(cx: &mut TestAppContext) {
        let field = Event::Ask {
            id: 15,
            what: AskKind::Question,
            title: "Which license?".into(),
            details: vec![],
            offers: vec!["MIT".into(), "Apache".into()],
            shape: chat::Shape { step: Some((1, 3)), ..chat::Shape::default() },
        };
        for (event, id) in [(which_parts(), 7), (field, 15)] {
            let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), event]);
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    window.focus(&view.focus, cx);
                    view.ask_sync(window, cx);
                });
                let boxes = drawn(window, cx);
                assert!(boxes.contains_key(&format!("chat-ask-{id}-send")), "the card is drawn: {:?}", boxes.keys().collect::<Vec<_>>());
                let strays: Vec<_> = boxes.keys().filter(|name| name.ends_with("-prev") || name.ends_with("-next") || name.ends_with("-steps")).collect();
                assert!(strays.is_empty(), "no pager on ask {id}: {strays:?}");
            })
            .unwrap();
        }
    }

    #[gpui_kit::test]
    fn the_arrow_on_tells_the_program_what_is_picked_and_waits_for_the_next_question_and_the_arrow_back_does_the_same(cx: &mut TestAppContext) {
        forget_told();
        let (_guard, handle, terminal, view) = at_question(cx, 0, &[], None);
        cx.update_window(handle, |_, window, cx| {
            // Nothing is picked: the arrow on does nothing, and the first question has nothing before it.
            click(window, cx, "chat-ask-11-next");
            click(window, cx, "chat-ask-11-prev");
            assert!(said_so().is_empty(), "no step was asked for: {:?}", said_so());
            // A row is picked: the arrow on says so, with the pick, and the card waits for the question that comes.
            view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
            drawn(window, cx);
            click(window, cx, "chat-ask-11-next");
            // Mended to the new fact (b4021): a step says which question it leaves, as an answer does, so that a window that is behind says nothing to the one that is asked now.
            assert_eq!(said_so(), [chat::Input::Placed { at: 0, input: Box::new(chat::Input::Step { ask: 11, to: 1, chosen: vec![1], text: None }) }]);
            assert!(view.read(cx).ask.draft.sent, "the card waits for the question that comes");
            click(window, cx, "chat-ask-11-next");
            assert_eq!(said_so().len(), 1, "a card that waits is not pressed twice");
        })
        .unwrap();
        // The program tells the second question: a card of its own, with nothing picked, that can go back and cannot go on.
        goes_to(cx, handle, &terminal, &view, 1, &[], None);
        cx.update_window(handle, |_, window, cx| {
            let draft = view.read(cx).ask.draft.clone();
            assert_eq!((draft.picks.is_empty(), draft.other, draft.sent, draft.moved), (true, false, false, 1), "{draft:?}");
            click(window, cx, "chat-ask-11-next");
            assert_eq!(said_so().len(), 1, "nothing is picked here, so there is no way on");
            click(window, cx, "chat-ask-11-prev");
            assert_eq!(
                said_so()[1],
                chat::Input::Placed { at: 1, input: Box::new(chat::Input::Step { ask: 11, to: 0, chosen: vec![], text: None }) },
                "going back says that nothing is given here, and from which question it goes"
            );
        })
        .unwrap();
        // The first again, as it was kept: the pick is picked, and it is the second move.
        goes_to(cx, handle, &terminal, &view, 0, &[1], None);
        cx.update_window(handle, |_, _, cx| {
            let draft = view.read(cx).ask.draft.clone();
            assert_eq!((draft.picks.clone(), draft.sent, draft.moved), (vec![1], false, 2), "{draft:?}");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_card_that_is_told_again_where_it_is_keeps_what_was_picked_in_it(cx: &mut TestAppContext) {
        let (_guard, handle, terminal, view) = at_question(cx, 1, &[], None);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_act(Act::Row(2), window, cx));
        })
        .unwrap();
        // A window that comes late, or the program that says it all again: the same question, as it was.
        goes_to(cx, handle, &terminal, &view, 1, &[], None);
        cx.update_window(handle, |_, _, cx| {
            let draft = view.read(cx).ask.draft.clone();
            assert_eq!((draft.picks.clone(), draft.moved), (vec![2], 0), "the card is the same one: {draft:?}");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn left_and_right_page_while_the_card_has_the_keyboard_and_only_move_the_caret_in_the_field(cx: &mut TestAppContext) {
        forget_told();
        let (_guard, handle, terminal, view) = at_question(cx, 1, &[2], None);
        cx.update_window(handle, |_, window, cx| {
            assert!(view.read(cx).ask.focus.is_focused(window), "the card has the keyboard");
            assert_eq!(view.read(cx).ask.draft.picks, [2], "the second question was answered before");
            window.press("left", cx);
            assert_eq!(said_so(), [chat::Input::Placed { at: 1, input: Box::new(chat::Input::Step { ask: 11, to: 0, chosen: vec![2], text: None }) }], "left goes back (b4021: from the question it is at)");
        })
        .unwrap();
        goes_to(cx, handle, &terminal, &view, 0, &[0], None);
        cx.update_window(handle, |_, window, cx| {
            window.press("left", cx);
            assert_eq!(said_so().len(), 1, "there is nothing before the first");
            window.press("right", cx);
            assert_eq!(
                said_so()[1],
                chat::Input::Placed { at: 0, input: Box::new(chat::Input::Step { ask: 11, to: 1, chosen: vec![0], text: None }) },
                "right goes on, from a question that is answered"
            );
        })
        .unwrap();
        // Where the field of words has the keyboard the arrows are the caret's.
        goes_to(cx, handle, &terminal, &view, 1, &[2], None);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_act(Act::Row(3), window, cx));
            drawn(window, cx);
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "the row for words has the keyboard");
            window.input("ab", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            window.press("left", cx);
            window.press("right", cx);
            assert_eq!(said_so().len(), 2, "no step: {:?}", said_so());
            assert_eq!(view.read(cx).ask.field.read(cx).text(), "ab");
            assert!(view.read(cx).ask.field.read(cx).focus.is_focused(window), "and the keyboard stays in the field");
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_pick_and_words_written_beside_it_go_together_from_the_last_question_of_a_set(cx: &mut TestAppContext) {
        forget_told();
        let (_guard, handle, _terminal, view) = at_question(cx, 2, &[], None);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.ask_act(Act::Row(0), window, cx);
                view.ask_act(Act::Row(3), window, cx);
            });
            drawn(window, cx);
            window.input("because", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            let draft = view.read(cx).ask.draft.clone();
            assert_eq!((draft.picks.clone(), draft.other), (vec![0], true), "writing does not take the pick away");
            view.update(cx, |view, cx| view.ask_act(Act::Send, window, cx));
            // Mended to the new fact (b3928): the card of a set says which question the answer is for (the third), so that a second window on the set that answers an earlier one is no answer to this.
            assert_eq!(said_so(), [chat::Input::Placed { at: 2, input: Box::new(chat::Input::Pick { ask: 11, chosen: vec![0], text: Some("because".into()) }) }]);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn a_pick_and_words_written_beside_it_go_together_from_a_question_that_is_asked_alone(cx: &mut TestAppContext) {
        forget_told();
        let alone = Event::Ask {
            id: 16,
            what: AskKind::Question,
            title: "Which mode?".into(),
            details: vec![],
            offers: vec!["Agent".into(), "Plan".into()],
            shape: chat::Shape { free: Some("Other".into()), kept: true, ..chat::Shape::default() },
        };
        let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![at_work(), alone]);
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(900.0), px(760.0)));
            window.bounds_changed(cx);
            view.update(cx, |view, cx| {
                window.focus(&view.focus, cx);
                view.ask_sync(window, cx);
                // A deliberate change: a press on a row of a question asked alone answers it, so the words are written first and the press on
                // the row sends it with them, as `Continue` sends the two that are picked and written in a set.
                view.ask_act(Act::Row(2), window, cx);
            });
            drawn(window, cx);
            window.input("but twice", cx);
        })
        .unwrap();
        cx.update_window(handle, |_, window, cx| {
            assert!(said_so().is_empty(), "the words alone send nothing");
            view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
            assert_eq!(said_so(), [chat::Input::Pick { ask: 16, chosen: vec![1], text: Some("but twice".into()) }]);
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn the_button_that_goes_on_answers_the_question_and_what_was_kept_of_a_question_comes_back_with_its_words(cx: &mut TestAppContext) {
        forget_told();
        let (_guard, handle, terminal, view) = at_question(cx, 0, &[], None);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_act(Act::Row(1), window, cx));
            drawn(window, cx);
            click(window, cx, "chat-ask-11-send");
            // Mended to the new fact (b3928): it says that it is the answer of the first question.
            assert_eq!(said_so(), [chat::Input::Placed { at: 0, input: Box::new(chat::Input::Answer { ask: 11, choice: Some(1) }) }], "`Next` is the answer of this question");
        })
        .unwrap();
        // The second question had been answered with a pick and words: it comes with both, and the words are in the field.
        goes_to(cx, handle, &terminal, &view, 1, &[2], Some("kept words"));
        cx.update_window(handle, |_, _, cx| {
            let view = view.read(cx);
            assert_eq!((view.ask.draft.picks.clone(), view.ask.draft.other, view.ask.field.read(cx).text().to_string()), (vec![2], true, "kept words".to_string()));
        })
        .unwrap();
        // The third has none of it: the words of the second are not carried over.
        goes_to(cx, handle, &terminal, &view, 2, &[], None);
        cx.update_window(handle, |_, _, cx| {
            let view = view.read(cx);
            assert_eq!((view.ask.draft.picks.is_empty(), view.ask.draft.other, view.ask.field.read(cx).text().to_string()), (true, false, String::new()));
        })
        .unwrap();
    }
}
