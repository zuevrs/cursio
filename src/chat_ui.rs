//! The conversation with an agent that speaks ACP, shown as one: what the user
//! said and what the agent said, set as messages; what it did as cards that
//! open to show what came of it; what it asks as buttons. Not a screen of
//! text that a terminal draws, though that screen is there in the pane all
//! the same, and is one click away (the pane's header has both).
//!
//! What is shown is `chat::ChatLog`, which the terminal of the pane builds
//! from what `cursio acp` says of its conversation. What the user does here
//! (a message, an answer, a stop) is said back to it, and it does it as it
//! does what is typed.
//!
//! The pieces are the library's: the list of messages (`MessageScroller`,
//! which keeps to the end of it while that is where the reader is, and has a
//! scrollbar and a way back to the end), the message and its bubble, the
//! Markdown (`TextView`), the buttons, the field to write in (`Textarea`).

use crate::acp::{Detail, Step, StepStatus};
use crate::assets;
use crate::chat::{self, Ask, AskKind, How, Item, Tool, ToolState};
use crate::probe::named;
use crate::terminal::Terminal;
use crate::theme::Theme;
use crate::widgets::{self, round_button};
use crate::workspace::glyph;
use gpui_kit::component::bubble::{Bubble, BubbleVariant};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::message::{Message, MessageAlignment, MessageContent};
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::shimmer::ShimmerText;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, StyleRefinement,
    Subscription, WeakEntity, Window, div, px, relative,
};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

/// How big what is said is.
const TEXT: f32 = 13.5;
/// How big what the agent did is, in the cards.
const SMALL: f32 = 12.0;
/// The most lines of what a step printed that are shown.
const MOST_DETAIL: usize = 40;

/// What the conversation asks of the window.
pub enum ChatEvent {
    /// The keyboard came to the field.
    Focused,
}

impl EventEmitter<ChatEvent> for ChatView {}

pub struct ChatView {
    terminal: Entity<Terminal>,
    theme: Theme,
    /// The font that code and what a step printed are set in.
    mono: SharedString,
    composer: Entity<TextareaState>,
    /// Where the keyboard is when it is in the field to write in.
    pub focus: FocusHandle,
    list: Entity<MessageScrollerState>,
    /// What each row was like when it was last measured: a row that is
    /// different is measured again.
    sigs: Vec<u64>,
    /// How much of the conversation was told when it was last looked at.
    told: u64,
    /// The steps whose details are shown against what is usual for them, and the thoughts that are open.
    flipped: HashSet<String>,
    /// Whether there is nothing written yet.
    empty: bool,
    /// Who the field speaks to, as it says to someone who has written nothing.
    who: String,
    _subscriptions: Vec<Subscription>,
}

