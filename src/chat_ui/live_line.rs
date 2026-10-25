//! mock: design18_thread_alive. The one line after the last row that says what the agent does now, drawn two ways for the pictures and
//! never merged (`CURSIO_MOCK_LIVE=a|b`; nothing set is today's Thread). Way A leaves the pill as it is; way B takes the pill's own
//! words away while the line shows. `CURSIO_MOCK_SECS=N` makes the clock of a picture say N seconds (a scripted run's clock stands at 0).

use super::*;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    A,
    B,
}

pub(super) fn way() -> Option<Way> {
    static WAY: OnceLock<Option<Way>> = OnceLock::new();
    *WAY.get_or_init(|| match std::env::var("CURSIO_MOCK_LIVE").ok().as_deref() {
        Some("a") => Some(Way::A),
        Some("b") => Some(Way::B),
        _ => None,
    })
}

pub(super) fn mock_secs() -> Option<u64> {
    static SECS: OnceLock<Option<u64>> = OnceLock::new();
    *SECS.get_or_init(|| std::env::var("CURSIO_MOCK_SECS").ok().and_then(|secs| secs.parse().ok()))
}

/// How tall the room of the line is, under the last row.
pub(super) const BOX: f32 = 28.0;
/// The air between the row's own bottom edge and the line.
const GAP: f32 = 4.0;
const SHOW_TIME_FROM: u64 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LiveLine {
    pub verb: String,
    pub rest: String,
    pub time: Option<String>,
}

pub(super) fn words(doing: Option<&str>, secs: u64) -> LiveLine {
    let (verb, rest) = match doing.map(doing_parts).filter(|(verb, _)| !verb.is_empty()) {
        Some((verb, rest)) => (verb, rest),
        None => ("Working", ""),
    };
    LiveLine {
        verb: crate::graphemes::head(verb, 24).to_string(),
        rest: crate::graphemes::head(rest, 200).to_string(),
        time: (secs >= SHOW_TIME_FROM).then(|| crate::elapsed::took_secs(secs)),
    }
}

/// Whether the line is up: the agent is at work and nothing else says so.
pub(super) fn wanted(log: &crate::chat::ChatLog, down: bool) -> bool {
    way().is_some() && !log.over && !down && log.ready && log.asked().is_none() && log.working.is_some() && log.retry.is_none()
}

/// What the agent does now, from the items of the turn: the call that goes on, the thought that is open, or nothing to say.
pub(super) fn doing_of(log: &crate::chat::ChatLog) -> Option<String> {
    let doing = crate::activity::of_items(&log.items, true);
    match doing.now {
        Some(crate::activity::Now::At { .. }) => doing.act_words(),
        _ if matches!(log.items.last(), Some(Item::Thought(_))) => Some("Thinking".to_string()),
        _ => None,
    }
}

pub(super) fn of_log(log: &crate::chat::ChatLog, down: bool) -> Option<LiveLine> {
    if !wanted(log, down) {
        return None;
    }
    let secs = log.working.as_ref().map_or(0, |working| working.for_how_long().as_secs());
    #[cfg(feature = "offscreen")]
    let secs = if widgets::deterministic_clock() { 0 } else { secs };
    Some(words(doing_of(log).as_deref(), mock_secs().unwrap_or(secs)))
}

fn line_el(line: &LiveLine, theme: Theme) -> AnyElement {
    let verb: AnyElement = if widgets::moves() {
        ShimmerText::new(line.verb.clone()).id("chat-live-verb").duration(widgets::Dur::SHIMMER).spread(widgets::SHIMMER_SPREAD).into_any_element()
    } else {
        SharedString::from(line.verb.clone()).into_any_element()
    };
    let verb = named(div().flex_none().child(verb), || "chat-live-verb".to_string());
    let inner = div()
        .h(px(BOX - GAP))
        .flex()
        .items_center()
        .gap(px(S1))
        .text_size(px(THREAD_META))
        .text_color(dim(theme))
        .child(verb)
        .when(!line.rest.is_empty(), |this| this.child(div().min_w_0().truncate().child(SharedString::from(line.rest.clone()))))
        .when_some(line.time.clone(), |this, time| this.child(div().flex_none().child(SharedString::from(format!("\u{b7} {time}")))));
    named(in_column(inner), || "chat-live-line".to_string()).into_any_element()
}

/// The row with the line hung under its own bottom edge (in the room that the list keeps there), when it is the last row.
pub(super) fn hang(row: AnyElement, last: bool, line: Option<&LiveLine>, theme: Theme) -> AnyElement {
    let Some(line) = line.filter(|_| last) else { return row };
    div()
        .relative()
        .w_full()
        .child(row)
        .child(div().absolute().top(relative(1.0)).left_0().right_0().pt(px(GAP)).child(line_el(line, theme)))
        .into_any_element()
}
