//! The panel of a spoken conversation (`voice::turns`): a small card that stands over the window, with the agent and the Thread that it is tied to, the stage the conversation is at, what
//! was said, and the few things a person does with it: talk, mute, switch hands-free, stop the voice, stop the task, go back to the Thread, end.
//!
//! The panel decides nothing about the conversation and sends nothing: the window gives it a `Model` at every change and takes its `CallPanelEvent`s back, which is the whole of the way
//! between them. What it shows of the conversation is plain functions with tests (`voice::call`: the main button, the place); the drawing is thin, and every word of it is the window's.
//!
//! It is movable by its head and held inside the window by what part of the room it stands at, so that a window that is made smaller never leaves it out of reach. It does not follow
//! the Thread that is in front: it says which Thread it is tied to, and the way back to it is a button.

use crate::assets;
use crate::probe::named;
use crate::scale::{self, px};
use crate::theme::Theme;
use crate::voice::call::{self, Main, Place, Size, Unavailable};
use crate::voice::turns::{Notice, Pause, Phase, Refusal, Snapshot, Mode, NoVoice, End, How, Place as Where};
use crate::widgets::{self, Kind};
use gpui_kit::component::Disableable as _;
use gpui_kit::AppContext as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, DragMoveEvent, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, KeyUpEvent, MouseButton, MouseDownEvent,
    MouseUpEvent,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window, div,
};
use std::cell::Cell;
use std::rc::Rc;

/// How wide the panel is, in points: the width of a card over the foot of a Thread.
pub const WIDTH: f32 = 340.0;
/// How tall it is taken to be before it has been drawn once (the first frame measures it).
const FIRST_HEIGHT: f32 = 200.0;
/// How many bars the chart of the microphone has, and how tall the least and the most of them are.
const BARS: usize = 36;
const BAR_LEAST: f32 = 2.0;
const BAR_MOST: f32 = 22.0;

/// What a person asks of the panel. The window does what each means; a press never does it here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CallPanelEvent {
    /// The main button was pressed (push to talk: the key goes down) and let go (the key goes up).
    TalkDown,
    TalkUp,
    /// The main button of a hands-free conversation: begin to listen, or stop.
    Listen,
    StopListening,
    /// Drop the phrase that is about to go.
    CancelPhrase,
    /// Stop the voice, and nothing else.
    StopSpeaking,
    /// Stop the agent's work: the Thread's own Stop, which the voice's Stop is not.
    StopTask,
    Mute(bool),
    HandsFree(bool),
    Resume,
    /// The words that were kept: say them again as a message of their own, or let them go.
    Resend,
    Discard,
    /// Go to the Thread that this is tied to.
    ShowThread,
    /// End the conversation. The microphone is let go of before anything else is done.
    End,
    /// The panel is put away (the conversation is over).
    Close,
    /// First use: the explanation was read and the conversation may begin; or it was not wanted.
    Begin,
    NotNow,
    /// Escape was pressed while the keyboard is in the panel: what is being said is dropped, or the voice stops. It is the panel's own key; in the Thread, Escape stops the agent, and the panel never takes it from there.
    Escape,
}

/// What the panel draws a conversation from.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub agent: String,
    pub thread: String,
    /// The computer the agent runs on, empty for this Mac.
    pub computer: String,
    /// The Thread in front is not the one the conversation is tied to.
    pub away: bool,
    /// How the key that talks is written, for the hint.
    pub key: String,
    /// Whole seconds since the conversation began; it stops where it was when the conversation is over.
    pub lasted: u64,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Before the first conversation ever: what is said before the microphone is asked for.
    Intro { place: Where, input: Option<String>, language: String },
    /// A conversation that is going, and what the agent said last (shown while nothing else is).
    Call { snapshot: Box<Snapshot>, reply: String },
}

/// What the pointer carries while the panel is moved: nothing that is seen.
#[derive(Clone, Copy)]
struct Carry;

