//! `Resume at 18:40` on the limit line (b2064, N08): a second, quiet action beside the way on that the line already has. One press asks the window to make this
//! Thread go on by itself when its limit resets; the line then reads `Resuming at 18:40 · Cancel` for as long as it waits, in the place of the buttons.
//!
//! It is the person's own switch for ONE Thread and one stop, the same going on as the switch of the page (`limit_go_on`): the word `continue` goes as a Send of theirs says
//! it, a quiet line in the Thread says that the window did it, and everything that says the person is in charge holds it back (a Stop, a message, a draft, another account,
//! an agent that may do everything without asking, six times in a day; `workspace/limit_go_on.rs`). So the window, which knows those, says what the line may offer
//! (`ResumeState`): nothing where the switch of the page is on already or nothing would let the Thread go on alone, the button where one press would do it, and the time where
//! it is asked for and nothing holds it. A Thread that is held again after it was asked (the person began to write) shows the button again, which is the truth.
//!
//! What the time is. A reset that the agent worded relatively (`resets in 2h`) is counted from the moment the stop was seen (the footer's time), never from now, so that
//! the time on the button does not creep on while the person looks at it. The window's own table of waits keeps the time that goes on being used once it is asked for.
//! Where a bridge could say the reset itself (`sessionFailure` of the agent) it would come into `limit_resume::reset_of` and this line would not change.

use super::*;
use crate::chat_ui::context_switch::DOT;
use crate::workspace::limit_resume;
use crate::design::{Form, Lit, Shaped};

/// What the window says of the go-on by hand of the stop at a row of the Thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResumeState {
    /// Not offered: every Thread goes on by itself (the switch of the page is on), or nothing would let this one go on alone.
    Unavailable,
    /// Offered: one press asks the window to go on by itself when the limit resets.
    Free,
    /// Asked, and nothing holds it now: the Thread goes on by itself at this time (Unix seconds).
    Armed(i64),
    /// Offered, for a Thread that the window found at its stop when Cursio was started again: one press would do it, at this time (Unix seconds), which is the reset that the window kept for this very Thread. The moment the
    /// Thread was found is no moment to count the words of the stop from, so the button says the kept time and never one counted from it.
    FreeAt(i64),
}

/// What the Thread knows of itself that the window's answer needs: how many Stops were asked in it and whether something is written in its field. The line is asked for while the
/// Thread is drawn, when the window cannot read the Thread (`cannot read ChatView while it is already being updated`), so the Thread says it and the window never asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// How many times a Stop was asked in the Thread.
    pub stops: u32,
    /// Whether the field has something written in it.
    pub drafting: bool,
}

/// How the Thread asks the window: the conversation, the row of its stop, and what the Thread says of itself.
pub type Source = std::rc::Rc<dyn Fn(&App, &str, usize, Said) -> ResumeState>;

/// What the limit line shows of it.
pub(super) enum Line {
    /// The button, with the time of the reset that it will wait for.
    Offer { at: String, resets_at: i64 },
    /// What was asked for.
    Armed { at: String },
}

/// The stop that the line offers `Resume at` for: the row of its failure in the Thread, and the reset that the button would wait for (Unix seconds). The palette's row asks for it
/// (`ChatView::resume_offer_by`) and presses it (`ChatView::press_resume`), so that it is the line's own button that it presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResumeOffer {
    pub row: usize,
    pub resets_at: i64,
}

const CANCEL: &str = tr_const!("Cancel");

/// The words of the button.
pub(super) fn offer_words(at: &str) -> String {
    tr_f!("Resume at {at}", at = at)
}

/// The words of the line once it is asked for.
pub(super) fn armed_words(at: &str) -> String {
    tr_f!("Resuming at {at}", at = at)
}

impl ChatView {
    /// Gives the Thread the window's answer to what the limit line may offer (see `ResumeState`). A Thread with none offers nothing.
    pub fn set_resume_source(&mut self, source: Source) {
        self.resume_source = Some(source);
    }

