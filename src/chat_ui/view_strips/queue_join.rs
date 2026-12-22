//! Messages that wait, combined into one before they are sent, and split apart again (the program's side is `acp/engine/joined.rs`).
//!
//! A person picks two or more lines of the queue that stand next to each other: with the pointer (Shift-click picks every line from the one picked first, Command-click or Control-click adds or
//! takes one, and `Select` in the menu of a line does the same for that line) or with the keys of the lines (`x` picks the line that is lit, `c` combines the picked ones, `u` splits a
//! combination, Escape puts the pick away before it shuts the card). The card then says what the combination would be, the first line of each message one under the other and the names of all
//! its files, and nothing is told to the program until `Combine` is pressed. A line is picked by the name that the program gave it (`chat::queue_join::QueueFact`), never by its place or its words:
//! two lines can say the same, and a place moves while the card is looked at. The window changes nothing of its own: the program answers with the lines that replace the picked ones, or with why
//! it would not (`Event::QueueRefused`), which is said once in a note.
//!
//! A combination shows how many messages it holds and is split with `Split` in its menu or `u`. Where its words were changed since (taken back and said again) a split asks first, for it puts the
//! change away.

use super::*;
use crate::chat::queue_join::{QueueFact, Why};
use crate::chat_ui::foot_row::{Kind, Slot};
use crate::reasons::{Reason, Spot};

/// How a press picks a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum How {
    /// The line is added to the picked ones where it stands next to them, taken out of them from its place on where it is one of them, and picked alone anywhere else.
    Toggle,
    /// Every line from the one that was picked first to this one.
    Range,
}

/// The lines that are picked, by their names, and the one that was picked first (the end of a range that Shift-click draws).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::chat_ui) struct Pick {
    ids: Vec<u64>,
    anchor: Option<u64>,
}

impl Pick {
    pub(in crate::chat_ui) fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The picked lines that are still there, in the order of the queue, where they stand next to each other among `names` (the name of each line, none for one that has none a window may use):
    /// where one is gone or another stands between them, none of them is picked any more.
    pub(in crate::chat_ui) fn standing(&self, names: &[Option<u64>]) -> Vec<u64> {
        let Some(rows) = self.ids.iter().map(|id| names.iter().position(|name| *name == Some(*id))).collect::<Option<Vec<usize>>>() else { return Vec::new() };
        let (Some(&first), Some(&last)) = (rows.iter().min(), rows.iter().max()) else { return Vec::new() };
        let whole: Vec<u64> = names[first..=last].iter().flatten().copied().collect();
        if whole.len() == last - first + 1 && whole.len() == self.ids.len() { whole } else { Vec::new() }
    }

    /// A press on the line called `id`, which stands among `names`.
    pub(in crate::chat_ui) fn pick(&mut self, id: u64, how: How, names: &[Option<u64>]) {
        self.ids = self.standing(names);
        let Some(row) = names.iter().position(|name| *name == Some(id)) else { return };
        let row_of = |id: &u64| names.iter().position(|name| *name == Some(*id));
        let span = self.ids.iter().filter_map(row_of).min().zip(self.ids.iter().filter_map(row_of).max());
        // The names of the lines from one row to another, where every one of them has a name a window may use.
        let among = |from: usize, to: usize| names[from..=to].iter().copied().collect::<Option<Vec<u64>>>();
        match (how, span) {
            (How::Toggle, Some((first, last))) if (first..=last).contains(&row) => {
                // Taken out: the first line goes alone; any other goes with the lines after it, so that what is left stands next to each other.
                let kept = if row == first { (first < last).then(|| among(first + 1, last)).flatten() } else { among(first, row - 1) };
                self.ids = kept.unwrap_or_default();
                self.anchor = self.ids.first().copied();
            }
            (How::Toggle, Some((first, last))) if row + 1 == first || row == last + 1 => {
                if let Some(ids) = among(first.min(row), last.max(row)) {
                    self.ids = ids;
                }
            }
            (How::Range, _) => {
                let from = self.anchor.as_ref().and_then(row_of).or(span.map(|(first, _)| first)).unwrap_or(row);
                match among(from.min(row), from.max(row)) {
                    Some(ids) => {
                        self.anchor = names[from];
                        self.ids = ids;
                    }
                    None => {
                        self.ids = vec![id];
                        self.anchor = Some(id);
                    }
                }
            }
            _ => {
                self.ids = vec![id];
                self.anchor = Some(id);
            }
        }
    }
}