struct Unseen;

impl Render for Unseen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub struct CallPanel {
    theme: Theme,
    model: Model,
    place: Place,
    /// Where the pointer and the panel were when the head was pressed.
    carried: Option<(gpui_kit::Point<gpui_kit::Pixels>, Place)>,
    /// How big the panel was drawn in the last frame, in points.
    shown: Rc<Cell<(f32, f32)>>,
    focus: FocusHandle,
    /// Whether the talk button is held by the pointer or by Space, so that the key goes up once.
    holding: bool,
}

impl EventEmitter<CallPanelEvent> for CallPanel {}

impl Focusable for CallPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl CallPanel {
    pub fn new(theme: Theme, model: Model, cx: &mut Context<Self>) -> CallPanel {
        CallPanel { theme, model, place: Place::FIRST, carried: None, shown: Rc::new(Cell::new((WIDTH, FIRST_HEIGHT))), focus: cx.focus_handle(), holding: false }
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            cx.notify();
        }
    }

    pub fn set_model(&mut self, model: Model, cx: &mut Context<Self>) {
        if self.model != model {
            // A talk button that was held while the conversation moved on is let go: nothing is held for a stage that is gone.
            if self.holding && !matches!(&model.what, What::Call { snapshot, .. } if call::main_of(snapshot) == Main::HoldToTalk) {
                self.holding = false;
            }
            self.model = model;
            cx.notify();
        }
    }

    /// The keyboard goes to the panel's own first stop, so that Escape and Tab are the panel's while it is asked for.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }

    /// The keyboard is in the panel or on one of its buttons: when the panel goes it has to be given back, or typing goes nowhere.
    pub fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    fn say(&self, event: CallPanelEvent, cx: &mut Context<Self>) {
        cx.emit(event);
    }

    fn window_size(window: &Window) -> Size {
        let viewport = window.viewport_size();
        Size { w: scale::design(f32::from(viewport.width)), h: scale::design(f32::from(viewport.height)) }
    }

    fn panel_size(&self) -> Size {
        let (w, h) = self.shown.get();
        Size { w, h }
    }
}

// ---- the words of the panel ---------------------------------------------------------------------------------------------------

/// The one word that says where the conversation stands, in the head.
pub fn stage_word(snapshot: &Snapshot) -> &'static str {
    if snapshot.muted && !matches!(snapshot.phase, Phase::Ended(_)) {
        return tr!("Mic off");
    }
    match snapshot.phase {
        Phase::Idle if snapshot.mode == Mode::HandsFree && snapshot.armed => tr!("Listening soon"),
        Phase::Idle => tr!("Ready"),
        Phase::Listening => tr!("Listening"),
        Phase::Finalizing => tr!("Finishing"),
        Phase::Pending => tr!("Sending soon"),
        Phase::Sending => tr!("Sending"),
        Phase::Waiting => tr!("Working"),
        Phase::Speaking => tr!("Speaking"),
        Phase::Paused(_) => tr!("Paused"),
        Phase::Ended(_) => tr!("Ended"),
    }
}

/// What the line over the words says: whose they are.
fn speaker(snapshot: &Snapshot, agent: &str) -> String {
    match snapshot.phase {
        Phase::Speaking => agent.to_string(),
        Phase::Ended(_) | Phase::Paused(_) if snapshot.saying.is_some() => agent.to_string(),
        _ => tr!("You").to_string(),
    }
}

/// The words of the main button.
pub fn main_words(main: Main, mode: Mode) -> &'static str {
    match main {
        Main::HoldToTalk => tr!("Hold to talk"),
        Main::Listen => tr!("Start listening"),
        Main::StopListening if mode == Mode::HandsFree => tr!("Stop listening"),
        Main::StopListening => tr!("Stop"),
        Main::CancelPhrase => tr!("Cancel"),
        Main::StopSpeaking => tr!("Stop speaking"),
        Main::Wait => tr!("Wait"),
        Main::Resume => tr!("Resume"),
        Main::Close => tr!("Close"),
    }
}

