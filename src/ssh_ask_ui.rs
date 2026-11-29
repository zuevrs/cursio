//! The card that puts a question of ssh to the person (`ssh_ask`): what ssh asked, as it asked it, and the way to answer. A secret is typed in a
//! field that shows no letters, a yes or a no is two buttons, and a note is only read. The card is a sheet over the whole window, as the import
//! is: ssh waits for the answer whichever Computer is in front, and the Computer that ssh is reaching may not be the one that is.
//!
//! The answer leaves the card in an event and nowhere else; the card keeps no copy of it, and the view of a question that has been answered is
//! dropped by the window.

use crate::assets;
use crate::design;
use crate::field::{Field, FieldEvent};
use crate::probe::named;
use crate::ssh_ask::{Kind, Question};
use crate::theme::Theme;
use crate::widgets::{self, Kind as Weight};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    MouseButton, MouseDownEvent, ParentElement, Render, SharedString, Styled, Subscription, Window, div, px,
};
use crate::design::{Form, Shaped};

/// What the card asks of the window.
pub enum AskEvent {
    /// The person answered: the words that ssh is to be given.
    Answered { id: u64, text: String },
    /// The person said no to the question: ssh is told that there is no answer.
    Refused(u64),
    /// The card is put away and the question stays open: the heading of the Computer says that it waits, and its menu brings the card back.
    PutAway(u64),
}

impl EventEmitter<AskEvent> for AskView {}

const WIDTH: f32 = 440.0;

pub struct AskView {
    focus: FocusHandle,
    theme: Theme,
    mono: SharedString,
    question: Question,
    /// What a secret is typed in; it is drawn for a question of that kind only.
    typed: Entity<Field>,
    _typing: Subscription,
}

impl AskView {
    pub fn new(question: Question, theme: Theme, mono: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let typed = cx.new(|cx| Field::secret(tr!("Your answer"), theme, 13.0, window, cx));
        let typing = cx.subscribe(&typed, |_, _, _: &FieldEvent, cx| cx.notify());
        let view = AskView { focus: cx.focus_handle(), theme, mono, question, typed, _typing: typing };
        view.take_keyboard(window, cx);
        view
    }

    pub fn question(&self) -> &Question {
        &self.question
    }

    /// The keyboard goes to the field of a secret, and to the card for the other kinds, where Escape is heard.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        if self.question.kind == Kind::Secret {
            let focus = self.typed.read(cx).focus.clone();
            window.focus(&focus, cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    pub fn set_look(&mut self, theme: Theme, mono: SharedString, cx: &mut Context<Self>) {
        if self.theme != theme || self.mono != mono {
            self.theme = theme;
            self.mono = mono;
            self.typed.update(cx, |typed, cx| typed.set_theme(theme, cx));
            cx.notify();
        }
    }

    /// Types into the field of a secret, as the input method would (for a script and for the tests).
    pub fn type_text(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.typed.update(cx, |typed, cx| typed.type_text(text, window, cx));
    }

    /// The typed words go to ssh. A question that is not a secret is answered by its buttons.
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        if self.question.kind != Kind::Secret {
            return;
        }
        let text = self.typed.read(cx).text().to_string();
        cx.emit(AskEvent::Answered { id: self.question.id, text });
    }

    /// The card is put away and the question stays open: what Escape and the close button do, and the key that closes a pane.
    pub fn put_away(&mut self, cx: &mut Context<Self>) {
        cx.emit(AskEvent::PutAway(self.question.id));
    }

    /// The person says no to being asked: ssh is told that there is no answer, and the attempt is not asked any more.
    pub fn refuse(&mut self, cx: &mut Context<Self>) {
        cx.emit(AskEvent::Refused(self.question.id));
    }

    /// The two buttons of a yes or a no, which a question that only a Unix asks has (`Kind::Confirm`).
    #[cfg(unix)]
    pub fn say(&mut self, yes: bool, cx: &mut Context<Self>) {
        let text = if yes { crate::ssh_ask::YES } else { crate::ssh_ask::NO };
        cx.emit(AskEvent::Answered { id: self.question.id, text: text.to_string() });
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.emit(AskEvent::PutAway(self.question.id));
                cx.stop_propagation();
            }
            "enter" => {
                self.submit(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Focusable for AskView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for AskView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (id, kind) = (self.question.id, self.question.kind);
        let lead = match kind {
            Kind::Note => tr!("ssh shows this while it goes on"),
            _ => tr!("ssh needs an answer to go on"),
        };
        let heading = div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(widgets::dot(if kind == Kind::Note { theme.working() } else { theme.waiting }, 9.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(15.0))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(tr_f!("Connecting to {}", self.question.machine))),
            )
            .child(named(
                widgets::round_button("ssh-ask-x", assets::CLOSE, theme, 28.0)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(AskEvent::PutAway(id)))),
                || "ssh-ask-x".to_string(),
            ));
        let asked = named(
            div()
                .max_h(px(240.0))
                .overflow_hidden()
                .p(px(10.0))
                .shaped(Form::Chip)
                .bg(theme.chip)
                .font_family(self.mono.clone())
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .child(SharedString::from(self.question.text.clone())),
            || "ssh-ask-text".to_string(),
        );
        let focus = self.typed.read(cx).focus.clone();
        let state = if focus.is_focused(window) { crate::controls::FieldState::Focused } else { crate::controls::FieldState::Rest };
        let well = named(
            crate::controls::field_well(&theme, state)
                .id("ssh-ask-field")
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(div().flex_1().min_w_0().child(self.typed.clone())),
            || "ssh-ask-field".to_string(),
        );
        let buttons = div().flex().justify_end().gap(px(8.0));
        let buttons = match kind {
            Kind::Secret => buttons
                .child(named(
                    widgets::button("ssh-ask-refuse", tr!("Cancel"), Weight::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.refuse(cx))),
                    || "ssh-ask-refuse".to_string(),
                ))
                .child(named(
                    widgets::button("ssh-ask-answer", tr!("Answer"), Weight::Primary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.submit(cx))),
                    || "ssh-ask-answer".to_string(),
                )),
            #[cfg(unix)]
            Kind::Confirm => buttons
                .child(named(
                    widgets::button("ssh-ask-no", tr!("No"), Weight::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(false, cx))),
                    || "ssh-ask-no".to_string(),
                ))
                .child(named(
                    widgets::button("ssh-ask-yes", tr!("Yes"), Weight::Primary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(true, cx))),
                    || "ssh-ask-yes".to_string(),
                )),
            Kind::Note => buttons.child(named(
                widgets::button("ssh-ask-close", tr!("Close"), Weight::Secondary, theme)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(AskEvent::PutAway(id)))),
                || "ssh-ask-close".to_string(),
            )),
        };
        let card = widgets::card_of(theme, design::CARD)
            .w(px(WIDTH))
            .max_w(gpui_kit::relative(0.94))
            .p(px(design::LG))
            .gap(px(12.0))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.take_keyboard(window, cx);
                cx.stop_propagation();
            }))
            .child(heading)
            .child(div().text_size(px(12.5)).text_color(theme.text_dim).child(lead))
            .child(asked)
            .when(kind == Kind::Secret, |card| card.child(well))
            .child(buttons);
        div()
            .id("ssh-ask")
            .focus_trap("ssh-ask-trap", &self.focus)
            .key_context("SshAsk")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .px(px(24.0))
            .bg(theme.scrim)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(card)
    }
}
