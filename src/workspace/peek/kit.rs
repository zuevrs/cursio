//! The kit's `Diff` as the body of the change over the panes: a prototype, behind `diff_kit` in the config.
//!
//! Cursio keeps what it read of a file as its own `diff::Diff`, and the comments, the pieces that go to an agent and the way a
//! comment follows its line all stand on that. The kit is given the same change as a patch written back from it (`patch_of`), so
//! that the two bodies show one thing, and what is picked in the kit (a side and a number) is mapped back to lines of ours
//! (`find_line`, `lines_in`). The head, the review bar and the way a comment is written stay Cursio's own.

use super::*;
use crate::config::DiffView;
use crate::config_edit::Setting;
use gpui_kit::component::diff::{
    Diff as KitDiff, DiffAnnotation, DiffEvent, DiffFile, DiffLinePosition, DiffLineRange, DiffMode, DiffParseError, DiffParseOptions, DiffSide, DiffState,
};
use std::rc::Rc;
use crate::design::{Form, Shaped, Surface as _};

/// The most lines of a selection that are handed to an agent; what is past them is said as a number.
const MOST_SELECTED: usize = 400;

/// What the kit's viewer keeps for the change that is looked at.
pub(super) struct Kit {
    pub(super) state: Entity<DiffState>,
    /// The piece of the change that `n` and `p` stopped at last.
    pub(super) at: Option<usize>,
    /// The lines picked out, as lines of ours. The viewer lets go of its own selection when a button outside it is pressed, before
    /// the button is let go, so what a button hands over is kept here until a new picking begins or `Clear` is pressed.
    pub(super) keep: Vec<(usize, usize)>,
    /// The marks of the track beside the viewer (`with_track`), kept with the change they were made for: the runs of lines are looked
    /// for when the change is read and when the view is switched, and not with every frame.
    pub(super) marks: Vec<Tick>,
    _events: Subscription,
}

/// The marks of the track beside the kit's viewer for a change, as the viewer has its rows: all of them, where Cursio's own body is
/// cut at `MOST_DRAWN`, a head for each piece and a row for each line (or for each pair of lines, side by side). The kit's rows are
/// not known to us to the point, so a change of many rows is told by `TRACK_ROWS` of them, which is as many as the track shows.
fn marks_of(shown: &diff::Diff, split: bool) -> Vec<Tick> {
    ticks(&coarse(&row_marks(&shown.hunks, split, usize::MAX), TRACK_ROWS))
}

/// The viewer with the track of marks beside it, as Cursio's own body has `peek-diff-markers`: green where lines were put in and
/// red where they were taken out, each at its place along the whole change. The track is a column of its own, so that it is neither
/// under the viewer's scrollbar (which the viewer draws at its own edge) nor over its lines. A change with no mark (no line put in
/// or taken out) leaves the viewer all the width.
fn with_track(viewer: impl IntoElement, marks: &[Tick], theme: Theme) -> gpui_kit::Div {
    let track = (!marks.is_empty()).then(|| {
        div()
            .flex_none()
            .relative()
            .w(px(MARKS + 2.0))
            .child(probe::named(marker_track(marks, theme), || "diff-kit-markers".to_string()))
    });
    div().flex_1().min_h_0().flex().child(div().flex_1().min_w_0().h_full().child(viewer)).children(track)
}

fn mode_of(view: DiffView) -> DiffMode {
    match view {
        DiffView::Unified => DiffMode::Unified,
        DiffView::Split => DiffMode::Split,
    }
}

/// How the kit reads the patch that `patch_of` writes. A hunk of ours can have fewer lines than its head says (a new file of more lines than
/// `diff::MOST_NEW` is cut there, and the head says how many it has), and the kit, asked to (`truncated_hunks`, since 0.8.1), counts such a hunk from
/// the lines that are there and keeps the head as git said it, which is how Cursio's own rows show it. What is given to it is not changed by
/// that: a whole hunk is read as the strict reader reads it, and a line past the counts of a head is still an error.
pub(super) fn read(patch: &str) -> Result<Vec<DiffFile>, DiffParseError> {
    DiffFile::parse_with(patch, DiffParseOptions::new().truncated_hunks(true))
}

/// The change written back as a patch, for the kit to read: what git said of the file, from what was kept of it.
pub(super) fn patch_of(path: &str, mark: files::Mark, shown: &diff::Diff) -> String {
    let path = path.trim_end_matches('/');
    let mut out = format!("diff --git a/{path} b/{path}\n");
    let (from, to) = match mark {
        files::Mark::Added | files::Mark::Untracked => {
            out.push_str("new file mode 100644\n");
            ("/dev/null".to_string(), format!("b/{path}"))
        }
        files::Mark::Deleted => {
            out.push_str("deleted file mode 100644\n");
            (format!("a/{path}"), "/dev/null".to_string())
        }
        _ => (format!("a/{path}"), format!("b/{path}")),
    };
    out.push_str(&format!("--- {from}\n+++ {to}\n"));
    for hunk in &shown.hunks {
        out.push_str(&hunk.head);
        out.push('\n');
        for line in &hunk.lines {
            match line.side {
                diff::Side::Added => out.push('+'),
                diff::Side::Removed => out.push('-'),
                diff::Side::Context => out.push(' '),
                // What git says of the end of the file is a line of its own, as it was read.
                diff::Side::Note => {}
            }
            out.push_str(&line.text);
            out.push('\n');
        }
    }
    out
}