    /// What the limit line of the failure at row `ix` offers: none unless it is the stop that the Thread stands at, the window says it may, and, for the button, the agent
    /// said when the limit resets (`limit_resume::reset_of`, counted from the moment the stop was seen: a time that is not in the future is no time to wait for).
    pub(super) fn resume_line(&self, ix: usize, cx: &App) -> Option<Line> {
        let source = self.resume_source.as_ref()?;
        self.resume_line_by(Some(ix), |thread, row, said| source(cx, thread, row, said), cx).map(|(_, line)| line)
    }

    /// The question of `resume_line`, with the window's answer given by `ask` (the stop's conversation, its row and what the Thread says of itself): the line asks it of the window through the
    /// source while it draws, and the palette, which is the window's own, asks the window's function directly (`resume_offer_by`). `row` is the one stop that is wanted, or none for the stop
    /// that the Thread stands at. The row of the stop comes with the line.
    fn resume_line_by(&self, row: Option<usize>, ask: impl FnOnce(&str, usize, Said) -> ResumeState, cx: &App) -> Option<(usize, Line)> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let stop = limit_resume::stop_of(log).filter(|stop| row.is_none_or(|row| stop.row == row))?;
        let said = Said {
            stops: self.stops_pressed(),
            drafting: !self.composer.read(cx).value().is_empty() || self.has_draft(cx) || self.editing.is_some() || self.edit_session.is_some(),
        };
        let line = match ask(&stop.thread, stop.row, said) {
            ResumeState::Unavailable => return None,
            ResumeState::Armed(at) => Line::Armed { at: limit_resume::clock_of(at) },
            ResumeState::FreeAt(resets_at) => Line::Offer { at: limit_resume::clock_of(resets_at), resets_at },
            ResumeState::Free => {
                let seen = self.stamps.get(&stop.row).copied().or_else(|| log.told_time(stop.row))?;
                let seen = i64::try_from(seen.duration_since(UNIX_EPOCH).ok()?.as_secs()).ok()?;
                let resets_at = limit_resume::reset_of_stop(&stop, seen).filter(|at| *at > crate::limits::now())?;
                Line::Offer { at: limit_resume::clock_of(resets_at), resets_at }
            }
        };
        Some((stop.row, line))
    }

    /// The stop that the limit line over this Thread offers the button `Resume at` for now, if it does: where `ask` (the window's answer, `Workspace::resume_state_of`) says the Thread may go on
    /// by itself, nothing holds it, it is not asked for yet and the agent said when its limit resets. The palette lists `Resume when the limit resets` by it and presses it.
    pub fn resume_offer_by(&self, ask: impl FnOnce(&str, usize, Said) -> ResumeState, cx: &App) -> Option<ResumeOffer> {
        match self.resume_line_by(None, ask, cx)? {
            (row, Line::Offer { resets_at, .. }) => Some(ResumeOffer { row, resets_at }),
            (_, Line::Armed { .. }) => None,
        }
    }

    /// The press of the palette's `Resume when the limit resets`: the line's own press, for the stop that `resume_offer_by` found.
    pub fn press_resume(&mut self, offer: ResumeOffer, cx: &mut Context<Self>) {
        self.resume_press(offer.row, offer.resets_at, cx);
    }

    /// What the limit line of the newest failure says of it, in the words that the line has, for a test: the button, or the line that waits. None where it says nothing.
    #[cfg(test)]
    pub fn resume_words(&self, cx: &App) -> Option<String> {
        let row = self.terminal.read(cx).chat().and_then(limit_resume::stop_of).map(|stop| stop.row)?;
        Some(match self.resume_line(row, cx)? {
            Line::Offer { at, .. } => offer_words(&at),
            Line::Armed { at } => armed_words(&at),
        })
    }

    /// The list is told what came into the conversation, as it is when the pane is told something. A test of the window that holds the Thread says it after the pane has heard
    /// a turn, so that the rows of that turn are drawn in the next frame and not left for the observer of the pane.
    #[cfg(test)]
    pub(crate) fn sync_for_test(&mut self, cx: &mut Context<Self>) {
        self.sync(cx);
    }

    /// A press on `Resume at 18:40`: the window is asked to make the Thread go on at the reset. It answers by what `ResumeState` says at the next frame.
    fn resume_press(&mut self, ix: usize, resets_at: i64, cx: &mut Context<Self>) {
        let Some(thread) = self.terminal.read(cx).chat().and_then(|log| log.session.clone()).filter(|session| !session.is_empty()) else { return };
        cx.emit(ChatEvent::ResumeAtReset { thread, row: ix, resets_at });
        cx.notify();
    }

    /// A press on `Cancel`: the Thread is left to the banner and to the buttons of the line, as before.
    fn resume_cancel(&mut self, cx: &mut Context<Self>) {
        let Some(thread) = self.terminal.read(cx).chat().and_then(|log| log.session.clone()).filter(|session| !session.is_empty()) else { return };
        cx.emit(ChatEvent::CancelResume { thread });
        cx.notify();
    }
}

