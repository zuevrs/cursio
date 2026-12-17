//! The card that puts a question of ssh to the person (`ssh_ask`): what ssh asked, as it asked it, and the way to answer. A secret is typed in a
//! field that shows no letters, a yes or a no is two buttons, and a note is only read. A yes or a no that is ssh's first meeting with a host (`HostKey`) is a card of its own: the
//! fingerprint is what the person looks at, and Trust and connect, Copy fingerprint and Cancel are the ways on. The card is a sheet over the whole window, as the import
//! is: ssh waits for the answer whichever Computer is in front, and the Computer that ssh is reaching may not be the one that is.
//!
//! The answer leaves the card in an event and nowhere else; the card keeps no copy of it, and the view of a question that has been answered is
//! dropped by the window.

use crate::assets;
use crate::controls::card_keys::{self, Keyboard, Moment, card_takes};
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
    MouseButton, MouseDownEvent, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use crate::design::{Form, Shaped};
use std::cell::Cell;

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

/// What the card says of Escape and the close button, which put it away and do not answer: ssh goes on waiting, for as long as one attempt may take. None for a note, whose one button says so.
pub fn away_words(kind: Kind) -> Option<String> {
    (kind != Kind::Note).then(|| tr_f!("Esc puts this away. ssh waits up to {span} for an answer", span = crate::elapsed::span(crate::ssh_ask::ANSWERS_WITHIN.as_secs())))
}

/// The quiet line under the buttons that says what Escape does.
fn away_line(theme: Theme, words: String) -> impl IntoElement {
    named(div().flex().justify_end().text_size(px(11.0)).text_color(theme.text_faint).child(SharedString::from(words)), || "ssh-ask-away".to_string())
}

/// What ssh says of a host whose key it has not met: the name it knows the host by, the kind of the key and its fingerprint, each as ssh wrote it. The card puts the fingerprint
/// where the person looks for it and offers to copy it, to be compared with the one that the owner of the Computer gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostKey {
    /// The host as ssh names it, with its address when it has one: `devbox (10.0.0.4)`.
    pub host: String,
    /// The kind of the key: `ED25519`, `ECDSA`, `RSA`.
    pub kind: String,
    /// The fingerprint: `SHA256:` and its letters, or the hex pairs that an older ssh writes.
    pub fingerprint: String,
}

impl HostKey {
    /// The key that the words of a question are about: none when they are not ssh's first meeting with a host (a passphrase, the use of a key, a prompt that is cut short), and then the card
    /// shows what ssh said as it said it, like any other yes or no. A name with a control character in it, or a fingerprint with a blank in it, is not taken for one: nothing that is put
    /// where a person decides to trust is more than what ssh wrote on one line.
    pub fn of(text: &str) -> Option<HostKey> {
        let host = text.lines().find_map(|line| {
            let (_, rest) = line.split_once("The authenticity of host '")?;
            let (host, _) = rest.rsplit_once("' can't be established")?;
            Some(host.trim().to_string())
        })?;
        let (kind, fingerprint) = text.lines().find_map(|line| {
            let (kind, rest) = line.trim().split_once(" key fingerprint is ")?;
            Some((kind.trim().to_string(), rest.split_whitespace().next()?.trim_end_matches('.').to_string()))
        })?;
        let plain = |word: &str| !word.is_empty() && word.chars().all(|letter| letter.is_ascii_graphic());
        (!host.is_empty() && !host.chars().any(char::is_control) && plain(&kind) && plain(&fingerprint)).then_some(HostKey { host, kind, fingerprint })
    }
}

pub struct AskView {
    focus: FocusHandle,
    theme: Theme,
    mono: SharedString,
    question: Question,
    /// What a secret is typed in; it is drawn for a question of that kind only.
    typed: Entity<Field>,
    _typing: Subscription,
    /// Whether the keyboard was used in the card since it came up: a key typed in it, a click, Tab. A Return answers only then, so that the Return of a person who was
    /// writing as the card came up is not the answer (`card_keys`).
    used: Cell<bool>,
    /// Hears Tab before the key bindings do, and gives the card the keyboard when a field that holds words kept it as the card came up.
    _tab: Subscription,
    /// The key that the question asks to trust, when it is ssh's first meeting with a host: the card is the one of a key then.
    key: Option<HostKey>,
    /// The fingerprint was copied: its button says so.
    copied: bool,
}