/// A line's number in the file on a side of the change, when it is in that file.
fn number_on(line: &diff::Line, side: DiffSide) -> Option<usize> {
    match side {
        DiffSide::Original => line.old,
        DiffSide::Modified => line.new,
    }
}

/// Where a line is, in the kit's words: the side it is on and its number there. A removed line is in the file that was, an
/// added one in the file that is, and one that did not change is in both (the file that is will do). A note about the end of
/// the file is on no line.
pub(super) fn place_of(side: diff::Side, old: Option<usize>, new: Option<usize>) -> Option<(DiffSide, usize)> {
    match (side, old, new) {
        (diff::Side::Note, _, _) => None,
        (diff::Side::Removed, Some(old), _) => Some((DiffSide::Original, old)),
        (_, _, Some(new)) => Some((DiffSide::Modified, new)),
        (_, Some(old), None) => Some((DiffSide::Original, old)),
        _ => None,
    }
}

pub(super) fn position_of(line: &diff::Line) -> Option<(DiffSide, usize)> {
    place_of(line.side, line.old, line.new)
}

/// The line of the change that the kit means by a side and a number: its hunk, and its place in the hunk.
pub(super) fn find_line(shown: &diff::Diff, side: DiffSide, number: usize) -> Option<(usize, usize)> {
    shown.hunks.iter().enumerate().find_map(|(hunk_ix, hunk)| {
        hunk.lines
            .iter()
            .position(|line| line.side != diff::Side::Note && number_on(line, side) == Some(number))
            .map(|line_ix| (hunk_ix, line_ix))
    })
}

/// The lines of the change that a range of the kit covers, in the order of the patch, as (hunk, line). On one side it is that
/// side's lines between the two numbers, in either order; from one side to the other it is the patch between the two lines.
pub(super) fn lines_in(shown: &diff::Diff, start: (DiffSide, usize), end: (DiffSide, usize)) -> Vec<(usize, usize)> {
    let all: Vec<(usize, usize, &diff::Line)> = shown
        .hunks
        .iter()
        .enumerate()
        .flat_map(|(hunk_ix, hunk)| hunk.lines.iter().enumerate().map(move |(line_ix, line)| (hunk_ix, line_ix, line)))
        .filter(|(_, _, line)| line.side != diff::Side::Note)
        .collect();
    if start.0 == end.0 {
        let (low, high) = (start.1.min(end.1), start.1.max(end.1));
        return all
            .iter()
            .filter(|(_, _, line)| number_on(line, start.0).is_some_and(|number| (low..=high).contains(&number)))
            .map(|(hunk_ix, line_ix, _)| (*hunk_ix, *line_ix))
            .collect();
    }
    let at = |(side, number): (DiffSide, usize)| all.iter().position(|(_, _, line)| number_on(line, side) == Some(number));
    let (Some(a), Some(b)) = (at(start), at(end)) else { return Vec::new() };
    all[a.min(b)..=a.max(b)].iter().map(|(hunk_ix, line_ix, _)| (*hunk_ix, *line_ix)).collect()
}

/// What an agent is told of lines picked out of a change: the head of each hunk they are in, and the lines. Not more of them
/// than an agent is given in one go, and of each line not more than `diff::MOST_SENT_LINE` characters.
pub(super) fn selection_for_agent(path: &str, shown: &diff::Diff, lines: &[(usize, usize)]) -> String {
    let mut block = String::new();
    let (mut head, mut told, mut cut) = (None, 0, 0);
    for &(hunk_ix, line_ix) in lines {
        let Some(hunk) = shown.hunks.get(hunk_ix) else { continue };
        let Some(line) = hunk.lines.get(line_ix) else { continue };
        if told == MOST_SELECTED {
            break;
        }
        if head != Some(hunk_ix) {
            block.push_str(&diff::plain(&hunk.head, diff::MOST_QUOTED));
            block.push('\n');
            head = Some(hunk_ix);
        }
        block.push_str(&diff::sent_line(line, &mut cut));
        told += 1;
    }
    if lines.len() > told {
        block.push_str(&format!("... and {} more lines\n", lines.len() - told));
    }
    diff::fenced(&format!("This part of a change in `{}` (git diff):\n", diff::plain(path, diff::MOST_SENT_LINE)), block, cut)
}

/// The piece that `n` (forward) or `p` goes to from the one it stopped at: the first one when it had not stopped, and the
/// last one past the first or the last, where it stays. The change may have been read again with fewer pieces since it
/// stopped: what it stopped at is then past the last piece, and both go to a piece that is there.
pub(super) fn hop(hunks: usize, at: Option<usize>, forward: bool) -> Option<usize> {
    if hunks == 0 {
        return None;
    }
    Some(match (at, forward) {
        (None, true) => 0,
        (None, false) => hunks - 1,
        (Some(at), true) => (at + 1).min(hunks - 1),
        (Some(at), false) => at.saturating_sub(1).min(hunks - 1),
    })
}

/// The first and the last line of a hunk as a range the kit takes: from the file that was to the file that is, which makes it
/// the whole hunk in the order of the patch. (A hunk of one side only is all of that side.)
pub(super) fn span_of(hunk: &diff::Hunk) -> Option<((DiffSide, usize), (DiffSide, usize))> {
    let mut lines = hunk.lines.iter().filter(|line| line.side != diff::Side::Note);
    let first = lines.next()?;
    let last = lines.next_back().unwrap_or(first);
    let from = match (first.old, first.new) {
        (Some(old), _) => (DiffSide::Original, old),
        (None, Some(new)) => (DiffSide::Modified, new),
        _ => return None,
    };
    let to = match (last.new, last.old) {
        (Some(_), Some(old)) if from.0 == DiffSide::Modified => (DiffSide::Original, old),
        (Some(new), _) => (DiffSide::Modified, new),
        (None, Some(old)) => (DiffSide::Original, old),
        _ => return None,
    };
    Some((from, to))
}