fn refusal_words(refusal: &Refusal, agent: &str) -> String {
    match refusal {
        Refusal::Empty => tr!("Nothing was heard").to_string(),
        Refusal::Target => tr!("This is not the Thread the call is with").to_string(),
        Refusal::NoText => tr!("This Thread takes no typed words").to_string(),
        Refusal::LinkDown => tr!("The connection is down").to_string(),
        Refusal::NotReady => tr_f!("{agent} is not ready", agent = agent),
        Refusal::Busy => tr_f!("{agent} is at work", agent = agent),
        Refusal::QueueWaits => tr!("Messages are waiting in the Thread").to_string(),
        Refusal::AskWaits => tr_f!("{agent} is waiting for your answer on the screen", agent = agent),
        Refusal::Budget => tr!("The spending limit of this task is reached").to_string(),
        Refusal::FirstChoice => tr!("The Thread needs a choice first: where its work goes").to_string(),
        Refusal::Command => tr!("That would run a command, so it was not sent").to_string(),
        Refusal::Declined(why) => why.clone(),
    }
}

/// Why a conversation could not be begun, in the words of the window. `agent` names the agent that was asked for, where one was.
pub fn unavailable_words(why: &Unavailable, agent: &str) -> String {
    match why {
        Unavailable::NotAThread => tr!("A voice call is held in a Thread").to_string(),
        Unavailable::NoAgent => tr!("This Thread has no agent yet").to_string(),
        Unavailable::OtherAgent(name) if name.trim().is_empty() => tr!("A voice call is not available for this agent yet").to_string(),
        Unavailable::OtherAgent(name) => tr_f!("A voice call is not available for {agent} yet", agent = name),
        Unavailable::NotThisSystem => tr!("A voice call is only on the Mac").to_string(),
        Unavailable::Off => tr!("Voice is off in Settings").to_string(),
        Unavailable::Taken if agent.trim().is_empty() => tr!("Dictation has the microphone").to_string(),
        Unavailable::Taken => tr_f!("A voice call with {agent} is going on. End it first", agent = agent),
    }
}

/// What a notice of the conversation says, in the words of the window.
pub fn notice_words(notice: &Notice, agent: &str) -> String {
    match notice {
        Notice::AccessAsked => tr!("macOS is asking to allow the microphone. Hold the key again after you answer").to_string(),
        Notice::AccessGiven => tr!("Allowed. Hold the key and speak").to_string(),
        Notice::HeardNothing => tr!("Nothing was heard").to_string(),
        Notice::TooShort => tr!("Hold a little longer and speak").to_string(),
        Notice::DidNotFinish => tr!("The recognizer did not finish, so nothing was sent").to_string(),
        Notice::Silence => tr!("Nothing was said, so listening stopped").to_string(),
        Notice::Failed(why) if why.trim().is_empty() => tr!("Listening failed").to_string(),
        Notice::Failed(why) => tr_f!("Listening failed: {why}", why = why),
        Notice::NotSent(refusal) => tr_f!("Not sent: {why}", why = refusal_words(refusal, agent)),
        Notice::Uncertain => tr!("It may or may not have reached the agent").to_string(),
        Notice::Echo => tr!("That was the voice itself, so it was dropped").to_string(),
        Notice::NothingToSay => tr!("The reply is code or a log, so it is only on the screen").to_string(),
        Notice::CutShort => tr!("Only the start of the reply is read; the rest is on the screen").to_string(),
        Notice::NoVoice(NoVoice::Language(language)) => tr_f!("No voice for {language} is installed, so the reply is only on the screen", language = language),
        Notice::NoVoice(NoVoice::Unavailable) => tr!("This Mac has no voice to read with, so the reply is only on the screen").to_string(),
        Notice::NoVoice(NoVoice::Failed(why)) => tr_f!("The voice failed: {why}", why = why),
        Notice::NoReply(How::Stopped) => tr_f!("{agent} was stopped, so there is no reply to read", agent = agent),
        Notice::NoReply(How::Failed) => tr_f!("{agent} failed, so there is no reply to read", agent = agent),
        Notice::NoReply(How::Empty) => tr_f!("{agent} had nothing to say", agent = agent),
        Notice::MicTaken => tr!("Dictation has the microphone; finish it first").to_string(),
        Notice::FocusLost => tr!("The window left the front, so what was said was dropped").to_string(),
        Notice::HandsFreeOff => tr!("Hands-free is off").to_string(),
        Notice::Cannot(refusal) => refusal_words(refusal, agent),
    }
}

