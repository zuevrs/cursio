//! The one dim line under a side's question that says what the side does now (`build245_side_ask_states`, s2): the Thread's own live line, with the
//! words and the time that the Thread's `live_line` works out (`Working`, `Thinking`, the verb and what it is done to, `· 12s` from ten seconds on),
//! made small for the card. It is no row of the list: the card draws it under the rows while the question is not yet answered, and it goes at the
//! answer's first word (`says::answering`). The Thread's own line is the same function's, and is in a Thread; this one is told by its own names
//! (`chat-side-live-*`), so that a window that has both is read by a script without the one standing in for the other.

use super::*;
use crate::chat_ui::live_line::{self, Shown};

/// How tall the line's box is: the Thread's own (`live_line::ROOM` less the air over it, which grew from 4 to 12 with the room, b2492, and to 14 with his A1188: the box is the 24 that it was).
pub(super) const LINE: f32 = live_line::ROOM - live_line::AIR;

/// The line as the card draws it, at the text edge of the rows over it (the card's own side padding, and `TEXT_IN` as in the Thread). It fades in as
/// the Thread's does; where motion is not wanted it is there whole.
pub(super) fn line(shown: &Shown, theme: Theme) -> AnyElement {
    let words = &shown.line;
    let verb: AnyElement = if widgets::moves() {
        widgets::Shimmer::new(words.verb.clone()).id("chat-side-live-shimmer").into_any_element()
    } else {
        SharedString::from(words.verb.clone()).into_any_element()
    };
    // What the line says is in the name of a second probe, so that a script reads the words from the boxes (`chat-side-live-says-thinking`).
    let says = crate::graphemes::head(&crate::probe::slug(&format!("{} {}", crate::i18n::source(&words.verb), words.rest), || "words".to_string()), 64).to_string();
    let verb = named(named(div().flex_none().child(verb), || "chat-side-live-verb".to_string()), move || format!("chat-side-live-says-{says}"));
    let quiet = |text: String| div().min_w_0().truncate().child(SharedString::from(format!("\u{b7} {text}")));
    let inner = div()
        .w_full()
        .h(px(LINE))
        .flex()
        .items_center()
        .gap(px(S1))
        .pl(px(user_box::TEXT_IN))
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .child(verb)
        .when(!words.rest.is_empty(), |this| this.child(live_line::rest_el(&words.verb, &words.rest)))
        .when_some(words.time.clone(), |this, time| {
            this.child(named(div().flex_none().child(SharedString::from(format!("\u{b7} {time}"))), || "chat-side-live-time".to_string()))
        })
        // A side that has said and done nothing for a minute says so in plain words, as the Thread's line does; the words are cut with an ellipsis
        // in a narrow card and never wrap: the line is one line.
        .when_some(words.quiet.clone(), |this, text| this.child(named(quiet(text), || "chat-side-live-quiet".to_string())))
        .when_some(words.waits.clone(), |this, text| this.child(named(quiet(text), || "chat-side-live-waits".to_string())));
    let line = named(div().flex_none().w_full().px(px(S3)).child(inner), || "chat-side-live".to_string());
    line.when(shown.alpha < 1.0, |this| this.opacity(shown.alpha)).into_any_element()
}