/// The file `]` (forward) or `[` goes to from the one that is looked at, in the list of the changes: the next one that is not a
/// folder, and none past the first or the last.
pub(super) fn neighbour(paths: &[&str], current: &str, forward: bool) -> Option<usize> {
    let files: Vec<usize> = (0..paths.len()).filter(|&at| !paths[at].ends_with('/')).collect();
    let here = files.iter().position(|&at| paths[at] == current)?;
    let to = if forward { (here + 1 < files.len()).then_some(here + 1)? } else { here.checked_sub(1)? };
    Some(files[to])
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
    /// How it stands: `sent to Alpha · 16:02`, `edited, not sent`; nothing for a note that is new.
    pub(super) state: String,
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
    let (mood, state) = match &comment.sent {
        diff::Sent::Not => (Mood::New, String::new()),
        diff::Sent::To { who, at } => (Mood::Sent, tr_f!("sent to {who} · {time}", who = who, time = clock_of(*at))),
        diff::Sent::Edited => (Mood::Edited, tr!("edited, not sent").to_string()),
    };
    NoteFacts { words: comment.said.clone(), place, mood, state }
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
        .child(div().flex_none().font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr!("Your note")))
        .children((!facts.place.is_empty()).then(|| div().flex_none().text_color(theme.text_faint).child(SharedString::from(facts.place.clone()))))
        .children((!facts.state.is_empty()).then(|| div().min_w_0().truncate().text_color(ink).child(SharedString::from(facts.state.clone()))))
        .child(div().flex_1())
        .child(probe::named(
            small_button(("peek-comment-edit", ix), tr!("Edit"), false, theme).tooltip(widgets::tip(tr!("Write the words over"), None, None, theme)).on_click(edit),
            move || format!("peek-comment-edit-{ix}"),
        ))
        .child(probe::named(
            small_button(("peek-comment-x", ix), tr!("Remove"), false, theme).tooltip(widgets::tip(tr!("Take the comment back"), None, None, theme)).on_click(remove),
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
                small_button(("peek-comment-again", ix), tr!("Add to prompt"), true, theme).tooltip(widgets::tip(tr!("Hand the new words to the agent"), None, None, theme)).on_click(add),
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
                // The one rim token, mixed into the card's own fill: no alpha is laid over the box (`look_rules::one_rounding_tests`).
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
                .child(probe::named(
                    small_button("peek-comment-add", tr!("Add"), true, theme)
                        .tooltip(widgets::tip(tr!("Put the comment down"), Some(tr!("Enter does the same")), None, theme))
                        .on_click(add),
                    || "peek-comment-add".to_string(),
                ))
                .child(probe::named(
                    small_button("peek-comment-leave", tr!("Cancel"), false, theme)
                        .tooltip(widgets::tip(tr!("Let it go"), Some(tr!("Esc does the same")), None, theme))
                        .on_click(leave),
                    || "peek-comment-leave".to_string(),
                )),
        )
        .into_any_element()
}

