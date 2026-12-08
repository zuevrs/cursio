//! The bar along the lines of the file in the viewer that have changed since the last commit, as the editor of Cursor draws it in its gutter: a stripe of three points at the left edge of a line
//! that was put in, the same stripe hatched on a line that was written over, and a small mark at the edge between two lines where lines were taken out. A line that stands as the last commit has
//! it has nothing. Git is asked out of the way of the window, for the file as the folder has it (`git diff HEAD`, so what is staged counts too), and asked again when the file is read again or
//! when what has changed in the project moves (a commit, a file staged or put back); a file that git has no history of (a new one, one of another computer, one shown at an older revision, one in
//! a folder that is no repository) draws nothing, and a refusal says nothing: the bar is a hint beside the lines and not a place for an error. The bars that were not there before come in over
//! half a second where motion is wanted, and the ones that were stay as they are. The facts come from `gitops::diff_text` and `diff::parse`; what is decided here is which line is which and how
//! the bar is drawn.

use super::*;
use crate::design::motion;
use crate::diff::{self, Side};
use crate::gitops::{self, Scope};
use gpui_kit::{AnyElement, PathBuilder, Task, canvas, pattern_slash, point};
use std::collections::{BTreeMap, BTreeSet};

/// How far from the left edge of its row the bar stands, and how wide it is: inside the margin that the rows have at the left of their numbers.
const LEFT: f32 = 4.0;
const WIDTH: f32 = 3.0;

/// The mark of lines that were taken out: a small triangle that points at the edge between two lines, this wide and this tall.
const NOTCH: (f32, f32) = (5.0, 6.0);

/// The most lines that one answer keeps a mark for: the viewer reads no more lines than this of a file (`disk::GLANCE_LINES`).
const MOST: usize = 20_000;

/// How a line stands against the last commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    /// A line that is new: no line of the last commit was taken out where it stands.
    Added,
    /// A line that was written over: lines of the last commit were taken out where it stands, and it was put in their place.
    Modified,
}

/// What changed in a file since the last commit, by the number of its lines (counted from 1).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Marks {
    /// The lines that were put in or written over.
    lines: BTreeMap<usize, Change>,
    /// The lines that have lines of the last commit taken out just above them; the number past the last line says that the end of the file lost some.
    taken: BTreeSet<usize>,
}

impl Marks {
    /// Whether the file stands as the last commit has it, as far as the lines can say.
    pub(super) fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.taken.is_empty()
    }

    /// How line `line` stands, when it differs from the last commit.
    pub(super) fn line(&self, line: usize) -> Option<Change> {
        self.lines.get(&line).copied()
    }

    /// Whether lines of the last commit were taken out just above line `line`.
    pub(super) fn taken_above(&self, line: usize) -> bool {
        self.taken.contains(&line)
    }
}

/// Which lines of the file as it is differ from the last commit, from what git wrote of it. A run of lines that were put in with none taken out is new; a run that took lines out and put
/// others in their place is written over, all of its new lines (a longer run does not split in two, as the editor does not split it); a run that only took lines out is a mark at the
/// line that follows it, or past the last line when nothing follows.
pub(super) fn marks_of(diff: &diff::Diff) -> Marks {
    let mut marks = Marks::default();
    if diff.binary {
        return marks;
    }
    for hunk in &diff.hunks {
        let lines = &hunk.lines;
        // The number of the last line of the file as it is that this piece has passed: where lines that were taken out stood when nothing is under them.
        let mut passed: Option<usize> = None;
        let mut at = 0;
        while at < lines.len() {
            if lines[at].side == Side::Context {
                passed = lines[at].new.or(passed);
                at += 1;
                continue;
            }
            let start = at;
            while at < lines.len() && lines[at].side != Side::Context {
                at += 1;
            }
            let run = &lines[start..at];
            let put_in: Vec<usize> = run.iter().filter(|line| line.side == Side::Added).filter_map(|line| line.new).collect();
            let taken_out = run.iter().filter(|line| line.side == Side::Removed).count();
            if put_in.is_empty() {
                if taken_out > 0 {
                    let below = lines.get(at).and_then(|line| line.new).or_else(|| passed.map(|line| line + 1)).unwrap_or(1);
                    marks.taken.insert(below);
                }
            } else {
                let change = if taken_out > 0 { Change::Modified } else { Change::Added };
                for line in put_in {
                    if marks.lines.len() >= MOST {
                        return marks;
                    }
                    marks.lines.insert(line, change);
                }
            }
            passed = run.iter().rev().find_map(|line| line.new).or(passed);
        }
    }
    marks
}