impl ChatView {
    pub fn new(terminal: Entity<Terminal>, theme: Theme, mono: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder("Message\u{2026}")
        });
        let focus = gpui_kit::Focusable::focus_handle(&composer, cx);
        let count = terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let list = cx.new(|cx| MessageScrollerState::new(count, cx));
        let sigs = terminal.read(cx).chat().map(|log| log.items.iter().map(signature).collect()).unwrap_or_default();
        let told = terminal.read(cx).chat().map_or(0, |log| log.told);
        let subscriptions = vec![
            cx.subscribe_in(&composer, window, |this, _, event: &InputEvent, window, cx| match event {
                // Return sends; Shift and Return begin another line.
                InputEvent::PressEnter { shift: false, .. } => this.send(window, cx),
                InputEvent::Change => {
                    let empty = this.composer.read(cx).value().trim().is_empty();
                    if empty != this.empty {
                        this.empty = empty;
                        cx.notify();
                    }
                }
                InputEvent::Focus => cx.emit(ChatEvent::Focused),
                _ => {}
            }),
            // What the program tells, and what the pane does, change what is shown.
            cx.observe_in(&terminal, window, |this, _, window, cx| {
                this.sync(cx);
                this.address(window, cx);
                cx.notify();
            }),
        ];
        // The seconds that it has been at work are counted on the screen.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    if this.terminal.read(cx).chat().is_some_and(|log| log.working.is_some()) {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut view = ChatView {
            terminal,
            theme,
            mono,
            composer,
            focus,
            list,
            sigs,
            told,
            flipped: HashSet::new(),
            empty: true,
            who: String::new(),
            _subscriptions: subscriptions,
        };
        view.address(window, cx);
        view
    }

    /// What the empty field says: whom it is that is written to.
    fn address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        if who == self.who {
            return;
        }
        let placeholder = if who.is_empty() { "Message\u{2026}".to_string() } else { format!("Message {who}\u{2026}") };
        self.composer.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
        self.who = who;
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// Types, as the input method would.
    pub fn type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        let text = text.to_string();
        self.composer.update(cx, |input, cx| input.replace(text, window, cx));
        cx.notify();
    }

    /// What is written, for a test to read.
    pub fn draft(&self, cx: &App) -> String {
        self.composer.read(cx).value().to_string()
    }

    /// What the list is told when the conversation changes: rows that came, and rows that are not as they
    /// were.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(log) = self.terminal.read(cx).chat() else {
            return;
        };
        if log.told == self.told {
            return;
        }
        let told = log.told;
        let sigs: Vec<u64> = log.items.iter().map(signature).collect();
        let before = std::mem::replace(&mut self.sigs, sigs.clone());
        self.told = told;
        if sigs.len() < before.len() {
            // It began again: all of it is to be told as new, and what was opened is shut.
            self.flipped.clear();
            self.list.update(cx, |list, cx| list.reset(sigs.len(), cx));
            return;
        }
        let changed: Vec<usize> = (0..before.len()).filter(|&at| before[at] != sigs[at]).collect();
        if sigs.len() > before.len() {
            let added = sigs.len() - before.len();
            self.list.update(cx, |list, cx| {
                list.append(added, cx);
            });
        }
        for at in changed {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(at..at + 1, cx);
            });
        }
    }

    /// Sends what is written.
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.read(cx).value().trim().to_string();
        if text.is_empty() || !self.terminal.read(cx).chat().is_some_and(|log| log.ready && !log.over) {
            return;
        }
        self.terminal.read(cx).send_chat(&chat::Input::Say { text });
        self.composer.update(cx, |input, cx| input.set_value("", window, cx));
        // What was said is at the end of it.
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        self.empty = true;
        cx.notify();
    }

    fn answer(&mut self, ask: u64, choice: Option<usize>, cx: &mut Context<Self>) {
        self.terminal.read(cx).send_chat(&chat::Input::Answer { ask, choice });
    }

    /// Asks the agent to stop what it is doing, if it is doing something or waits to be answered.
    fn stop(&mut self, cx: &mut Context<Self>) {
        let busy = self.terminal.read(cx).chat().is_some_and(|log| log.working.is_some() || log.asked().is_some());
        if busy {
            self.terminal.read(cx).send_chat(&chat::Input::Cancel);
        }
    }

    /// Opens what a row has to show, or closes it.
    fn toggle(&mut self, key: &str, row: usize, cx: &mut Context<Self>) {
        if !self.flipped.remove(key) {
            self.flipped.insert(key.to_string());
        }
        self.list.update(cx, |list, cx| {
            list.remeasure_items(row..row + 1, cx);
        });
        cx.notify();
    }

    /// Whether what a row shows is shown: what is usual for it (`usual`), turned over if the user did.
    fn is_open(&self, key: &str, usual: bool) -> bool {
        usual != self.flipped.contains(key)
    }

    // ---- the line under the messages

    /// What is going on, in a line above the field: it is starting, it is at work, it waits to be answered, it
    /// is over.
    fn status(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let line = div()
            .flex_none()
            .h(px(28.0))
            .px(px(10.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .text_color(theme.text_dim);
        if log.over {
            return Some(
                line.child(widgets::dot(theme.text_faint, 6.0))
                    .child("The conversation has ended")
                    .into_any_element(),
            );
        }
        if !log.ready {
            return Some(
                line.child(widgets::breathing(widgets::dot(theme.accent, 6.0), "chat-start"))
                    .child(SharedString::from(format!("Starting {}\u{2026}", if log.who.is_empty() { "the agent" } else { &log.who })))
                    .into_any_element(),
            );
        }
        if let Some(ask) = log.asked() {
            return Some(
                line.child(widgets::dot(theme.warn, 6.0))
                    .child(div().text_color(theme.warn).font_weight(FontWeight::MEDIUM).child("Waiting for you"))
                    .child(div().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(ask.title.clone())))
                    .into_any_element(),
            );
        }
        let working = log.working.as_ref()?;
        let secs = working.for_how_long().as_secs();
        let doing = working.doing.clone();
        let label = if widgets::moves() {
            ShimmerText::new("Working").id("chat-working").font_weight(FontWeight::MEDIUM).into_any_element()
        } else {
            div().font_weight(FontWeight::MEDIUM).child("Working").into_any_element()
        };
        Some(
            line.child(widgets::breathing(widgets::dot(theme.accent, 6.0), "chat-working-dot"))
                .child(label)
                .when_some(doing, |this, doing| {
                    this.child(div().min_w_0().flex_1().truncate().text_color(theme.text_faint).child(SharedString::from(doing)))
                })
                .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(format!("{secs}s"))))
                .child(named(
                    round_button("chat-stop", assets::STOP, theme, 22.0)
                        .ml_auto()
                        .tooltip(widgets::tip("Stop", Some("Ask the agent to stop what it is doing"), Some("Ctrl-C".to_string()), theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop(cx))),
                    || "chat-stop".to_string(),
                ))
                .into_any_element(),
        )
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let terminal = self.terminal.clone();
        let mono = self.mono.clone();
        let (who, usable, nothing) = terminal
            .read(cx)
            .chat()
            .map(|log| (log.who.clone(), log.ready && !log.over, log.ready && !log.over && log.items.is_empty()))
            .unwrap_or_default();

        let rows = {
            let (terminal, view, mono) = (terminal.clone(), view.clone(), mono.clone());
            MessageScroller::new("chat-list", self.list.clone(), move |ix, window, cx| {
                let item = terminal.read(cx).chat().and_then(|log| log.items.get(ix)).cloned();
                match item {
                    Some(item) => row(&item, ix, theme, &mono, &view, window, cx),
                    None => div().into_any_element(),
                }
            })
            .with_row_style(StyleRefinement::default().pb(px(12.0)).px(px(2.0)))
            .with_list_style(StyleRefinement::default().pt(px(10.0)).pb(px(6.0)))
            .with_jump_button_label("Latest")
        };

        let sending = !self.empty && usable;
        let composer = div()
            .flex_none()
            .px(px(2.0))
            .pb(px(2.0))
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(px(6.0))
                    .pl(px(12.0))
                    .pr(px(6.0))
                    .py(px(6.0))
                    .rounded(px(12.0))
                    .bg(theme.chip)
                    .border_1()
                    .border_color(if self.focus.is_focused(window) { theme.card_focus_border } else { theme.card_border })
                    .child(
                        div().flex_1().min_w_0().py(px(2.0)).key_context("Composer").child(
                            Textarea::new(&self.composer)
                                .appearance(false)
                                .bordered(false)
                                .disabled(!usable)
                                .text_size(px(TEXT)),
                        ),
                    )
                    .child(named(
                        round_button("chat-send", assets::SEND, theme, 28.0)
                            .selected(sending)
                            .tooltip(widgets::tip(
                                "Send",
                                Some("Enter sends, Shift and Enter begin a new line"),
                                Some("\u{21a9}".to_string()),
                                theme,
                            ))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.send(window, cx))),
                        || "chat-send".to_string(),
                    )),
            );

        let status = self.status(cx);
        named(
            div()
                .size_full()
                .min_h_0()
                .flex()
                .flex_col()
                .key_context("Chat")
                // Ctrl-C stops the agent, as it does on the screen of the program; the field has no use for it.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    let keys = &event.keystroke;
                    if keys.key == "c" && keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt {
                        this.stop(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(div().flex_1().min_h_0().relative().child(rows).when(nothing, |this| this.child(greeting(&who, theme))))
                .children(status)
                .child(composer),
            || "chat".to_string(),
        )
    }
}

