//! What the review draws that is not a line of a change: the card of a note that was put down and the place where one is written, the bar that says how many lines are picked, the switch of the
//! head between one under the other and side by side, and what an agent is told of lines that were picked out.
//!
//! Cursio keeps what it read of a file as its own `diff::Diff`; the comments, the pieces that go to an agent and the way a comment follows its line all stand on that, and the rows are drawn
//! by `rows` for every card of the list (`cards`).

use super::*;
use crate::config::DiffView;
use crate::config_edit::Setting;
use crate::design::{Form, Shaped, Surface as _};

/// The most lines of a selection that are handed to an agent; what is past them is said as a number.
const MOST_SELECTED: usize = 400;

/// What an agent is told of lines picked out of a change: the head of each hunk they are in, and the lines. Not more of them
/// than an agent is given in one go, and of each line not more than `diff::MOST_SENT_LINE` characters.
pub(super) fn selection_for_agent(path: &str, shown: &diff::Diff, lines: &[(usize, usize)]) -> String {
    let block = block_of(shown, lines);
    diff::fenced(&format!("This part of a change in `{}` (git diff):\n", diff::plain(path, diff::MOST_SENT_LINE)), block.text, block.cut)
}

/// What went into the block of a selection: its text, how many lines were cut at `diff::MOST_SENT_LINE`, and which lines (hunk and line) it holds, in order.
struct Block {
    text: String,
    cut: usize,
    went: Vec<(usize, usize)>,
}

/// The block of lines picked out of a change: the head of each hunk they are in, and the lines. Not more of them than an agent is given in one go (`MOST_SELECTED`); what is past them
/// is said as a number.
fn block_of(shown: &diff::Diff, lines: &[(usize, usize)]) -> Block {
    let mut text = String::new();
    let (mut head, mut cut) = (None, 0);
    let mut went = Vec::new();
    for &(hunk_ix, line_ix) in lines {
        let Some(hunk) = shown.hunks.get(hunk_ix) else { continue };
        let Some(line) = hunk.lines.get(line_ix) else { continue };
        if went.len() == MOST_SELECTED {
            break;
        }
        if head != Some(hunk_ix) {
            text.push_str(&diff::plain(&hunk.head, diff::MOST_QUOTED));
            text.push('\n');
            head = Some(hunk_ix);
        }
        text.push_str(&diff::sent_line(line, &mut cut));
        went.push((hunk_ix, line_ix));
    }
    if lines.len() > went.len() {
        text.push_str(&format!("... and {} more lines\n", lines.len() - went.len()));
    }
    Block { text, cut, went }
}

/// What an agent is told of lines picked out of what separates two commits in a file: both commits whole, in the order the change goes (`from` first), the file, and the numbers of the
/// lines on the side they belong to: a line that was taken out is a line of the first commit, one that was put in is a line of the second, and one that stands is a line of both. Only the
/// lines that went are numbered, and a side with none is not said. A file that was renamed is at another path in the first commit: `was` is that path, and the first side says it after the
/// commit, so that its numbers are looked for in the file where it stood and not in a path that the first commit does not have.
pub(super) fn selection_between(path: &str, was: Option<&str>, shown: &diff::Diff, lines: &[(usize, usize)], from: &str, to: &str) -> String {
    let block = block_of(shown, lines);
    let (mut before, mut after) = (Vec::new(), Vec::new());
    for &(hunk_ix, line_ix) in &block.went {
        let line = &shown.hunks[hunk_ix].lines[line_ix];
        match line.side {
            diff::Side::Context => {
                before.extend(line.old);
                after.extend(line.new);
            }
            diff::Side::Removed => before.extend(line.old),
            diff::Side::Added => after.extend(line.new),
            diff::Side::Note => {}
        }
    }
    let mut told = format!("This part of the change in `{}` between two commits (git diff {from} {to}):\n", diff::plain(path, diff::MOST_SENT_LINE));
    let stood = was.filter(|was| *was != path).map(|was| format!(" (`{}`)", diff::plain(was, diff::MOST_SENT_LINE))).unwrap_or_default();
    if let Some((one, runs)) = line_runs(before) {
        told.push_str(&if one { format!("Before, in {from}{stood}: line {runs}\n") } else { format!("Before, in {from}{stood}: lines {runs}\n") });
    }
    if let Some((one, runs)) = line_runs(after) {
        told.push_str(&if one { format!("After, in {to}: line {runs}\n") } else { format!("After, in {to}: lines {runs}\n") });
    }
    diff::fenced(&told, block.text, block.cut)
}

