//! The card of a side question of omp: its head with the close button, the questions of one topic with their answers as they are written, a strip of what can be done
//! with the answer (Copy, Add to the Thread, New question, Earlier) and a small field to ask in. It stands over the right part of the pane where the card of a side does
//! (`side::layout`) and takes no room from the Thread under it; the person's hand carries and sizes it as it does the card of a side (`side::grips`). What is asked here goes
//! to omp's own side question (`Input::Btw`) and is answered by its records (`chat::btw::Log`), which are drawn here and nowhere else: the Thread has neither the question nor
//! the answer, and omp does not add them to the session. Closing the card while an answer is on its way stops it (omp serves a side question in the line of its commands, so one left running would hold up the Thread's own next message).

use crate::whole_letters::WholeLetters as _;
use super::model::{self, Body, Row, Shown, State, Ui};
use super::side::conclusion::{self, Conclusion};
use super::side::{Arrival, Hand, Handed, Held, Kept, STILL_ANSWERING, SideMemory, layout};
use super::*;
use crate::assets;
use crate::controls;
use crate::design::card as anatomy;
use crate::design::Tone;
use crate::scale;
use gpui_kit::{ClickEvent, ClipboardItem, EventEmitter, FocusHandle, KeyDownEvent, ScrollHandle, Stateful, canvas};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;
use crate::design::{Form, Shaped};

/// How many lines the field grows to before it scrolls.
const FIELD_LINES: usize = 4;

/// What the head says under its name: the one sentence that the card of a side says, in the same words.
const USES: &str = tr_const!("Uses this Thread's context. Nothing is added to it.");
/// What the field says before a question is asked, and when the question goes on from the one that is shown.
const ASK: &str = tr_const!("Ask on the side");
const FOLLOW_UP: &str = tr_const!("Ask a follow-up");
/// What the field says while an answer is on its way.
const WAITING: &str = tr_const!("Waiting for the answer\u{2026}");
/// What the card says to a question that begins with a slash: the side takes words, not commands.
const NO_COMMANDS: &str = tr_const!("Commands are not run on the side. Ask in words.");
const STOPPED: &str = tr_const!("Stopped.");
const INTERRUPTED: &str = tr_const!("The session ended before the answer did.");
/// What the card says under the refusal of a program that has no side questions at all, where asking again would be refused the same way: the one thing that does help. A Thread of omp begins its
/// program once and cannot go back to its session in another process (`Restart agent` says so in words for it), so the way on is a Thread that begins now. The line does not say which copy of
/// omp that Thread will run: the window only knows the program answered `Unknown command`, never whether a newer file is installed or which of two copies on the disk the Thread was started with.
const NEW_THREAD_WAY: &str = tr_const!("Update omp, then start a new Thread.");

/// The most of a question that the line under the list says when it names one that was not sent: a long one is cut at a whole letter, with an ellipsis.
const QUESTION_SHOWN: usize = 120;

/// The question as the line under the list shows it.
fn question_shown(question: &str) -> String {
    let question = question.trim();
    let head = crate::graphemes::head(question, QUESTION_SHOWN);
    if head.len() < question.len() { format!("{}\u{2026}", head.trim_end()) } else { head.to_string() }
}

/// How big the agent's mark in the head is: a line of the head's name (`anatomy::HEAD_LINE`).
const MARK: f32 = anatomy::HEAD_LINE;

/// The card asks to be taken away: the person closed it, or the Thread it stands over ended.
pub(in crate::chat_ui) struct Closed;

pub(in crate::chat_ui) struct BtwCard {
    theme: Theme,
    /// The Thread's own program: what it tells is the log that the card is drawn from, and what is asked goes to it.
    terminal: Entity<Terminal>,
    /// The Thread's view, which the links of an answer go through and which takes `Add to the Thread`.
    thread: WeakEntity<ChatView>,
    field: Entity<TextareaState>,
    field_focus: FocusHandle,
    /// The stop of the Tab key that the close button is.
    close_focus: FocusHandle,
    ui: Ui,
    /// The questions that were asked while an answer was on its way, and wait for it to be over (b4311).
    held: Held,
    /// What the card says of what was typed, when it was not sent, or of a question that waits.
    said: Option<SharedString>,
    /// What the field's placeholder says now: it is told to the field only when it changes.
    placeholder: &'static str,
    /// The pane's size as the last frame measured it.
    room: Rc<Cell<(f32, f32)>>,
    scroll: ScrollHandle,
    /// How much the last frame drew (the questions and the bytes of their answers): the list is taken to its end when it grew, and left where it is when it did not.
    drawn: usize,
    /// What the log had been told when the card last took it in (`Log::changes`).
    seen: u64,
    /// How many tellings again of the session (`Log::again`) the card has asked omp for the topics after.
    again: u64,
    /// Whether a Stop was asked for the answer that is on its way: the square is the quieter one from the press until the answer is over.
    stopping: bool,
    copied: Option<Instant>,
    /// What the person's hand made of the card and holds, which the window shares with the card of a side (`side::grips`).
    hand: Hand,
    /// The words selected in an answer and the bar that offers them to the Thread's draft (`side::conclusion`).
    conclusion: Conclusion,
    _listening: Vec<Subscription>,
}

impl EventEmitter<Closed> for BtwCard {}
impl EventEmitter<Kept> for BtwCard {}

impl Handed for BtwCard {
    fn hand(&self) -> &Hand {
        &self.hand
    }

    fn hand_mut(&mut self) -> &mut Hand {
        &mut self.hand
    }