/// The line under the buttons: what holds now, and what is left to do.
pub fn hint_words(snapshot: &Snapshot, agent: &str, key: &str) -> String {
    if snapshot.ask_waits && !matches!(snapshot.phase, Phase::Ended(_)) {
        return tr_f!("{agent} needs your approval on the screen. What you say does not answer it", agent = agent);
    }
    match snapshot.phase {
        Phase::Idle if snapshot.mode == Mode::HandsFree => tr!("Hands-free listens after each reply and sends after a short pause").to_string(),
        Phase::Idle if key.is_empty() => tr!("Hold the button and speak. Let go to send").to_string(),
        Phase::Idle => tr_f!("Hold {key} or the button and speak. Let go to send", key = key),
        Phase::Listening if snapshot.mode == Mode::HandsFree => tr!("Say it, and pause to send").to_string(),
        Phase::Listening => tr!("Let go to send").to_string(),
        Phase::Finalizing => tr!("Getting the last words").to_string(),
        Phase::Pending => match snapshot.grace_left {
            Some(left) if key.is_empty() => tr_f!("Sends in {time}. Cancel to drop it, or keep talking", time = crate::elapsed::span(left.as_secs() + 1)),
            Some(left) => tr_f!("Sends in {time}. Press {key} or Cancel to drop it, or keep talking", time = crate::elapsed::span(left.as_secs() + 1), key = key),
            None => tr!("Cancel to drop it, or keep talking").to_string(),
        },
        Phase::Sending => tr!("Handing the words to the Thread").to_string(),
        Phase::Waiting => tr_f!("Waiting for {agent}. Stopping the voice never stops the task", agent = agent),
        Phase::Speaking => tr!("Stopping the voice does not stop the agent's work").to_string(),
        Phase::Paused(why) => pause_words(why, agent),
        Phase::Ended(End::Person) => tr!("The call ended. The words stay in the Thread").to_string(),
        Phase::Ended(End::ThreadClosed) => tr!("The Thread was closed, so the call ended").to_string(),
        Phase::Ended(End::Quit) => tr!("The call ended").to_string(),
    }
}

/// Why the conversation stands still, and what to do.
pub fn pause_words(why: Pause, agent: &str) -> String {
    match why {
        Pause::Person => tr!("Paused. Nothing is heard or sent").to_string(),
        Pause::Inactive => tr!("Paused while the window is not in front").to_string(),
        Pause::Sleep => tr!("Paused while the Mac was asleep").to_string(),
        Pause::Target => tr_f!("The Thread or {agent} is not what this began with. End it and begin another", agent = agent),
        Pause::Link => tr_f!("{agent} cannot be reached just now", agent = agent),
        Pause::Permission => tr!("Cursio may not listen. Allow it in System Settings, Privacy and Security").to_string(),
        Pause::Uncertain => tr!("The words may or may not have gone. Send them again or discard them").to_string(),
        Pause::ReplyLost => tr!("The reply can no longer be told from the rest of the Thread. It is on the screen").to_string(),
        Pause::Device => tr!("The microphone is gone or cannot be opened").to_string(),
    }
}

