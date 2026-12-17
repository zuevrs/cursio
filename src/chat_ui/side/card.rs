//! The card of a side: its head with the close button, the rows of what was asked and answered, and a small field to ask in. It stands over the
//! right part of the pane (`layout`) and takes no room from the Thread under it, which keeps its rows, its field and its scroll. What is
//! asked here goes to the side's program and nowhere else, and what comes back is drawn here, so the Thread has neither the question nor the
//! answer. Closing the card ends the program's pane, unless an answer is on its way: then the card is only put out of sight (`Hidden`) and the answer
//! finishes; the card is also gone with the Thread's own end or the pane's.

use crate::whole_letters::WholeLetters as _;
use super::copy_key::{self, ControlC};
use super::*;
use crate::assets;
use crate::controls;
use crate::design::card as anatomy;
use crate::design::Tone;
use crate::scale;
use gpui_kit::{ClickEvent, EventEmitter, FocusHandle, KeyDownEvent, Stateful, Task, canvas};
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};
use crate::design::{Form, Lit, Shaped};

/// How many lines the field grows to before it scrolls.
const FIELD_LINES: usize = 4;

/// What the head says under the name of the card, in the one place it is said.
pub(super) const USES: &str = tr_const!("Uses this Thread's context. Nothing is added to it.");
/// What the head says of a side that has no copy of the session to read, only a brief of the Thread that went with its first question (`Plan::seeded`).
pub(super) const USES_SEEDED: &str = tr_const!("Uses a summary of this Thread. Nothing is added to it.");
/// What the head says under that while the Thread beside it is at work (b2430): a side is a fork of the session as the agent holds it, and what the agent is writing may not be in it yet.
pub(super) const STALE: &str = tr_const!("The Thread is still writing: this side may not have its newest words.");
/// What the card says to a question that begins with a slash: the side takes words, not the Thread's commands or the agent's.
pub(super) const NO_COMMANDS: &str = tr_const!("Commands are not run on the side. Ask in words.");
/// What the card says while a question that was asked before the side was open waits for it (`SideCard::ask`, `send_held`).
pub(super) const WAITS: &str = tr_const!("Your question goes as soon as the side is open.");

/// The card asks to be taken away: the person closed it, or the Thread it is beside ended.
pub(in crate::chat_ui) struct Closed;

/// The card asks to be put out of sight and not ended: the person closed it while an answer was on its way, and ending the side then would lose the
/// answer with no question. The side runs on, and `Ask on the side` brings the card back as it was.
pub(in crate::chat_ui) struct Hidden;

/// The card of a side that failed asks for another in its place (`Try again`), and says the question that it was asked last, which goes to the new side
/// when it is up: empty where nothing had been asked.
pub(in crate::chat_ui) struct Again(pub String);

pub(in crate::chat_ui) struct SideCard {
    pub(super) theme: Theme,
    /// The program of the side and what it tells: held here, never in a tab.
    pub(super) terminal: Entity<Terminal>,
    /// The view whose rows are drawn here (`body`): over the side's terminal and not drawn as a Thread.
    pub(super) view: Entity<ChatView>,
    pub(super) field: Entity<TextareaState>,
    field_focus: FocusHandle,
    /// The stop of the Tab key that the close button is.
    close_focus: FocusHandle,
    pub(super) phase: Phase,
    /// The agent's name as the Thread says it: a failure is said with it (`words::said`).
    pub(super) who: String,
    /// The font of the program's own words, which are set under `Details` when a failure has them.
    mono: SharedString,
    /// Whether the agent's own words of a failure are shown under its sentence.
    details_open: bool,
    began: Instant,
    /// Whether the Thread that the card is beside is at work: the head says that the side may lack the newest words while it is (`STALE`). The card is drawn again only when this turns.
    parent_working: bool,
    /// What the Thread remembered of its earlier questions on the side when this card was made, oldest first (`earlier`): listed in a block over the rows.
    pub(super) earlier: Vec<earlier::Exchange>,
    /// Which of those are open to their answer, by their place in the list.
    pub(super) earlier_open: HashSet<usize>,
    /// The questions of the side's agent that were answered with no, by their number.
    refused: HashSet<u64>,
    /// What the card says of what was typed, when it was not sent, or of a door that is shut (`say`).
    pub(super) said: Option<SharedString>,
    /// When the answer to the question that runs began to be waited for, and none while there is none to wait for: the minute after which the card says
    /// that there is no answer yet is counted from here (`says::NO_ANSWER_AFTER`).
    waiting_since: Option<Instant>,
    /// Whether Return was pressed on a question while the side was still opening: the field keeps it, and it goes by itself when the side is up
    /// (`send_held`). Cleared when it goes, when the side fails and when the card is gone.
    waiting: bool,
    /// A question has gone to the side and its answer is not over: when it went and how many items the log had then (`says::ended_since`). It is kept
    /// from the press, so that the card answers (the field empties, the arrow becomes the square, the head's mark breathes) before the program has
    /// said that it works.
    sent: Option<(Instant, usize)>,
    /// The brief of the Thread that goes with the first question of a side that has no fork, until it has gone (`chat_restart::side_prelude`): the side's session knows the Thread by it alone.
    prelude: Option<String>,
    /// Whether the side was begun with such a brief (`Plan::seeded`): the head says that it uses a summary of the Thread and not the Thread's own context.
    seeded: bool,
    /// What the line that says what the side does now remembers from frame to frame: when it comes, and what it said (`live`).
    live: live_line::Live,
    /// The next second of that line's time, asked for while an answer is on its way.
    tick: Option<Task<()>>,
    /// What the field's placeholder says now: it is told to the field only when it changes.
    pub(super) placeholder: &'static str,
    /// The pane's size as the last frame measured it, shared with the Thread that holds the card.
    pub(super) room: Rc<Cell<(f32, f32)>>,
    /// How far the Thread's column stands from the left and from the right edge of the Thread (its margin, which the strip of the history takes none of): the edges of the
    /// field that a sheet stands over, told by the Thread each frame (`ChatView::side_card`). Before the first frame, the margin that a card keeps.
    pub(super) edges: Cell<(f32, f32)>,
    /// What the paint saw of the list's height, which the card's own height follows once there are rows (`fit`).
    fit: Rc<fit::Fit>,
    /// What the person's hand made of the card (carried, wider, taller) and holds, which the window shares between its Threads (`grips`).
    hand: Hand,
    mark: Rc<dyn Fn()>,
    marked: bool,
    ended: bool,
    /// The words selected in an answer and the bar that offers them to the Thread's draft (`conclusion`).
    conclusion: conclusion::Conclusion,
    /// The Thread's own program, which the replies that the Thread completes after the side was opened are read from (`fresh`). It is only read.
    pub(super) parent: Entity<Terminal>,
    /// What the fork has of the Thread, the replies that the person picked for the next question, and those that went along with a question already.
    pub(super) known: fresh::Known,
    pub(super) picked: Vec<fresh::Reply>,
    pub(super) handed: HashSet<(fresh::Source, u64)>,
    /// Whether the list of the Thread's new replies is open, which of them are open to be read (by their place among the Thread's replies), and how many rows the Thread's log had
    /// when the card last looked: it is drawn again when that moves, for a reply that the Thread completes is a row of it.
    pub(super) fresh_open: bool,
    pub(super) fresh_read: HashSet<usize>,
    parent_len: usize,
    _listening: Vec<Subscription>,
    _wake: Task<()>,
}

