//! The sheet of the remark key (`remarks.rs`): one field in a card over the window, with the word "Remark" in it while it is empty. Return hands the words
//! to the window, which keeps them with the state of the window as it was when the key was pressed; Escape leaves with nothing kept. The sheet has no button, no
//! setting and no second key: it is a place to write a line.
//!
//! After Return the sheet is not a sheet any more: the keyboard has gone back to where it was (the window does that when it hears the words), and what stays for a
//! moment is a line at the foot that says what the keep came to ("Kept as 007") and takes neither a click nor a key. The window drops the view when the moment is up.

use crate::controls::{self, FieldState};
use crate::design::{self, Form, Shaped as _};
use crate::field::{Field, FieldEvent};
use crate::probe::named;
use crate::scale::px;
use crate::theme::Theme;
use crate::widgets;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement, Render,
    SharedString, Styled, Subscription, Window, div,
};

/// The binding of the chord that opens the sheet: one in a window that is a trial, and none in any other (`remarks::chord`).
pub(crate) fn bindings(cx: &App) -> Vec<gpui_kit::KeyBinding> {
    bindings_for(crate::remarks::is_trial(), cx)
}

/// `bindings` for a window that is a trial or not, which a test says.
pub(crate) fn bindings_for(trial: bool, cx: &App) -> Vec<gpui_kit::KeyBinding> {
    crate::remarks::chord(trial)
        .and_then(|chord| crate::keymap::bindings::bind(chord, Box::new(crate::actions::OpenRemark), "", cx))
        .into_iter()
        .collect()
}

/// What the sheet asks of the window.
pub enum RemarkEvent {
    /// Return: the words that were written, which may be none.
    Write(String),
    /// Escape, or the key that closes a pane: nothing is kept.
    Leave,
}

impl EventEmitter<RemarkEvent> for RemarkView {}

/// How wide the card is.
const WIDTH: f32 = 520.0;

/// How far under the top of the window the card stands: where the eye is when a key was pressed over a Thread.
const TOP: f32 = 96.0;

/// Where the view is in its short life.
enum Stage {
    /// The card is up and the keyboard is in its field.
    Writing,
    /// Return was pressed and the window is keeping: nothing is drawn, and a second Return changes nothing.
    Keeping,
    /// What the keep came to, drawn at the foot for a moment: the words, and the same as a plain report for a script and a test.
    Said { words: SharedString, report: String, trouble: bool },
}

pub struct RemarkView {
    focus: FocusHandle,
    theme: Theme,
    field: Entity<Field>,
    stage: Stage,
    _typing: Subscription,
}

impl RemarkView {
    pub fn new(theme: Theme, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| Field::new(tr!("Remark"), theme, 13.0, window, cx));
        let typing = cx.subscribe(&field, |_, _, _: &FieldEvent, cx| cx.notify());
        let view = RemarkView { focus: cx.focus_handle(), theme, field, stage: Stage::Writing, _typing: typing };
        view.take_keyboard(window, cx);
        view
    }

    /// The keyboard goes to the field.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        let focus = self.field.read(cx).focus.clone();
        window.focus(&focus, cx);
    }

    pub fn set_look(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if self.theme != theme {
            self.theme = theme;
            self.field.update(cx, |field, cx| field.set_theme(theme, cx));
            cx.notify();
        }
    }

    /// Whether the card is up and takes what is typed: false once Return was pressed.
    pub fn is_writing(&self) -> bool {
        matches!(self.stage, Stage::Writing)
    }

    /// What is in the field now.
    pub fn text(&self, cx: &App) -> String {
        self.field.read(cx).text().to_string()
    }

    /// Types into the field, as the input method would (for a script and for the tests).
    pub fn type_text(&self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.type_text(text, window, cx));
    }

    /// Return: the words go to the window, once. The card is gone from this moment, whatever the window does with the words.
    pub fn write(&mut self, cx: &mut Context<Self>) {
        if !self.is_writing() {
            return;
        }
        let text = self.field.read(cx).text().to_string();
        self.stage = Stage::Keeping;
        cx.emit(RemarkEvent::Write(text));
        cx.notify();
    }

    /// Escape: nothing is kept.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        if self.is_writing() {
            cx.emit(RemarkEvent::Leave);
        }
    }

    /// What the keep came to, drawn at the foot until the window drops the view. `trouble` is for a keep that did not happen or lost a piece. `report` says the same in the
    /// words of a script, which do not change with the language or the wording of the line, and ends with a line end as the lines of `describe` do.
    pub fn say(&mut self, words: String, report: String, trouble: bool, cx: &mut Context<Self>) {
        self.stage = Stage::Said { words: words.into(), report, trouble };
        cx.notify();
    }

    /// What the line at the foot reports, for a test and a script.
    pub fn said(&self) -> Option<&str> {
        match &self.stage {
            Stage::Said { report, .. } => Some(report),
            _ => None,
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                self.leave(cx);
                cx.stop_propagation();
            }
            "enter" => {
                self.write(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let focus = self.field.read(cx).focus.clone();
        let state = if focus.is_focused(window) { FieldState::Focused } else { FieldState::Rest };
        let well = named(
            controls::field_well(&theme, state)
                .id("remark-field")
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, window, cx| {
                    window.focus(&focus, cx);
                    cx.stop_propagation();
                })
                .child(div().flex_1().min_w_0().child(self.field.clone())),
            || "remark-field".to_string(),
        );
        let card = widgets::card_of(theme, design::CARD)
            .w(px(WIDTH))
            .max_w(gpui_kit::relative(0.94))
            .p(px(design::MD))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _: &MouseDownEvent, window, cx| {
                this.take_keyboard(window, cx);
                cx.stop_propagation();
            }))
            .child(well);
        div()
            .id("remark")
            .focus_trap("remark-trap", &self.focus)
            .key_context("Remark")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(TOP))
            .px(px(24.0))
            .bg(theme.scrim)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
            .child(card)
            .into_any_element()
    }

    fn line(&self, words: &SharedString, trouble: bool) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = widgets::card_of(theme, design::CARD)
            .px(px(design::MD))
            .py(px(design::SM))
            .shaped(Form::Chip)
            .text_size(px(12.5))
            .text_color(if trouble { theme.danger } else { theme.text })
            .child(words.clone());
        // It takes no hit of the pointer: a click on the window under it is the window's.
        named(
            div().absolute().left_0().right_0().bottom(px(design::XL)).flex().justify_center().child(card),
            || "remark-said".to_string(),
        )
        .into_any_element()
    }
}

impl Focusable for RemarkView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for RemarkView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.stage {
            Stage::Writing => self.sheet(window, cx),
            Stage::Keeping => div().absolute().size_0().into_any_element(),
            Stage::Said { words, trouble, .. } => self.line(&words.clone(), *trouble),
        }
    }
}