impl Workspace {
    /// The kit's viewer is made for the change that is looked at when `diff_kit` is on, empty (`kit_sync` gives it the change when
    /// that is read, and `kit_take_keyboard` the keyboard when it is on the screen).
    pub(super) fn kit_open(&mut self, cx: &mut Context<Self>) {
        if !self.config.diff_kit {
            return;
        }
        let mode = mode_of(self.config.diff_view);
        let state = cx.new(|cx| DiffState::new(Vec::new(), cx).with_mode(mode));
        let events = cx.subscribe(&state, |this, _, event: &DiffEvent, cx| this.kit_heard(event, cx));
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.kit = Some(Kit { state, at: None, keep: Vec::new(), marks: Vec::new(), _events: events });
        }
    }

    /// The viewer is given the keyboard once it is on the screen (it scrolls by the keys itself), when nothing else in the change
    /// has it; and the overlay takes it back when the viewer is not on the screen (a note is shown), for the keys would go nowhere.
    /// Called with every frame.
    pub(super) fn kit_take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Some(kit) = peek.kit.as_ref() else { return };
        let focus = kit.state.read(cx).focus_handle(cx);
        if matches!(peek.state, Looked::Shown(_)) {
            if peek.writing.is_none() && self.peek_focus.is_focused(window) {
                window.focus(&focus, cx);
            }
        } else if focus.is_focused(window) {
            window.focus(&self.peek_focus, cx);
        }
    }

    /// What the viewer says of the picking of lines: the lines are kept as lines of ours (see `Kit::keep`).
    fn kit_heard(&mut self, event: &DiffEvent, cx: &mut Context<Self>) {
        if let Some(peek) = self.files.card.peek.as_mut()
            && let Looked::Shown(shown) = &peek.state
            && let Some(kit) = peek.kit.as_mut()
        {
            match event {
                DiffEvent::SelectionStarted(_) => kit.keep.clear(),
                DiffEvent::SelectionChanged(Some(range)) | DiffEvent::SelectionEnded(range) => {
                    kit.keep = lines_in(shown, (range.side(), range.start()), (range.end_side(), range.end()));
                }
                _ => {}
            }
        }
        cx.notify();
    }

    /// What was read of the change is given to the kit's viewer, as a patch. A change that the kit cannot read is shown as it is
    /// by Cursio's own rows: the viewer is put away for it.
    pub(super) fn kit_sync(&mut self, cx: &mut Context<Self>) {
        let split = self.config.diff_view == DiffView::Split;
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        let Some(kit) = peek.kit.as_mut() else { return };
        match read(&patch_of(&peek.path, peek.mark, shown)) {
            Ok(files) => {
                // The pieces of the change that was read before are not these ones: neither what was picked out nor where
                // `n` and `p` stopped belongs to them, nor are the marks that were made for it.
                kit.keep.clear();
                kit.at = None;
                kit.marks = marks_of(shown, split);
                kit.state.update(cx, |state, cx| state.set_files(files, cx));
            }
            Err(why) => {
                eprintln!("cursio: the kit could not read the change of {}: {why}", peek.path);
                peek.kit = None;
            }
        }
    }

    /// The head's switch: one under the other, or side by side. It is written in the config, where it is remembered.
    pub(super) fn kit_view(&mut self, view: DiffView, cx: &mut Context<Self>) {
        if self.config.diff_view == view {
            return;
        }
        self.config.diff_view = view;
        let change = Change::Set { table: "", key: "diff_view", value: Setting::Text(view.word().to_string()) };
        if let Err(problem) = config_edit::save(&[change]) {
            eprintln!("cursio: {problem}");
        }
        if let Some(peek) = self.files.card.peek.as_mut()
            && let Some(kit) = peek.kit.as_mut()
        {
            kit.state.update(cx, |state, cx| state.set_mode(mode_of(view), cx));
            // Side by side a pair of lines is one row, so the rows the marks are by are other ones.
            if let Looked::Shown(shown) = &peek.state {
                kit.marks = marks_of(shown, view == DiffView::Split);
            }
        }
        cx.notify();
    }

    /// `n` and `p`: to the next piece of the change, or the last one, which is scrolled to and picked out, so that what is
    /// sent is it.
    pub(super) fn kit_hop(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let (Some(kit), Looked::Shown(shown)) = (peek.kit.as_mut(), &peek.state) else { return };
        let Some(to) = hop(shown.hunks.len(), kit.at, forward) else { return };
        kit.at = Some(to);
        let hunk = &shown.hunks[to];
        let Some((from, until)) = span_of(hunk) else { return };
        let first = hunk
            .lines
            .iter()
            .find(|line| matches!(line.side, diff::Side::Added | diff::Side::Removed))
            .and_then(position_of)
            .unwrap_or(from);
        kit.keep = (0..hunk.lines.len()).filter(|&ix| hunk.lines[ix].side != diff::Side::Note).map(|ix| (to, ix)).collect();
        let path = peek.path.clone();
        kit.state.update(cx, |state, cx| {
            state.scroll_to_line(DiffLinePosition::new(path.clone(), first.0, first.1), cx);
            state.set_selected_lines(Some(DiffLineRange::new(path, from.0, from.1, until.1).with_end_side(until.0)), cx);
        });
        cx.notify();
    }

    /// `]` and `[`: the next file of the changes, or the one before; for a file of an older turn, the next or the one before among the files of
    /// that turn, and for a file of a commit among the files of that commit, each opened as it is, read only (`peek_neighbour` says which).
    pub(super) fn peek_file(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Some(to) = self.peek_neighbour(peek, forward) else { return };
        match (peek.turn, peek.commit.clone()) {
            (Some(number), _) => {
                let Some(file) = self.turn_files(number).and_then(|files| files.get(to)).cloned() else { return };
                self.card_peek_past(number, file, window, cx);
            }
            (None, Some(oid)) => {
                let root = peek.root.clone();
                let Some(file) = self.commit_files(&root, &oid).and_then(|files| files.get(to)).cloned() else { return };
                self.card_peek_commit(&root, &oid, &file.path, file.kind, window, cx);
            }
            (None, None) => {
                let Some(change) = self.files.tree.as_ref().and_then(|tree| tree.changes().get(to)).cloned() else { return };
                self.card_peek(change, None, window, cx);
            }
        }
    }

    /// The lines of the change that are picked out in the kit's viewer, as lines of ours.
    pub(super) fn kit_selection(&self) -> Vec<(usize, usize)> {
        match self.files.card.peek.as_ref() {
            // Command-A in the usual view marks the whole change as picked: every line of it (`select_all`).
            Some(peek) if peek.all => match &peek.state {
                Looked::Shown(shown) => super::select_all::every_line(shown),
                _ => Vec::new(),
            },
            // The lines that were picked by their numbers in the usual view (`pick`, b5175): the range from the line that was pressed to the one it goes on to.
            Some(peek) if peek.kit.is_none() && peek.draw.pick.is_some() => match (&peek.state, peek.draw.pick) {
                (Looked::Shown(shown), Some(pick)) => super::select_all::every_line(shown).into_iter().filter(|&at| pick.has(at)).collect(),
                _ => Vec::new(),
            },
            Some(peek) if matches!(peek.state, Looked::Shown(_)) => peek.kit.as_ref().map(|kit| kit.keep.clone()).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// `c`: a comment on the line that the picked lines end on.
    pub(super) fn kit_comment_here(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(range) = self.files.card.peek.as_ref().and_then(|peek| peek.kit.as_ref()).and_then(|kit| kit.state.read(cx).selected_lines())
        else {
            return;
        };
        self.kit_comment_at(range.end_side(), range.end(), window, cx);
    }

    fn kit_comment_at(&mut self, side: DiffSide, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        let found = self.files.card.peek.as_ref().and_then(|peek| match &peek.state {
            Looked::Shown(shown) => find_line(shown, side, number),
            _ => None,
        });
        if let Some((hunk, line)) = found {
            self.comment_on(hunk, line, window, cx);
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
        let text = selection_for_agent(&peek.path, shown, &lines);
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
        if let Some(kit) = self.files.card.peek.as_mut().and_then(|peek| peek.kit.as_mut()) {
            kit.keep.clear();
            kit.state.update(cx, |state, cx| state.set_selected_lines(None, cx));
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
            Target::Agent => (self.add_to_agent(Adds::Lines, cx), tr!("They go on that pane’s line, to add to and send")),
            Target::Line => (tr!("Add these lines to the line in front").to_string(), tr!("They are not run: they wait there for you")),
            Target::Nowhere => (tr!("The pane in front does not take them").to_string(), tr!("Bring an agent in front: it would run there as lines that are typed")),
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

    /// The change drawn by the kit's viewer: its own scrolling, split or unified, with what was written on the lines of the
    /// file under them as annotations, and the place for a comment under the line it is about. What was written about lines that
    /// the change has not got now is over it.
    pub(super) fn render_kit(
        &self,
        peek: &Peek,
        kit: &Kit,
        shown: &diff::Diff,
        here: &[(usize, &diff::Comment)],
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let position_in_change = |on: &dyn Fn(&diff::Line) -> bool| {
            shown.hunks.iter().flat_map(|hunk| hunk.lines.iter()).find(|line| on(line)).and_then(position_of)
        };
        let mut notes: Vec<DiffAnnotation> = Vec::new();
        let mut orphans: Vec<(usize, &diff::Comment)> = Vec::new();
        for (ix, comment) in here {
            match position_in_change(&|line| comment.is_on(&peek.path, line)) {
                Some((side, number)) => notes.push(DiffAnnotation::line(
                    ElementId::named_usize("peek-note", *ix),
                    DiffLinePosition::new(peek.path.clone(), side, number),
                )),
                None => orphans.push((*ix, *comment)),
            }
        }
        if let Some(anchor) = peek.writing.as_ref()
            && let Some((side, number)) = position_in_change(&|line| anchor.is_on(&peek.path, line))
        {
            notes.push(DiffAnnotation::line("peek-writing", DiffLinePosition::new(peek.path.clone(), side, number)));
        }
        let said: Rc<Vec<(usize, NoteFacts)>> = Rc::new(here.iter().map(|(ix, comment)| (*ix, note_facts(comment))).collect());
        let field = self.files.card.field.clone();
        let this = cx.entity();
        let (for_remove, for_edit, for_again, for_add, for_leave, for_note) =
            (this.clone(), this.clone(), this.clone(), this.clone(), this.clone(), this.clone());
        const LEFT: f32 = 56.0;
        let diff = KitDiff::new(&kit.state)
            .header_visible(false)
            .annotations(notes)
            .render_annotation(move |annotation, _, _| match annotation.id() {
                ElementId::NamedInteger(_, ix) => {
                    let ix = *ix as usize;
                    let Some((_, facts)) = said.iter().find(|(at, _)| *at == ix) else { return div().into_any_element() };
                    let (edit, remove, again) = (for_edit.clone(), for_remove.clone(), for_again.clone());
                    // A note that went and was written over since is handed over again from its own card (`Add to prompt`).
                    let add: Option<Does> = (facts.mood == Mood::Edited).then(|| {
                        Box::new(move |_: &ClickEvent, window: &mut Window, cx: &mut gpui_kit::App| {
                            again.update(cx, |this, cx| this.review_send(window, cx));
                        }) as Does
                    });
                    note_row(
                        theme,
                        ix,
                        facts,
                        LEFT,
                        move |_, window, cx| {
                            edit.update(cx, |this, cx| this.comment_edit(ix, window, cx));
                        },
                        move |_, _, cx| {
                            remove.update(cx, |this, cx| this.comment_remove(ix, cx));
                        },
                        add,
                    )
                }
                _ => {
                    let (add, leave) = (for_add.clone(), for_leave.clone());
                    composer_row(
                        theme,
                        field.clone(),
                        LEFT,
                        move |_, window, cx| {
                            add.update(cx, |this, cx| this.comment_down(window, cx));
                        },
                        move |_, window, cx| {
                            leave.update(cx, |this, cx| this.comment_leave(window, cx));
                        },
                    )
                }
            })
            .on_add_annotation(move |range, window, cx| {
                let (side, number) = (range.end_side(), range.end());
                for_note.update(cx, |this, cx| this.kit_comment_at(side, number, window, cx));
            })
            .size_full();
        let mut body = div().id("peek-body").flex_1().min_h_0().flex().flex_col();
        if !orphans.is_empty() {
            let mut gone = div().flex_none().max_h(px(160.0)).overflow_hidden().child(heading(tr!("Comments on lines that are not shown now"), theme));
            for (ix, comment) in orphans {
                gone = gone.child(self.comment_row(ix, comment, cx));
            }
            body = body.child(gone);
        }
        probe::named(body.child(with_track(diff, &kit.marks, theme)), || "peek-body".to_string()).into_any_element()
    }
}

/// What the bar under the head says of the lines that are picked out: how many, with the thousands told apart from 1,000 (b205).
fn picked_words(count: usize) -> String {
    tr_n!(count, "{count} line picked", "{count} lines picked", count = crate::diff::thousands(count))
}

#[cfg(test)]
mod cut_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const PATCH: &str = "diff --git a/lib.txt b/lib.txt\nindex 1..2 100644\n--- a/lib.txt\n+++ b/lib.txt\n\
        @@ -1,6 +1,6 @@\n line 01\n line 02\n-line 03\n+line 03 changed\n line 04\n line 05\n line 06\n\
        @@ -18,6 +18,7 @@ line 17\n line 18\n line 19\n line 20\n+line 20a added\n line 21\n line 22\n line 23\n\
        @@ -32,7 +33,7 @@ line 31\n line 32\n line 33\n line 34\n-line 35\n+line 36 changed\n line 36\n line 37\n line 38\n";

    fn shown() -> diff::Diff {
        diff::parse(PATCH)
    }

    #[test]
    fn a_change_is_written_back_as_a_patch_that_the_kit_reads_as_ours_does() {
        let shown = shown();
        let patch = patch_of("lib.txt", files::Mark::Modified, &shown);
        let strict = DiffFile::parse(&patch).expect("the kit reads it");
        assert_eq!(strict.len(), 1);
        assert_eq!((strict[0].additions(), strict[0].deletions()), (shown.counts().0, shown.counts().1));
        assert_eq!(strict[0].path().to_string(), "lib.txt");
        // A file that is new, one that is gone, and a new file that Cursio cut short (its head says more than it kept). Mended to the new fact
        // (build110, t4): the head is written as git said it, so the strict reader refuses the cut one and `read`, which `kit_sync` uses, takes it.
        let all = diff::all_added("one\ntwo\nthree\nfour\n", 3);
        assert!(all.hunks[0].head.contains("+1,4"), "the head says how many there were");
        assert!(DiffFile::parse(&patch_of("new.txt", files::Mark::Untracked, &all)).is_err(), "the strict reader wants the four lines of the head");
        let new = read(&patch_of("new.txt", files::Mark::Untracked, &all)).expect("a new file");
        assert_eq!((new[0].additions(), new[0].deletions()), (3, 0));
        let gone = diff::parse("@@ -1,2 +0,0 @@\n-one\n-two\n");
        let gone = DiffFile::parse(&patch_of("old.txt", files::Mark::Deleted, &gone)).expect("a file that is gone");
        assert_eq!((gone[0].additions(), gone[0].deletions()), (0, 2));
        // The note about the end of the file stays a line of the hunk, and is no line of the file.
        let noted = diff::parse("@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+b\n\\ No newline at end of file\n");
        let noted = DiffFile::parse(&patch_of("n.txt", files::Mark::Modified, &noted)).expect("with notes");
        assert_eq!((noted[0].additions(), noted[0].deletions()), (1, 1));
    }

    #[test]
    fn a_line_is_found_again_by_its_side_and_its_number() {
        let shown = shown();
        for (hunk_ix, hunk) in shown.hunks.iter().enumerate() {
            for (line_ix, line) in hunk.lines.iter().enumerate() {
                let (side, number) = position_of(line).expect("a line of text");
                let found = find_line(&shown, side, number).expect("it is there");
                assert_eq!(found, (hunk_ix, line_ix), "{line:?}");
            }
        }
        // The line that was taken out is only in the file that was; the one that was put in only in the file that is.
        let removed = shown.hunks[0].lines.iter().find(|line| line.side == diff::Side::Removed).unwrap();
        assert_eq!(position_of(removed), Some((DiffSide::Original, 3)));
        let added = shown.hunks[0].lines.iter().find(|line| line.side == diff::Side::Added).unwrap();
        assert_eq!(position_of(added), Some((DiffSide::Modified, 3)));
        assert_eq!(find_line(&shown, DiffSide::Modified, 999), None);
        assert_eq!(place_of(diff::Side::Note, None, None), None);
    }

    #[test]
    fn a_range_of_the_kit_is_the_lines_of_ours_it_covers() {
        let shown = shown();
        let text = |lines: &[(usize, usize)]| -> Vec<String> {
            lines.iter().map(|&(hunk_ix, line_ix)| shown.hunks[hunk_ix].lines[line_ix].text.clone()).collect()
        };
        // On the side that is, in either order: what is there, and not what was taken out.
        let same = lines_in(&shown, (DiffSide::Modified, 2), (DiffSide::Modified, 4));
        assert_eq!(text(&same), ["line 02", "line 03 changed", "line 04"]);
        assert_eq!(lines_in(&shown, (DiffSide::Modified, 4), (DiffSide::Modified, 2)), same);
        // From the file that was to the file that is: the patch between, with both the line taken out and the one put in.
        let across = lines_in(&shown, (DiffSide::Original, 2), (DiffSide::Modified, 4));
        assert_eq!(text(&across), ["line 02", "line 03", "line 03 changed", "line 04"]);
        // Across the hunks.
        let long = lines_in(&shown, (DiffSide::Original, 6), (DiffSide::Modified, 19));
        assert_eq!(long.first(), Some(&(0, 6)));
        assert_eq!(long.last(), Some(&(1, 1)));
        assert_eq!(long.len(), 1 + 2);
        // A line that is not there covers nothing.
        assert!(lines_in(&shown, (DiffSide::Original, 500), (DiffSide::Modified, 3)).is_empty());
    }

    #[test]
    fn a_whole_hunk_is_a_range_from_the_file_that_was_to_the_file_that_is() {
        let shown = shown();
        for (hunk_ix, hunk) in shown.hunks.iter().enumerate() {
            let (from, to) = span_of(hunk).expect("it has lines");
            let covered = lines_in(&shown, from, to);
            let whole: Vec<(usize, usize)> = (0..hunk.lines.len()).map(|line_ix| (hunk_ix, line_ix)).collect();
            assert_eq!(covered, whole, "hunk {hunk_ix}");
        }
        // A hunk of lines put in, and one of lines taken out, are each all of their one side.
        let put = diff::all_added("a\nb\nc\n", 10);
        let (from, to) = span_of(&put.hunks[0]).unwrap();
        assert_eq!((from, to), ((DiffSide::Modified, 1), (DiffSide::Modified, 3)));
        assert_eq!(lines_in(&put, from, to).len(), 3);
        assert_eq!(span_of(&diff::Hunk { head: String::new(), lines: Vec::new() }), None);
    }

    #[test]
    fn n_and_p_hop_from_piece_to_piece_and_stay_at_the_ends() {
        assert_eq!(hop(0, None, true), None);
        assert_eq!(hop(3, None, true), Some(0), "n, from nowhere, is the first");
        assert_eq!(hop(3, None, false), Some(2), "p, from nowhere, is the last");
        assert_eq!(hop(3, Some(0), true), Some(1));
        assert_eq!(hop(3, Some(2), true), Some(2), "the last stays the last");
        assert_eq!(hop(3, Some(2), false), Some(1));
        assert_eq!(hop(3, Some(0), false), Some(0), "the first stays the first");
    }

    #[test]
    fn n_and_p_stay_among_the_pieces_when_the_change_has_shrunk_since_they_stopped() {
        // The change was read again with three pieces after they had stopped at the sixth (an agent took part of its edit back).
        assert_eq!(hop(3, Some(5), false), Some(2), "p goes to the last piece there is");
        assert_eq!(hop(3, Some(5), true), Some(2), "and n stays at it");
        assert_eq!(hop(1, Some(40), false), Some(0));
        for hunks in 1..6 {
            for at in 0..12 {
                for forward in [false, true] {
                    let to = hop(hunks, Some(at), forward).expect("there are pieces to go to");
                    assert!(to < hunks, "hop({hunks}, Some({at}), {forward}) is {to}, past the last piece");
                }
            }
        }
    }

    #[test]
    fn the_next_file_is_the_next_one_that_is_not_a_folder() {
        let paths = ["a.rs", "docs/", "b.rs", "c.rs"];
        assert_eq!(neighbour(&paths, "a.rs", true), Some(2), "over the folder");
        assert_eq!(neighbour(&paths, "c.rs", true), None, "the last has none after it");
        assert_eq!(neighbour(&paths, "b.rs", false), Some(0));
        assert_eq!(neighbour(&paths, "a.rs", false), None);
        assert_eq!(neighbour(&paths, "gone.rs", true), None, "a file that is not in the list");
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
        let lines = lines_in(&shown, (DiffSide::Original, 2), (DiffSide::Modified, 4));
        let told = selection_for_agent("lib.txt", &shown, &lines);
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

    #[test]
    fn a_change_of_twenty_thousand_lines_is_read_by_both() {
        let mut text = String::from("diff --git a/big.txt b/big.txt\n--- a/big.txt\n+++ b/big.txt\n");
        let (mut old, mut new) = (1, 1);
        for hunk in 0..2000 {
            text.push_str(&format!("@@ -{old},9 +{new},9 @@ fn f{hunk}()\n"));
            for line in 0..5 {
                text.push_str(&format!(" context {hunk} {line}\n"));
            }
            text.push_str(&format!("-old {hunk}\n+new {hunk}\n"));
            for line in 0..3 {
                text.push_str(&format!(" after {hunk} {line}\n"));
            }
            (old, new) = (old + 20, new + 20);
        }
        let began = Instant::now();
        let ours = diff::parse(&text);
        let ours_took = began.elapsed();
        let began = Instant::now();
        let patch = patch_of("big.txt", files::Mark::Modified, &ours);
        let written = began.elapsed();
        let began = Instant::now();
        let kit = DiffFile::parse(&patch).expect("the kit reads it");
        let kit_took = began.elapsed();
        eprintln!(
            "20,000-line change ({} lines): ours parse {ours_took:?}, written back {written:?}, the kit's parse {kit_took:?}",
            text.lines().count()
        );
        assert_eq!(ours.counts(), (2000, 2000));
        assert_eq!((kit[0].additions(), kit[0].deletions()), (2000, 2000));
        assert!(ours_took < crate::testkit::slack_for(std::time::Duration::from_secs(5)) && kit_took < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "both read it in a few seconds at the most");
    }

    #[test]
    fn the_marks_beside_the_viewer_are_where_the_lines_are_among_its_rows_in_either_view() {
        let shown = shown();
        // One under the other: three heads and 7 + 7 + 8 lines, 25 rows. The first piece has its line taken out at row 3 (a head and
        // two lines of context come before it) and the line put in for it at row 4; the second a line put in at row 12; the third
        // a line taken out at row 20 and one put in at row 21.
        let unified = marks_of(&shown, false);
        let (removed, added): (Vec<Tick>, Vec<Tick>) = unified.iter().partition(|tick| !tick.added);
        assert_eq!((removed.len(), added.len()), (2, 3));
        let near = |tick: &Tick, row: f32, rows: f32| (tick.from - row / rows).abs() < 1e-6 && (tick.len - 1.0 / rows).abs() < 1e-6;
        assert!(near(&removed[0], 3.0, 25.0) && near(&removed[1], 20.0, 25.0), "{removed:?}");
        assert!(near(&added[0], 4.0, 25.0) && near(&added[1], 12.0, 25.0) && near(&added[2], 21.0, 25.0), "{added:?}");
        assert!(unified.iter().all(|tick| !tick.shared), "no row holds both of them");
        // Side by side: a line taken out and the one put in for it are one row, so there are 23 rows, and where the two are on the
        // same row they share the width of the track.
        let split = marks_of(&shown, true);
        assert_eq!(split.len(), 5);
        let (removed, added): (Vec<Tick>, Vec<Tick>) = split.iter().partition(|tick| !tick.added);
        assert!(near(&removed[0], 3.0, 23.0) && near(&removed[1], 19.0, 23.0), "{removed:?}");
        assert!(near(&added[0], 3.0, 23.0) && near(&added[1], 11.0, 23.0) && near(&added[2], 19.0, 23.0), "{added:?}");
        assert_eq!(split.iter().filter(|tick| tick.shared).count(), 4, "the line put in alone in the second piece has the width to itself");
        assert!(!added[1].shared);
    }

    #[test]
    fn the_marks_beside_the_viewer_go_to_the_end_of_a_change_that_is_longer_than_cursios_own_body_draws() {
        let line = |side| diff::Line { side, text: String::new(), old: None, new: None };
        let head = || "@@ -1 +1 @@".to_string();
        // The last hundred of a change of more lines than `MOST_DRAWN` are put in: Cursio's own track does not know of them (its body
        // does not draw them), and the viewer draws every line.
        let lines: Vec<diff::Line> =
            (0..MOST_DRAWN + 500).map(|ix| line(if ix >= MOST_DRAWN + 400 { diff::Side::Added } else { diff::Side::Context })).collect();
        let long = diff::Diff { hunks: vec![diff::Hunk { head: head(), lines }], binary: false };
        let marks = marks_of(&long, false);
        assert_eq!(marks.len(), 1);
        assert!(marks[0].from > 0.94 && (marks[0].from + marks[0].len - 1.0).abs() < 1e-6, "{:?}", marks[0]);
        // A change in which no line was put in or taken out has nothing to mark, and nor has one that is not read.
        let same = diff::Diff { hunks: vec![diff::Hunk { head: head(), lines: (0..3).map(|_| line(diff::Side::Context)).collect() }], binary: false };
        assert!(marks_of(&same, false).is_empty() && marks_of(&same, true).is_empty());
        assert!(marks_of(&diff::Diff { hunks: Vec::new(), binary: false }, false).is_empty());
    }

    /// The viewer and its track of marks in a box of a known size.
    #[cfg(feature = "offscreen")]
    struct Beside {
        marks: Vec<Tick>,
    }

    #[cfg(feature = "offscreen")]
    impl gpui_kit::Render for Beside {
        fn render(&mut self, _window: &mut Window, _cx: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            let viewer = probe::named(div().size_full(), || "kit-test-viewer".to_string());
            div().size_full().flex().flex_col().child(with_track(viewer, &self.marks, Theme::new(crate::theme::Appearance::Dark)))
        }
    }

    /// Where a control that a frame drew is: its left and top edge, its width and its height.
    #[cfg(feature = "offscreen")]
    fn spot_of(name: &str) -> Option<[f32; 4]> {
        crate::probe::all().lines().find_map(|line| {
            let rest = line.strip_prefix(name)?.strip_prefix(": ")?;
            let at: Vec<f32> = rest.split_whitespace().filter_map(|number| number.parse().ok()).collect();
            <[f32; 4]>::try_from(at).ok()
        })
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn the_track_of_marks_is_a_column_at_the_right_edge_beside_the_viewer_which_keeps_the_rest(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::AppContext as _;
        use gpui_kit::test::TestWindowExt as _;
        let _guard = crate::probe::lock_window();
        let (handle, host) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |_, cx| cx.new(|_| Beside { marks: marks_of(&shown(), false) }))
                .expect("a window")
        });
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(px(300.0), px(200.0)));
            window.bounds_changed(cx);
        })
        .expect("the window is open");
        // The table of what was drawn is one for the whole process: draw until what is looked for is in it.
        let drawn = |cx: &mut gpui_kit::TestAppContext, name: &str| {
            cx.update_window(handle, |_, window, cx| {
                for _ in 0..8 {
                    window.render_frame(cx);
                    if let Some(at) = spot_of(name) {
                        return Some(at);
                    }
                }
                None
            })
            .expect("the window is open")
        };
        crate::probe::forget_named("diff-kit-markers");
        crate::probe::forget_named("kit-test-viewer");
        // The track is `MARKS` wide, one point in from the right edge as Cursio's own track is, and as tall as the viewer; the
        // column that holds it is the track and a point on each side, and the viewer has what is left of the width.
        assert_eq!(drawn(cx, "diff-kit-markers"), Some([300.0 - 1.0 - MARKS, 0.0, MARKS, 200.0]));
        assert_eq!(drawn(cx, "kit-test-viewer"), Some([0.0, 0.0, 300.0 - MARKS - 2.0, 200.0]));
        // A change with nothing to mark has no track, and the viewer has all the width.
        host.update(cx, |host, cx| {
            host.marks.clear();
            cx.notify();
        });
        crate::probe::forget_named("diff-kit-markers");
        crate::probe::forget_named("kit-test-viewer");
        assert_eq!(drawn(cx, "kit-test-viewer"), Some([0.0, 0.0, 300.0, 200.0]));
        assert_eq!(spot_of("diff-kit-markers"), None);
        crate::probe::forget_named("diff-kit-markers");
        crate::probe::forget_named("kit-test-viewer");
    }
}