/// What the conversation shows before anything is said: who it is with, and how to begin.
fn greeting(who: &str, theme: Theme) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .px(px(24.0))
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child(SharedString::from(if who.is_empty() { "The agent is ready".to_string() } else { format!("{who} is ready") })),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(theme.text_faint)
                .child("Write below. Enter sends, Shift and Enter begin a new line."),
        )
        .into_any_element()
}

// ---- what a row is --------------------------------------------------------------------------

/// What tells a row apart from what it was: when it is different, it is measured again.
fn signature(item: &Item) -> u64 {
    let mut hasher = DefaultHasher::new();
    match item {
        Item::User { text, queued } => (0u8, text, queued).hash(&mut hasher),
        Item::Said(text) => (1u8, text).hash(&mut hasher),
        Item::Thought(text) => (2u8, text.len()).hash(&mut hasher),
        Item::Tool(tool) => (
            3u8,
            &tool.title,
            match tool.state {
                ToolState::Running => 0u8,
                ToolState::Done => 1,
                ToolState::Failed => 2,
                ToolState::Stopped => 3,
            },
            tool.details.len(),
        )
            .hash(&mut hasher),
        Item::Plan(steps) => {
            4u8.hash(&mut hasher);
            for step in steps {
                (&step.what, step.status as u8).hash(&mut hasher);
            }
        }
        Item::Ask(ask) => (5u8, ask.id, ask.answer.is_some(), ask.details.len(), ask.offers.len()).hash(&mut hasher),
        Item::Footer { how, words, secs } => (6u8, *how as u8, words, secs).hash(&mut hasher),
        Item::Note { text, bad } => (7u8, text, bad).hash(&mut hasher),
    }
    hasher.finish()
}