/// What the menu of a line needs to know of how the line stands in the pick: its name, how many messages it holds, whether its words were changed, and whether it is picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct MenuJoin {
    pub id: u64,
    pub parts: u32,
    pub edited: bool,
    pub picked: bool,
}

/// The sentence of the note that says why the program would not combine or split, or none where the press was never meant to get that far (fewer than two lines).
pub(in crate::chat_ui) fn reason_of(split: bool, why: Why) -> Option<Reason> {
    if split {
        return match why {
            // A change that a split would put away is asked about (`queue_refusal_said`), never said.
            Why::Edited => None,
            Why::Sending => Some(Reason::QueueSplitSending),
            _ => Some(Reason::QueueSplitGone),
        };
    }
    match why {
        Why::Few => None,
        Why::Gone => Some(Reason::QueueJoinGone),
        Why::Apart => Some(Reason::QueueJoinApart),
        Why::Wake => Some(Reason::QueueJoinWake),
        Why::Sending => Some(Reason::QueueJoinSending),
        Why::Provider => Some(Reason::QueueJoinProvider),
        Why::Command => Some(Reason::QueueJoinCommand),
        Why::Edited => Some(Reason::QueueJoinEdited),
        Why::TooLong => Some(Reason::QueueJoinTooLong),
        Why::TooManyFiles => Some(Reason::QueueJoinTooManyFiles),
        Why::FileGone => Some(Reason::QueueJoinFileGone),
    }
}

/// How many messages of a combination the card names before it cuts the rest.
const PREVIEW_MESSAGES: usize = 5;

/// What the card says of the messages that would be combined: the first line of each, one under the other in the order they were said, the ones that have no words (a file alone) left out. Where
/// more of them have words than the card names, the last that fits ends in an ellipsis.
pub(in crate::chat_ui) fn combined_preview<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut lines: Vec<String> = texts.into_iter().filter_map(|text| text.lines().map(str::trim).find(|line| !line.is_empty()).map(str::to_string)).collect();
    if lines.len() > PREVIEW_MESSAGES {
        lines.truncate(PREVIEW_MESSAGES);
        if let Some(last) = lines.last_mut() {
            last.push('\u{2026}');
        }
    }
    lines
}

/// What a combination says of how many messages it was made of, at the right of its line: the words where the Thread has room, and the count alone where it has not, for there the line needs
/// the room for its own words.
pub(in crate::chat_ui) fn combined_figure(parts: u32, roomy: bool) -> String {
    if roomy { tr_f!("Combined: {n}", n = parts) } else { format!("\u{d7}{parts}") }
}

/// What the line of a combination says: the first line of each paragraph of its words, one after the other, so that every message in it shows and not the first alone. The words of a line that
/// has none say what `queued_summary` says.
pub(in crate::chat_ui) fn combined_summary(text: &str, files: usize) -> String {
    let said: Vec<&str> = text.split("\n\n").filter_map(|paragraph| paragraph.lines().map(str::trim).find(|line| !line.is_empty())).collect();
    if said.is_empty() { queued_summary(text, files) } else { said.join(" / ") }
}

/// The names of the files, one after the other, as the card says what a combination carries.
fn file_names(files: &[String]) -> String {
    files.iter().map(|file| std::path::Path::new(file).file_name().map_or_else(|| file.clone(), |name| name.to_string_lossy().into_owned())).collect::<Vec<_>>().join(", ")
}

/// The sign of a line that is picked: a check in the accent, which the grip of the pointer does not take the place of (the line is still taken by hand).
pub(in crate::chat_ui) fn picked_sign(n: usize, theme: Theme) -> AnyElement {
    named(
        div().flex().items_center().justify_center().size(px(thread_card::SIGN)).child(glyph(assets::CHECK, crate::controls::ICON_SMALL, crate::widgets::action_ink(theme))),
        move || format!("chat-queue-picked-sign-{n}"),
    )
    .into_any_element()
}

