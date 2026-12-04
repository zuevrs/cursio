//! The row of a compaction (b2066): a context that was cut down is a hairline across the column with the numbers on it, `Context compacted · 84k → 22k tokens ·
//! 14:02`, and one that could not be cut is ONE warm line that says why, with `Try again` where the agent has a `/compact` to try it with. They were two bare notes
//! (a grey `compacted: 84k -> 22k`, a red `Context compaction failed: ...`). What the engine tells is the same, and so is the text of the note in the Thread's list,
//! its copy and its dump: only the row of it is new, and it is told by the words of the note as nothing else tells it yet. A bridge that names a compaction by a key
//! (`contextCompaction` with the sizes, the trigger and the error) can tell the same two notes with no words to read.

use super::*;
use crate::chat::ChatLog;
use crate::chat_ui::context_switch::{ARROW, DOT, warm};

/// What the row says of a compaction that was done; the notes that tell it, with the sizes the agent gave and without any, are read by `chat::compaction_words`.
const DONE: &str = tr_const!("Context compacted");
/// What it says of one that failed: its own words (omp's own notice, `omp_rpc::COMPACTION_FAILED`, which the engine knows again, says the same).
const FAILED: &str = tr_const!("Context compaction failed");

/// The most of an agent's reason that the row says: the engine cuts a line of its own already, and a long one is cut here at a whole letter.
const MOST_WHY: usize = 160;

/// The air that the divider of a compaction has above and below it, over the gap that every row has.
const DIVIDER_AIR: f32 = 4.0;

/// The least room that the hairline of a divider may be left with: a rule of less than this is not a rule, and the words give up their last part (the time first).
const RULE_ROOM: f32 = 24.0;

/// What a note of a compaction says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::chat_ui) enum Kind {
    /// It was done: the size of the context before and after it, as the agent wrote them (`84k`), when it gave them.
    Done { before: Option<String>, after: Option<String> },
    /// It could not be done: why, when the agent said.
    Failed { why: Option<String> },
}

/// The kind of a note, or none for a note that is not a compaction's. A note that an agent wrote in its own words (a summary it gave in place of numbers) is
/// not one: it has no mark that says it is, and it stays a note.
pub(in crate::chat_ui) fn kind_of(text: &str, bad: bool) -> Option<Kind> {
    let text = text.trim();
    if bad {
        let rest = text.strip_prefix(FAILED).or_else(|| text.strip_prefix(crate::acp::omp_rpc::COMPACTION_FAILED))?;
        let why = rest.strip_prefix(':').map(str::trim).filter(|why| !why.is_empty());
        // Only the colon and the reason may follow: `Compaction failed over` is another sentence.
        return (rest.is_empty() || why.is_some()).then(|| Kind::Failed { why: why.map(str::to_string) });
    }
    // The words of every route that says a compaction (`chat::compaction_words`), which the log also reads to keep ONE note of the two reports of one compaction.
    crate::chat::compaction_words::done_of(text).map(|sizes| Kind::Done { before: sizes.before, after: sizes.after })
}

/// Whether the Thread stamps this item with the moment it was seen to come (`sync_stamps_from`): what was sent and the end of a turn, as before, and the note of a
/// compaction that was done, whose divider says when.
pub(in crate::chat_ui) fn wears_a_time(item: &Item) -> bool {
    match item {
        Item::Footer { .. } | Item::User { queued: false, .. } => true,
        Item::Note { text, bad } => matches!(kind_of(text, *bad), Some(Kind::Done { .. })),
        _ => false,
    }
}

/// The ways that the divider can say a compaction that was done, the fullest first: the words, the sizes and the time; then without the time (the narrow pane
/// gives that up first); then the words alone.
pub(in crate::chat_ui) fn done_ways(before: Option<&str>, after: Option<&str>, at: Option<&str>) -> Vec<String> {
    let mut parts = vec![tr!(DONE).to_string()];
    match (before, after) {
        (Some(before), Some(after)) => parts.push(tr_f!("{before} {arrow} {after} tokens", before = before, arrow = ARROW, after = after)),
        (Some(before), None) => parts.push(tr_f!("from {before} tokens", before = before)),
        (None, Some(after)) => parts.push(tr_f!("to {after} tokens", after = after)),
        (None, None) => {}
    }
    parts.extend(at.map(str::to_string));
    (1..=parts.len()).rev().map(|count| parts[..count].join(DOT)).collect()
}