/// What is written of how a conversation ended is a mark and some words.
fn ended(how: How, theme: Theme) -> (&'static str, gpui_kit::Hsla) {
    match how {
        How::Fine => (assets::CHECK, theme.ok),
        How::Stopped => (assets::STOP, theme.warn),
        How::Failed => (assets::ALERT, theme.danger),
    }
}

/// One thing of the conversation, as a row of the list.
fn row(item: &Item, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, _window: &mut Window, cx: &mut App) -> AnyElement {
    match item {
        Item::User { text, queued } => user_row(text, *queued, ix, theme),
        Item::Said(text) => div()
            .w_full()
            .text_size(px(TEXT))
            .text_color(theme.text)
            .line_height(relative(1.55))
            .child(TextView::markdown(("said", ix), text.clone()))
            .into_any_element(),
        Item::Thought(text) => thought_row(text, ix, theme, view, cx),
        Item::Tool(tool) => tool_row(tool, ix, theme, mono, view, cx),
        Item::Plan(steps) => plan_row(steps, theme),
        Item::Ask(ask) => ask_row(ask, ix, theme, mono, view, cx),
        Item::Footer { how, words, secs } => {
            let (icon, color) = ended(*how, theme);
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(11.5))
                .text_color(if *how == How::Failed { theme.danger } else { theme.text_faint })
                .child(glyph(icon, 11.0, color))
                .child(SharedString::from(format!("{words} \u{b7} {}", seconds(*secs))))
                .into_any_element()
        }
        Item::Note { text, bad } => div()
            .w_full()
            .font_family(mono.clone())
            .text_size(px(11.5))
            .text_color(if *bad { theme.danger } else { theme.text_faint })
            .child(SharedString::from(text.clone()))
            .into_any_element(),
    }
}

fn seconds(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs} s"),
        60..=3599 => format!("{} min {} s", secs / 60, secs % 60),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

fn user_row(text: &str, queued: bool, ix: usize, theme: Theme) -> AnyElement {
    let bubble = Bubble::new()
        .alignment(MessageAlignment::End)
        .with_variant(BubbleVariant::Tinted)
        .child(div().text_size(px(TEXT)).text_color(theme.text).whitespace_normal().child(SharedString::from(text.to_string())));
    Message::new()
        .id(("user", ix))
        .alignment(MessageAlignment::End)
        .content(MessageContent::new().bubble(bubble))
        .when(queued, |message| {
            message.footer(
                gpui_kit::component::message::MessageFooter::new()
                    .content_inset(false)
                    .child("Waits until the agent is free"),
            )
        })
        .opacity(if queued { 0.7 } else { 1.0 })
        .into_any_element()
}