impl ChatView {
    /// What the program told of each line of its queue, for the lines that the Thread has it for: none for a line that has no name (it said none, or the rows are not what it told, as one that was
    /// moved here and is not yet answered).
    pub(in crate::chat_ui) fn queue_names(&self, cx: &App) -> Vec<Option<QueueFact>> {
        self.terminal.read(cx).chat().map(|log| log.queue_facts_by_row().into_iter().map(|fact| fact.filter(|fact| fact.id != 0).cloned()).collect()).unwrap_or_default()
    }

    fn queue_ids(&self, cx: &App) -> Vec<Option<u64>> {
        self.queue_names(cx).iter().map(|fact| fact.as_ref().map(|fact| fact.id)).collect()
    }

    /// The names of the lines that are picked now, in the order of the queue.
    pub(in crate::chat_ui) fn queue_picked(&self, cx: &App) -> Vec<u64> {
        self.queue_pick.standing(&self.queue_ids(cx))
    }

    /// A press on the line at `row` among those the engine holds, with the pointer or a key.
    pub(in crate::chat_ui) fn queue_pick_row(&mut self, row: usize, how: How, cx: &mut Context<Self>) {
        let ids = self.queue_ids(cx);
        let Some(id) = ids.get(row).copied().flatten() else { return };
        self.queue_pick_id(id, how, cx);
    }

    /// A press on the line called `id`.
    pub(in crate::chat_ui) fn queue_pick_id(&mut self, id: u64, how: How, cx: &mut Context<Self>) {
        let ids = self.queue_ids(cx);
        self.queue_pick.pick(id, how, &ids);
        self.queue_split_ask = None;
        cx.notify();
    }

    /// The pick is put away. Whether there was one.
    pub(in crate::chat_ui) fn queue_pick_clear(&mut self, cx: &mut Context<Self>) -> bool {
        let had = !self.queue_pick.is_empty() || self.queue_split_ask.is_some();
        self.queue_pick = Pick::default();
        self.queue_split_ask = None;
        if had {
            cx.notify();
        }
        had
    }

    /// `Combine`: the picked lines are asked to become one, by their names. They stay picked until the program has answered (the rows that it sends take their place), and where the question could not be told
    /// (the link is down: `tell` said so) nothing is lost.
    pub(in crate::chat_ui) fn queue_combine(&mut self, cx: &mut Context<Self>) {
        let ids = self.queue_picked(cx);
        if ids.len() < 2 {
            return;
        }
        if self.tell(&chat::Input::QueueJoin { ids }, cx) {
            self.queue_pick = Pick::default();
        }
        cx.notify();
    }

    /// `Split` on the combination called `id`: it is asked to become the messages that it was made of, where it was; where its words were changed the card asks first (`queue_split_confirmed`).
    pub(in crate::chat_ui) fn queue_split(&mut self, id: u64, edited: bool, cx: &mut Context<Self>) {
        if edited {
            self.queue_pick = Pick::default();
            self.queue_split_ask = Some(id);
            cx.notify();
            return;
        }
        self.tell(&chat::Input::QueueSplit { id, discard: false }, cx);
        cx.notify();
    }

    /// `Split` on the card that asked: the change of the words is let go.
    pub(in crate::chat_ui) fn queue_split_confirmed(&mut self, id: u64, cx: &mut Context<Self>) {
        self.queue_split_ask = None;
        self.tell(&chat::Input::QueueSplit { id, discard: true }, cx);
        cx.notify();
    }