/// How tall a bar of the chart is for a level from 0 to 1.
fn bar_height(level: f32) -> f32 {
    BAR_LEAST + (BAR_MOST - BAR_LEAST) * level.clamp(0.0, 1.0)
}

/// The bars of the chart, `BARS` of them and oldest first.
pub fn bars(levels: &[f32]) -> Vec<f32> {
    let kept = &levels[levels.len().saturating_sub(BARS)..];
    let mut out = vec![BAR_LEAST; BARS - kept.len()];
    out.extend(kept.iter().map(|level| bar_height(*level)));
    out
}

// ---- the drawing ---------------------------------------------------------------------------------------------------------------

impl CallPanel {
    fn head(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let model = &self.model;
        let (word, dot, length) = match &model.what {
            What::Call { snapshot, .. } => {
                let dot = match snapshot.phase {
                    Phase::Idle => theme.text_faint,
                    Phase::Paused(_) => theme.waiting,
                    Phase::Ended(_) => theme.done,
                    _ if snapshot.muted => theme.warn,
                    _ => theme.working(),
                };
                (stage_word(snapshot).to_string(), dot, Some(call::clock(model.lasted)))
            }
            What::Intro { .. } => (tr!("First time").to_string(), theme.text_faint, None),
        };
        let muted = matches!(&model.what, What::Call { snapshot, .. } if snapshot.muted && !matches!(snapshot.phase, Phase::Ended(_)));
        let place = if model.computer.is_empty() { model.thread.clone() } else { format!("{} \u{b7} {}", model.thread, model.computer) };
        let state = div()
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(div().flex_none().size(px(6.0)).rounded(px(3.0)).bg(dot))
            .child(div().truncate().text_size(px(11.5)).text_color(if muted { theme.warn } else { theme.text_dim }).child(SharedString::from(word)));
        let titles = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(div().truncate().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(model.agent.clone())))
            .child(state)
            .child(named(div().truncate().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(place)), || "call-thread".to_string()));
        let mic = crate::workspace::glyph(assets::MIC, crate::controls::ICON, theme.text_dim);
        let mut head = div()
            .id("call-head")
            .flex()
            .items_center()
            .gap(px(8.0))
            .cursor_grab()
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &MouseDownEvent, _, _| this.carried = Some((event.position, this.place))))
            .on_drag(Carry, |_, _, _, cx| cx.new(|_| Unseen))
            .child(mic)
            .child(titles);
        if let Some(length) = length {
            head = head.child(named(
                div()
                    .flex_none()
                    .min_w(px(46.0))
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded(px(10.0))
                    .text_center()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text_dim)
                    .bg(theme.pill_hover)
                    .child(SharedString::from(length)),
                || "call-length".to_string(),
            ));
        }
        named(head, || "call-head".to_string()).into_any_element()
    }

    fn chart(&self, snapshot: Option<&Snapshot>) -> AnyElement {
        let theme = self.theme;
        let levels: Vec<f32> = snapshot.map(|snapshot| snapshot.levels.clone()).unwrap_or_default();
        let live = snapshot.is_some_and(|snapshot| snapshot.listening && !snapshot.muted);
        let ink = if live { theme.text } else { theme.text_faint };
        div()
            .h(px(BAR_MOST))
            .flex()
            .items_center()
            .gap(px(2.0))
            .children(bars(&levels).into_iter().map(|height| div().w(px(2.0)).h(px(height)).rounded(px(1.0)).bg(ink)))
            .into_any_element()
    }

    fn words(&self, snapshot: &Snapshot, reply: &str) -> AnyElement {
        let theme = self.theme;
        let agent = &self.model.agent;
        let (who, text) = match snapshot.phase {
            Phase::Speaking => (speaker(snapshot, agent), snapshot.saying.clone().unwrap_or_default()),
            _ if !snapshot.words.trim().is_empty() => (speaker(snapshot, agent), snapshot.words.clone()),
            _ if !reply.trim().is_empty() => (agent.clone(), reply.to_string()),
            _ => (String::new(), String::new()),
        };
        let kept = snapshot.kept.as_ref().map(|kept| kept.text.clone());
        let body = if !text.is_empty() { text } else { kept.clone().unwrap_or_default() };
        let who = if text_is_kept(snapshot) { tr!("Not sent").to_string() } else { who };
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .min_h(px(54.0))
            .child(div().h(px(14.0)).text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(who)))
            .child(named(
                div().id("call-words").max_h(px(96.0)).overflow_y_scroll().text_size(px(14.0)).line_height(px(19.0)).text_color(theme.text).child(SharedString::from(body)),
                || "call-words".to_string(),
            ))
            .into_any_element()
    }

    fn buttons(&self, snapshot: &Snapshot, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let main = call::main_of(snapshot);
        let words = main_words(main, snapshot.mode);
        let enabled = !matches!(main, Main::Wait);
        let ended = matches!(snapshot.phase, Phase::Ended(_));
        // Mute: a press of the pill. Its words say what it will do.
        let muted = snapshot.muted;
        let mute = named(
            widgets::button("call-mute", if muted { tr!("Unmute") } else { tr!("Mute") }, Kind::Secondary, theme)
                .disabled(ended)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::Mute(!muted), cx))),
            || "call-mute".to_string(),
        );
        let primary = widgets::button("call-main", words, Kind::Primary, theme).disabled(!enabled);
        let primary = match main {
            Main::HoldToTalk => primary
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.holding = true;
                    this.say(CallPanelEvent::TalkDown, cx);
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if std::mem::take(&mut this.holding) {
                        this.say(CallPanelEvent::TalkUp, cx);
                    }
                }))
                .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if std::mem::take(&mut this.holding) {
                        this.say(CallPanelEvent::TalkUp, cx);
                    }
                }))
                // From the keyboard the button is held by Space or Return, and let go by letting them go.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "space" | "enter") && !event.is_held && !this.holding {
                        this.holding = true;
                        this.say(CallPanelEvent::TalkDown, cx);
                        cx.stop_propagation();
                    }
                }))
                .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "space" | "enter") && std::mem::take(&mut this.holding) {
                        this.say(CallPanelEvent::TalkUp, cx);
                    }
                })),
            other => primary.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let event = match other {
                    Main::Listen => CallPanelEvent::Listen,
                    Main::StopListening => CallPanelEvent::StopListening,
                    Main::CancelPhrase => CallPanelEvent::CancelPhrase,
                    Main::StopSpeaking => CallPanelEvent::StopSpeaking,
                    Main::Resume => CallPanelEvent::Resume,
                    Main::Close => CallPanelEvent::Close,
                    Main::Wait | Main::HoldToTalk => return,
                };
                this.say(event, cx);
            })),
        };
        let end = named(
            widgets::button("call-end", if ended { tr!("Close") } else { tr!("End") }, Kind::Secondary, theme)
                .danger()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.say(if ended { CallPanelEvent::Close } else { CallPanelEvent::End }, cx))),
            || "call-end".to_string(),
        );
        div().flex().items_center().gap(px(8.0)).child(mute).child(div().flex_1().min_w_0().child(named(primary.w_full(), || "call-main".to_string()))).child(end).into_any_element()
    }

    /// The row of what is asked of the screen and what is kept for the person: the approval, the words that did not go, hands-free, stopping the task, the way back.
    fn aside(&self, snapshot: &Snapshot, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut row = div().flex().flex_wrap().items_center().gap(px(6.0));
        if snapshot.kept.is_some() {
            row = row.child(named(
                widgets::button("call-resend", tr!("Send again"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::Resend, cx))),
                || "call-resend".to_string(),
            ));
            row = row.child(named(
                widgets::button("call-discard", tr!("Discard"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::Discard, cx))),
                || "call-discard".to_string(),
            ));
        }
        if call::can_stop_task(snapshot) {
            row = row.child(named(
                widgets::button("call-stop-task", tr!("Stop task"), Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::StopTask, cx))),
                || "call-stop-task".to_string(),
            ));
        }
        if self.model.away || call::needs_the_screen(snapshot) {
            let words = if call::needs_the_screen(snapshot) { tr!("Show approval") } else { tr!("Back to the Thread") };
            row = row.child(named(
                widgets::button("call-source", words, Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::ShowThread, cx))),
                || "call-source".to_string(),
            ));
        }
        let ended = matches!(snapshot.phase, Phase::Ended(_));
        if !ended {
            let on = snapshot.mode == Mode::HandsFree;
            row = row.child(named(
                widgets::button("call-hands-free", if on { tr!("Hands-free: on") } else { tr!("Hands-free: off") }, Kind::Quiet, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::HandsFree(!on), cx))),
                || "call-hands-free".to_string(),
            ));
        }
        row.into_any_element()
    }

    fn intro(&self, place: Where, input: Option<&str>, language: &str, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = self.model.agent.clone();
        let where_words = match place {
            Where::OnThisMac => tr!("Your voice is recognized on this Mac and does not leave it.").to_string(),
            Where::AppleServers => tr!("Your voice is recognized by Apple, as macOS dictation does for this language.").to_string(),
            Where::Nowhere => tr!("Speech recognition is not available for this language right now, so a call cannot begin.").to_string(),
        };
        let line = |words: String| div().text_size(px(12.5)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(words));
        let mut body = div().flex().flex_col().gap(px(6.0));
        body = body.child(line(tr_f!("What you say becomes an ordinary message to {agent}, and its last reply is read aloud.", agent = agent)));
        body = body.child(line(where_words));
        if !language.is_empty() {
            body = body.child(line(tr_f!("Language: {language}", language = language)));
        }
        if let Some(input) = input {
            body = body.child(line(tr_f!("Microphone: {name}", name = input)));
        }
        body = body.child(line(tr!("macOS asks to allow the microphone and speech recognition the first time you talk. Nothing is heard until you hold the key or the button.").to_string()));
        body = body.child(line(tr!("Approvals stay on the screen: what you say never answers them.").to_string()));
        let begin = named(
            widgets::button("call-begin", tr!("Begin"), Kind::Primary, theme).disabled(place == Where::Nowhere).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::Begin, cx))),
            || "call-begin".to_string(),
        );
        let later = named(
            widgets::button("call-not-now", tr!("Not now"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(CallPanelEvent::NotNow, cx))),
            || "call-not-now".to_string(),
        );
        div().flex().flex_col().gap(px(10.0)).child(body).child(div().flex().gap(px(8.0)).justify_end().child(later).child(begin)).into_any_element()
    }
}