/// What the warm line says of a compaction that failed: the words, and the agent's reason after them when it gave one.
pub(in crate::chat_ui) fn failed_words(why: Option<&str>) -> String {
    let words = tr!(FAILED);
    let Some(why) = why else { return words.to_string() };
    let cut = crate::graphemes::head(why, MOST_WHY);
    let ellipsis = if cut.len() < why.len() { "\u{2026}" } else { "" };
    format!("{words}{DOT}{cut}{ellipsis}")
}

/// Whether `Try again` stands on the failed compaction of row `ix`: it is the last thing said about the context (no message and no later compaction), the agent is
/// up and still, and it has a `/compact` to try it with: an agent that has none had no way to be asked for one, and the button would say a word that does nothing.
pub(in crate::chat_ui) fn retry_stands(log: &ChatLog, ix: usize) -> bool {
    let here = log.items.get(ix).is_some_and(|item| matches!(item, Item::Note { text, bad } if matches!(kind_of(text, *bad), Some(Kind::Failed { .. }))));
    let asks_for_it = log.commands.iter().any(|command| command.name.trim_start_matches('/') == "compact");
    let later = log.items.get(ix + 1..).unwrap_or_default().iter().any(|item| match item {
        Item::User { .. } => true,
        Item::Note { text, bad } => kind_of(text, *bad).is_some(),
        _ => false,
    });
    here && log.ready && !log.over && log.working.is_none() && log.asked().is_none() && asks_for_it && !later
}

impl ChatView {
    /// The moment that the divider of row `ix` says: when the window saw the note come, or, for a note that came with a session that was read again, none.
    pub(in crate::chat_ui) fn compaction_time(&self, ix: usize, cx: &App) -> Option<String> {
        let at = self.stamps.get(&ix).copied().or_else(|| self.terminal.read(cx).chat().and_then(|log| log.told_time(ix)))?;
        Some(clock_words(at, when::wall(), &crate::sessions::utc_offset))
    }

    /// Whether `Try again` stands on row `ix` (see `retry_stands`).
    fn compaction_can_retry(&self, ix: usize, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| retry_stands(log, ix))
    }

    /// `Try again` on a compaction that failed: the agent is asked for `/compact` once more, as if the person had written it.
    fn compact_again(&mut self, cx: &mut Context<Self>) {
        self.say_again("/compact".to_string(), Vec::new(), cx);
    }
}

/// The row of a note of a compaction.
pub(super) fn row(ix: usize, kind: Kind, theme: Theme, view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> AnyElement {
    match kind {
        Kind::Done { before, after } => done_row(ix, before.as_deref(), after.as_deref(), theme, view, window, cx),
        Kind::Failed { why } => failed_row(ix, why.as_deref(), theme, view, cx),
    }
}

/// A compaction that was done: its words, and a hairline across what is left of the line. The words stand as every note's do (a drag selects them and they are
/// copied with the rest), as wide as they are, and the way that says the most that leaves the hairline `RULE_ROOM` is the one that is drawn.
fn done_row(ix: usize, before: Option<&str>, after: Option<&str>, theme: Theme, view: &WeakEntity<ChatView>, window: &Window, cx: &App) -> AnyElement {
    let (room, seen, at) = view.read_with(cx, |this, cx| (this.note_room.get(), this.note_room.clone(), this.compaction_time(ix, cx))).unwrap_or_default();
    let ways = done_ways(before, after, at.as_deref());
    let line = ways
        .iter()
        .find(|way| room <= 0.0 || measured(window, way) + 2.0 * SLACK + RULE_ROOM <= room)
        .or(ways.last())
        .cloned()
        .unwrap_or_default();
    let ink = dim(theme);
    let words = div()
        .flex_initial()
        .min_w_0()
        .w(px(measured(window, &line) + 2.0 * SLACK))
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(&line)), theme, Some(ink), view));
    let rule = div().flex_1().min_w_0().h(px(1.0)).bg(design::row_rule(&theme, Tone::Ground));
    let line = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .child(named(words, move || format!("chat-note-{ix}")))
        .child(named(rule, move || format!("chat-compaction-rule-{ix}")));
    // A divider is a break in what is said: it has the air of one above and below, and does not hug the message that asked for it.
    div().w_full().relative().flex().flex_col().py(px(DIVIDER_AIR)).child(width_mark(&seen, view)).child(line).into_any_element()
}