/// A line that stands for what an agent thought, which opens.
fn thought_row(text: &str, ix: usize, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let key = format!("thought-{ix}");
    let open = view.read_with(cx, |this, _| this.is_open(&key, false)).unwrap_or(false);
    let toggle = view.clone();
    let header = div()
        .id(("thought", ix))
        .flex()
        .items_center()
        .gap(px(5.0))
        .cursor_pointer()
        .text_size(px(12.0))
        .text_color(theme.text_faint)
        .hover(|style| style.text_color(theme.text_dim))
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 11.0, theme.text_faint))
        .child("Thinking")
        .on_click(move |_: &ClickEvent, _, cx| {
            let key = key.clone();
            toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
        });
    let header = named(header, move || format!("chat-thought-{ix}"));
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(header)
        .when(open, |this| {
            this.child(
                div()
                    .pl(px(16.0))
                    .text_size(px(12.5))
                    .text_color(theme.text_dim)
                    .line_height(relative(1.5))
                    .child(TextView::markdown(("thinking", ix), text.to_string())),
            )
        })
        .into_any_element()
}

/// What the agent did: a line with its mark, which opens to show what came of it.
fn tool_row(tool: &Tool, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    // By its place in the conversation: an agent may number its tools again in the next turn.
    let key = format!("tool-{ix}");
    // What changed a file is shown, as it is what is looked for; what was printed is not.
    let edits = tool.details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    let open = !tool.details.is_empty() && view.read_with(cx, |this, _| this.is_open(&key, edits)).unwrap_or(edits);
    let mark: AnyElement = match tool.state {
        ToolState::Running => widgets::breathing(widgets::dot(theme.accent, 7.0), ("tool-dot", ix)),
        ToolState::Done => glyph(assets::CHECK, 12.0, theme.ok).into_any_element(),
        ToolState::Failed => glyph(assets::CLOSE, 12.0, theme.danger).into_any_element(),
        ToolState::Stopped => glyph(assets::STOP, 10.0, theme.text_faint).into_any_element(),
    };
    let more = tool.details.len();
    let toggle = view.clone();
    let header = div()
        .id(("tool", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(6.0))
        .when(more > 0, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                }
            })
        })
        .child(div().w(px(14.0)).flex_none().flex().items_center().justify_center().child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.5))
                .text_color(match tool.state {
                    ToolState::Failed => theme.danger,
                    ToolState::Stopped => theme.text_dim,
                    _ => theme.text,
                })
                .child(SharedString::from(tool.title.clone())),
        )
        .when(tool.kind != "other" && !tool.kind.is_empty(), |this| {
            this.child(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(tool.kind.clone())))
        })
        .when(more > 0, |this| {
            this.child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, 11.0, theme.text_faint))
        });
    let header = named(header, move || format!("chat-tool-{ix}"));
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(widgets::RADIUS))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .child(header);
    if open {
        card = card.child(details(&tool.details, theme, mono));
    }
    card.into_any_element()
}

/// The lines of what a step printed or changed, as a code view shows them.
fn details(lines: &[Detail], theme: Theme, mono: &SharedString) -> Div {
    let shown = lines.iter().take(MOST_DETAIL);
    div()
        .w_full()
        .flex()
        .flex_col()
        .py(px(4.0))
        .border_t_1()
        .border_color(theme.card_border)
        .font_family(mono.clone())
        .text_size(px(SMALL))
        .children(shown.map(|line| {
            let (mark, text, color, fill) = match line {
                Detail::Output(text) => ("\u{2502}", text.clone(), theme.text_dim, None),
                Detail::File(path) => ("~", path.clone(), theme.accent, None),
                Detail::Added(text) => ("+", text.clone(), theme.ok, Some(theme.ok.opacity(0.10))),
                Detail::Removed(text) => ("-", text.clone(), theme.danger, Some(theme.danger.opacity(0.10))),
                Detail::More(count) => ("\u{2026}", format!("{count} more lines"), theme.text_faint, None),
            };
            div()
                .w_full()
                .flex()
                .gap(px(8.0))
                .px(px(10.0))
                .when_some(fill, |this, fill| this.bg(fill))
                .text_color(color)
                .child(div().w(px(10.0)).flex_none().child(mark))
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(text)))
        }))
        .when(lines.len() > MOST_DETAIL, |this| {
            this.child(
                div()
                    .px(px(28.0))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(format!("\u{2026} {} more lines", lines.len() - MOST_DETAIL))),
            )
        })
}