impl AskView {
    pub fn new(question: Question, theme: Theme, mono: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Before anything takes the keyboard: a person who is writing keeps it (`card_keys`).
        let keyboard = card_keys::keyboard_now(window, cx);
        let typed = cx.new(|cx| Field::secret(tr!("Your answer"), theme, 13.0, window, cx));
        // What is typed in the card is the keyboard used there.
        let typing = cx.subscribe(&typed, |this, _, _: &FieldEvent, cx| {
            this.used.set(true);
            cx.notify();
        });
        let (mine, this) = (window.window_handle(), cx.weak_entity());
        let tab = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if key.key != "tab" || key.modifiers.modified() || window.window_handle() != mine {
                return;
            }
            if this.update(cx, |card, cx| card.tab_taken(window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let key = if question.kind == Kind::Confirm { HostKey::of(&question.text) } else { None };
        let view = AskView {
            focus: cx.focus_handle(),
            theme,
            mono,
            question,
            typed,
            _typing: typing,
            used: Cell::new(false),
            _tab: tab,
            key,
            copied: false,
        };
        if card_takes(keyboard, Moment::Arrives { modal: true }) {
            view.grab_keyboard(window, cx);
        }
        view
    }

    pub fn question(&self) -> &Question {
        &self.question
    }

    /// The keyboard goes to the card on purpose (a click in it, Tab, the menu that brings it back): it is used from then on, and a Return answers.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        self.used.set(true);
        self.grab_keyboard(window, cx);
    }

    /// The keyboard goes to the field of a secret, and to the card for the other kinds, where Escape is heard.
    fn grab_keyboard(&self, window: &mut Window, cx: &mut App) {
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

    /// The two buttons of a yes or a no (`Kind::Confirm`).
    pub fn say(&mut self, yes: bool, cx: &mut Context<Self>) {
        let text = if yes { crate::ssh_ask::YES } else { crate::ssh_ask::NO };
        cx.emit(AskEvent::Answered { id: self.question.id, text: text.to_string() });
    }

    /// The fingerprint of the key that ssh asks to trust goes to the clipboard, to be compared with the one that the owner of the Computer gives. False for a question that is of no key.
    pub fn copy_fingerprint(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(key) = &self.key else { return false };
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(key.fingerprint.clone()));
        self.copied = true;
        cx.notify();
        true
    }

    /// The key that the card asks to trust, none for any other question: for a test.
    #[cfg(all(test, unix))]
    pub fn host_key(&self) -> Option<&HostKey> {
        self.key.as_ref()
    }

    /// Whether the keyboard is in the card.
    fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx) || self.typed.read(cx).focus.contains_focused(window, cx)
    }

    /// Tab with the keyboard outside the card: the card is the one that is up over the window, so the key is its own and the keyboard comes into it. True when the key is used up.
    fn tab_taken(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.has_keyboard(window, cx) {
            return false;
        }
        self.take_keyboard(window, cx);
        cx.notify();
        true
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.emit(AskEvent::PutAway(self.question.id));
                cx.stop_propagation();
            }
            "enter" => {
                // The answer is what the person typed and sent: a Return before the card was used, or one that is held down, is not that.
                if card_takes(Keyboard::Card { used: self.used.get() }, Moment::Return { held: event.is_held }) {
                    self.submit(cx);
                }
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

impl AskView {
    /// The line at the top of a card: what is being reached, and the way to put the card away.
    fn heading(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (theme, id, kind) = (self.theme, self.question.id, self.question.kind);
        div()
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
            ))
    }

    /// The sheet over the whole window that a card stands in the middle of: it takes the keyboard and the clicks, so that nothing under it hears them.
    fn sheet(&self, card: impl IntoElement, cx: &mut Context<Self>) -> impl IntoElement {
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
            .bg(self.theme.scrim)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(card)
    }

    /// The card of ssh's first meeting with a host (`HostKey`): what the person is asked to trust, the fingerprint where it is read and compared, and the three ways on. The two buttons
    /// that answer are the plain yes and no with other words, so what ssh is given and what a script clicks (`ssh-ask-yes`, `ssh-ask-no`) are what they are for any yes or no.
    fn host_key_card(&self, key: &HostKey, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let fingerprint = named(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(10.0))
                .shaped(Form::Chip)
                .bg(theme.chip)
                .font_family(self.mono.clone())
                .text_size(px(12.0))
                .text_color(theme.text_dim)
                .child(SharedString::from(key.host.clone()))
                .child(SharedString::from(key.kind.clone()))
                .child(div().text_color(theme.text).child(SharedString::from(key.fingerprint.clone()))),
            || "ssh-ask-fingerprint".to_string(),
        );
        // Three buttons are wider than a narrow card, or than the card in a language of longer words: the row goes on under itself and none is cut off at the card's edge.
        let buttons = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.0))
            .child(named(
                widgets::button_of("ssh-ask-copy", &[tr!("Copy fingerprint"), tr!("Copied")], usize::from(self.copied), Weight::Secondary, theme).on_click(
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.copy_fingerprint(cx);
                    }),
                ),
                || "ssh-ask-copy".to_string(),
            ))
            .child(named(
                widgets::button("ssh-ask-no", tr!("Cancel"), Weight::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(false, cx))),
                || "ssh-ask-no".to_string(),
            ))
            .child(named(
                widgets::button("ssh-ask-yes", tr!("Trust and connect"), Weight::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.say(true, cx))),
                || "ssh-ask-yes".to_string(),
            ));
        let card = widgets::card_of(theme, design::CARD)
            .w(px(WIDTH))
            .max_w(gpui_kit::relative(0.94))
            .max_h(gpui_kit::relative(0.94))
            .p(px(design::LG))
            .gap(px(12.0))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.take_keyboard(window, cx);
                cx.stop_propagation();
            }))
            .child(self.heading(cx))
            .child(
                div()
                    .id("ssh-ask-key-advice")
                    // Where the card does not fit its window (words of a long language at a large interface scale, in the least window) the advice is what gives way, and it scrolls: the
                    // fingerprint, the ways on and what Escape does stay in view.
                    .min_h_0()
                    .overflow_y_scroll()
                    .text_size(px(12.5))
                    .text_color(theme.text_dim)
                    .child(tr!("ssh has not met this computer before. Trust it only if this is the fingerprint you expect.")),
            )
            .child(fingerprint)
            .child(buttons)
            .children(away_words(Kind::Confirm).map(|words| away_line(theme, words)));
        self.sheet(card, cx)
    }
}