impl EventEmitter<Closed> for SideCard {}
impl EventEmitter<Hidden> for SideCard {}
impl EventEmitter<Again> for SideCard {}
impl EventEmitter<Kept> for SideCard {}

impl Handed for SideCard {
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

impl SideCard {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        made: Made,
        plan: &Plan,
        parent: Entity<Terminal>,
        thread: WeakEntity<ChatView>,
        theme: Theme,
        mono: SharedString,
        room: Rc<Cell<(f32, f32)>>,
        memory: SideMemory,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Made { terminal, mark } = made;
        let parent_working = parent.read(cx).chat().is_some_and(|log| log.working.is_some());
        // What the fork has of the Thread is what the Thread has now (`fresh`): what it completes after this is offered, and nothing before it.
        let known = parent.read(cx).chat().map(fresh::Known::of).unwrap_or_default();
        let parent_len = parent.read(cx).chat().map_or(0, |log| log.items.len());
        let view = cx.new(|cx| ChatView::new(terminal.clone(), theme, mono.clone(), true, window, cx));
        // The view of the rows knows the Thread that the side is beside: it is the Thread's field that `Add to the Thread` puts an answer in.
        view.update(cx, |view, _| view.set_beside(parent.clone(), thread));
        let field = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, FIELD_LINES).submit_on_enter(true).placeholder(tr!(says::ASK)));
        let field_focus = gpui_kit::Focusable::focus_handle(&field, cx);
        let listening = vec![
            // What the side's program tells: the phase moves, a question of the agent's is answered with no, and the rows are drawn again. A
            // question that was asked while the side opened goes when it is up, which needs the window to empty the field.
            cx.observe_in(&terminal, window, |this, _, window, cx| {
                this.heard(cx);
                this.send_held(window, cx);
            }),
            // What is typed into the field: the line that says a question waits is there only while there is a question in the field.
            cx.observe(&field, |this, _, cx| {
                if this.waiting {
                    cx.notify();
                }
            }),
            // The Thread that the card is beside ends, or its pane goes to the agent's own screen: the side ends with it.
            cx.observe(&parent, |this, parent, cx| {
                let (gone, working) = {
                    let parent = parent.read(cx);
                    (parent.chat().is_none() || parent.ended().is_some(), parent.chat().is_some_and(|log| log.working.is_some()))
                };
                if gone {
                    cx.emit(Closed);
                }
                if working != this.parent_working {
                    this.parent_working = working;
                    cx.notify();
                }
                // A row of the Thread that came or went may be a reply that is complete now: the card is drawn again (not for each piece of the words of the reply that is written).
                let len = parent.read(cx).chat().map_or(0, |log| log.items.len());
                if len != this.parent_len {
                    this.parent_len = len;
                    cx.notify();
                }
            }),
            // Return asks; Shift and Return begin another line.
            cx.subscribe_in(&field, window, |this, _, event: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.ask(window, cx);
                }
            }),
        ];
        // However the card goes (closed, or let go of with its Thread), its pane does not stay on the server.
        cx.on_release(|this, cx| this.end_pane(cx)).detach();
        // Nor does the window keep its field as the place of the keyboard (`keyboard_let_go`).
        crate::keyboard_let_go::forget_when_let_go(window, cx, |card: &SideCard, window, _| card.field_focus.is_focused(window));
        let wake = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STARTS_WITHIN).await;
            this.update(cx, |this, cx| this.heard(cx)).ok();
        });
        // The paint asks the card for one more frame when what it saw of the list moved: the card is told by what runs while the frame is made, so it
        // is asked after it.
        let fit = {
            let card = cx.entity().downgrade();
            fit::Fit::new(move |cx| {
                let card = card.clone();
                cx.defer(move |cx| {
                    card.update(cx, |_, cx| cx.notify()).ok();
                });
            })
        };
        SideCard {
            theme,
            terminal,
            view,
            field,
            field_focus,
            close_focus: cx.focus_handle(),
            phase: Phase::Starting,
            who: plan.who.clone(),
            mono,
            details_open: false,
            began: Instant::now(),
            parent_working,
            earlier: Vec::new(),
            earlier_open: HashSet::new(),
            refused: HashSet::new(),
            said: None,
            waiting_since: None,
            waiting: false,
            sent: None,
            prelude: None,
            seeded: plan.seeded,
            live: live_line::Live::default(),
            tick: None,
            placeholder: tr!(says::ASK),
            room,
            edges: Cell::new((layout::MARGIN, layout::MARGIN)),
            fit,
            // The card begins where the hand last put one in this window (none: where it comes).
            hand: Hand::new(memory),
            mark,
            marked: false,
            ended: false,
            conclusion: conclusion::Conclusion::default(),
            known,
            parent,
            picked: Vec::new(),
            handed: HashSet::new(),
            fresh_open: false,
            fresh_read: HashSet::new(),
            parent_len,
            _listening: listening,
            _wake: wake,
        }
    }

    /// The brief that goes with the first question (`Plan::seeded`), once: where the Thread could not be forked the side knows it by this alone.
    pub(super) fn with_brief(mut self, brief: Option<String>) -> Self {
        self.prelude = brief;
        self
    }

    /// The Thread has other colours: this card and the view of its rows follow.
    pub(super) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.view.update(cx, |view, cx| view.set_theme(theme, cx));
        cx.notify();
    }

    /// The keyboard goes to the field.
    pub(super) fn take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.field_focus, cx);
    }

    /// Types into the field, when the keyboard is in it (a card that failed draws no field and has none). Whether the words were taken.
    pub(super) fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.field_focus.is_focused(window) {
            return false;
        }
        let text = text.to_string();
        self.field.update(cx, |field, cx| field.replace(text, window, cx));
        true
    }

    /// What the side's program told: the phase after it, and the answer no to each question of its agent, once.
    fn heard(&mut self, cx: &mut Context<Self>) {
        self.hear_after(self.began.elapsed(), cx);
    }

    /// `heard`, with how long the side has been opening said by the caller (a test says it; the card reads its clock).
    pub(super) fn hear_after(&mut self, waited: Duration, cx: &mut Context<Self>) {
        let mut seen = Seen::of(self.terminal.read(cx).chat(), waited);
        // A program that is gone before it could say why (it is not installed, it died as it started, the pane ended) leaves no note of the engine's: the
        // Thread's own words for it, which the state of a Thread that ended says (`ended_reason`: `Claude Code is not installed`, or where it is Node.js that was not
        // found, the sentence of the first screen), are the reason, and the card does not say only that it ended. The same where the engine's last note is only the
        // code of the end and the Thread can say why in words (`reads_in_words`: the lines that the program printed say its launcher found no Node.js, or it is too old for its start): the card
        // reads what the band of the Thread reads.
        if seen.over {
            let terminal = self.terminal.read(cx);
            let command = chat_states::command_for_reason(terminal.chat(), terminal.chat_command());
            let details = terminal.chat().map(chat_states::ended_details_in).unwrap_or_default();
            if let Some(ended) = terminal.ended()
                && (seen.reason.is_none() || chat_states::reads_in_words(&ended, &details))
            {
                seen.reason = Some(chat_states::ended_reason(&self.who, &ended, command, &details));
            }
        }
        let refusing = self.terminal.read(cx).chat().and_then(refusal);
        if let Some(input) = refusing
            && let chat::Input::Answer { ask, .. } = input
            && self.refused.insert(ask)
        {
            self.view.update(cx, |view, cx| view.tell(&input, cx));
        }
        let before = self.phase.clone();
        self.phase = step(&before, &seen);
        if seen.heard && !self.marked {
            self.marked = true;
            (self.mark)();
        }
        // A side that has failed is not touched again: its pane goes, and the card says why.
        if matches!(self.phase, Phase::Failed(_)) && !matches!(before, Phase::Failed(_)) {
            // What was asked while it opened is not sent to a side that failed, and the text stays in the field.
            self.waiting = false;
            self.end_pane(cx);
        }
        self.settle_sent(&before, cx);
        cx.notify();
    }

    /// The question that went is over when the side said that it worked and now does not, or a turn has ended since the press (the footer that a
    /// turn leaves: a card that never saw the side work, because the turn was over between two looks, is told so), or the side failed. A question
    /// that waits for its turn keeps the card busy by itself (`says::queued`), so a clear here never makes it look idle between two turns.
    fn settle_sent(&mut self, before: &Phase, cx: &mut Context<Self>) {
        let ended = self.sent.zip(self.terminal.read(cx).chat()).is_some_and(|((_, since), log)| says::ended_since(&log.items, since));
        let queued = self.facts(cx).queued;
        let finished = matches!(before, Phase::Asking) && matches!(self.phase, Phase::Ready);
        if matches!(self.phase, Phase::Failed(_)) || finished || (ended && matches!(self.phase, Phase::Ready) && !queued) {
            self.sent = None;
        }
        // A stop that this card asked for is over with the answer it stopped (the Thread's view is told the same where it draws).
        if !says::busy(&self.phase, &self.facts(cx)) {
            self.view.update(cx, |view, _| view.stop_asked = false);
        }
    }

    /// Return in the field: the question goes to the side's agent, and the field is empty again. A line that begins with a slash is no question, in
    /// whatever phase the side is in. Before the side is up the question is not sent and not lost: it stays in the field, the card says that it
    /// goes as soon as the side is open, and `send_held` sends it then, once (a second Return while it waits does not queue another). A side that
    /// failed is asked nothing.
    pub(super) fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The question goes as it was written, with the indent of its first line of words kept (`with_indent`).
        let text = crate::chat_ui::view_draft::with_indent(self.field.read(cx).value().as_ref());
        if text.is_empty() {
            return;
        }
        if text.starts_with('/') {
            self.said = Some(tr!(NO_COMMANDS).into());
            cx.notify();
            return;
        }
        match self.phase {
            Phase::Failed(_) => return,
            Phase::Starting => {
                self.said = None;
                self.waiting = true;
                cx.notify();
                return;
            }
            Phase::Ready | Phase::Asking => {}
        }
        self.waiting = false;
        self.said = None;
        let items = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        // The replies of the Thread that the person picked for this question go before it, once, in the same message: no second call is made for them (`fresh`).
        let question = match self.picked_for_question(cx) {
            Some(context) => format!("{context}{text}"),
            None => text.clone(),
        };
        // A side that has no fork has its brief put before the first question, once; the rows show the question alone (`chat_restart::displayed_user_text`). A question that did not go keeps it for the next.
        let kept = self.prelude.clone();
        let outbound = crate::chat_restart::take_prelude(&mut self.prelude, &question);
        let sent = self.view.update(cx, |view, cx| view.tell(&chat::Input::Say { text: outbound, files: Vec::new() }, cx));
        if !sent {
            self.prelude = kept;
        }
        if sent {
            self.hand_over();
            // The card answers from the press: the field says that it waits and the arrow is the square, before the program says that it works.
            self.sent = Some((live_line::clock(), items));
            self.field.update(cx, |field, cx| field.set_value("", window, cx));
            self.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
        }
        cx.notify();
    }

    /// The question that was asked while the side opened goes now that the side is up. What is in the field is what goes: a field that was emptied
    /// meanwhile has nothing to send, and a text that was changed is the one that is seen. Once: the hold is over whether or not it was sent.
    fn send_held(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.waiting || !self.phase.takes_questions() {
            return;
        }
        self.waiting = false;
        self.ask(window, cx);
    }

    /// What the card knows of its own state, for the words of the field and the button (`says`): the questions that went, that are in the log with their turn
    /// open and that wait, and whether there are words in the field. `stopping` is the caller's, who knows whether the card is busy.
    fn facts(&self, cx: &App) -> says::Facts {
        let log = self.terminal.read(cx).chat();
        says::Facts {
            went: self.sent.is_some(),
            open: log.is_some_and(|log| says::turn_open(&log.items)),
            queued: log.is_some_and(|log| says::queued(&log.items)),
            words: !self.field.read(cx).value().trim().is_empty(),
            stopping: false,
        }
    }

    /// `Try again` on the card of a side that failed: a new side is opened in its place by the Thread, and the question that was asked last, or the one that was
    /// waiting in the field when the side failed, goes to it when it is up.
    fn again(&mut self, cx: &mut Context<Self>) {
        let asked = self.terminal.read(cx).chat().and_then(|log| says::last_question(&log.items).map(str::to_string));
        let question = asked.unwrap_or_else(|| crate::chat_ui::view_draft::with_indent(self.field.read(cx).value().as_ref()));
        cx.emit(Again(question));
    }

    /// A question that waits in the field of a card that is opening: it goes by itself when the side is up (`send_held`), as one typed while it opens does.
    pub(super) fn hold(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_value(question.to_string(), window, cx));
        self.waiting = true;
        cx.notify();
    }

    /// A question that comes from the Thread's own field (`/btw question`, b2426): it is put in this card's field and asked as Return in it asks: at once where the side is up, held
    /// until it is up where it opens, and not at all where it failed (the words stay in the field, and `Try again` asks them).
    pub(super) fn ask_with(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.set_value(question.to_string(), window, cx));
        self.ask(window, cx);
    }

    /// The card says something under what it holds, where nothing was typed to say it of: a door that is shut (`Try again` with the Thread not open to a side).
    pub(super) fn say(&mut self, words: String, cx: &mut Context<Self>) {
        self.said = Some(words.into());
        cx.notify();
    }

    /// The card asks the Thread to take it away: Escape, the close button and Return on it. Where an answer is on its way the card is only put out of sight
    /// (`Hidden`), for ending the side would lose that answer with no question; a card that is not at work ends, as it always did.
    fn close(&mut self, cx: &mut Context<Self>) {
        if says::busy(&self.phase, &self.facts(cx)) {
            cx.emit(Hidden);
        } else {
            cx.emit(Closed);
        }
    }

    /// `Add to the Thread` over a selection: the words that are selected in an answer go into the Thread's draft as a quote, with the question that was asked on the side
    /// (`conclusion`). Nothing is sent. The bar and the selection are let go of once the words are in; where the Thread did not take them they stay, for the Thread may take
    /// them a moment later.
    fn add_conclusion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(words) = self.conclusion.words().map(str::to_string) else { return };
        let question = self.terminal.read(cx).chat().and_then(|log| conclusion::question_of(&log.items, &words));
        let quote = conclusion::quoted(&words, question.as_deref());
        let taken = self.view.read(cx).thread_beside().is_some_and(|thread| thread.update(cx, |thread, cx| thread.take_conclusion(&quote, window, cx)).unwrap_or(false));
        if taken {
            self.conclusion.let_go(window, cx);
        }
        cx.notify();
    }

    /// The bar over the selection in an answer, drawn over the whole pane as the menu of an answer is. A selection is offered while no answer is being written (the list follows
    /// the end of one, and the words would move from under the bar) and the Thread beside takes it.
    fn conclusion_bar(&mut self, busy: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let takes = self.view.read(cx).takes_conclusion(cx);
        self.conclusion.refresh(!busy && takes, window, cx);
        self.conclusion.bar(self.theme, self.room.get().0, cx.entity().downgrade(), |card| &mut card.conclusion, Self::add_conclusion, window)
    }

    /// The square at the end of the field: it ends the question that is on its way, as Control and C do, and asks once (`ChatView::press_stop`: from the
    /// press until the answer is over the square is the quieter one, and a second press sends nothing).
    fn stop(&mut self, cx: &mut Context<Self>) {
        self.view.update(cx, |view, cx| view.press_stop(cx));
        cx.notify();
    }

    /// The side's pane is closed on the server, once.
    fn end_pane(&mut self, cx: &mut App) {
        if !self.ended {
            self.ended = true;
            self.terminal.read(cx).close();
        }
    }

    /// The Thread takes the card away: the pane goes now, without waiting for the card to be let go of.
    pub(super) fn end(&mut self, cx: &mut Context<Self>) {
        self.end_pane(cx);
    }

    /// What the person's hand has made of the card, for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn made_by_hand(&self) -> Option<crate::config::SideCardState> {
        self.hand.made().copied()
    }

    /// Whether the side's pane was closed on the server, for the tests (a card that is out of sight must still have its pane).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn pane_is_ended(&self) -> bool {
        self.ended
    }

    /// The view whose rows are drawn in the card, which the settings of the Thread are given to as well as to the Thread (`Workspace::thread_views`), and the tests press what is in it.
    pub(super) fn rows_view(&self) -> Entity<ChatView> {
        self.view.clone()
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let plain = !keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt && !keys.modifiers.shift;
        match keys.key.as_str() {
            // Escape ends the side. It never goes on to the Thread under, where it would stop the agent that works there. While the bar over a selection is up it is the bar's:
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
            // Tab walks the two stops of the card, the field and the close button, and never leaves it (`app.rs` leaves Tab to this context).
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
            // Control and C stop the side's answer, as they stop the Thread's, and are not the Thread's. On a PC it is also the copy: with words selected the card leaves the key to the
            // copy and ends nothing (`copy_key`), and it still does not go on to the Thread under.
            "c" if keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt => {
                if self.control_c(window, cx) == ControlC::Stop {
                    self.stop(cx);
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    /// Whether words are selected in the card: in its field, or in the rows that it draws (the bar over a selection, the words of his that a drag took, the window's own selection of the
    /// answer), so that Control and C is the copy of them and not the stop.
    fn has_selection(&self, window: &mut Window, cx: &mut App) -> bool {
        let view = self.view.read(cx);
        view.bar_is_up() || view.his_selects() || self.field.read(cx).is_copyable() || gpui_kit::base::TextSelection::has_selection(window, cx)
    }

    /// What Control and C is in the card now: `keymap::windows::windows_keys` says whether Control is the key of the copy here (a PC), and `has_selection` whether there is a copy to make.
    fn control_c(&self, window: &mut Window, cx: &mut App) -> ControlC {
        copy_key::control_c(crate::keymap::windows::windows_keys(), self.has_selection(window, cx))
    }

    /// Control and C where it is the copy (a PC), asked before the field takes it: the field has the keyboard and does nothing with the key when it has no selection of its own, so the
    /// key would never be the stop. With nothing selected and an answer on its way it is the stop, and the key is taken. Whether it was.
    fn stop_by_copy_key(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !crate::keymap::windows::windows_keys() || self.control_c(window, cx) != ControlC::Stop || !says::busy(&self.phase, &self.facts(cx)) {
            return false;
        }
        self.stop(cx);
        true
    }
}

/// How big the agent's mark in the head is: a line of the head's name (`anatomy::HEAD_LINE`).
const MARK: f32 = anatomy::HEAD_LINE;

impl SideCard {
    /// The field of the card, which is the Thread's own field in small (`build245_side_ask_states`, s1): the same fill and rim (`Surface::pocket`, the
    /// form fill and the form border), the corner that the ladder gives what stands inside a card, the same type (`PROSE` on `field::LINE`),
    /// and at its right end the round button of the Thread's field (`SEND`): the arrow, dim while nothing is written and lit with words, or the square while
    /// an answer is on its way and the field is empty. Return sends and Shift and Return begin another line; a press on the button sends or stops, and the
    /// keyboard stays in the field.
    fn ask_field(&mut self, button: says::Button, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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
        let button = match button {
            says::Button::Send { lit } => {
                let colours = send_colours(theme, lit, false);
                let tip = widgets::tip(tr!("Send"), None, Some(crate::chat_ui::send_ways::return_words().to_string()), theme);
                named(
                    round("chat-side-send", colours.fill)
                        .cursor_pointer()
                        .map(|button| crate::controls::fade_fill_with_press(button, colours.hover))
                        .active(move |style| style.bg(colours.press))
                        .tooltip(tip)
                        .role(gpui_kit::Role::Button)
                        .aria_label(tr!("Send"))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ask(window, cx)))
                        .child(glyph(assets::SEND, controls::ICON, colours.text)),
                    || "side-send".to_string(),
                )
            }
            says::Button::Stop { stopping } => {
                let colours = send_colours(theme, false, true);
                // From the press until the answer is over the square is the quieter ink, with no wash under the pointer, no hand and no press: a stop that
                // takes seconds must look as if it had been heard.
                let ink = if stopping { stopping_ink(&colours) } else { colours.text };
                let mark = if stopping { "side-stopping-mark" } else { "side-stop-mark" };
                let base = round(if stopping { "chat-side-stopping" } else { "chat-side-stop" }, colours.fill);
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
                named(base.role(gpui_kit::Role::Button).aria_label(view_draft::stop_words(stopping)), || "side-stop".to_string())
            }
        };
        // The text stands `field::SIDE` from the edge of the field, as the Thread's does: what the kit leaves at the side of its smallest textarea is part
        // of that. The button stands as far from the edge as the Thread's controls do, and at the foot of the box where the text grows to more lines.
        let text = div()
            .flex_1()
            .min_w_0()
            .py(px((field::CONTROLS - field::LINE) / 2.0))
            .whole_letters_of(&self.field)
            .child(Textarea::new(&self.field).xsmall().appearance(false).bordered(false).text_size(px(PROSE)).line_height(px(field::LINE)));
        let inside = div()
            .id("chat-side-field-box")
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
        named(div().flex_none().px(px(anatomy::PAD)).pb(px(anatomy::PAD)).child(inside), || "chat-side-field".to_string()).into_any_element()
    }
}

impl SideCard {
    /// What a side that failed says, as a quiet card inside the card (`chat_states`' look): the danger's dot and one plain sentence (the failures that are known
    /// are worded in `words`; any other is said as it was), `Try again` and the program's own words one press away behind `Details`. The card's own close button
    /// stays where it was, in the head.
    fn failure_card(&self, why: &str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let said = words::said(&self.who, why);
        let sentence = named(
            div().flex_1().min_w_0().text_size(px(THREAD_ROW)).line_height(px(rich::TOOL_LINE)).text_color(theme.text).child(said.line),
            || "chat-side-failed".to_string(),
        );
        let first = div()
            .flex()
            .items_start()
            .gap(px(S2))
            .child(div().flex_none().h(px(rich::TOOL_LINE)).flex().items_center().child(widgets::dot(theme.danger, 6.0)))
            .child(sentence);
        // The button of the Thread's own error row, for the same thing: the question is asked again, here of a new side.
        let again = named(
            cards::error_button(Button::new("chat-side-retry").label(tr!(chat_states::words::TRY_AGAIN)), theme, cx)
                .key_context(controls::stop_context("chat-side-retry"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.again(cx))),
            || "chat-side-retry".to_string(),
        );
        let fold = (!said.details.is_empty()).then(|| {
            let open = self.details_open;
            let toggle = named(
                div()
                    .id("chat-side-fold")
                    .cursor_pointer()
                    .text_size(px(THREAD_META))
                    .text_color(theme.text_dim)
                    .lit_shaped(&theme, Lit::Link)
                    .child(chat_states::details_trigger(open, theme.text_faint))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.details_open = !this.details_open;
                        cx.notify();
                    })),
                || "chat-side-details".to_string(),
            );
            // The agent's words, selectable: what a person copies to look the failure up or to send it on.
            let shown = open.then(|| {
                named(
                    div()
                        .w_full()
                        .p(px(S2))
                        .shaped(Form::Chip)
                        .tone(&theme, Tone::Raised)
                        .child(controls::said_words(&said.details, self.mono.clone(), THREAD_META - 1.0, 16.0, theme.text_dim)),
                    || "chat-side-detail-lines".to_string(),
                )
            });
            div().flex().flex_col().gap(px(S1)).child(toggle).children(shown)
        });
        let ways = div().flex().items_center().gap(px(S2)).child(again);
        let inner = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(S2))
            .p(px(S3))
            .shaped(Form::Card)
            .tone(&theme, Tone::Sunken)
            .child(first)
            .child(ways)
            .children(fold);
        // The program's own words can be long, and the sheet of a narrow pane has only the room over the Thread's field: what does not fit scrolls inside the sheet and is never cut off by it. It
        // was a line from being cut at 300 points before the sheet stood on the field's edges (b4647), which took 8 points of its width and made the words one line longer.
        let scroll = named(div().id("chat-side-failure-scroll").w_full().min_h_0().overflow_y_scroll().child(inner), || "chat-side-failure".to_string());
        div().min_h_0().flex().flex_col().px(px(anatomy::PAD)).pb(px(anatomy::PAD)).child(scroll)
    }

    /// The line that stands in place of the working line when a question has had no word of an answer for a minute: it says so and keeps waiting, with Stop to
    /// end the question (the card does not take the side for lost: an answer may yet come, and the first word of it takes the line away).
    fn no_answer(&self, stopping: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let end = if stopping {
            named(div().flex_none().child(view_draft::stop_words(true)), || "chat-side-no-answer-stopping".to_string())
        } else {
            let stop = cards::error_button(Button::new("chat-side-no-answer-stop").label(tr!("Stop")), theme, cx)
                .key_context(controls::stop_context("chat-side-no-answer-stop"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx)));
            named(div().flex_none().child(stop), || "chat-side-no-answer-stop".to_string())
        };
        let words = named(div().min_w_0().truncate().child(tr!(says::NO_ANSWER)), || "chat-side-no-answer-words".to_string());
        named(
            div()
                .flex_none()
                .w_full()
                .h(px(live::LINE))
                .flex()
                .items_center()
                .gap(px(S2))
                .pl(px(S3 + crate::chat_ui::user_box::TEXT_IN))
                .pr(px(S3))
                .text_size(px(THREAD_META))
                .text_color(dim(theme))
                .child(words)
                .child(end),
            || "chat-side-no-answer".to_string(),
        )
        .into_any_element()
    }
}