    fn room(&self) -> (f32, f32) {
        self.room.get()
    }

    fn theme(&self) -> Theme {
        self.theme
    }
}

/// The button at the end of the field.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    /// The arrow, lit while there are words in the field.
    Send { lit: bool },
    /// The square, while an answer is on its way.
    Stop { stopping: bool },
}

impl BtwCard {
    pub(super) fn new(
        terminal: Entity<Terminal>,
        thread: WeakEntity<ChatView>,
        theme: Theme,
        room: Rc<Cell<(f32, f32)>>,
        memory: SideMemory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, FIELD_LINES).submit_on_enter(true).placeholder(tr!(ASK)));
        let field_focus = gpui_kit::Focusable::focus_handle(&field, cx);
        let again = terminal.read(cx).chat().map_or(0, |log| log.btw.again);
        let listening = vec![
            // The Thread's program tells something: the card is taken away with a Thread that ended or went to the agent's own screen, and takes in what the log was told of
            // side questions, which is drawn again only when it changed (the Thread's own words come all the time).
            cx.observe_in(&terminal, window, |this, terminal, window, cx| {
                let (gone, changes, again, down, lost) = {
                    let terminal = terminal.read(cx);
                    let log = terminal.chat();
                    (
                        log.is_none() || terminal.ended().is_some(),
                        log.map(|log| log.btw.changes),
                        log.map_or(0, |log| log.btw.again),
                        terminal.reconnecting,
                        terminal.lost,
                    )
                };
                if gone {
                    cx.emit(Closed);
                    return;
                }
                // The link to the Thread's Computer is broken: a question that waits for its record may have gone into the break. That alone says nothing of it (an answer that is slow is
                // not one that is gone); the list that omp gives once the link is mended does (`Ui::settle`). A link that is lost for good ends the wait, for nothing will come (`Ui::link_gone`).
                if lost {
                    if this.ui.link_gone() {
                        this.heard(window, cx);
                    }
                } else if down {
                    this.ui.link_broke();
                }
                // The session was told to the window again (the link to its Computer was mended, or another window asked for it): omp went on while this card was not told, so an answer that
                // ended meanwhile would stand here as one at work for good. omp lists the topics with the partial answer of one that still runs, and what it lists settles the card. A card
                // that could not ask (the link is down) asks again at the next word that the Thread hears.
                if again != this.again && this.tell(&chat::Input::ReadBtw, cx) {
                    this.again = again;
                    // A Stop that went into a break was heard by nobody, and the list will say whether the answer still runs: the square is the live one again until it says it does not, and the
                    // press that stops it is the person's, as the first was.
                    this.stopping = false;
                    let mended = this.ui.waited().is_some_and(|waited| terminal.read(cx).mended_within(waited));
                    if let Some(log) = terminal.read(cx).chat() {
                        this.ui.relisted(&log.btw, mended);
                    }
                }
                if let Some(changes) = changes.filter(|changes| *changes != this.seen) {
                    this.seen = changes;
                    this.heard(window, cx);
                }
            }),
            // What is typed lights the arrow.
            cx.observe(&field, |_, _, cx| cx.notify()),
            // Return asks; Shift and Return begin another line.
            cx.subscribe_in(&field, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.send(window, cx);
                }
            }),
        ];
        let mut card = BtwCard {
            theme,
            terminal,
            thread,
            field,
            field_focus,
            close_focus: cx.focus_handle(),
            ui: Ui::default(),
            held: Held::default(),
            said: None,
            placeholder: tr!(ASK),
            room,
            scroll: ScrollHandle::new(),
            drawn: 0,
            seen: 0,
            // The card asks for the topics when it opens, which is what a telling again before it would have made it do.
            again,
            stopping: false,
            copied: None,
            // The card begins where the hand last put one in this window (none: where it comes).
            hand: Hand::new(memory),
            conclusion: Conclusion::default(),
            _listening: listening,
        };
        // omp keeps the topics of the session: the ones it has are asked for, so that the card can show them under `Earlier`.
        card.tell(&chat::Input::ReadBtw, cx);
        // The window is not left holding the card's field as the place of the keyboard when the card goes (`keyboard_let_go`).
        crate::keyboard_let_go::forget_when_let_go(window, cx, |card: &BtwCard, window, _| card.field_focus.is_focused(window));
        card
    }

    /// The Thread has other colours.
    pub(super) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// The keyboard goes to the field.
    pub(super) fn take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.field_focus, cx);
    }

    /// Types into the field, when the keyboard is in it. Whether the words were taken.
    pub(super) fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.field_focus.is_focused(window) {
            return false;
        }
        let text = text.to_string();
        self.field.update(cx, |field, cx| field.replace(text, window, cx));
        true
    }

    /// Says something to the Thread's program. Whether it was sent: where the link is down nothing is, and the card says so under its list.
    fn tell(&mut self, input: &chat::Input, cx: &mut Context<Self>) -> bool {
        #[cfg(all(test, feature = "offscreen"))]
        crate::chat_ui::window_tests::told(input);
        let terminal = self.terminal.read(cx);
        if terminal.send_chat(input) {
            return true;
        }
        // The panel's own read when it opens is no question, and a link that is down says nothing of it (`tell_quietly`).
        if !matches!(input, chat::Input::ReadBtw) {
            let why = if terminal.signing_in() { NOT_SENT_SIGNING_IN } else { NOT_SENT_RECONNECTING };
            self.said = Some(tr!(why).into());
            cx.notify();
        }
        false
    }

    /// What the log of the Thread was told of side questions changed: the question that went has its record, or was refused.
    fn heard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(log) = self.terminal.read(cx).chat() {
            self.ui.settle(&log.btw);
        }
        let busy = self.body(cx).busy;
        if !busy {
            self.stopping = false;
        }
        // The answer that held a question is over (b4311): the question goes now, as one that begins a topic, and the line that said it waited goes with it. One at a time: the answer to
        // it is on its way, which holds the next.
        if let Some(question) = self.held.released(busy) {
            // The question that went before it may have been lost to a break while this one waited: the card shows the one that goes now, so a line under the list names the lost one,
            // which is not asked again for the person and is not let go of unseen.
            let lost = self.ui.lost_question();
            self.ui.start_over();
            if !self.go(question.clone(), None, cx) {
                if self.field.read(cx).value().trim().is_empty() {
                    // It did not go (the link is down, or a sign-in goes on) and the card says so under its list: the words are in the field again, where Return asks them.
                    self.field.update(cx, |field, cx| field.set_value(question, window, cx));
                } else {
                    // The field has words that were typed while the question waited, and they are the person's: the question cannot go back under them, and it is not let go of with only
                    // `not sent` (b4849). The line under the list names it, after the reason that `tell` gave.
                    let why = self.said.take().unwrap_or_default();
                    self.said = Some(tr_f!("{why}. Your question: {question}", why = why, question = question_shown(&question)).into());
                }
            } else if let Some((lost, why)) = lost {
                self.said = Some(tr_f!("{why}. Your question: {question}", why = why.trim_end_matches('.'), question = question_shown(&lost)).into());
            }
        }
        cx.notify();
    }

    /// What the card draws, from the log and what the card remembers.
    fn body(&self, cx: &App) -> Body {
        self.terminal.read(cx).chat().map(|log| model::body(&log.btw, &self.ui)).unwrap_or_default()
    }

    /// Return in the field: the question goes to omp. It goes on from the topic that is shown, or begins one when none is. A line that begins with a slash is no question.
    pub(super) fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value().trim().to_string();
        if text.is_empty() || self.body(cx).busy {
            return;
        }
        if text.starts_with('/') {
            self.said = Some(tr!(NO_COMMANDS).into());
            cx.notify();
            return;
        }
        let topic = self.terminal.read(cx).chat().and_then(|log| self.ui.goes_on_from(&log.btw));
        if self.go(text, topic, cx) {
            self.field.update(cx, |field, cx| field.set_value("", window, cx));
        }
    }

    /// A question that comes from the Thread's own field (`/btw question`): it begins a topic of its own, whatever is shown, and the keyboard is in the field after it. Whether the card has the
    /// words: it sent them, holds them for the answer that is on its way, or has them in its field where the link is down. It has not where they could not go and words of the person's own stand
    /// in its field: they cannot go back under those, and what was shown stays as it was, for the words in the field may be a follow-up of it. The caller then keeps them in the Thread's own field.
    pub(super) fn ask_new(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let text = text.trim().to_string();
        if text.is_empty() {
            return false;
        }
        // A second question while an answer is on its way waits for it (b4311): omp serves a side question in the line of its commands and the panel keeps one topic in view, so a second
        // sent now would begin another conversation under the first. The card says in one line that the first is still being answered, and the question goes when that answer is over
        // (`heard`). The words are the card's now: the Thread's own field has let go of them.
        if self.held.arrives(&text, self.body(cx).busy) == Arrival::Wait {
            self.said = Some(tr!(STILL_ANSWERING).into());
            window.focus(&self.field_focus, cx);
            cx.notify();
            return true;
        }
        // Where it goes, it begins a topic and what was shown gives way to it (`Ui::asked`). Where it does not (the link is down, or a sign-in goes on) the card says so under its list and the words
        // are the person's: with the field empty they stay in the field of the card, where Return asks them again as a topic of their own, as the words of a `/btw` stay in the field of the card of a fork
        // (`SideCard::ask_with`), and the caller lets go of them in the Thread's own field. With words of the person's own in it nothing is done: they were written first and are not written over.
        let free = self.field.read(cx).value().trim().is_empty();
        if !self.go(text.clone(), None, cx) {
            if !free {
                return false;
            }
            self.ui.start_over();
            self.field.update(cx, |field, cx| field.set_value(text, window, cx));
        }
        window.focus(&self.field_focus, cx);
        true
    }

    /// The question goes to omp, and the card shows it at once. Whether it was sent.
    fn go(&mut self, question: String, topic: Option<String>, cx: &mut Context<Self>) -> bool {
        if !self.tell(&chat::Input::Btw { question: question.clone(), topic: topic.clone() }, cx) {
            return false;
        }
        self.said = None;
        if let Some(log) = self.terminal.read(cx).chat() {
            self.ui.asked(&log.btw, question, topic);
        }
        cx.notify();
        true
    }

    /// The square: the answer that is on its way is stopped, and omp keeps the words that were written. Asked once.
    fn stop(&mut self, cx: &mut Context<Self>) {
        if self.stopping || !self.body(cx).busy {
            return;
        }
        let topic = self.ui.stop_topic();
        // Asked once, when it went: a stop that did not (the link is down: `tell` says so under the list) leaves the square as it was, and a second press asks again, as a Stop of the
        // Thread's own does (`ChatView::stop`).
        self.stopping = self.tell(&chat::Input::BtwCancel { topic }, cx);
        cx.notify();
    }

    /// `Try again`: the question that failed is asked again, of the topic it was asked of.
    fn try_again(&mut self, cx: &mut Context<Self>) {
        let again = self.terminal.read(cx).chat().and_then(|log| self.ui.to_ask_again(&log.btw));
        if let Some((question, topic)) = again {
            self.go(question, topic, cx);
        }
    }

    /// `New question`: nothing is shown, and the keyboard is in the field.
    fn new_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ui.start_over();
        window.focus(&self.field_focus, cx);
        cx.notify();
    }

    fn toggle_earlier(&mut self, cx: &mut Context<Self>) {
        self.ui.earlier = !self.ui.earlier;
        cx.notify();
    }

    /// A row of the list of earlier topics: that topic is shown, and the list is put away.
    fn open_topic(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.ui.show(id);
        window.focus(&self.field_focus, cx);
        cx.notify();
    }

    /// The words of the newest answer, which Copy and `Add to the Thread` take.
    fn latest_answer(&self, cx: &App) -> Option<String> {
        let body = self.body(cx);
        body.turns.last().filter(|turn| matches!(turn.state, State::Done | State::Stopped)).map(|turn| turn.answer.clone()).filter(|answer| !answer.trim().is_empty())
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let Some(answer) = self.latest_answer(cx) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(answer));
        self.copied = Some(widgets::now());
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(cards::COPIED).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }

    /// `Add to the Thread`: the words of the answer, quoted, go into the Thread's own field as a draft; nothing is sent. The Thread that is at work is not touched.
    fn add_to_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(answer) = self.latest_answer(cx) else { return };
        let quote = chat_msgs::quote(&answer);
        self.thread.update(cx, |thread, cx| thread.take_from_side(&quote, window, cx)).ok();
    }

    /// Whether `Add to the Thread` is offered: the Thread is open and at rest, as it is for the answer of a side.
    fn thread_takes_words(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().map(chat_msgs::Now::of).is_some_and(|now| now.open && !now.busy)
    }

    /// `Add to the Thread` over a selection: the words that are selected in an answer go into the Thread's draft as a quote with the question they answer (`side::conclusion`).
    /// Nothing is sent. The bar and the selection are let go of once the words are in.
    fn add_conclusion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(words) = self.conclusion.words().map(str::to_string) else { return };
        let body = self.body(cx);
        let question = conclusion::question_among(body.turns.iter().map(|turn| (turn.question.as_str(), turn.answer.as_str())), &words);
        let quote = conclusion::quoted(&words, question.as_deref());
        let taken = self.thread.update(cx, |thread, cx| thread.take_conclusion(&quote, window, cx)).unwrap_or(false);
        if taken {
            self.conclusion.let_go(window, cx);
        }
        cx.notify();
    }

    /// The bar over the selection in an answer. A selection is offered while no answer is being written (the list goes to the end of one, and the words would move from under
    /// the bar) and the Thread takes it.
    fn conclusion_bar(&mut self, busy: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let takes = self.terminal.read(cx).chat().map(chat_msgs::Now::of).is_some_and(conclusion::thread_takes);
        self.conclusion.refresh(!busy && takes, window, cx);
        self.conclusion.bar(self.theme, self.room.get().0, cx.entity().downgrade(), |card| &mut card.conclusion, Self::add_conclusion, window)
    }

    /// The card asks the Thread to take it away: Escape, the close button and Return on it.
    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(Closed);
    }

    /// The Thread takes the card away: an answer that is on its way is stopped, for omp would go on with it and hold up the Thread's own next message.
    pub(super) fn end(&mut self, cx: &mut Context<Self>) {
        if self.body(cx).busy {
            let topic = self.ui.stop_topic();
            self.tell(&chat::Input::BtwCancel { topic }, cx);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
        match keys.key.as_str() {
            // Escape closes the card. It never goes on to the Thread under, where it would stop the agent that works there. While the bar over a selection is up it is the bar's:
            // the bar and the selection go, and the card stays.
            "escape" if plain => {
                if self.conclusion.is_up() {
                    self.conclusion.let_go(window, cx);
                    cx.notify();
                } else {
                    self.close(cx);
                }
                cx.stop_propagation();
            }
            // Tab walks the two stops of the card, the field and the close button, and never leaves it.
            "tab" if !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt => {
                if self.close_focus.is_focused(window) {
                    window.focus(&self.field_focus, cx);
                } else {
                    window.focus(&self.close_focus, cx);
                }
                cx.stop_propagation();
            }
            "enter" | "space" if plain && self.close_focus.is_focused(window) => {
                self.close(cx);
                cx.stop_propagation();
            }
            // Control and C stop the answer, as they stop the Thread's, and are not the Thread's.
            "c" if keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt => {
                self.stop(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

/// The dot of a topic or a question in the list of earlier ones: the colour that says how it ended.
fn dot_of(state: &State, theme: &Theme) -> gpui_kit::Hsla {
    match state {
        State::Waiting | State::Writing => theme.working(),
        State::Done => theme.done,
        State::Failed(_) | State::Refused(_) | State::Unavailable(_) => theme.danger,
        State::Stopped | State::Interrupted => theme.text_faint,
    }
}

/// What a failure's card says under its sentence.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Then {
    /// Nothing: a question of the topic that is not the newest.
    Nothing,
    /// `Try again`: the newest question may be asked once more.
    Retry,
    /// The way that helps where asking again cannot: the program has no side questions at all, so omp is to be updated and a new Thread begins it again.
    NewThread,
}

impl Then {
    /// What the newest question's failure offers, and an older one's: nothing.
    fn of(retry: bool) -> Then {
        if retry { Then::Retry } else { Then::Nothing }
    }
}

/// What a failed answer says: omp's own words of why, after a plain sentence.
fn failed_words(why: &Option<String>) -> String {
    match why {
        Some(why) if !why.trim().is_empty() => tr_f!("The answer failed: {why}", why = why),
        _ => tr!("The answer failed.").to_string(),
    }
}

impl BtwCard {
    /// The field of the card, which is the Thread's own field in small, as the field of a side card is: the same fill and rim, the same type, and at its right end the round
    /// button of the Thread's field, the arrow or the square. Return sends and Shift and Return begin another line; a press on the button sends or stops, and the keyboard
    /// stays in the field.
    fn ask_field(&mut self, end: End, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let ringed = field::ring_shown(self.field_focus.is_focused(window), window.last_input_was_keyboard());
        // What is pressed on a button never takes the keyboard from the field, and never starts a selection of the words round it.
        let keeps_field = |button: Stateful<Div>| {
            button.on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
            })
        };
        let round = |id: &'static str, fill| keeps_field(div().id(id).relative().size(px(SEND)).flex_none().flex().items_center().justify_center().shaped(Form::Round).bg(fill));
        let button = match end {
            End::Send { lit } => {
                let colours = send_colours(theme, lit, false);
                let tip = widgets::tip(tr!("Send"), None, Some(crate::chat_ui::send_ways::return_words().to_string()), theme);
                named(
                    round("chat-btw-send", colours.fill)
                        .cursor_pointer()
                        .map(|button| crate::controls::fade_fill_with_press(button, colours.hover))
                        .active(move |style| style.bg(colours.press))
                        .tooltip(tip)
                        .role(gpui_kit::Role::Button)
                        .aria_label(tr!("Send"))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx)))
                        .child(glyph(assets::SEND, controls::ICON, colours.text)),
                    || "btw-send".to_string(),
                )
            }
            End::Stop { stopping } => {
                let colours = send_colours(theme, false, true);
                // From the press until the answer is over the square is the quieter ink, with no wash under the pointer, no hand and no press: a stop that takes seconds must
                // look as if it had been heard.
                let ink = if stopping { stopping_ink(&colours) } else { colours.text };
                let mark = if stopping { "btw-stopping-mark" } else { "btw-stop-mark" };
                let base = round(if stopping { "chat-btw-stopping" } else { "chat-btw-stop" }, colours.fill);
                let base = if stopping {
                    base.cursor_default().tooltip(widgets::tip(view_draft::stop_words(true), None, None, theme))
                } else {
                    crate::controls::fade_fill_with_press(base.cursor_pointer(), colours.hover)
                        .active(move |style| style.bg(colours.press))
                        .tooltip(widgets::tip(view_draft::stop_words(false), None, crate::keymap::live::mac_only("\u{2303}C").map(str::to_string), theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx)))
                };
                // The mark is added after the wash, which is the first child of the button.
                let base = base.child(named(div().flex_none().child(controls::stop_mark(ink)), || mark.to_string()));
                named(base.role(gpui_kit::Role::Button).aria_label(view_draft::stop_words(stopping)), || "btw-stop".to_string())
            }
        };
        let text = div()
            .flex_1()
            .min_w_0()
            .py(px((field::CONTROLS - field::LINE) / 2.0))
            .whole_letters_of(&self.field)
            .child(Textarea::new(&self.field).xsmall().appearance(false).bordered(false).text_size(px(PROSE)).line_height(px(field::LINE)));
        let inside = div()
            .id("chat-btw-field-box")
            .w_full()
            .min_w_0()
            .relative()
            .flex()
            .items_end()
            .gap(px(S2))
            .shaped(Form::Control)
            // The pocket of every field (`Surface::pocket`): its edge is one step firmer while the keyboard has it and while the pointer is on it.
            .pocket(&theme, ringed)
            .lit_on_hover(&theme)
            .pl(px(field::TEXT_INSET))
            .pr(px(field::SIDE_CONTROLS))
            .py(px(field::SIDE_CONTROLS))
            // A click on what is round the text gives the field the keyboard, as it does in the Thread's card.
            .cursor_text()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| window.focus(&this.field_focus, cx)))
            .child(text)
            .child(button);
        named(div().flex_none().px(px(anatomy::PAD)).pb(px(anatomy::PAD)).child(inside), || "chat-btw-field".to_string()).into_any_element()
    }

    /// A question as the person asked it: in a quiet box, as the Thread sets a message of the person's.
    fn question_box(&self, ix: usize, question: &str) -> AnyElement {
        let theme = self.theme;
        named(
            div().w_full().px(px(S3)).py(px(S2)).shaped(Form::Chip).tone(&theme, Tone::Sunken).text_size(px(PROSE)).text_color(theme.text).child(question.to_string()),
            move || format!("btw-question-{ix}"),
        )
        .into_any_element()
    }

    /// A line of the card in the quiet ink.
    fn quiet_line(&self, words: impl Into<SharedString>, name: &'static str) -> AnyElement {
        named(anatomy::sub(self.theme.text_dim).child(words.into()), move || name.to_string()).into_any_element()
    }

    /// A question that failed or was not taken, as a quiet card inside the card: the danger's dot and one plain sentence, and under the newest question `Try again`, or where asking
    /// again cannot help (`Then::NewThread`) the one line that says what does.
    fn failure(&self, ix: usize, words: String, then: Then, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let sentence = named(
            div().flex_1().min_w_0().text_size(px(THREAD_ROW)).line_height(px(rich::TOOL_LINE)).text_color(theme.text).child(words),
            move || format!("btw-failed-{ix}"),
        );
        let first = div()
            .flex()
            .items_start()
            .gap(px(S2))
            .child(div().flex_none().h(px(rich::TOOL_LINE)).flex().items_center().child(widgets::dot(theme.danger, 6.0)))
            .child(sentence);
        // The button of the Thread's own error row, for the same thing.
        let again = (then == Then::Retry).then(|| {
            named(
                cards::error_button(Button::new("chat-btw-retry").label(tr!(chat_states::words::TRY_AGAIN)), theme, cx)
                    .key_context(controls::stop_context("chat-btw-retry"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.try_again(cx))),
                || "btw-retry".to_string(),
            )
            .into_any_element()
        });
        let again = again.or_else(|| (then == Then::NewThread).then(|| self.quiet_line(tr!(NEW_THREAD_WAY), "btw-new-thread-way")));
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(S2))
            .p(px(S3))
            .shaped(Form::Card)
            .tone(&theme, Tone::Sunken)
            .child(first)
            .children(again)
            .into_any_element()
    }

    /// The turns of the topic that is shown, each a question over its answer or what stands in the answer's place.
    fn turns(&self, body: &Body, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let last = body.turns.len().saturating_sub(1);
        let mut out = Vec::new();
        for (ix, turn) in body.turns.iter().enumerate() {
            let Shown { question, answer, state } = turn;
            let mut one = div().w_full().flex().flex_col().gap(px(S2)).child(self.question_box(ix, question));
            let words = || prose_view_moving(("chat-btw-answer", ix), answer.clone().into(), theme, &self.thread, None, true);
            match state {
                State::Waiting => {
                    let line = anatomy::sub(theme.text_dim).child(tr!(WAITING));
                    one = one.child(named(div().flex_none().child(widgets::breathing(line, "chat-btw-waiting-pulse")), || "btw-waiting".to_string()));
                }
                State::Writing | State::Done => one = one.child(named(div().w_full().child(words()), move || format!("btw-answer-{ix}"))),
                State::Stopped => {
                    if !answer.trim().is_empty() {
                        one = one.child(named(div().w_full().child(words()), move || format!("btw-answer-{ix}")));
                    }
                    one = one.child(self.quiet_line(tr!(STOPPED), "btw-stopped"));
                }
                State::Interrupted => {
                    if !answer.trim().is_empty() {
                        one = one.child(named(div().w_full().child(words()), move || format!("btw-answer-{ix}")));
                    }
                    one = one.child(self.quiet_line(tr!(INTERRUPTED), "btw-interrupted"));
                }
                State::Failed(why) => {
                    if !answer.trim().is_empty() {
                        one = one.child(named(div().w_full().child(words()), move || format!("btw-answer-{ix}")));
                    }
                    one = one.child(self.failure(ix, failed_words(why), Then::of(ix == last), cx));
                }
                State::Refused(why) => one = one.child(self.failure(ix, why.clone(), Then::of(ix == last), cx)),
                State::Unavailable(why) => one = one.child(self.failure(ix, why.clone(), Then::NewThread, cx)),
            }
            out.push(one.into_any_element());
        }
        out
    }

    /// The topics before the one that is shown, as rows to press.
    fn earlier(&self, body: &Body, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = self.theme;
        let mut out: Vec<AnyElement> = vec![named(anatomy::label(&theme, tr!("Earlier questions")), || "btw-earlier-label".to_string()).into_any_element()];
        for (ix, Row { id, question, state }) in body.earlier.iter().enumerate() {
            let id = id.clone();
            let row = div()
                .id(("chat-btw-earlier", ix))
                .w_full()
                .h(px(28.0))
                .px(px(S2))
                .flex()
                .items_center()
                .gap(px(S2))
                .shaped(Form::Control)
                .cursor_pointer()
                .map(|row| controls::fade_fill(row, controls::hover_fill(&theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.open_topic(&id, window, cx)))
                .child(div().flex_none().child(widgets::dot(dot_of(state, &theme), 6.0)))
                .child(div().flex_1().min_w_0().truncate().text_size(px(THREAD_ROW)).text_color(theme.text).child(question.lines().next().unwrap_or_default().to_string()));
            out.push(named(row, move || format!("btw-earlier-{ix}")).into_any_element());
        }
        if let Some(why) = &body.why_no_list {
            out.push(self.quiet_line(tr_f!("The earlier questions could not be listed: {why}", why = why), "btw-earlier-why"));
        }
        out
    }

    /// The chips under the list: what can be done with the answer, and the way to another question or an earlier one. None while there is nothing to offer.
    fn strip(&self, body: &Body, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let mut chips: Vec<AnyElement> = Vec::new();
        let answer = self.latest_answer(cx).is_some();
        if self.ui.shown.is_some() || self.ui.failed.is_some() {
            chips.push(named(
                controls::chip("chat-btw-new", tr!("New question"), theme).on(Tone::Floating).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.new_question(window, cx))),
                || "btw-new".to_string(),
            )
            .into_any_element());
        }
        if answer {
            let copied = self.copied.is_some_and(|since| widgets::now().saturating_duration_since(since) < cards::COPIED);
            let label = if copied { tr!("Copied") } else { tr!("Copy") };
            // The chip keeps the room of the longer word, so that the chips after it do not slide when it says `Copied`.
            chips.push(named(
                controls::chip("chat-btw-copy", label, theme).room_for(&[tr!("Copy"), tr!("Copied")]).on(Tone::Floating).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy(cx))),
                || "btw-copy".to_string(),
            )
            .into_any_element());
            if self.thread_takes_words(cx) {
                chips.push(named(
                    controls::chip("chat-btw-add", tr!("Add to the Thread"), theme)
                        .on(Tone::Floating)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.add_to_thread(window, cx))),
                    || "btw-add".to_string(),
                )
                .into_any_element());
            }
        }
        if !body.earlier.is_empty() || body.why_no_list.is_some() {
            chips.push(named(
                controls::chip("chat-btw-earlier-toggle", tr!("Earlier"), theme)
                    .on(Tone::Floating)
                    .chevron()
                    .selected(self.ui.earlier)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_earlier(cx))),
                || "btw-earlier".to_string(),
            )
            .into_any_element());
        }
        (!chips.is_empty()).then(|| div().flex_none().flex().flex_wrap().items_center().gap(px(S1)).px(px(anatomy::PAD)).pb(px(anatomy::GAP)).children(chips).into_any_element())
    }

    /// What the card says under its list of what was typed and did not go, or of a question that waits for the answer on its way (b4311).
    pub(in crate::chat_ui) fn said_under(&self) -> Option<String> {
        self.said.as_ref().map(ToString::to_string)
    }
}