/// The numbers of lines as an agent reads them, in runs: `5`, `5-8`, `5, 8-9`, and whether it is one line only. None where there are none.
fn line_runs(mut numbers: Vec<usize>) -> Option<(bool, String)> {
    numbers.sort_unstable();
    numbers.dedup();
    let mut runs: Vec<String> = Vec::new();
    let mut at = 0;
    while at < numbers.len() {
        let mut end = at;
        while end + 1 < numbers.len() && numbers[end + 1] == numbers[end] + 1 {
            end += 1;
        }
        runs.push(if end == at { numbers[at].to_string() } else { format!("{}-{}", numbers[at], numbers[end]) });
        at = end + 1;
    }
    (!numbers.is_empty()).then(|| (numbers.len() == 1, runs.join(", ")))
}

/// What a click on a button of a card does.
pub(super) type Does = Box<dyn Fn(&ClickEvent, &mut Window, &mut gpui_kit::App)>;

/// How a note stands with the agent: not told to one yet, handed over (the card says to whom and when), or handed over and written over since
/// (b2081: a note stays on its line after it went, and says so).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mood {
    New,
    Sent,
    Edited,
}

/// What the card of a note says, as words (`note_facts`); `note_row` only draws them.
#[derive(Clone, Debug)]
pub(super) struct NoteFacts {
    /// What the person wrote.
    pub(super) words: String,
    /// Where it is, `line 5`; nothing where the line is not known.
    pub(super) place: String,
    pub(super) mood: Mood,
    /// How it stands on the head line of the card: `added · 16:02`, `edited, not added`; nothing for a note that is new. It does not say to whom: the line is short, and a name that
    /// the line cut in the middle (`added to Clau…`) told less than none (the bar above says the review went).
    pub(super) state: String,
    /// The same with the name of the agent it went to, `added to Alpha · 16:02`, for the tip of the state; nothing where the state says it all.
    pub(super) state_whole: String,
}

/// The hours and minutes of a moment where the person is (`16:02`), as a card says when a note went.
pub(super) fn clock_of(at: std::time::SystemTime) -> String {
    let since = at.duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    let day = (since + crate::sessions::utc_offset(at)).rem_euclid(86_400);
    format!("{:02}:{:02}", day / 3_600, day % 3_600 / 60)
}

/// The words of a note's card, from the note and what was done with it.
pub(super) fn note_facts(comment: &diff::Comment) -> NoteFacts {
    let place = match comment.number() {
        Some((number, false)) => tr_f!("line {number}", number = number),
        Some((number, true)) => tr_f!("old line {number}", number = number),
        None => String::new(),
    };
    let (mood, state, state_whole) = match &comment.sent {
        diff::Sent::Not => (Mood::New, String::new(), String::new()),
        diff::Sent::To { who, at } => {
            (Mood::Sent, tr_f!("added · {time}", time = clock_of(*at)), tr_f!("added to {who} · {time}", who = who, time = clock_of(*at)))
        }
        diff::Sent::Edited => (Mood::Edited, tr!("edited, not added").to_string(), String::new()),
    };
    NoteFacts { words: comment.said.clone(), place, mood, state, state_whole }
}

