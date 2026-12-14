//! A Thread that cannot be drawn (`build156_when_things_go_away`, D4; the owner's A574 «и когда табов нет - ...», the study of Tern: one view that fails to
//! draw takes the whole window down with it, and a person loses every pane for a bug in one row).
//!
//! The part of the program that BUILDS the Thread's frame, and each row of its list, runs inside a guard that catches a panic where it happened. What was
//! drawn up to the panic is dropped, and the pane says what happened in a card with two buttons in place of the list and the field: `Reload` makes the rows
//! again from what the Thread holds (`rebuild_after_swap`, the same remaking that a replaced list asks for), and `Open in Terminal` goes to the agent's own
//! screen where the agent has one. The agent is not touched, the other panes and the window live, and the panic's one line is in the window log as ever (the
//! hook of `window_log` runs before the unwinding, at the place where it happened).
//!
//! What is NOT caught: a panic in GPUI's own layout or paint of what was built (those run after this function returns, and half a frame of the window's
//! element stacks is not something to go on from), and a panic inside a `Entity::update` of ANOTHER entity (the library leaves that entity taken away when
//! the stack unwinds through its lease, so a Thread that needs it breaks again at once and keeps the card; `Open in Terminal` is the way out then, and the card
//! never reads such an entity).

use super::*;
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// What the card says first: that the drawing broke, in the Thread's word.
pub(super) const TITLE: &str = tr_const!("This Thread could not be drawn");

/// What it says next: the agent is not in it, and what the first button does.
pub(super) const LINE: &str = tr_const!("The agent is not affected. Reload draws it again.");

/// The first button: the rows are made again from what the Thread holds.
pub(super) const RELOAD: &str = tr_const!("Reload");

/// Why the Thread stands as a card: the first words of the panic, cleaned the way the window log cleans them.
pub(super) struct Undrawn {
    pub(super) why: String,
}

/// The part of the drawing that a test makes break, to see the card without a program that is broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Frame,
    Rows,
    Reload,
}