/// What git says of the file `rel` of the project at `root`, as marks: none where it cannot say (not a repository, no commit yet) or the file is not text.
fn marks_in(root: &Path, rel: &str) -> Option<Marks> {
    let text = gitops::diff_text(root, rel, Scope::Head).ok()?;
    let diff = diff::parse(&text);
    (!diff.binary).then(|| marks_of(&diff))
}

/// How far the bars that are new have come in, `age` after the answer came: nothing at first and all of it when the move is over; at once where motion is not wanted.
fn shade_after(age: Duration, moves: bool) -> f32 {
    if !moves {
        return 1.0;
    }
    let done = age.as_secs_f32() / motion::BAR_IN.time.as_secs_f32();
    motion::BAR_IN.curve.at(done)
}

/// The bar of a file in the viewer.
pub(super) struct Changed {
    /// What git said, once it has said it. It stays while the next answer is asked for, so that a file that is written to does not blink.
    said: Option<Said>,
    /// The asking: dropped, it ends.
    _reading: Task<()>,
}

/// An answer of git: what it said, of a text of how many lines, what was said before it and when this came.
struct Said {
    marks: Arc<Marks>,
    /// How many lines the text had when git was asked. A text that has more or fewer now is not what `marks` is of, and nothing is drawn until the new answer comes.
    of: usize,
    /// The marks of the answer before, whatever lines it was of: a bar that stood at the same line the same way is not new, so it does not come in again.
    before: Option<Arc<Marks>>,
    came: Instant,
}

impl Preview {
    /// Whether the lines of the file can be marked: the text of a file of this computer as the folder has it, not an older revision and not a plugin's document.
    pub(super) fn can_mark(&self) -> bool {
        !self.far && self.at.is_none() && self.on_file() && matches!(self.file(), Shown::Text { rows, .. } if !rows.is_empty())
    }

    /// What the rows of a text of `drawn` lines draw of the bar: none for a file git has said nothing of, or said nothing was changed in, or said it of another text.
    pub(super) fn bars(&self, drawn: usize) -> Option<Bars> {
        let said = self.aids.changed.as_ref()?.said.as_ref().filter(|said| said.of == drawn && !said.marks.is_empty())?;
        let age = crate::widgets::now().saturating_duration_since(said.came);
        Some(Bars { marks: said.marks.clone(), before: said.before.clone(), shade: shade_after(age, crate::widgets::moves()) })
    }
}

/// Asks git what changed in the file that `preview` shows. A text that cannot be marked puts the bar away; for one that can, what was said before stays to be drawn until the new answer comes.
pub(super) fn ask(preview: &mut Preview, cx: &mut Context<Workspace>) {
    if !preview.can_mark() {
        preview.aids.changed = None;
        return;
    }
    let of = match preview.file() {
        Shown::Text { rows, .. } => rows.len(),
        _ => return,
    };
    let (root, rel, path) = (preview.root.clone(), preview.rel.clone(), preview.path.clone());
    let said = preview.aids.changed.take().and_then(|changed| changed.said);
    let reading = cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn(async move { marks_in(&root, &rel) }).await;
        let _ = this.update(cx, |this, cx| this.preview_changed_read(path, of, found, cx));
    });
    preview.aids.changed = Some(Changed { said, _reading: reading });
}

impl Workspace {
    /// What has changed in the project moved (a commit, a file staged or put back, a branch left): the bar of the file that is read is asked for again, as it is not read again for that.
    pub(in crate::workspace) fn preview_changed_ask(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        if preview.can_mark() {
            ask(preview, cx);
        }
    }