/// Whether the words shown are words that did not go, and wait for the person.
fn text_is_kept(snapshot: &Snapshot) -> bool {
    snapshot.kept.is_some() && snapshot.words.trim().is_empty() && snapshot.saying.is_none()
}

impl Render for CallPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (window_size, panel) = (Self::window_size(window), self.panel_size());
        let (left, top) = self.place.corner(window_size, panel);
        let body: AnyElement = match self.model.what.clone() {
            What::Intro { place, input, language } => self.intro(place, input.as_deref(), &language, cx),
            What::Call { snapshot, reply } => {
                let agent = self.model.agent.clone();
                let notice = snapshot.notice.as_ref().map(|notice| notice_words(notice, &agent));
                let hint = notice.clone().unwrap_or_else(|| hint_words(&snapshot, &agent, &self.model.key));
                let warn = notice.is_some() || matches!(snapshot.phase, Phase::Paused(_)) || call::needs_the_screen(&snapshot);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(self.chart(Some(&snapshot)))
                    .child(self.words(&snapshot, &reply))
                    .child(self.buttons(&snapshot, cx))
                    .child(named(
                        div().text_size(px(11.5)).line_height(px(15.0)).text_color(if warn { theme.warn } else { theme.text_dim }).child(SharedString::from(hint)),
                        || "call-hint".to_string(),
                    ))
                    .child(self.aside(&snapshot, cx))
                    .into_any_element()
            }
        };
        let sized = {
            let (shown, panel) = (self.shown.clone(), cx.entity().downgrade());
            gpui_kit::canvas(
                move |bounds, _, cx| {
                    let now = (scale::design(f32::from(bounds.size.width)), scale::design(f32::from(bounds.size.height)));
                    let was = shown.replace(now);
                    // The room that the panel can move in depends on its size: it is drawn again where it was measured to be another size.
                    if (was.0 - now.0).abs() > 0.5 || (was.1 - now.1).abs() > 0.5 {
                        let panel = panel.clone();
                        cx.defer(move |cx| {
                            panel.update(cx, |_, cx| cx.notify()).ok();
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
        // The least window is short, and the text may be set large: a card that is taller than the window scrolls, and every button of it is reached.
        let most = (window_size.h - 2.0 * call::EDGE).max(call::LEAST_ROOM);
        let card = widgets::card_of(theme, crate::design::CARD)
            .id("call-panel")
            .track_focus(&self.focus)
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(WIDTH))
            .max_h(px(most))
            .overflow_y_scroll()
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .on_mouse_down(MouseButton::Left, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.stop_propagation()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && !event.is_held {
                    this.say(CallPanelEvent::Escape, cx);
                    cx.stop_propagation();
                }
            }))
            .on_drag_move::<Carry>(cx.listener(|this, event: &DragMoveEvent<Carry>, window, cx| {
                let Some((start, place)) = this.carried else { return };
                let (dx, dy) = (scale::design(f32::from(event.event.position.x - start.x)), scale::design(f32::from(event.event.position.y - start.y)));
                let moved = place.carried(dx, dy, Self::window_size(window), this.panel_size());
                if moved != this.place {
                    this.place = moved;
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.carried = None))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.carried = None))
            .child(sized)
            .child(self.head(cx))
            .child(body);
        named(card, || "call-panel".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chart_is_always_as_wide_as_it_is_and_the_newest_level_is_last() {
        assert_eq!(bars(&[]).len(), BARS);
        let levels: Vec<f32> = (0..100).map(|n| (n % 2) as f32).collect();
        let chart = bars(&levels);
        assert_eq!(chart.len(), BARS);
        assert_eq!(*chart.last().unwrap(), bar_height(levels[99]));
        assert!(bars(&[5.0, -3.0]).iter().all(|height| *height >= BAR_LEAST && *height <= BAR_MOST), "a level that is out of range is held to the chart");
    }

    #[test]
    fn every_notice_and_every_pause_of_a_call_has_words_to_show() {
        let agent = "Codex";
        let notices = [
            Notice::AccessAsked,
            Notice::AccessGiven,
            Notice::HeardNothing,
            Notice::TooShort,
            Notice::DidNotFinish,
            Notice::Silence,
            Notice::Failed(String::new()),
            Notice::Failed("no input".into()),
            Notice::NotSent(Refusal::AskWaits),
            Notice::Uncertain,
            Notice::Echo,
            Notice::NothingToSay,
            Notice::CutShort,
            Notice::NoVoice(NoVoice::Unavailable),
            Notice::NoReply(How::Stopped),
            Notice::MicTaken,
            Notice::FocusLost,
            Notice::HandsFreeOff,
            Notice::Cannot(Refusal::Busy),
        ];
        for notice in &notices {
            assert!(!notice_words(notice, agent).trim().is_empty(), "{notice:?}");
        }
        for why in [Pause::Person, Pause::Inactive, Pause::Sleep, Pause::Target, Pause::Link, Pause::Permission, Pause::Uncertain, Pause::ReplyLost, Pause::Device] {
            assert!(!pause_words(why, agent).trim().is_empty(), "{why:?}");
        }
    }
}