#[cfg(test)]
thread_local! {
    /// The parts of the drawing that panic now, one bit for each (`Part::bit`), in this thread: a window is one thread, so one set for each app.
    static BREAKS: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
impl Part {
    fn bit(self) -> u8 {
        match self {
            Part::Frame => 1,
            Part::Rows => 2,
            Part::Reload => 4,
        }
    }
}

/// A test that makes the drawing break holds this; what it broke is put right when it goes, also when an assertion fails.
#[cfg(test)]
pub(super) struct Breaks;

#[cfg(test)]
impl Breaks {
    pub(super) fn of(parts: &[Part]) -> Breaks {
        BREAKS.with(|breaks| breaks.set(parts.iter().fold(0, |all, part| all | part.bit())));
        Breaks
    }
}

#[cfg(test)]
impl Drop for Breaks {
    fn drop(&mut self) {
        BREAKS.with(|breaks| breaks.set(0));
    }
}

/// Where a test may break the drawing. In the program it is nothing.
fn trip(part: Part) {
    #[cfg(test)]
    if BREAKS.with(|breaks| breaks.get()) & part.bit() != 0 {
        panic!("a test broke the drawing of the {part:?}");
    }
    #[cfg(not(test))]
    let _ = part;
}

/// The words of what a panic carried (a `&str` or a `String`, what `panic!` makes), made safe to show and to keep: its first line, what stands between
/// quotes or brackets left out (it may quote what the program was working on, and the person's own words are in it), and cut to one line.
pub(super) fn why_of(payload: &(dyn Any + Send)) -> String {
    let said = payload
        .downcast_ref::<&str>()
        .map(|words| (*words).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    let said = crate::window_log::clean(&said, 140);
    if said.is_empty() { tr!("no words").to_string() } else { said }
}

/// Runs `draw`; a panic in it is caught where it happened and its words are what comes back.
pub(super) fn caught<T>(draw: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(draw)).map_err(|payload| why_of(payload.as_ref()))
}

/// One row of the list, made inside the guard. A row that cannot be made is an empty one for the frame that asked, and the Thread is a card from the next
/// (`note_undrawn`, asked for once the library has let go of the list's own borrow: the list calls this while it lays its rows out).
pub(super) fn guard_row(view: &WeakEntity<ChatView>, cx: &mut App, make: impl FnOnce(&mut App) -> (AnyElement, bool)) -> (AnyElement, bool) {
    match caught(|| {
        trip(Part::Rows);
        make(cx)
    }) {
        Ok(row) => row,
        Err(why) => {
            let view = view.clone();
            cx.defer(move |cx| {
                view.update(cx, |this, cx| this.note_undrawn(why, cx)).ok();
            });
            (div().into_any_element(), false)
        }
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        let _in = crate::testkit::alloc::phase(crate::testkit::alloc::Phase::Frame);
        crate::frame_log::count("thread");
        if self.undrawn.is_none() {
            let drawn = caught(|| {
                trip(Part::Frame);
                self.draw(window, cx).into_any_element()
            });
            match drawn {
                Ok(frame) => {
                    // The names of the card are not where a frame that draws has put anything.
                    forget_named("chat-undrawn");
                    self.drawn = true;
                    return frame;
                }
                Err(why) => self.undrawn = Some(Undrawn { why }),
            }
        }
        self.card_of_the_undrawn(cx)
    }
}

impl ChatView {
    /// A row could not be made: the Thread is a card from the next frame, and the first words stay.
    fn note_undrawn(&mut self, why: String, cx: &mut Context<Self>) {
        if self.undrawn.is_none() {
            self.undrawn = Some(Undrawn { why });
        }
        cx.notify();
    }

    /// `Reload`: whatever the rows were made of is made again from what the Thread holds, and the frame is tried again. A remaking that breaks too leaves the
    /// card as it is, with the new words, and the press has not taken the window down.
    fn reload_drawing(&mut self, cx: &mut Context<Self>) {
        match caught(|| {
            trip(Part::Reload);
            self.rebuild_after_swap(cx)
        }) {
            Ok(()) => self.undrawn = None,
            Err(why) => self.undrawn = Some(Undrawn { why }),
        }
        cx.notify();
    }

    /// What stands in the place of the list and the field of a Thread that cannot be drawn. It reads nothing but the log of the Thread (a window that is
    /// drawn from a broken entity would break again here), and it is named `chat` as the frame is, so that what looks for the pane finds it.
    fn card_of_the_undrawn(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let why = self.undrawn.as_ref().map(|undrawn| undrawn.why.clone()).unwrap_or_default();
        // The door to the agent's own screen is there for every agent that has one, and for one that Cursio does not know (`chat_states::silent`).
        let screen = self.terminal.read(cx).chat().is_none_or(|log| crate::sessions::Product::named(&log.who).is_none_or(|product| product.has_screen(self.local)));
        let reload = named(
            widgets::button("chat-undrawn-reload", tr!(RELOAD), widgets::Kind::Primary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reload_drawing(cx))),
            || "chat-undrawn-reload".to_string(),
        );
        let terminal = screen.then(|| {
            named(
                widgets::button("chat-undrawn-terminal", tr!(crate::chat_states::words::OPEN_IN_TERMINAL), widgets::Kind::Secondary, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ChatEvent::OpenTerminal))),
                || "chat-undrawn-terminal".to_string(),
            )
        });
        let card = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(S3))
            .max_w(px(420.0))
            .child(div().text_center().text_size(px(PROSE)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(tr!(TITLE)))
            .child(div().text_center().text_size(px(PROSE)).text_color(theme.text_dim).child(tr!(LINE)))
            .when(!why.is_empty(), |card| {
                card.child(named(
                    div().text_center().text_size(px(META)).text_color(theme.text_faint).child(SharedString::from(why)),
                    || "chat-undrawn-why".to_string(),
                ))
            })
            .child(div().mt(px(S1)).flex().items_center().gap(px(S2)).child(reload).children(terminal));
        named(
            div().size_full().min_h_0().flex().items_center().justify_center().px(px(S5)).bg(pane(theme)).child(named(card, || "chat-undrawn".to_string())),
            || "chat".to_string(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_run_gives_its_value_and_a_panic_gives_its_words() {
        assert_eq!(caught(|| 7).ok(), Some(7));
        let words = caught(|| -> u8 { panic!("index out of bounds: the len is 3 but the index is 7") }).err();
        assert_eq!(words.as_deref(), Some("index out of bounds: the len is 3 but the index is 7"));
        let formatted = caught(|| -> u8 { panic!("{}", String::from("a String payload")) }).err();
        assert_eq!(formatted.as_deref(), Some("a String payload"), "what panic! makes of a format is a String, and it is read as well");
    }

    #[test]
    fn what_a_panic_quotes_is_left_out_of_the_words_and_they_are_one_line() {
        let words = caught(|| -> u8 { panic!("no row 'my private words' in `secret.txt`\nsecond line") }).err().unwrap();
        assert_eq!(words, "no row \u{2026} in \u{2026}", "what stood between quotes is not shown: it may be the person's own text");
        assert!(!words.contains('\n'));
        // A payload that is neither: a panic with a value of its own says nothing, and the card says so.
        let other = caught(|| -> u8 { std::panic::panic_any(42_u32) }).err();
        assert_eq!(other.as_deref(), Some("no words"));
    }

    #[test]
    fn the_words_of_the_card_are_the_threads_and_the_buttons_are_in_sentence_case() {
        assert!(TITLE.contains("Thread") && !TITLE.to_lowercase().contains("chat"));
        assert_eq!(RELOAD, "Reload");
        assert_eq!(crate::chat_states::words::OPEN_IN_TERMINAL, "Open in Terminal", "the card shares the word with the ended band and the failed start");
    }
}