impl Render for SideCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        // What the card says of its state (`says`): the field's words and its button, from what the side is at and what is written. A question that went
        // makes the card busy from the press, before the program says anything (`sent`).
        let mut facts = self.facts(cx);
        let busy = says::busy(&self.phase, &facts);
        facts.stopping = busy && self.view.read(cx).stopping(cx);
        let stopping = facts.stopping;
        let say = says::say(&self.phase, facts);
        // The minute after which a question with no answer is said to have none yet runs from when the card began to wait for it, and starts again with the
        // next question: it stops while the answer is being written (its first word is the end of the wait) and when none is on its way.
        let answering = self.terminal.read(cx).chat().is_some_and(|log| says::answering(&log.items));
        let now = live_line::clock();
        if busy && !answering {
            self.waiting_since.get_or_insert(now);
        } else {
            self.waiting_since = None;
        }
        let silent = self.waiting_since.is_some_and(|since| now.saturating_duration_since(since) >= says::NO_ANSWER_AFTER);
        if self.placeholder != say.placeholder {
            self.placeholder = say.placeholder;
            self.field.update(cx, |field, cx| field.set_placeholder(say.placeholder, window, cx));
        }
        // The line that says what the side does now: the Thread's own words and time, under the question, until the answer's first word.
        let laid = {
            let term = self.terminal.read(cx);
            let facts = term.chat().filter(|log| !says::answering(&log.items)).and_then(|log| live_line::facts(log, false, term.chat_command()));
            self.live.lay_with(facts.as_ref(), None, now, widgets::moves())
        };
        if laid.frames && !widgets::step_mode() {
            window.request_animation_frame();
        }
        // The line's time counts seconds: while an answer is on its way the card is drawn again each second, and not when none is.
        if busy && self.tick.is_none() {
            self.tick = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                this.update(cx, |this, cx| {
                    this.tick = None;
                    cx.notify();
                })
                .ok();
            }));
        } else if !busy {
            self.tick = None;
        }
        // A side that failed has no field any more, and a keyboard left on a field that is not drawn reaches nothing of the card (Escape would go
        // to the Thread under it): it goes to the close button, only if it was in the card's field.
        if matches!(self.phase, Phase::Failed(_)) && self.field_focus.is_focused(window) {
            let stop = self.close_focus.clone();
            window.defer(cx, move |window, cx| window.focus(&stop, cx));
        }
        // A side that failed before it was asked anything says why in its own line: the note that its program left is the same words, and is no
        // row of a card that has nothing to show (it would be said twice, in a card as tall as one with an answer).
        let failed = matches!(self.phase, Phase::Failed(_));
        let has_rows = self.terminal.read(cx).chat().is_some_and(|log| {
            log.items.iter().any(|item| !failed || matches!(item, crate::chat::Item::User { .. }))
        });
        let place = layout::place(self.room.get(), has_rows);
        // What the person's hand made of the card (carried, wider, taller) is laid over the place it comes at: a card only, and held to the pane at every frame,
        // never written over, so that a pane made big again gives the card back where it was put (`layout::stand`).
        let stood = layout::stand(place, self.room.get(), self.hand.made(), self.hand.shown());
        // With rows the card is as tall as they are, and no taller than the room that `place` has for it; before there are rows it is as tall as its head
        // and its field (a card) or the half of the pane (a sheet), as it was. A height that the hand gave is the card's height, rows or none.
        let count = self.view.read(cx).list.read(cx).item_count();
        self.fit.render(count);
        let place = match stood.given {
            Some(height) => {
                self.fit.given(height);
                stood.place
            }
            None if has_rows => self.fit.place(stood.place),
            None => stood.place,
        };
        let sheet = matches!(place, layout::Place::Sheet { .. });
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

        // A press on the close button is not a press on the head that carries the card: it stops here, over the button and its stop of the Tab key, and goes no
        // further than this wrapper, so that the head neither holds the card nor counts the press for a double press.
        let close = div().flex_none().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(
            div().id("chat-side-close-stop").track_focus(&self.close_focus).flex_none().child(named(
                controls::icon_button("chat-side-close", assets::CLOSE, theme)
                    .on(Tone::Floating)
                    .tip(tr!("Close"), Some(tr!("Esc")))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close(cx))),
                || "chat-side-close".to_string(),
            )),
        );
        let uses = named(anatomy::sub(theme.text_dim).child(if self.seeded { tr!(USES_SEEDED) } else { tr!(USES) }), || "chat-side-uses".to_string());
        // While the Thread works, a line under it says that the side may not have what the agent is writing (b2430).
        let stale = self.parent_working.then(|| named(anatomy::sub(theme.text_dim).child(tr!(STALE)), || "chat-side-stale".to_string()));
        let title = named(anatomy::head(&theme, tr!("Ask on the side"), [uses].into_iter().chain(stale)), || "chat-side-title".to_string());
        // The agent's own mark, while an answer is on its way: it breathes as a working dot does (and sits still where motion is not wanted), so that the
        // head of the card says who works. At rest the head has the two lines and the close button, as it had.
        let mark = busy.then(|| {
            let tile = crate::mark::tile(MARK, crate::mark::auto_rgb(&self.who), rows::face_of(&self.who), None, theme, "chat-side-mark-tile");
            named(div().flex_none().child(widgets::breathing(tile, "chat-side-mark-pulse")), || "chat-side-mark".to_string())
        });
        let header = div()
            .id("chat-side-head")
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
        let header = named(if sheet { header } else { self.carry_by(header, cx) }, || "chat-side-head".to_string());

        let definite = !matches!(place, layout::Place::Card { height: None, .. });
        // The line that says what the side does (or, after a minute, that there is no answer yet) is the card's one statement of it: the row of the thought that is
        // being thought is left out while it stands (`says::in_the_line`).
        let line_up = silent || laid.line.is_some();
        let rows = has_rows.then(|| {
            let list = self.view.update(cx, |view, cx| view.side_list(&self.fit, line_up, window, cx));
            named(
                div()
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(list)
                    .child(self.fit.viewport())
                    // A selection made in an answer is finished where the pointer is let go, and has the bar that offers it to the Thread's draft (`conclusion`); a turn of the wheel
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
                    })),
                || "chat-side-answer".to_string(),
            )
        });
        let padded = |words: SharedString, ink, name: &'static str| {
            named(anatomy::sub(ink).flex_none().px(px(anatomy::PAD)).pb(px(anatomy::GAP)).child(words), move || name.to_string())
        };
        let state = match &self.phase {
            // The row breathes while the side opens, as the head's mark does while it answers: the card is alive and has not stopped.
            Phase::Starting => Some(named(
                div().flex_none().child(widgets::breathing(
                    anatomy::sub(theme.text_dim).flex_none().px(px(anatomy::PAD)).pb(px(anatomy::GAP)).child(tr!("Opening the side\u{2026}")),
                    "chat-side-opening-pulse",
                )),
                || "chat-side-starting".to_string(),
            )),
            Phase::Failed(why) => Some(self.failure_card(why, cx)),
            _ => None,
        };
        // A question that waits for the side says so, for as long as there is a question in the field; otherwise it is what was said of a line that
        // was not sent.
        // A reply that was picked and has changed in the Thread since is not what the person picked: it is let go of, and the card says so (`fresh`).
        self.settle_picks(cx);
        let holding = self.waiting && matches!(self.phase, Phase::Starting) && !self.field.read(cx).value().trim().is_empty();
        let note = if holding { Some(SharedString::from(tr!(WAITS))) } else { self.said.clone() }.map(|words| padded(words, theme.text_dim, "chat-side-note"));
        let field = (!matches!(self.phase, Phase::Failed(_))).then(|| self.ask_field(say.button, window, cx));
        // The one dim line under the question says what the side does; a question with no word of an answer for a minute has the line that says so, with
        // the way to end it, in its place (the side is not said to have failed: it may yet answer).
        let live = if silent { Some(self.no_answer(stopping, cx)) } else { laid.line.as_ref().map(|shown| live::line(shown, theme)) };

        let frame = anatomy::frame(&theme, Tone::Floating).occlude().overflow_hidden().absolute();
        let frame = match place {
            layout::Place::Card { width, height } => {
                // Where the card comes at is the right margin and the top margin; where the hand carried it is less of the one and more of the other.
                let frame = frame.top(px(stood.top)).right(px(stood.right)).w(px(width));
                match height {
                    Some(height) => frame.h(px(height)),
                    None => frame,
                }
            }
            layout::Place::Sheet { height } => {
                // A side that failed has no rows and no field: its sheet is as tall as what it says, up to the room over the Thread's field, so that the program's
                // words under `Details` are never cut off by the half of a short pane (the sentence, `Try again` and the words come to more than a half of 500
                // points at 300 wide). Its foot stands over the Thread's own field and its send button, as the foot of a card does (`layout::sheet_foot`).
                let says = failed && !has_rows;
                let high = if says { layout::most_height(self.room.get()) } else { height };
                // It stands on the edges of the field it is over, which the Thread tells each frame (`edges`), and not on a margin of its own: a sheet four points wider
                // than the field under it read as a second, loose thing (b4647).
                let (left, right) = self.edges.get();
                let frame = frame.left(px(left)).right(px(right)).bottom(px(layout::sheet_foot(self.room.get(), high)));
                if says { frame.max_h(px(high)) } else { frame.h(px(high)) }
            }
        };
        // With a height of its own and nothing to list, what is under the head still goes to the foot of the card: the field is at the bottom.
        let spacer = (definite && !has_rows).then(|| div().flex_1().into_any_element());
        // The size the card is drawn at is told to the next frame (a press on the head or an edge measures from it, and a card that was carried is held to
        // the pane by its own height); the strips of the edges come last, so that they lie over what the card holds at its edge. A sheet has neither.
        let sized = self.sized(cx);
        let grips = if sheet { Vec::new() } else { self.grips(cx) };
        let earlier = self.earlier_block(cx);
        let fresh = self.fresh_block(cx);
        let context = self.context_strip(cx);
        let frame = named(
            frame
                .child(header)
                .children(fresh)
                .children(earlier)
                .children(rows)
                .children(spacer)
                .children(live)
                .children(state)
                .children(note)
                .children(context)
                .children(field)
                .child(sized)
                .children(grips),
            || "chat-side-card".to_string(),
        );
        // The root takes no mouse of its own: what is not the card is the Thread's, and goes on being touched. It listens to the drag of the card's head and edges
        // (`grips`), which follows the pointer wherever it goes.
        let conclusion_bar = self.conclusion_bar(busy, window, cx);
        let root = div()
            .id("chat-side")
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
            // Control and C where it is also the copy (a PC): the field has the keyboard and takes the key as the copy before the card hears it, so the card asks first, and with
            // nothing selected and an answer on its way the key is the stop (b4310).
            .capture_action(cx.listener(|this, _: &gpui_kit::component::input::Copy, window, cx| {
                if this.stop_by_copy_key(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(measure)
            .child(frame)
            // The menu of an answer (a right-click on it, or the menu key on its stop) is the one of the view that draws the rows, which is never drawn as a Thread: its layer
            // stands here, over the whole pane as the Thread's own does, so that a line of it can reach past the card's edge (b2678).
            .children(self.view.update(cx, |view, cx| view.msg_menu_layer(window, cx)))
            .children(conclusion_bar);
        let root = named(self.listen_to_the_hand(root, cx), move || if sheet { "chat-side-sheet".to_string() } else { "chat-side".to_string() });
        // It comes up from a little below, as the other cards docked over the field do (`design::motion::TRAY_IN`); the root fills the pane, so the root is what is lowered.
        crate::chat_ui::motion::tray_in(crate::chat_ui::motion::tray_moves(), root, "chat-side-in", |root, below| root.top(px(below)))
    }
}