    /// The combination that the keyboard is on, split or asked about (the key `u`).
    pub(in crate::chat_ui) fn queue_split_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let fact = self.queue_names(cx).get(row).cloned().flatten();
        if let Some(fact) = fact.filter(|fact| fact.parts >= 2) {
            self.queue_split(fact.id, fact.edited, cx);
        }
    }

    /// What the program said when it would not combine or split, once, in the Thread's note. A split that would put a change away is asked about, as the card of `Split` does.
    pub(in crate::chat_ui) fn queue_refusal_said(&mut self, cx: &mut Context<Self>) {
        let Some((seq, split, why, id)) = self.terminal.read(cx).chat().and_then(|log| log.queue_refusal()) else { return };
        if seq <= self.queue_refusal_seq {
            return;
        }
        self.queue_refusal_seq = seq;
        if split && why == Why::Edited {
            self.queue_split_ask = Some(id);
            cx.notify();
            return;
        }
        if let Some(reason) = reason_of(split, why) {
            self.queue_said_once(reason.at(Spot::Note), cx);
        }
    }

    /// A quiet word of the window's own, not twice in a row. The lines that wait stand last in the Thread, so the word that was said last is the last row that is not one of them.
    fn queue_said_once(&mut self, words: &str, cx: &mut Context<Self>) {
        let again = self.terminal.read(cx).chat().is_some_and(|log| {
            let last = log.items.iter().rev().find(|item| !matches!(item, Item::User { queued: true, .. }));
            last.is_some_and(|last| matches!(last, Item::Note { text, bad: false } if text == words))
        });
        if !again {
            self.quiet(words, cx);
        }
    }

    /// A press on a line of a menu is away from the card as far as the card can tell, and it shuts the card once the press has done what it was for (`shut_by_a_press_away`). A person who picks a line
    /// or splits one is not done with the lines, so the card is put back after that shut, in the same turn of the loop and before anything is drawn: nothing is seen to close.
    pub(in crate::chat_ui) fn queue_card_stays(cx: &mut App, view: &WeakEntity<ChatView>) {
        let view = view.clone();
        cx.defer(move |cx| {
            cx.defer(move |cx| {
                view.update(cx, |this, cx| {
                    if !this.pills.foot.hold.is_open(Kind::Queue) {
                        this.foot_toggle(Slot::Chip(Kind::Queue), cx);
                    }
                })
                .ok();
            });
        });
    }

    /// What the card says over the lines that wait while some are picked: what their combination would say and carry, with `Combine` and `Cancel`; with one picked, what to do next. Where a combination
    /// whose words were changed is to be split, the question that asks first. None where nothing is picked and nothing is asked.
    pub(in crate::chat_ui) fn queue_pick_card(&self, rows: &[(usize, String, Vec<String>)], picked: &[usize], cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let line = || div().w_full().px(px(thread_card::SIDE)).pb(px(S1)).text_size(px(thread_card::FIGURE)).line_height(px(thread_card::LINE));
        let buttons = |n: usize, go: Option<(&'static str, &'static str)>, cancel: &'static str, on_go: Box<dyn Fn(&mut ChatView, &mut Context<ChatView>)>, on_cancel: Box<dyn Fn(&mut ChatView, &mut Context<ChatView>)>| {
            let mut row = div().w_full().flex().items_center().justify_end().gap(px(S1));
            if let Some((label, name)) = go {
                let view = view.clone();
                let go = thread_card::action(("queue-join-go", n), name, label, theme.text).on_click(move |_: &ClickEvent, _, cx| {
                    view.update(cx, |this, cx| on_go(this, cx)).ok();
                });
                row = row.child(named(go, move || name.to_string()));
            }
            let view = view.clone();
            let no = thread_card::action(("queue-join-cancel", n), "queue-join-cancel", cancel, dim(theme)).on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| on_cancel(this, cx)).ok();
            });
            row.child(named(no, || "queue-join-cancel".to_string()))
        };
        if let Some(id) = self.queue_split_ask {
            let words = line().text_color(dim(theme)).child(SharedString::from(tr!("Its words were changed. Splitting brings back the messages it was made of and drops the change.")));
            let ask = buttons(
                1,
                Some((tr!("Split apart"), "queue-split-go")),
                tr!("Keep"),
                Box::new(move |this, cx| this.queue_split_confirmed(id, cx)),
                Box::new(|this, cx| {
                    this.queue_pick_clear(cx);
                }),
            );
            return Some(named(div().w_full().flex().flex_col().child(words).child(line().child(ask)), || "chat-queue-split-ask".to_string()).into_any_element());
        }
        let count = picked.len();
        if count == 0 {
            return None;
        }
        let cancel = Box::new(|this: &mut ChatView, cx: &mut Context<ChatView>| {
            this.queue_pick_clear(cx);
        });
        if count == 1 {
            // The hint and the way out share one line, and the hint is the one that is cut where the line is short.
            let hint = div().flex_1().min_w_0().truncate().text_color(dim(theme)).child(SharedString::from(tr!("Pick the message next to it to combine them")));
            let bar = div().flex_none().child(buttons(0, None, tr!("Cancel"), Box::new(|_, _| {}), cancel));
            return Some(named(line().flex().items_center().gap(px(S1)).child(hint).child(bar), || "chat-queue-pick-hint".to_string()).into_any_element());
        }
        let chosen: Vec<&(usize, String, Vec<String>)> = picked.iter().filter_map(|n| rows.get(*n)).collect();
        let firsts = combined_preview(chosen.iter().map(|(_, text, _)| text.as_str()));
        let files: Vec<String> = chosen.iter().flat_map(|(_, _, files)| files.iter().cloned()).collect();
        let title = line().text_color(theme.text).font_weight(crate::theme::medium()).child(SharedString::from(tr_n!(count, "Combine {n} message", "Combine {n} messages")));
        let preview = (!firsts.is_empty()).then(|| {
            let lines = firsts.into_iter().map(|words| div().w_full().truncate().child(SharedString::from(words)));
            named(line().text_color(dim(theme)).flex().flex_col().children(lines), || "chat-queue-join-words".to_string())
        });
        let carries = (!files.is_empty()).then(|| {
            let said = format!("{}: {}", tr_n!(files.len(), "{n} file", "{n} files"), file_names(&files));
            named(line().text_color(dim(theme)).truncate().child(SharedString::from(said)), || "chat-queue-join-files".to_string())
        });
        let bar = buttons(
            0,
            Some((tr!("Combine"), "queue-join-go")),
            tr!("Cancel"),
            Box::new(|this, cx| this.queue_combine(cx)),
            cancel,
        );
        Some(named(div().w_full().flex().flex_col().child(title).children(preview).children(carries).child(line().child(bar)), || "chat-queue-join".to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(ids: &[u64]) -> Vec<Option<u64>> {
        ids.iter().map(|id| (*id != 0).then_some(*id)).collect()
    }

    #[test]
    fn the_line_of_a_combination_says_each_of_its_messages_in_the_order_they_were_said() {
        let said = combined_summary("two\n\nthree and more\nlines\n\n\u{56db}", 0);
        let at = |words: &str| said.find(words).unwrap_or_else(|| panic!("{words} is in {said:?}"));
        assert!(at("two") < at("three and more") && at("three and more") < at("\u{56db}"), "{said:?}");
        assert!(!said.contains("lines") && !said.contains('\n'), "a message says its first line, in one line: {said:?}");
        assert_eq!(combined_summary("only", 0), "only");
        assert_eq!(combined_summary("", 2), queued_summary("", 2), "a combination of files alone says how many");
    }

    #[test]
    fn pressing_a_line_picks_it_and_the_next_press_next_to_it_adds_it() {
        let rows = names(&[11, 12, 13, 14]);
        let mut pick = Pick::default();
        pick.pick(12, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [12]);
        pick.pick(13, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [12, 13]);
        pick.pick(11, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [11, 12, 13], "above the first is next to it as well");
    }

    #[test]
    fn a_press_on_a_line_that_is_not_next_to_the_pick_starts_the_pick_again() {
        let rows = names(&[11, 12, 13, 14]);
        let mut pick = Pick::default();
        pick.pick(11, How::Toggle, &rows);
        pick.pick(14, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [14], "a gap would be combined across lines that are left out, so the pick begins at the new line");
    }

    #[test]
    fn a_press_on_a_picked_line_takes_it_out_and_what_is_left_stands_next_to_each_other() {
        let rows = names(&[11, 12, 13, 14]);
        let mut pick = Pick::default();
        pick.pick(11, How::Toggle, &rows);
        pick.pick(12, How::Toggle, &rows);
        pick.pick(13, How::Toggle, &rows);
        pick.pick(13, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [11, 12], "the last is taken out alone");
        pick.pick(11, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [12], "so is the first");
        pick.pick(12, How::Toggle, &rows);
        assert!(pick.standing(&rows).is_empty(), "the one that is left, taken out, leaves nothing picked");
        assert!(pick.is_empty());
        for id in [11, 12, 13] {
            pick.pick(id, How::Toggle, &rows);
        }
        pick.pick(12, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [11], "a line in the middle takes those after it with it");
    }

    #[test]
    fn a_range_runs_from_the_line_that_was_picked_first_in_either_direction() {
        let rows = names(&[11, 12, 13, 14, 15]);
        let mut pick = Pick::default();
        pick.pick(13, How::Toggle, &rows);
        pick.pick(15, How::Range, &rows);
        assert_eq!(pick.standing(&rows), [13, 14, 15]);
        pick.pick(11, How::Range, &rows);
        assert_eq!(pick.standing(&rows), [11, 12, 13], "the anchor stays where the pick began");
    }

    #[test]
    fn a_range_over_a_line_that_has_no_name_picks_only_the_line_pressed() {
        let rows = names(&[11, 0, 13]);
        let mut pick = Pick::default();
        pick.pick(11, How::Toggle, &rows);
        pick.pick(13, How::Range, &rows);
        assert_eq!(pick.standing(&rows), [13]);
    }

    #[test]
    fn a_pick_whose_lines_moved_apart_or_left_stands_for_none() {
        let mut pick = Pick::default();
        let rows = names(&[11, 12, 13]);
        pick.pick(11, How::Toggle, &rows);
        pick.pick(12, How::Toggle, &rows);
        assert_eq!(pick.standing(&names(&[11, 13, 12])), Vec::<u64>::new(), "another line came between them");
        assert_eq!(pick.standing(&names(&[12, 13])), Vec::<u64>::new(), "one of them left");
        assert_eq!(pick.standing(&names(&[12, 11, 13])), [12, 11], "the order is the queue's, whatever order they were picked in");
    }

    #[test]
    fn two_lines_that_say_the_same_are_two_picks() {
        // The names are the lines' own: the same words on two lines never make one of them the other.
        let rows = names(&[21, 22]);
        let mut pick = Pick::default();
        pick.pick(22, How::Toggle, &rows);
        assert_eq!(pick.standing(&rows), [22]);
        assert!(pick.standing(&names(&[21, 23])).is_empty(), "a line with another name in the place is not the picked one");
    }

    #[test]
    fn the_card_names_each_message_by_its_first_line_in_order_and_leaves_out_a_file_alone() {
        assert_eq!(combined_preview(["one", "", "two\nmore", "  ", "\n\u{56db}"]), ["one", "two", "\u{56db}"]);
        assert_eq!(combined_preview(["one"]), ["one"]);
        assert!(combined_preview([]).is_empty());
    }

    #[test]
    fn a_list_that_is_too_long_for_the_card_is_cut_after_the_last_that_fits_with_a_mark_of_it() {
        let many: Vec<String> = (1..=PREVIEW_MESSAGES + 3).map(|n| format!("m{n}")).collect();
        let shown = combined_preview(many.iter().map(String::as_str));
        assert_eq!(shown.len(), PREVIEW_MESSAGES);
        assert_eq!(shown.first().map(String::as_str), Some("m1"));
        let last = shown.last().cloned().unwrap_or_default();
        assert!(last.starts_with(&format!("m{PREVIEW_MESSAGES}")) && last.ends_with('\u{2026}'), "the last that fits says that more follow: {shown:?}");
        let fits: Vec<String> = (1..=PREVIEW_MESSAGES).map(|n| format!("m{n}")).collect();
        assert_eq!(combined_preview(fits.iter().map(String::as_str)), fits, "what fits is not marked");
    }

    #[test]
    fn where_the_thread_is_narrow_the_figure_of_a_combination_keeps_the_count_and_is_the_shorter() {
        let (roomy, narrow) = (combined_figure(3, true), combined_figure(3, false));
        assert!(roomy.contains('3') && narrow.contains('3'), "both say how many: {roomy:?} {narrow:?}");
        assert!(narrow.chars().count() < roomy.chars().count(), "the narrow one leaves the room to the words: {roomy:?} {narrow:?}");
    }

    #[test]
    fn a_refusal_that_is_no_news_to_a_person_says_nothing_and_each_other_has_its_sentence() {
        assert_eq!(reason_of(false, Why::Few), None);
        for why in [Why::Gone, Why::Apart, Why::Wake, Why::Sending, Why::Provider, Why::Command, Why::Edited, Why::TooLong, Why::TooManyFiles, Why::FileGone] {
            assert!(reason_of(false, why).is_some(), "{why:?} of a combining has a sentence");
        }
        assert_eq!(reason_of(true, Why::Sending), Some(Reason::QueueSplitSending));
        assert_eq!(reason_of(true, Why::Gone), Some(Reason::QueueSplitGone));
        assert_eq!(reason_of(true, Why::Edited), None, "a change that a split would put away is asked about, not said");
    }
}
