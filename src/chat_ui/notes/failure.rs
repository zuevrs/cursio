//! The row of the agent's own record of a failure (`Item::Failure`, AIR `sessionFailure`): ONE line for an incident, in the words the agent chose.
//!
//! It is the line that a turn which did not end well has (`cards::turn_error_line`): a quiet sign, the sentence, `more` where the agent said more, and the
//! ways out as buttons. The differences are the point. The words are the agent's: its `title` whole on the line and its `details` behind `more`, where the
//! error line guesses words out of what a program printed (`chat_states::plain_error`). The sign says the agent's `category`, and nothing else is made of it.
//! A button is drawn for each way out that the record lists and that the window can run (`retry`: the message is said again; `new_session`: a new Thread;
//! `login`: the agent's own screen), and for no other: no button is made up from the category. The newest record owns the buttons while the person has said
//! nothing since (`ChatLog::failure_owns_buttons`); an older one keeps its words. The row of an incident that the agent revises is the same row (a higher
//! `revision` takes its place, `ChatLog::record_failure`), so a retry that goes on and then ends is one line that changes, never a list.

use super::*;
use crate::chat::{Failure, FailureAction, FailureKind};
use crate::sessions::Product;
use crate::design::{Form, Shaped};

/// The words of a record that a search and a copy read: its title, and the details when it has them.
pub(in crate::chat_ui) fn words_of(failure: &Failure) -> String {
    if failure.details.trim().is_empty() { failure.title.clone() } else { format!("{}\n{}", failure.title, failure.details) }
}

/// The picture that the category stands for: the plug for the connection, the clock for a limit, the server for the service, and the one mark that
/// every line of trouble has for a request that was wrong or a category that the window does not know.
fn sign_of(kind: FailureKind) -> &'static str {
    match kind {
        FailureKind::Connection => assets::PLUG,
        FailureKind::Limit => assets::HISTORY,
        FailureKind::Service => assets::SERVER,
        FailureKind::Request | FailureKind::Unknown => assets::ALERT,
    }
}

/// The colour of the sign: the amber of waiting for a limit and for a warning (the turn goes on, or the person waits), and the danger tone for an error.
fn tone_of(failure: &Failure, theme: Theme) -> gpui_kit::Hsla {
    if failure.error && failure.kind != FailureKind::Limit { theme.danger } else { theme.waiting }
}

/// The words of a button that stands for a way out, and the name a script knows it by (the key stop is that name).
fn offer_of(action: FailureAction) -> (String, &'static str) {
    match action {
        FailureAction::Retry => (tr!(chat_states::words::TRY_AGAIN).to_string(), "chat-failure-retry"),
        FailureAction::NewSession => (tr!("New Thread").to_string(), "chat-failure-new-thread"),
        FailureAction::Login => (tr!(chat_states::words::SIGN_IN).to_string(), "chat-failure-sign-in"),
    }
}

/// Whether the window can run the way out here: a sign-in is the agent's own screen, which not every agent has, and not on another computer.
fn can_run(action: FailureAction, who: &str, local: bool) -> bool {
    match action {
        FailureAction::Retry | FailureAction::NewSession => true,
        FailureAction::Login => Product::named(who).is_some_and(|product| product.has_screen(local)),
    }
}

/// The row of the record number `ix` of the list.
pub(in crate::chat_ui) fn row(ix: usize, failure: &Failure, theme: Theme, mono: &SharedString, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (owns, who, local, expanded) = view
        .read_with(cx, |this, cx| {
            let log = this.terminal.read(cx).chat();
            (log.is_some_and(|log| log.failure_owns_buttons(ix)), log.map(|log| log.who.clone()).unwrap_or_default(), this.local, this.is_open(&format!("failure-{ix}"), false))
        })
        .unwrap_or_default();
    let has_details = !failure.details.trim().is_empty();
    let more = has_details.then(|| {
        let handle = view.read_with(cx, |this, cx| this.stop_handle(&format!("chat-failure-more-{ix}"), cx)).unwrap_or_else(|_| cx.focus_handle());
        let view = view.clone();
        let label = tr!(if expanded { chat_states::words::LESS } else { chat_states::words::MORE });
        let toggle = div()
            .id(("chat-failure-more", ix))
            .flex_none()
            .h(px(PILL))
            .min_w(px(PILL))
            .flex()
            .items_center()
            .cursor_pointer()
            .shaped(Form::Chip)
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .hover(move |style| style.text_color(theme.text))
            .child(label)
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.toggle(&format!("failure-{ix}"), ix, cx)).ok();
            });
        named(crate::controls::key_stop(toggle, &handle, format!("chat-failure-more-{ix}"), &theme), move || format!("chat-failure-more-{ix}")).into_any_element()
    });
    let buttons: Vec<AnyElement> = if owns {
        failure.actions.iter().copied().filter(|action| can_run(*action, &who, local)).map(|action| button(ix, action, theme, view, cx)).collect()
    } else {
        Vec::new()
    };
    let line = named(
        div()
            .w_full()
            .min_h(px(24.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(S2))
            .text_size(px(THREAD_META))
            // The sign and the sentence wrap as one: a sentence longer than the room goes on under its own first line, beside the sign.
            .child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .child(div().flex_none().child(glyph(sign_of(failure.kind), crate::controls::ICON_SMALL, tone_of(failure, theme))))
                    .child(div().min_w_0().text_color(if owns { theme.text } else { dim(theme) }).child(SharedString::from(failure.title.clone()))),
            )
            .children(more)
            .children(buttons),
        move || format!("chat-failure-{ix}"),
    );
    // What the agent said besides, as it said it, under the line.
    let said = (expanded && has_details).then(|| {
        named(
            div().w_full().pl(px(S4 + S1)).text_size(px(THREAD_META - 0.5)).text_color(dim(theme)).font_family(mono.clone()).child(SharedString::from(failure.details.clone())),
            move || format!("chat-failure-details-{ix}"),
        )
    });
    div().w_full().flex().flex_col().gap(px(S1)).child(line).children(said).into_any_element()
}

/// The button of one way out: the same raised small button as the ones of the error line.
fn button(ix: usize, action: FailureAction, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (label, name) = offer_of(action);
    let view = view.clone();
    let made = cards::error_button(Button::new((name, ix)).label(label), theme, cx).key_context(crate::controls::stop_context(name)).on_click(move |_: &ClickEvent, _, cx| {
        view.update(cx, |this, cx| this.run_failure_action(ix, action, cx)).ok();
    });
    named(made, || name.to_string()).into_any_element()
}

impl ChatView {
    /// A press on a way out of the record at `at`. `retry` says the last message of the person again (as `Try again` of an error line does, but read from the record
    /// and not from a failed footer: the agent ended that turn as it says it did), `new_session` is the new Thread of the instruction note, and `login` the agent's own
    /// screen, where the person signs in.
    pub(in crate::chat_ui) fn run_failure_action(&mut self, at: usize, action: FailureAction, cx: &mut Context<Self>) {
        match action {
            FailureAction::Retry => {
                let Some((text, files, rows)) = self.terminal.read(cx).chat().and_then(|log| log.failure_retry(at).map(|(text, files)| (text, files, log.items.len()))) else {
                    return;
                };
                // The button is drawn until the agent takes the message up (it adds a row when it does): a second press before that is the first one again.
                if self.retry_said == Some((at, rows)) {
                    return;
                }
                if self.say_again(text, files, cx) {
                    self.retry_said = Some((at, rows));
                }
            }
            FailureAction::NewSession => self.new_thread_from_note(cx),
            FailureAction::Login => cx.emit(ChatEvent::OpenTerminal),
        }
    }
}