/// A note that was put down, as a card under its line (b2081, N26): that it is yours and where, how it stands with the agent (a dot, and in
/// words: sent to whom and when, or written over since and not sent), its words, and what can be done with it: `Edit` and `Remove`, and `Add to
/// prompt` where it was written over after it went. `left` is how far in it starts. The card is neutral: a state is told by its dot and words.
pub(super) fn note_row(
    theme: Theme,
    ix: usize,
    facts: &NoteFacts,
    left: f32,
    edit: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    remove: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    add: Option<Does>,
) -> gpui_kit::AnyElement {
    // The dot is the colour of the state, its words the one that reads as text (`ok`, `warn`); a note that is new says nothing of the kind.
    let (dot, ink) = match facts.mood {
        Mood::New => (None, theme.text_dim),
        Mood::Sent => (Some(theme.done), theme.ok),
        Mood::Edited => (Some(theme.waiting), theme.warn),
    };
    let head = div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(11.5))
        .children(dot.map(|colour| widgets::dot(colour, 6.0)))
        .child(div().flex_none().font_weight(crate::theme::medium()).text_color(theme.text).child(tr!("Your comment")))
        .children((!facts.place.is_empty()).then(|| div().flex_none().text_color(theme.text_faint).child(SharedString::from(facts.place.clone()))))
        .children((!facts.state.is_empty()).then(|| {
            let state = div().id(("peek-comment-state", ix)).min_w_0().truncate().text_color(ink).child(SharedString::from(facts.state.clone()));
            // The name of the agent that got the note is what the head line gave up for room: it is in the tip.
            match facts.state_whole.is_empty() {
                true => state,
                false => state.tooltip(widgets::tip_of(facts.state_whole.clone(), None, theme)),
            }
        }))
        .child(div().flex_1())
        .child(probe::named(
            small_button(("peek-comment-edit", ix), tr!("Edit"), false, theme).on_click(edit),
            move || format!("peek-comment-edit-{ix}"),
        ))
        .child(probe::named(
            small_button(("peek-comment-x", ix), tr!("Remove"), false, theme).on_click(remove),
            move || format!("peek-comment-x-{ix}"),
        ));
    let body = div()
        .w_full()
        .flex()
        .items_end()
        .gap(px(8.0))
        .child(div().flex_1().min_w_0().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(facts.words.clone())))
        .children(add.map(|add| {
            probe::named(
                small_button(("peek-comment-again", ix), tr!("Add to prompt"), true, theme).tooltip(widgets::tip(tr!("Add the changed comment to the prompt again"), None, None, theme)).on_click(add),
                move || format!("peek-comment-again-{ix}"),
            )
        }));
    div()
        .flex_none()
        .w_full()
        .pl(px(left))
        .pr(px(14.0))
        .py(px(3.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .px(px(12.0))
                .py(px(8.0))
                .shaped(Form::Control)
                .bg(theme.card)
                // The one rim token, mixed into the card's own fill: no alpha is laid over the box.
                .edged(theme.outline_of(theme.card))
                .child(head)
                .child(body),
        )
        .into_any_element()
}

/// The place for a comment, under the line it is about.
pub(super) fn composer_row(
    theme: Theme,
    field: Option<Entity<Field>>,
    left: f32,
    add: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    leave: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> gpui_kit::AnyElement {
    let Some(field) = field else {
        return div().into_any_element();
    };
    div()
        .flex_none()
        .w_full()
        .pl(px(left))
        .pr(px(14.0))
        .py(px(4.0))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.0))
                .pl(px(10.0))
                .pr(px(6.0))
                .py(px(6.0))
                .border_l_2()
                // accent: owed — the composer band in the diff view has an accent edge (B6)
                .border_color(theme.accent)
                // accent: owed — the composer band in the diff view has an accent tint (B6)
                .bg(theme.accent.opacity(0.08))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(controls::CONTROL))
                        .px(px(10.0))
                        .flex()
                        .items_center()
                        .shaped(Form::Chip)
                        .bg(theme.chip)
                        .border_1()
                        // accent: owed — the box a comment is written in has an accent edge (B6)
                        .border_color(theme.accent.opacity(0.55))
                        .child(field),
                )
                // A press on either button leaves the keyboard in the place of the comment, as a press on a button of the library does: the press that takes it away reads, in the frame that is
                // drawn before the let-go, as the place being left (`card_keep_keyboard`), and the click that follows would find no comment being written and put nothing down.
                .child(probe::named(
                    small_button("peek-comment-add", tr!("Add"), true, theme)
                        .tooltip(widgets::tip(tr!("Add the comment"), None, Some(tr!("Enter").to_string()), theme))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(add),
                    || "peek-comment-add".to_string(),
                ))
                .child(probe::named(
                    small_button("peek-comment-leave", tr!("Cancel"), false, theme)
                        .tooltip(widgets::tip(tr!("Cancel"), None, Some(tr!("Esc").to_string()), theme))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(leave),
                    || "peek-comment-leave".to_string(),
                )),
        )
        .into_any_element()
}

