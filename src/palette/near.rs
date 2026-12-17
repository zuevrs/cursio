//! The strip under the list of the one search that shows what stands next to the message that is lit, while the list is of the words of the Threads: the messages before it, the message, and the
//! messages after it, each on one line. It is made from the index in memory (`Index::around`) and from nothing else, as the row is: no Thread is opened, no agent is asked and no file is read, so
//! there is nothing to wait for and nothing that can come late. It is made for the row that is lit and no other, and it is not made at all for a Thread that the index no longer holds as the row
//! saw it or that this window may no longer look through.

use super::*;
use crate::session_index::{Around, Hit as Found, Near, Who};

/// How many messages the strip shows before the one that was found and after it.
pub(super) const EACH: usize = 2;

/// How tall a line of the strip is.
const LINE: f32 = 18.0;

/// How wide the column is that says who said a line, and when.
const WHO: f32 = 132.0;

/// What a strip was made for, so that it is made again only for another row, another index or another scope.
#[derive(Clone, PartialEq, Eq)]
struct Key {
    product: crate::sessions::Product,
    id: String,
    place: usize,
    seen: (u64, u64),
    index: usize,
    scope: usize,
}

/// The strip that was made last, and what it was made for.
pub(super) struct Made {
    key: Key,
    around: Option<Around>,
    /// The index and the scope that `key` names by their addresses, kept so that the addresses cannot be another's while the strip is kept: an index that was let go of and one that is made after it may stand in one place.
    _held: (Arc<crate::session_index::Index>, Option<Arc<crate::session_index::Scope>>),
}

/// The messages that stand next to `hit`, for the row that is lit: none when it is the one message of its Thread or the Thread is not as the row saw it. The last strip is kept, so that a
/// frame that draws the same row again asks the index nothing.
pub(super) fn around(one: &One, hit: &Found) -> Option<Around> {
    let index = one.sources.words.as_ref()?;
    let key = Key {
        product: hit.product,
        id: hit.id.clone(),
        place: hit.place,
        seen: hit.seen,
        index: Arc::as_ptr(index) as usize,
        scope: one.sources.scope.as_ref().map_or(0, |scope| Arc::as_ptr(scope) as usize),
    };
    let mut kept = one.sources.looked.near.lock().ok()?;
    if let Some(made) = kept.as_ref().filter(|made| made.key == key) {
        return made.around.clone();
    }
    let around = index.around(hit, one.sources.scope.as_deref(), EACH).filter(|around| !around.is_empty());
    *kept = Some(Made { key, around: around.clone(), _held: (index.clone(), one.sources.scope.clone()) });
    around
}

/// How tall the strip is, and with it the room that the list leaves: a line for each message, the room above them and below, and the divider that stands over it.
pub(super) fn height(around: &Around) -> f32 {
    (around.before.len() + 1 + around.after.len()) as f32 * LINE + 2.0 * controls::SM + 1.0
}

/// What a line says of who said it: the person, or the agent that the Thread is of, and when where the line says.
fn who_said(near: &Near, hit: &Found, now: SystemTime) -> String {
    let who = match near.who {
        Who::You => tr!("You").to_string(),
        Who::Agent => hit.product.name().to_string(),
    };
    match near.said_at.and_then(crate::asked::time_of_secs) {
        Some(at) => format!("{who} \u{b7} {}", crate::elapsed::ago_at(now, at)),
        None => who,
    }
}

/// One line of the strip: who and when in a quiet column, and then what was said, cut at the end of the line.
fn line(near: &Near, hit: &Found, now: SystemTime, found: bool, theme: &Theme) -> gpui_kit::Div {
    let words = if found { theme.text } else { theme.text_faint };
    div()
        .h(px(LINE))
        .flex()
        .items_center()
        .gap(px(controls::SM))
        .text_size(px(11.5))
        .child(div().w(px(WHO)).flex_none().truncate().text_color(theme.text_faint).child(SharedString::from(who_said(near, hit, now))))
        .child(div().flex_1().min_w_0().truncate().text_color(words).child(SharedString::from(near.text.clone())))
}

/// The strip: the lines before the message that was found, the message, and the lines after it. A script finds each line as `palette-near-N`, the first of them first.
pub(super) fn strip(around: &Around, hit: &Found, now: SystemTime, theme: &Theme) -> gpui_kit::Div {
    let mut lines: Vec<gpui_kit::Div> = Vec::new();
    lines.extend(around.before.iter().map(|near| line(near, hit, now, false, theme)));
    lines.push(line(&around.found, hit, now, true, theme));
    lines.extend(around.after.iter().map(|near| line(near, hit, now, false, theme)));
    div().flex_none().px(px(controls::LG)).py(px(controls::SM)).flex().flex_col().children(
        lines.into_iter().enumerate().map(|(at, line)| probe::named(line, move || format!("palette-near-{at}"))),
    )
}