/// What it means to do, as a list that is ticked off.
fn plan_row(steps: &[Step], theme: Theme) -> AnyElement {
    let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(widgets::RADIUS))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.text_dim)
                .child("Plan")
                .child(div().text_color(theme.text_faint).child(SharedString::from(format!("{done}/{}", steps.len())))),
        )
        .children(steps.iter().map(|step| {
            let (mark, color): (AnyElement, _) = match step.status {
                StepStatus::Done => (glyph(assets::CHECK, 12.0, theme.ok).into_any_element(), theme.text_faint),
                StepStatus::Doing => (widgets::dot(theme.accent, 7.0).into_any_element(), theme.text),
                StepStatus::Pending => (
                    div().size(px(7.0)).rounded_full().border_1().border_color(theme.text_faint).into_any_element(),
                    theme.text_dim,
                ),
            };
            div()
                .flex()
                .items_start()
                .gap(px(8.0))
                .text_size(px(12.5))
                .text_color(color)
                .when(step.status == StepStatus::Doing, |this| this.font_weight(FontWeight::MEDIUM))
                .child(div().w(px(14.0)).h(px(18.0)).flex_none().flex().items_center().justify_center().child(mark))
                .child(div().flex_1().min_w_0().child(SharedString::from(step.what.clone())))
        }))
        .into_any_element()
}

/// What was asked and answered: a line with what the answer was, which opens to show what it was about.
fn answered_row(ask: &Ask, answer: &chat::Answer, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    // Its buttons are gone: a script is not to find them where they were.
    crate::probe::forget_named(&format!("chat-ask-{}-", ask.id));
    let (icon, color) = match (answer.ok, &answer.label) {
        (true, _) => (assets::CHECK, theme.ok),
        (false, Some(_)) => (assets::CLOSE, theme.danger),
        (false, None) => (assets::CLOSE, theme.text_faint),
    };
    let said = answer.label.clone().unwrap_or_else(|| "Left unanswered".to_string());
    // What a change was is what is looked for, as it is with the tools: it stays open.
    let key = format!("ask-{}", ask.id);
    let edits = ask.details.iter().any(|detail| matches!(detail, Detail::Added(_) | Detail::Removed(_)));
    let more = !ask.details.is_empty();
    let open = more && view.read_with(cx, |this, _| this.is_open(&key, edits)).unwrap_or(edits);
    let toggle = view.clone();
    let header = div()
        .id(("answered", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(6.0))
        .text_size(px(12.5))
        .text_color(theme.text_dim)
        .when(more, |this| {
            this.cursor_pointer().hover(|style| style.bg(theme.pill_hover)).on_click({
                let key = key.clone();
                move |_: &ClickEvent, _, cx| {
                    let key = key.clone();
                    toggle.update(cx, |this, cx| this.toggle(&key, ix, cx)).ok();
                }
            })
        })
        .child(div().w(px(14.0)).flex_none().flex().items_center().justify_center().child(glyph(icon, 12.0, color)))
        .map(|header| {
            // What is asked to be let is the tool, which the card above it is of: the answer is the news.
            if ask.what == AskKind::Permission {
                header
                    .child(div().flex_none().child(SharedString::from(said)))
                    .child(div().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(ask.title.clone())))
            } else {
                header
                    .child(div().min_w_0().truncate().child(SharedString::from(ask.title.clone())))
                    .child(div().flex_none().ml_auto().text_color(theme.text_faint).child(SharedString::from(said)))
            }
        })
        .when(more, |this| {
            this.child(div().flex_none().ml_auto().child(glyph(
                if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT },
                11.0,
                theme.text_faint,
            )))
        });
    let header = named(header, move || format!("chat-answered-{ix}"));
    let mut card = div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(widgets::RADIUS))
        .bg(theme.chip)
        .border_1()
        .border_color(theme.card_border)
        .child(header);
    if open {
        card = card.child(details(&ask.details, theme, mono));
    }
    card.into_any_element()
}