impl Workspace {
    /// The head's switch: one under the other, or side by side. It is written in the config, where it is remembered, and every card is measured again, for the rows of a change are other ones.
    pub(super) fn kit_view(&mut self, view: DiffView, cx: &mut Context<Self>) {
        if self.config.diff_view == view {
            return;
        }
        self.config.diff_view = view;
        let change = Change::Set { table: "", key: "diff_view", value: Setting::Text(view.word().to_string()) };
        if let Err(problem) = config_edit::save(&[change]) {
            eprintln!("cursio: {problem}");
        }
        if let Some(pile) = self.files.card.pile.as_ref() {
            pile.list.remeasure_items(0..pile.entries.len());
        }
        cx.notify();
    }

    /// The lines of the change that are picked out, as (piece, line): all of them after Command-A, or the range that was pressed and gone on from by the numbers of the lines (`pick`).
    pub(super) fn kit_selection(&self) -> Vec<(usize, usize)> {
        let Some(peek) = self.files.card.peek.as_ref() else { return Vec::new() };
        let Looked::Shown(shown) = &peek.state else { return Vec::new() };
        if peek.all {
            return super::select_all::every_line(shown);
        }
        match peek.draw.pick {
            Some(pick) => super::select_all::every_line(shown).into_iter().filter(|&at| pick.has(at)).collect(),
            None => Vec::new(),
        }
    }

    /// The picked lines are put on the line of an agent, for it to be told of them, and the keyboard goes back.
    pub(super) fn kit_send_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.hunk_target(cx);
        if target == Target::Nowhere {
            cx.emit(WorkspaceEvent::Tell(tr!(NOT_HERE).to_string()));
            return;
        }
        let lines = self.kit_selection();
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        if lines.is_empty() {
            return;
        }
        let text = match peek.compare.as_ref() {
            Some((from, to)) => self.told_where_the_pair_is(selection_between(&peek.path, peek.from.as_deref(), shown, &lines, from, to), peek.root.as_path(), from, to),
            None => self.told_where_it_is(selection_for_agent(&peek.path, shown, &lines), peek.root.as_path()),
        };
        if target == Target::Agent {
            self.send_to_agent(Send::Hunk(text), window, cx);
        } else if self.paste_into_focused_or_chat(&text, window, cx) {
            self.close_peek(window, cx);
        }
    }

    /// The picked lines are let go of.
    pub(super) fn kit_clear(&mut self, cx: &mut Context<Self>) {
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.all = false;
            peek.draw.pick = None;
            peek.draw.dragging = false;
        }
        cx.notify();
    }

    /// The switch in the head: one under the other, or side by side. Each choice is a stop of the Tab key, as the choices of the switch of
    /// the panel at the right are.
    pub(super) fn view_toggle(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let view = self.config.diff_view;
        let choice = |id: &'static str, label: &'static str, this: DiffView, cx: &mut Context<Self>| {
            let segment = probe::named(
                controls::segment(id, label, view == this, theme)
                    .on_click(cx.listener(move |this_one, _: &ClickEvent, _, cx| this_one.kit_view(this, cx))),
                move || id.to_string(),
            );
            self.card_stop(id, segment, Form::Chip.corner(), window, cx, move |this_one, _, cx| this_one.kit_view(this, cx))
        };
        probe::named(
            controls::segmented(theme)
                .child(choice("peek-unified", tr!("Unified"), DiffView::Unified, cx))
                .child(choice("peek-split", tr!("Split"), DiffView::Split, cx)),
            || "peek-mode-toggle".to_string(),
        )
    }

    /// Under the head, while lines are picked out: how many, and the button that hands them to the agent in front.
    pub(super) fn selection_bar(&self, count: usize, target: Target, words: &str, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let help = match target {
            Target::Agent => (self.add_to_agent(Adds::Lines, cx), tr!("Nothing is sent: add your question, then send it")),
            Target::Line => (tr!("Add these lines to the command line").to_string(), tr!("They are not run: they wait there for you")),
            Target::Nowhere => (tr!("The pane in front would run them as commands").to_string(), tr!("Bring an agent in front")),
        };
        div()
            .flex_none()
            .h(px(BAR))
            .pl(px(controls::MD))
            .pr(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .border_b_1()
            .border_color(theme.overlay_border)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(SECOND))
                    .text_color(theme.text_dim)
                    .child(picked_words(count)),
            )
            .child(div().flex_1())
            .child(probe::named(
                small_button("peek-selection-clear", tr!("Clear"), false, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.kit_clear(cx))),
                || "peek-selection-clear".to_string(),
            ))
            .child(probe::named(
                small_button("peek-selection-copy", tr!("Copy"), false, theme)
                    .tooltip(widgets::tip(tr!("Copy the picked lines"), Some(tr!("Their text, a line to a line, as the file has it")), Some(pick::copy_keys().to_string()), theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.peek_copy(cx);
                    })),
                || "peek-selection-copy".to_string(),
            ))
            .child(probe::named(
                self.send_pill("peek-send-selection", words, target, help)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.kit_send_selection(window, cx))),
                || "peek-send-selection".to_string(),
            ))
    }
}