impl Render for AskView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(key) = self.key.clone() {
            return self.host_key_card(&key, cx).into_any_element();
        }
        let theme = self.theme;
        let kind = self.question.kind;
        let lead = match kind {
            Kind::Note => tr!("ssh shows this while it goes on"),
            _ => tr!("ssh needs an answer to go on"),
        };
        let id = self.question.id;
        // What ssh said is read whole: a long notice scrolls in its box, as the text of any question here may be up to `MOST_TEXT` letters.
        let asked = named(
            div()
                .id("ssh-ask-text-box")
                .max_h(px(240.0))
                // The card is no taller than the window (`max_h` of the card): what ssh said is the part that gives way, and it scrolls.
                .min_h_0()
                .overflow_y_scroll()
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
                // A card cut to the height of its window gives way in the text above, not in the field: the well keeps its height.
                .flex_none()
                .id("ssh-ask-field")
                .cursor_text()
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.used.set(true);
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                }))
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
            .max_h(gpui_kit::relative(0.94))
            .p(px(design::LG))
            .gap(px(12.0))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.take_keyboard(window, cx);
                cx.stop_propagation();
            }))
            .child(self.heading(cx))
            .child(div().text_size(px(12.5)).text_color(theme.text_dim).child(lead))
            .child(asked)
            .when(kind == Kind::Secret, |card| card.child(well))
            .child(buttons)
            .children(away_words(kind).map(|words| away_line(theme, words)));
        self.sheet(card, cx).into_any_element()
    }
}

#[cfg(test)]
mod host_key_tests;
#[cfg(test)]
mod away_tests;
#[cfg(all(test, unix, feature = "offscreen"))]
mod keys_tests;
#[cfg(all(test, unix, feature = "offscreen"))]
mod fit_tests;