/// What the agent asks: what it wants to do, and the buttons to answer with. Once it is answered it is a line.
fn ask_row(ask: &Ask, ix: usize, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (kind, tone) = match ask.what {
        AskKind::Permission => ("Permission", theme.warn),
        AskKind::Question => ("Question", theme.accent),
        AskKind::Plan => ("Plan", theme.accent),
    };
    if let Some(answer) = &ask.answer {
        return answered_row(ask, answer, ix, theme, mono, view, cx);
    }
    let buttons = ask.offers.iter().enumerate().map(|(at, offer)| {
        let id = ask.id;
        let lowered = offer.to_lowercase();
        let rejects = ["reject", "deny", "no", "don't", "do not", "cancel", "skip"].iter().any(|word| lowered == *word || lowered.starts_with(&format!("{word} ")));
        let answer = view.clone();
        let button = Button::new(("ask", id as usize * 64 + at))
            .label(SharedString::from(offer.clone()))
            .with_size(Size::Small)
            .h(px(28.0))
            .px(px(12.0))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .tab_stop(false)
            .map(|button| {
                if rejects {
                    button.ghost()
                } else if at == 0 && ask.what != AskKind::Question {
                    button.primary()
                } else {
                    button.outline()
                }
            })
            .on_click(move |_: &ClickEvent, _, cx| {
                answer.update(cx, |this, cx| this.answer(id, Some(at), cx)).ok();
            });
        named(button, move || format!("chat-ask-{id}-{at}"))
    });
    div()
        .id(("ask", ix))
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(widgets::RADIUS))
        .bg(tone.opacity(0.07))
        .border_1()
        .border_color(tone.opacity(0.35))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().flex_none().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(tone).child(kind))
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text)
                        .child(SharedString::from(ask.title.clone())),
                ),
        )
        .when(!ask.details.is_empty(), |this| {
            this.child(
                div()
                    .rounded(px(widgets::RADIUS - 2.0))
                    .bg(theme.card_border)
                    .child(details(&ask.details, theme, mono).border_t_0()),
            )
        })
        .child(div().flex().flex_wrap().gap(px(6.0)).children(buttons))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_that_is_different_is_not_the_same_row() {
        let said = Item::Said("one".to_string());
        assert_eq!(signature(&said), signature(&Item::Said("one".to_string())));
        assert_ne!(signature(&said), signature(&Item::Said("one two".to_string())));
        let tool = |state, details: Vec<Detail>| Item::Tool(Tool { id: "t".into(), title: "Read".into(), kind: "read".into(), state, details });
        assert_ne!(signature(&tool(ToolState::Running, vec![])), signature(&tool(ToolState::Done, vec![])));
        assert_ne!(
            signature(&tool(ToolState::Done, vec![])),
            signature(&tool(ToolState::Done, vec![Detail::Output("x".into())]))
        );
        // The same words of another kind are not the same.
        assert_ne!(signature(&Item::Said("x".into())), signature(&Item::Thought("x".into())));
    }

    #[test]
    fn how_long_it_took_is_said_in_the_units_that_fit() {
        assert_eq!(seconds(0), "0 s");
        assert_eq!(seconds(59), "59 s");
        assert_eq!(seconds(61), "1 min 1 s");
        assert_eq!(seconds(3600), "1 h 0 min");
        assert_eq!(seconds(3 * 3600 + 25 * 60 + 9), "3 h 25 min");
    }

    #[test]
    fn what_is_asked_of_probes_is_named_by_what_it_is() {
        // The names that scripted runs click by are made of the ask and the offer.
        assert_eq!(format!("chat-ask-{}-{}", 3, 1), "chat-ask-3-1");
        assert_eq!(crate::probe::slug("Allow once", || "x".to_string()), "allow-once");
    }
}