/// What the bar under the head says of the lines that are picked out: how many, with the thousands told apart from 1,000 (b205).
fn picked_words(count: usize) -> String {
    tr_n!(count, "{count} line picked", "{count} lines picked", count = crate::diff::thousands(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "diff --git a/lib.txt b/lib.txt\nindex 1..2 100644\n--- a/lib.txt\n+++ b/lib.txt\n\
        @@ -1,6 +1,6 @@\n line 01\n line 02\n-line 03\n+line 03 changed\n line 04\n line 05\n line 06\n\
        @@ -18,6 +18,7 @@ line 17\n line 18\n line 19\n line 20\n+line 20a added\n line 21\n line 22\n line 23\n\
        @@ -32,7 +33,7 @@ line 31\n line 32\n line 33\n line 34\n-line 35\n+line 36 changed\n line 36\n line 37\n line 38\n";

    fn shown() -> diff::Diff {
        diff::parse(PATCH)
    }

    #[test]
    fn the_bar_under_the_head_says_how_many_lines_are_picked_with_the_thousands_told_apart() {
        assert_eq!(picked_words(1), "1 line picked");
        assert_eq!(picked_words(12), "12 lines picked");
        assert_eq!(picked_words(999), "999 lines picked");
        // b205: a count from 1,000 has its thousands told apart, as every count of the window has (a whole file of a diff can be picked).
        assert_eq!(picked_words(1234), "1,234 lines picked");
    }

    #[test]
    fn lines_picked_out_are_told_with_the_head_of_their_hunk() {
        let shown = shown();
        let told = selection_for_agent("lib.txt", &shown, &[(0, 1), (0, 2), (0, 3), (0, 4)]);
        assert_eq!(
            told,
            "This part of a change in `lib.txt` (git diff):\n```diff\n@@ -1,6 +1,6 @@\n line 02\n-line 03\n+line 03 changed\n line 04\n```\n"
        );
        let two = selection_for_agent("lib.txt", &shown, &[(0, 6), (1, 0)]);
        assert!(two.contains("@@ -1,6 +1,6 @@\n line 06\n@@ -18,6 +18,7 @@ line 17\n line 18\n"), "{two}");
        let all = vec![(0, 0); MOST_SELECTED + 5];
        assert!(selection_for_agent("lib.txt", &shown, &all).contains("... and 5 more lines"));
    }

    #[test]
    fn lines_picked_out_are_cut_like_the_lines_of_a_hunk_and_a_line_that_is_a_fence_does_not_end_them() {
        let line = |side, text: String, new| diff::Line { side, text, old: None, new: Some(new) };
        let shown = diff::Diff {
            hunks: vec![diff::Hunk {
                head: "@@ -1,2 +1,3 @@".to_string(),
                lines: vec![
                    line(diff::Side::Added, "z".repeat(3 << 20), 1),
                    line(diff::Side::Added, "```".to_string(), 2),
                    line(diff::Side::Added, "a\u{1b}b".to_string(), 3),
                ],
            }],
            binary: false,
        };
        let told = selection_for_agent("min.js", &shown, &[(0, 0), (0, 1), (0, 2)]);
        assert!(told.len() < 10_000, "{} bytes were handed over", told.len());
        assert!(!told.chars().any(|ch| ch.is_control() && ch != '\n'), "a control character went with it: {told:?}");
        assert!(told.contains("\n````diff\n") && told.contains("\n+a\u{fffd}b\n"), "{told}");
        assert!(told.ends_with("... 1 line is cut at 2000 characters\n````\n"), "{told}");
    }
}