#[cfg(all(test, feature = "offscreen"))]
impl BtwCard {
    /// What the card shows, for the tests of the window: each question with its answer and how far it has come.
    pub(in crate::chat_ui) fn turns_shown(&self, cx: &App) -> Vec<(String, String, &'static str)> {
        self.body(cx).turns.into_iter().map(|turn| (turn.question, turn.answer, turn.state.word())).collect()
    }

    /// The sentence that stands in the place of the newest question's answer when omp did not take the question, as the card draws it.
    pub(in crate::chat_ui) fn refusal_said(&self, cx: &App) -> Option<String> {
        self.body(cx).turns.pop().and_then(|turn| match turn.state {
            State::Refused(why) | State::Unavailable(why) => Some(why),
            _ => None,
        })
    }

    /// The topics before the one that is shown, as the list has them: the question each began with and how it ended.
    pub(in crate::chat_ui) fn earlier_shown(&self, cx: &App) -> Vec<(String, &'static str)> {
        self.body(cx).earlier.into_iter().map(|row| (row.question, row.state.word())).collect()
    }

    /// What the field of the card holds.
    pub(in crate::chat_ui) fn field_words(&self, cx: &App) -> String {
        self.field.read(cx).value().to_string()
    }

}

impl Render for BtwCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let body = self.body(cx);
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        let words = self.field.read(cx).value().trim().is_empty();
        let end = if body.busy { End::Stop { stopping: self.stopping } } else { End::Send { lit: !words } };
        let placeholder = if body.busy {
            tr!(WAITING)
        } else if self.ui.shown.is_some() {
            tr!(FOLLOW_UP)
        } else {
            tr!(ASK)
        };
        if self.placeholder != placeholder {
            self.placeholder = placeholder;
            self.field.update(cx, |field, cx| field.set_placeholder(placeholder, window, cx));
        }
        let showing_earlier = self.ui.earlier && (!body.earlier.is_empty() || body.why_no_list.is_some());
        let has_rows = !body.turns.is_empty() || showing_earlier;
        let place = layout::place(self.room.get(), has_rows);
        // What the person's hand made of the card is laid over the place it comes at: a card only, and held to the pane at every frame, never written over, so that a pane
        // made big again gives the card back where it was put (`layout::stand`).
        let stood = layout::stand(place, self.room.get(), self.hand.made(), self.hand.shown());
        let sheet = matches!(stood.place, layout::Place::Sheet { .. });
        let measure = {
            let room = self.room.clone();
            let card = cx.entity().downgrade();
            canvas(
                move |bounds, _, cx| {
                    let now = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
                    let was = room.get();
                    room.set(now);
                    // The size is not what the frame was made with: one more frame, made with it (a card and a sheet differ by the width).
                    if (was.0 - now.0).abs() > 0.5 || (was.1 - now.1).abs() > 0.5 {
                        let card = card.clone();
                        cx.defer(move |cx| {
                            card.update(cx, |_, cx| cx.notify()).ok();
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };
        // A press on the close button is not a press on the head that carries the card: it stops here, over the button and its stop of the Tab key, so that the head neither
        // holds the card nor counts the press for a double press.
        let close = div().flex_none().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(
            div().id("chat-btw-close-stop").track_focus(&self.close_focus).flex_none().child(named(
                controls::icon_button("chat-btw-close", assets::CLOSE, theme)
                    .on(Tone::Floating)
                    .tip(tr!("Close"), Some(tr!("Esc")))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx))),
                || "chat-btw-close".to_string(),
            )),
        );
        let uses = named(anatomy::sub(theme.text_dim).child(tr!(USES)), || "chat-btw-uses".to_string());
        let title = named(anatomy::head(&theme, tr!(ASK), [uses]), || "chat-btw-title".to_string());
        // The agent's own mark, while an answer is on its way: it breathes as a working dot does, so that the head says who works.
        let mark = body.busy.then(|| {
            let tile = crate::mark::tile(MARK, crate::mark::auto_rgb(&who), rows::face_of(&who), None, theme, "chat-btw-mark-tile");
            named(div().flex_none().child(widgets::breathing(tile, "chat-btw-mark-pulse")), || "chat-btw-mark".to_string())
        });
        let header = div()
            .id("chat-btw-head")
            .flex_none()
            .flex()
            .items_start()
            .gap(px(anatomy::GAP))
            .px(px(anatomy::PAD))
            .pt(px(anatomy::PAD))
            .pb(px(anatomy::GAP))
            .child(div().flex_1().min_w_0().child(title))
            .children(mark)
            .child(close);
        // The head of a card carries it (a sheet is not carried: it stands where a sheet does).
        let header = named(if sheet { header } else { self.carry_by(header, cx) }, || "chat-btw-head".to_string());

        // What the last frame drew grew: the list goes to its end, where the newest words are. It is left where the person put it when nothing grew.
        let drawn = body.turns.len() + body.turns.iter().map(|turn| turn.answer.len()).sum::<usize>();
        if drawn > self.drawn && !showing_earlier {
            self.scroll.scroll_to_bottom();
        }
        self.drawn = drawn;
        let rows = has_rows.then(|| {
            let inside = if showing_earlier { self.earlier(&body, cx) } else { self.turns(&body, cx) };
            // The room round the rows is the column's and not the scroll box's: a scroll box counts its own padding once more in how far it can scroll when a child fills it (the
            // mark of a control in a scripted build does), and a list that fits was moved up under the head by that much.
            let list = div()
                .id("chat-btw-list")
                .w_full()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                // A selection made in an answer is finished where the pointer is let go, and has the bar that offers it to the Thread's draft (`side::conclusion`); a turn of the wheel
                // moves the words from under the bar and takes it away.
                .capture_any_mouse_down(cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, _| {
                    if event.button == MouseButton::Left {
                        this.conclusion.press();
                    }
                }))
                .capture_any_mouse_up(cx.listener(|this, event: &gpui_kit::MouseUpEvent, window, cx| {
                    if event.button == MouseButton::Left {
                        this.conclusion.release(event.position, cx.entity().downgrade(), |card| &mut card.conclusion, window, cx);
                    }
                }))
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|this, event: &gpui_kit::MouseUpEvent, window, cx| this.conclusion.release(event.position, cx.entity().downgrade(), |card| &mut card.conclusion, window, cx)),
                )
                .on_scroll(cx.listener(|this, _: &gpui_kit::ScrollEvent, _, cx| {
                    if this.conclusion.put_away() {
                        cx.notify();
                    }
                }))
                .child(div().w_full().flex().flex_col().gap(px(S3)).px(px(anatomy::PAD)).pb(px(anatomy::GAP)).children(inside));
            let list = if sheet || stood.given.is_some() { list.flex_1() } else { list.flex_shrink_1() };
            named(list, || "chat-btw-answer".to_string())
        });
        // With a height of its own and nothing to list, what is under the head still goes to the foot of the card: the field is at the bottom.
        let spacer = (stood.given.is_some() && !has_rows).then(|| div().flex_1().into_any_element());
        let strip = self.strip(&body, cx);
        let note = self.said.clone().map(|words| named(anatomy::sub(theme.text_dim).flex_none().px(px(anatomy::PAD)).pb(px(anatomy::GAP)).child(words), || "chat-btw-note".to_string()));
        let field = self.ask_field(end, window, cx);

        let frame = anatomy::frame(&theme, Tone::Floating).occlude().overflow_hidden().absolute();
        let frame = match stood.place {
            layout::Place::Card { width, height } => {
                // Where the card comes at is the right margin and the top margin; where the hand carried it is less of the one and more of the other.
                let frame = frame.top(px(stood.top)).right(px(stood.right)).w(px(width));
                match (stood.given, height) {
                    // A height that the hand gave is the card's height, rows or none.
                    (Some(given), _) => frame.h(px(given)),
                    (None, Some(most)) => frame.max_h(px(most)),
                    (None, None) => frame,
                }
            }
            layout::Place::Sheet { height } => frame.left(px(layout::MARGIN)).right(px(layout::MARGIN)).bottom(px(layout::sheet_foot(self.room.get(), height))).h(px(height)),
        };
        // The size the card is drawn at is told to the next frame, and the strips of the edges come last, so that they lie over what the card holds at its edge. A sheet has neither.
        let sized = self.sized(cx);
        let grips = if sheet { Vec::new() } else { self.grips(cx) };
        let frame = named(
            frame.child(header).children(rows).children(spacer).children(strip).children(note).child(field).child(sized).children(grips),
            || "chat-btw-card".to_string(),
        );
        // The root takes no mouse of its own: what is not the card is the Thread's, and goes on being touched. It listens to the drag of the card's head and edges, which
        // follows the pointer wherever it goes.
        let conclusion_bar = self.conclusion_bar(body.busy, window, cx);
        let root = div()
            .id("chat-btw")
            .key_context(selection::key_context("SideCard", self.conclusion.is_up()))
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_key_down(cx.listener(Self::key_down))
            // The key of the Thread's quote, while the bar over a selection is up: it adds the selected words to the Thread's draft, as the bar's action does.
            .on_action(cx.listener(|this, _: &crate::chat_ui::QuoteSelection, window, cx| {
                if this.conclusion.is_up() {
                    this.add_conclusion(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(measure)
            .child(frame)
            .children(conclusion_bar);
        let root = named(self.listen_to_the_hand(root, cx), move || if sheet { "chat-btw-sheet".to_string() } else { "chat-btw".to_string() });
        // It comes up from a little below, as the other cards docked over the field do.
        crate::chat_ui::motion::tray_in(crate::chat_ui::motion::tray_moves(), root, "chat-btw-in", |root, below| root.top(px(below)))
    }
}