/// A compaction that could not be done: ONE warm line, with the agent's reason after the words, and `Try again` at its end where it stands. The button hangs out
/// of the line as `Details` does, so that the line is as high with it as without it.
fn failed_row(ix: usize, why: Option<&str>, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let (seen, can_retry) = view.read_with(cx, |this, cx| (this.note_room.clone(), this.compaction_can_retry(ix, cx))).unwrap_or_default();
    let ink = warm(theme);
    let words = div()
        .flex_1()
        .min_w_0()
        .text_size(px(THREAD_META))
        .text_color(ink)
        .line_height(relative(1.5))
        .child(prose_view_inked(("chat-note", part_id(ix, 0)), SharedString::from(markdown_of(&failed_words(why))), theme, Some(ink), view));
    let retry = can_retry.then(|| out_of_the_line(div().mt(px(-LIFT)).child(retry_button(theme, view, cx)).into_any_element()));
    let line = div().w_full().flex().items_center().gap(px(S2)).child(named(words, move || format!("chat-note-{ix}"))).children(retry);
    div().w_full().relative().flex().flex_col().child(width_mark(&seen, view)).child(line).into_any_element()
}

/// The raised `Try again` that the other lines of a failure have, named `chat-compaction-retry`.
fn retry_button(theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
    let view = view.clone();
    named(
        error_button(Button::new("chat-compaction-retry").label(SharedString::from(tr!(chat_states::words::TRY_AGAIN).to_string())), theme, cx)
            .key_context(crate::controls::stop_context("chat-compaction-retry"))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| this.compact_again(cx)).ok();
            }),
        || "chat-compaction-retry".to_string(),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Command;

    fn done(before: &str, after: &str) -> Option<Kind> {
        Some(Kind::Done { before: Some(before.into()), after: Some(after.into()) })
    }

    /// The notes that the engine writes for a compaction are read as the two kinds, with the sizes as the agent wrote them, and the notes that only look like
    /// them are not.
    #[test]
    fn the_notes_that_the_engine_writes_are_read_as_what_they_say_and_nothing_else_is() {
        assert_eq!(kind_of("compacted: 84k -> 22k", false), done("84k", "22k"));
        assert_eq!(kind_of("compacted: 8.2k -> 900", false), done("8.2k", "900"));
        assert_eq!(kind_of("compacted: 1.2M -> 120k", false), done("1.2M", "120k"));
        assert_eq!(kind_of("compacted: 84k", false), Some(Kind::Done { before: Some("84k".into()), after: None }));
        assert_eq!(kind_of("compacted: 36.6k \u{2192} 7.7k tokens", false), done("36.6k", "7.7k"), "the words that the report with the sizes writes (`air.rs`)");
        assert_eq!(kind_of("Context compacted", false), Some(Kind::Done { before: None, after: None }));
        assert_eq!(kind_of("  Context compacted \n", false), Some(Kind::Done { before: None, after: None }));
        assert_eq!(kind_of("Context compaction failed", true), Some(Kind::Failed { why: None }));
        assert_eq!(
            kind_of("Context compaction failed: the summary was too long", true),
            Some(Kind::Failed { why: Some("the summary was too long".into()) })
        );
        assert_eq!(kind_of("Compaction failed: no room", true), Some(Kind::Failed { why: Some("no room".into()) }), "omp's own notice says the same");
        // What is not the engine's: the agent's summary in place of numbers, a word of the person's, a failure that is not a compaction's, a size that is not one.
        for (text, bad) in [
            ("The conversation so far was about tests.", false),
            ("compacted: the history", false),
            ("compacted: 84k -> lots", false),
            ("compacted: -> 22k", false),
            ("Context compacted twice", false),
            ("Context compaction failed", false),
            ("Context compacted", true),
            ("Compaction failed over", true),
            ("Compaction aborted", false),
            ("Compaction skipped", false),
            ("", false),
        ] {
            assert_eq!(kind_of(text, bad), None, "{text:?} bad={bad}");
        }
    }

    /// The divider has a way for every width: the fullest first, the time given up first, then the sizes, and the words alone at the end. Nothing is made up for a
    /// compaction that told no sizes, and no time is said that was not seen.
    #[test]
    fn the_divider_has_its_ways_from_the_fullest_to_the_words_alone() {
        assert_eq!(
            done_ways(Some("84k"), Some("22k"), Some("14:02")),
            ["Context compacted \u{b7} 84k \u{2192} 22k tokens \u{b7} 14:02", "Context compacted \u{b7} 84k \u{2192} 22k tokens", "Context compacted"]
        );
        assert_eq!(done_ways(Some("84k"), None, None), ["Context compacted \u{b7} from 84k tokens", "Context compacted"]);
        assert_eq!(done_ways(None, None, Some("Nov 8, 14:02")), ["Context compacted \u{b7} Nov 8, 14:02", "Context compacted"]);
        assert_eq!(
            done_ways(None, Some("7.7k"), Some("21:02")),
            ["Context compacted \u{b7} to 7.7k tokens \u{b7} 21:02", "Context compacted \u{b7} to 7.7k tokens", "Context compacted"]
        );
        assert_eq!(done_ways(None, None, None), ["Context compacted"]);
    }

    /// The warm line says the words and the reason, and a long reason is cut at a whole letter with a mark that it was cut.
    #[test]
    fn the_warm_line_says_the_reason_and_cuts_a_long_one_whole() {
        assert_eq!(failed_words(None), "Context compaction failed");
        assert_eq!(failed_words(Some("the summary was too long")), "Context compaction failed \u{b7} the summary was too long");
        let long = "a\u{301}".repeat(MOST_WHY + 20);
        let said = failed_words(Some(&long));
        assert!(said.ends_with('\u{2026}'), "{said:?}");
        assert!(said.matches('\u{301}').count() == MOST_WHY / 2 && said.ends_with("a\u{301}\u{2026}"), "the cut keeps each letter with its accent: {said:?}");
    }

    /// The stamp: a compaction that was done is stamped with its moment, one that failed is not (it says no time), and what was stamped before still is.
    #[test]
    fn the_stamp_goes_to_a_compaction_that_was_done_and_to_what_was_stamped_before() {
        let note = |text: &str, bad: bool| Item::Note { text: text.into(), bad };
        assert!(wears_a_time(&note("compacted: 84k -> 22k", false)));
        assert!(wears_a_time(&note("Context compacted", false)));
        assert!(!wears_a_time(&note("Context compaction failed: x", true)));
        assert!(!wears_a_time(&note("a note", false)));
        assert!(wears_a_time(&Item::Footer { how: chat::How::Fine, words: String::new(), secs: 1 }));
        assert!(wears_a_time(&Item::User { text: "go".into(), files: Vec::new(), queued: false }));
        assert!(!wears_a_time(&Item::User { text: "go".into(), files: Vec::new(), queued: true }));
        assert!(!wears_a_time(&Item::Said("hello".into())));
    }

    fn log_with(items: Vec<Item>) -> ChatLog {
        ChatLog { ready: true, commands: vec![Command { name: "compact".into(), about: String::new(), hint: None }], items: items.into(), ..ChatLog::default() }
    }

    fn said(text: &str) -> Item {
        Item::User { text: text.into(), files: Vec::new(), queued: false }
    }

    fn failed() -> Item {
        Item::Note { text: "Context compaction failed: too long".into(), bad: true }
    }

    /// `Try again` stands on the failure that is the last thing said about the context, while the agent is up and still and has a `/compact`; a message after it,
    /// a later compaction, a turn at work, a question, an agent that is gone and an agent with no `/compact` all take it away.
    #[test]
    fn try_again_stands_on_the_last_failure_while_the_agent_can_be_asked_and_never_otherwise() {
        let log = log_with(vec![said("go"), failed()]);
        assert!(retry_stands(&log, 1), "the last thing said, an agent that is up with a /compact");
        assert!(!retry_stands(&log, 0), "a row that is not a failure has nothing to try again");
        assert!(!retry_stands(&log, 9), "nor a row that is not there");

        assert!(!retry_stands(&log_with(vec![said("go"), failed(), said("go on")]), 1), "a message after it is the person's answer to it");
        let settled = Item::Note { text: "compacted: 84k -> 22k".into(), bad: false };
        assert!(!retry_stands(&log_with(vec![said("go"), failed(), settled]), 1), "a compaction after it settled it");
        assert!(retry_stands(&log_with(vec![said("go"), failed(), Item::Said("some words".into())]), 1), "words of the agent after it do not");

        let mut over = log_with(vec![said("go"), failed()]);
        over.over = true;
        assert!(!retry_stands(&over, 1));
        let mut not_ready = log_with(vec![said("go"), failed()]);
        not_ready.ready = false;
        assert!(!retry_stands(&not_ready, 1));
        let mut none = log_with(vec![said("go"), failed()]);
        none.commands.clear();
        assert!(!retry_stands(&none, 1), "an agent with no /compact could not be asked for one");
        let mut slash = log_with(vec![said("go"), failed()]);
        slash.commands = vec![Command { name: "/compact".into(), about: String::new(), hint: None }];
        assert!(retry_stands(&slash, 1), "the name with its slash is the same name");
    }
}
