//! The line that says a program the agent left running has ended (`b2043`, R28 of the study `research105a_thread_work_rows_vs_all`, sketch 8): ONE quiet line at the end of the Thread,
//! the program's name first and then what happened, `npm run dev  ended after 12m`; `failed after 12m, exit 1` where the program told a code that is not zero, with `failed` in the
//! warning's ink and never in the red of a danger (a program that was left running is not the turn's failure); `stopped` for the one the person stopped. It is told once by the
//! engine (`Event::RunEnded`), it has no box and no button, and it is no text of the Thread: the search does not find it, a Markdown copy leaves it out and a selection does not
//! take it (it is drawn as plain words and not as the library's text), since it is the window's line and nobody's words. A Thread that is read from the agent's file later has no
//! line for a program that ended before it was opened.

use super::*;
use crate::running::End;

/// The most letters of a program's name that the line takes; the row cuts what is longer than its room with an ellipsis.
const MOST_NAME: usize = 80;

/// The ink of a word of the line: the quiet one of the row's other words, or the warning's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Dim,
    Warn,
}

/// What the line says of the end, in the two parts that its ink asks for: the word that says how it ended and, after it, how long it had run and the code where there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Words {
    pub(super) verb: String,
    pub(super) rest: String,
    pub(super) ink: Ink,
}

/// The words of the end of a program that had run `secs` seconds. A code of zero, or none, is no word at all; a code that is not zero makes it `failed`, in the warning's ink, and
/// says the code; a program the person stopped says `stopped` and nothing more, whatever code a signal gave it.
pub(super) fn words(how: End, secs: u64, exit: Option<i32>) -> Words {
    let ran = crate::elapsed::span(secs);
    match (how, exit) {
        (End::Stopped, _) => Words { verb: tr!("stopped").to_string(), rest: String::new(), ink: Ink::Dim },
        (End::Ended, Some(code)) if code != 0 => Words { verb: tr!("failed").to_string(), rest: tr_f!("after {ran}, exit {code}", ran = ran, code = code), ink: Ink::Warn },
        (End::Ended, _) => Words { verb: tr!("ended").to_string(), rest: tr_f!("after {ran}", ran = ran), ink: Ink::Dim },
    }
}

/// The row of the line: the name, the word of how it ended and what follows it, in the small words of what is said beside the answer (`THREAD_META`) at the edge of the column.
pub(super) fn row(ix: usize, name: &str, how: End, secs: u64, exit: Option<i32>, theme: Theme) -> AnyElement {
    let said = words(how, secs, exit);
    let quiet = dim(theme);
    let ink = match said.ink {
        Ink::Dim => quiet,
        Ink::Warn => legible(theme.warn, theme),
    };
    let piece = |text: String, color: gpui_kit::Hsla| div().flex_none().whitespace_nowrap().text_size(px(THREAD_META)).text_color(color).child(SharedString::from(text));
    let name = SharedString::from(crate::graphemes::head(name, MOST_NAME).to_string());
    let line = div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(S2))
        .line_height(relative(1.5))
        .child(named(div().min_w_0().truncate().text_size(px(THREAD_META)).text_color(quiet).child(name), move || format!("chat-run-ended-name-{ix}")))
        .child(named(piece(said.verb, ink), move || format!("chat-run-ended-verb-{ix}")))
        .children((!said.rest.is_empty()).then(|| named(piece(said.rest, quiet), move || format!("chat-run-ended-words-{ix}"))));
    named(div().w_full().child(line), move || format!("chat-run-ended-{ix}")).into_any_element()
}