    /// What git said of `path`, for a text of `of` lines. It is kept if that file is still the one that is read; an answer that says what was said before changes nothing, so the bars do not come in
    /// again for a file that was read again and is the same.
    fn preview_changed_read(&mut self, path: PathBuf, of: usize, found: Option<Marks>, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == path) else { return };
        let Some(changed) = preview.aids.changed.as_mut() else { return };
        let old = changed.said.take();
        changed.said = match (found, old) {
            (Some(marks), Some(old)) if *old.marks == marks => Some(Said { of, ..old }),
            (Some(marks), old) => Some(Said { marks: Arc::new(marks), of, before: old.map(|old| old.marks), came: crate::widgets::now() }),
            (None, _) => None,
        };
        cx.notify();
    }
}

/// What the rows of a text draw of the bar: the marks, and how far the bars that are new have come in.
pub(super) struct Bars {
    marks: Arc<Marks>,
    before: Option<Arc<Marks>>,
    /// 0 when the new bars have just come and 1 when they are all there.
    shade: f32,
}

impl Bars {
    /// Asks for the next frame while the new bars are coming in; none once they are all there, and none under a clock that is stepped by hand, where time does not go on by itself.
    pub(super) fn keep_coming(&self, window: &Window) {
        if self.shade < 1.0 && !crate::widgets::step_mode() {
            window.request_animation_frame();
        }
    }

    /// How whole a bar of this kind is at this line: a bar that stood there the same way before is whole, a new one is as far in as the move has come.
    fn shade_of(&self, line: usize, change: Change) -> f32 {
        if self.before.as_ref().is_some_and(|before| before.line(line) == Some(change)) { 1.0 } else { self.shade }
    }

    /// The same for the mark of lines taken out above line `line`.
    fn shade_of_taken(&self, line: usize) -> f32 {
        if self.before.as_ref().is_some_and(|before| before.taken_above(line)) { 1.0 } else { self.shade }
    }

    /// Which marks stand in the row of line `line` (of `last` lines): its bar, the mark of lines taken out above it, and under the last line the mark of lines taken out after it.
    fn parts(&self, line: usize, last: usize) -> Vec<Part> {
        let mut parts = Vec::new();
        if let Some(change) = self.marks.line(line) {
            parts.push(Part::Bar { change, shade: self.shade_of(line, change) });
        }
        if self.marks.taken_above(line) {
            parts.push(Part::Notch { at_top: true, shade: self.shade_of_taken(line) });
        }
        if line == last && self.marks.taken_above(last + 1) {
            parts.push(Part::Notch { at_top: false, shade: self.shade_of_taken(last + 1) });
        }
        parts
    }

    /// What goes in the row of line `line` (of `last` lines): its marks, each at the left edge of the row and taking no room.
    pub(super) fn of(&self, line: usize, last: usize, theme: Theme) -> Vec<AnyElement> {
        let drawn = |part| match part {
            Part::Bar { change, shade } => bar(change, line, shade, theme),
            Part::Notch { at_top, shade } => notch(at_top, shade, theme),
        };
        self.parts(line, last).into_iter().map(drawn).collect()
    }
}

/// One mark of a row, as far as it is decided and not yet drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    /// The bar of the line, and how far in it is.
    Bar { change: Change, shade: f32 },
    /// The mark of lines that were taken out, at the top of the row or at the foot of it, and how far in it is.
    Notch { at_top: bool, shade: f32 },
}

/// The bar of one line: solid where lines were put in, hatched where they were written over.
fn bar(change: Change, line: usize, shade: f32, theme: Theme) -> AnyElement {
    let stripe = div().absolute().left(px(LEFT)).top_0().h_full().w(px(WIDTH));
    let (stripe, kind) = match change {
        Change::Added => (stripe.bg(theme.diff_add().opacity(shade)), "added"),
        // accent: owed — the stripe of a line that was changed is told in the accent: a state that a later slice moves to a tone
        Change::Modified => (stripe.bg(pattern_slash(theme.accent.opacity(shade), 2.5, 2.5)), "modified"),
    };
    probe::named(stripe, move || format!("file-preview-bar-{kind}-{line}")).into_any_element()
}