/// An action of the line that is words and no box, as `more` is: the quiet ink, the ink of the text under the pointer, a Tab stop with its ring, and its own name, and the
/// tooltip (the words on one line and the line under them) where the action has one.
/// The line is drawn while the Thread is drawn, so the Tab stop is asked of `this` and never of the Thread through its handle, which cannot be read then.
#[allow(clippy::too_many_arguments)]
fn quiet_action(
    id: &'static str,
    ix: usize,
    label: String,
    tip: Option<(&'static str, &'static str)>,
    ink: gpui_kit::Hsla,
    theme: Theme,
    this: &ChatView,
    view: &WeakEntity<ChatView>,
    press: impl Fn(&mut ChatView, &mut Context<ChatView>) + 'static,
    cx: &App,
) -> AnyElement {
    let handle = this.stop_handle(&format!("{id}-{ix}"), cx);
    let view = view.clone();
    let action = div()
        .id((id, ix))
        .flex_none()
        .h(px(PILL))
        .px(px(S2))
        .flex()
        .items_center()
        .cursor_pointer()
        .shaped(Form::Chip)
        .text_size(px(THREAD_META))
        .text_color(ink)
        .lit_shaped(&theme, Lit::Link)
        .when_some(tip, |action, (words, more)| action.tooltip(widgets::tip(words, Some(more), None, theme)))
        .child(SharedString::from(label))
        .on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |this, cx| press(this, cx)).ok();
        });
    named(crate::controls::key_stop(action, &handle, id, &theme), move || id.to_string()).into_any_element()
}

/// What a rest on `Resume at 18:40` says: what the window does for the Thread, and then what holds it back. These are the facts of `workspace/limit_go_on.rs`, said in the least words that keep them
/// true; the line under `Continue after reset` in Settings (`page_words::LIMIT_GO_ON_ABOUT`) says the same in a line of 90 letters, so the two are changed together.
fn resume_tip() -> (&'static str, &'static str) {
    (
        tr!("Sends \u{201c}continue\u{201d} once at the reset"),
        tr!("At most six times a day, only in a safe or edit mode, never after a Stop, a draft or another account"),
    )
}

/// The second action of a limit line: `Resume at 18:40`.
pub(super) fn offer_button(ix: usize, at: &str, resets_at: i64, theme: Theme, this: &ChatView, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    quiet_action("chat-limit-resume", ix, offer_words(at), Some(resume_tip()), theme.text, theme, this, view, move |this, cx| this.resume_press(ix, resets_at, cx), cx)
}

/// What the line says while it waits: `Resuming at 18:40 · Cancel`. The words are the line's own ink, the rest is quiet.
pub(super) fn armed_line(ix: usize, at: &str, theme: Theme, this: &ChatView, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let words = named(div().flex_none().text_color(theme.text).child(SharedString::from(armed_words(at))), || "chat-limit-resuming".to_string());
    let cancel = quiet_action("chat-limit-resume-cancel", ix, tr!(CANCEL).to_string(), None, dim(theme), theme, this, view, |this, cx| this.resume_cancel(cx), cx);
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(S1))
        .child(words)
        .child(div().flex_none().text_color(dim(theme)).child(SharedString::from(DOT.trim().to_string())))
        .child(cancel)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_the_button_and_of_the_line_that_waits_name_the_time_of_the_reset() {
        assert_eq!(offer_words("18:40"), "Resume at 18:40");
        assert_eq!(armed_words("18:40"), "Resuming at 18:40");
    }
}