/// The mark of lines that were taken out: a triangle at the left edge, at the top of the row that follows them or, for lines taken out of the end of the file, at the bottom of the last row.
fn notch(at_top: bool, shade: f32, theme: Theme) -> AnyElement {
    let colour = theme.diff_del().opacity(shade);
    let mark = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let (left, right) = (bounds.origin.x, bounds.origin.x + bounds.size.width);
            let (top, bottom) = (bounds.origin.y, bounds.origin.y + bounds.size.height);
            let middle = top + bounds.size.height / 2.0;
            let mut path = PathBuilder::fill();
            path.add_polygon(&[point(left, top), point(right, middle), point(left, bottom)], true);
            if let Ok(path) = path.build() {
                window.paint_path(path, colour);
            }
        },
    )
    .absolute()
    .left(px(LEFT))
    .w(px(NOTCH.0))
    .h(px(NOTCH.1));
    if at_top { mark.top_0() } else { mark.bottom_0() }.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What git writes before the first piece of a file's change.
    const HEAD: &str = "diff --git a/f b/f\nindex 1111111..2222222 100644\n--- a/f\n+++ b/f\n";

    fn marks(pieces: &str) -> Marks {
        marks_of(&diff::parse(&format!("{HEAD}{pieces}")))
    }

    fn lines(marks: &Marks) -> Vec<(usize, Change)> {
        marks.lines.iter().map(|(line, change)| (*line, *change)).collect()
    }

    #[test]
    fn lines_put_in_are_added_and_lines_put_in_the_place_of_others_are_modified() {
        let said = marks("@@ -1,3 +1,5 @@\n a\n b\n+c\n+d\n e\n@@ -10,3 +12,3 @@\n x\n-old\n+new\n y\n");
        assert_eq!(lines(&said), vec![(3, Change::Added), (4, Change::Added), (13, Change::Modified)]);
        assert!(said.taken.is_empty(), "nothing was taken out without a line put in its place");
    }

    #[test]
    fn a_run_that_takes_out_lines_and_puts_in_more_is_modified_whole_and_one_that_puts_in_fewer_is_too() {
        let longer = marks("@@ -1,2 +1,4 @@\n-a\n+A1\n+A2\n+A3\n b\n");
        assert_eq!(lines(&longer), vec![(1, Change::Modified), (2, Change::Modified), (3, Change::Modified)]);
        let shorter = marks("@@ -1,4 +1,2 @@\n-a\n-b\n-c\n+A\n d\n");
        assert_eq!(lines(&shorter), vec![(1, Change::Modified)]);
        assert!(shorter.taken.is_empty(), "the lines that went are counted against the one put in");
    }

    #[test]
    fn lines_taken_out_leave_a_mark_above_the_line_that_follows_them() {
        let said = marks("@@ -4,4 +4,2 @@\n a\n-b\n-c\n d\n");
        assert!(said.lines.is_empty());
        assert!(said.taken_above(5) && !said.taken_above(4) && !said.taken_above(6), "{:?}", said.taken);
        let top = marks("@@ -1,3 +1,2 @@\n-first\n second\n third\n");
        assert!(top.taken_above(1), "the first line went: the mark is above the line that is first now");
    }

    #[test]
    fn lines_taken_out_of_the_end_of_the_file_leave_their_mark_past_the_last_line() {
        let said = marks("@@ -8,3 +8,1 @@\n z\n-tail one\n-tail two\n");
        assert!(said.taken_above(9), "the file has eight lines now: the mark is past the last: {:?}", said.taken);
        assert!(said.lines.is_empty());
    }

    #[test]
    fn what_git_says_of_the_end_of_a_file_is_not_a_line_and_a_file_that_is_not_text_has_no_marks() {
        let said = marks("@@ -1,1 +1,2 @@\n a\n+b\n\\ No newline at end of file\n");
        assert_eq!(lines(&said), vec![(2, Change::Added)]);
        assert!(marks_of(&diff::parse("Binary files a/x and b/x differ\n")).is_empty());
        assert!(marks("").is_empty(), "a file that has not changed has no marks");
    }

    #[test]
    fn a_file_rewritten_from_its_first_line_to_its_last_keeps_no_more_marks_than_the_most() {
        let pieces = format!("@@ -0,0 +1,{} @@\n{}", MOST + 5, "+x\n".repeat(MOST + 5));
        let said = marks(&pieces);
        assert_eq!(said.lines.len(), MOST);
        assert_eq!(said.line(1), Some(Change::Added));
        assert_eq!(said.line(MOST + 1), None, "past the most nothing is kept");
    }

    #[test]
    fn the_bars_that_are_new_come_in_over_the_move_and_the_ones_that_stood_before_stay_whole() {
        let before = marks("@@ -1,3 +1,4 @@\n a\n b\n+c\n e\n");
        let now = marks("@@ -1,3 +1,4 @@\n a\n b\n+c\n e\n@@ -10,3 +11,3 @@\n x\n-old\n+new\n y\n");
        let bars = Bars { marks: Arc::new(now), before: Some(Arc::new(before)), shade: 0.25 };
        assert_eq!(bars.shade_of(3, Change::Added), 1.0, "it stood there already");
        assert_eq!(bars.shade_of(12, Change::Modified), 0.25, "it is new");
        assert_eq!(bars.shade_of(3, Change::Modified), 0.25, "it stood there as another kind");
        let first = Bars { marks: bars.marks.clone(), before: None, shade: 0.0 };
        assert_eq!(first.shade_of(3, Change::Added), 0.0, "the first answer has nothing before it: every bar comes in");
    }

    #[test]
    fn the_move_begins_with_nothing_and_ends_with_all_of_it_and_is_over_at_once_where_motion_is_not_wanted() {
        assert_eq!(shade_after(Duration::ZERO, true), 0.0);
        let half = shade_after(motion::BAR_IN.time / 2, true);
        assert!(half > 0.0 && half < 1.0, "{half}");
        assert_eq!(shade_after(motion::BAR_IN.time, true), 1.0);
        assert_eq!(shade_after(motion::BAR_IN.time * 3, true), 1.0);
        assert_eq!(shade_after(Duration::ZERO, false), 1.0, "motion is not wanted");
    }

    #[test]
    fn a_row_holds_what_its_line_has_and_nothing_for_a_line_that_is_as_the_last_commit_has_it() {
        let bars = |pieces: &str| Bars { marks: Arc::new(marks(pieces)), before: None, shade: 1.0 };
        let put = bars("@@ -1,2 +1,3 @@\n a\n+b\n c\n");
        assert!(put.parts(1, 3).is_empty(), "a line as it was");
        assert_eq!(put.parts(2, 3), vec![Part::Bar { change: Change::Added, shade: 1.0 }], "the bar of a line that was put in");
        let over = bars("@@ -1,2 +1,2 @@\n a\n-b\n+B\n");
        assert_eq!(over.parts(2, 2), vec![Part::Bar { change: Change::Modified, shade: 1.0 }], "the bar of a line that was written over");
        let above = bars("@@ -4,4 +4,2 @@\n a\n-b\n-c\n d\n");
        assert_eq!(above.parts(5, 9), vec![Part::Notch { at_top: true, shade: 1.0 }], "the mark of the lines that went is on the row of the line that follows them");
        assert!(above.parts(4, 9).is_empty());
        let end = bars("@@ -8,2 +8,1 @@\n z\n-tail\n");
        assert!(end.parts(7, 8).is_empty(), "the lines went from after the last line, not from here");
        assert_eq!(end.parts(8, 8), vec![Part::Notch { at_top: false, shade: 1.0 }], "the mark of the lines that went from the end is at the foot of the last row");
        let both = bars("@@ -1,3 +1,3 @@\n-a\n b\n+c\n");
        assert_eq!(both.parts(1, 2), vec![Part::Notch { at_top: true, shade: 1.0 }], "a line went from the top of the file: the mark is above the first line that is left");
        assert_eq!(both.parts(2, 2), vec![Part::Bar { change: Change::Added, shade: 1.0 }], "and the line put in at its end has its own bar");
    }
}
