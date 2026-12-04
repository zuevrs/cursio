//! More lines around a change: `Show 20 more lines` over, between and under the pieces of the change that is looked at.
//!
//! `git diff` shows three unchanged lines on each side of a piece. A person who reads a change wants more of them now and then: the line over a
//! changed condition, the end of the function under it. What is opened is kept here, by stretch (`gitops::context::Expansion`), and the lines
//! are those of the whole file, which is read the first time one is asked for, in one go, by the same `cursio git diff` that the pieces came
//! from (`Do::DiffWide`): on this computer or on another one, for what is staged, what is not, and what is since the base. The arithmetic is
//! `gitops::context`; what is here is the state of one change that is looked at, the read, the rows and the keys. The pieces themselves
//! are never touched: staging a piece, a comment on a line and the markers along the edge go on as they were.

use super::rows::Face;
use super::*;
use crate::gitops::context::{self, Expansion, Gap, MOST_LINES, Row, Shown, Wide, Why};

/// How tall the row that opens more lines is.
const ROW: f32 = 26.0;

/// What is said where the rows would be, when a file is too long for them.
const TOO_LONG: &str = tr_const!("More lines are not shown around the change of a file of more than 5,000 lines.");
/// What is said when as many lines are open as there is room for.
const FULL: &str = tr_const!("That is as many lines as are opened around a change (600).");
/// What is said when what git printed cannot be taken for the lines of the file.
const UNREADABLE: &str = tr_const!("The lines around the change could not be read.");

/// What a press of a row or of a key asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    /// The row of a stretch: twenty more lines.
    Step(usize),
    /// The row of a stretch: all of it, where it is not long.
    All(usize),
    /// The key `z`: twenty more on each side of a piece.
    Around(usize),
    /// The key `shift-z`: every stretch whole, as far as there is room.
    Everything,
}

/// The whole file around the pieces: not read until a person asks for a line of it.
enum File {
    Unread,
    /// On its way. `then` is what is done with it when it comes.
    Reading { then: Option<Ask>, _task: Task<()> },
    /// Read, and it is the file that the pieces were read of.
    Held(Wide),
    /// It cannot be had, and why: that is said where the rows would be.
    Refused(String),
}

/// What is opened of the change that is looked at, and the file it is opened out of.
pub(super) struct More {
    open: Expansion,
    file: File,
    /// How many pieces the change had when something was opened: a change of another number of pieces has other stretches.
    pieces: usize,
    /// What was asked while the file was read of a change that had moved, and how many pieces that change had: it is asked again when the
    /// pieces have been read again and are as many (a row that was pressed is a number of a stretch, which is another stretch if they are not).
    wanted: Option<(Ask, usize)>,
}

impl Default for More {
    fn default() -> More {
        More { open: Expansion::default(), file: File::Unread, pieces: 0, wanted: None }
    }
}

/// What the stretches around the pieces of a change come to, for drawing.
pub(super) struct Plan {
    /// The stretch `n` lies before the piece `n`; the last one lies after the last piece.
    pub(super) stretches: Vec<Shown>,
    /// What is said after the last piece in the place of rows that cannot be offered, and why.
    pub(super) said: Option<String>,
}

impl Plan {
    /// How many rows are drawn in each stretch, for the track of marks along the edge.
    pub(super) fn rows(&self) -> Vec<usize> {
        let mut rows: Vec<usize> =
            self.stretches.iter().map(|stretch| stretch.top.len() + usize::from(stretch.row.is_some()) + stretch.bottom.len()).collect();
        if let Some(last) = rows.last_mut() {
            *last += usize::from(self.said.is_some());
        }
        rows
    }
}

/// Whether the last piece ends past the most lines that a file that is opened up may have: that is known without reading the file.
fn too_long(gaps: &[Gap]) -> bool {
    gaps.last().is_some_and(|gap| gap.new > MOST_LINES + 1)
}

impl More {
    /// The file as far as it is read.
    fn wide(&self) -> Option<&Wide> {
        match &self.file {
            File::Held(wide) => Some(wide),
            _ => None,
        }
    }

    /// Whether there is anything to open: a stretch that hides lines, in a file that may be opened up. A key asks it first, so that a new file,
    /// one that is long and one that was refused are never read for nothing.
    fn can_open(&self, shown: &diff::Diff) -> bool {
        let Some(gaps) = context::gaps(shown, self.wide().map(Wide::total)) else { return false };
        !too_long(&gaps) && !matches!(self.file, File::Refused(_)) && gaps.iter().any(|gap| gap.hidden != Some(0))
    }

    /// The stretches of `shown` and what each comes to now, or none when the numbers of its pieces do not hold together (nothing is offered
    /// then: lines in the wrong place are worse than none).
    pub(super) fn plan(&self, shown: &diff::Diff) -> Option<Plan> {
        let wide = self.wide();
        let gaps = context::gaps(shown, wide.map(Wide::total))?;
        let mut stretches = context::plan(&gaps, &self.open, wide);
        // The file is longer than a file that is opened up may be.
        let long = too_long(&gaps);
        let said = match &self.file {
            File::Refused(why) => Some(why.clone()),
            _ if long => Some(tr!(TOO_LONG).to_string()),
            File::Held(_) if self.open.is_full() => Some(tr!(FULL).to_string()),
            _ => None,
        };
        if long || matches!(self.file, File::Refused(_)) {
            for stretch in &mut stretches {
                stretch.row = None;
            }
        }
        Some(Plan { stretches, said })
    }

    /// What was asked, done: opened in the stretches of `shown`. The file must be held.
    fn apply(&mut self, ask: Ask, shown: &diff::Diff) {
        let File::Held(wide) = &self.file else { return };
        let Some(gaps) = context::gaps(shown, Some(wide.total())) else { return };
        match ask {
            Ask::Step(at) => self.open.more(&gaps, at),
            Ask::All(at) => self.open.all_of(&gaps, at),
            Ask::Around(piece) => self.open.around(&gaps, piece),
            Ask::Everything => self.open.everything(&gaps),
        }
        self.pieces = shown.hunks.len();
    }

    /// What the harness is told of it: the file, how much is open, and for each stretch the lines opened under the piece above it and over the
    /// piece below it (`10+10`) and what its row offers.
    pub(super) fn describe(&self, shown: &diff::Diff) -> String {
        let file = match &self.file {
            File::Unread => "not read".to_string(),
            File::Reading { .. } => "being read".to_string(),
            File::Held(wide) => format!("{} lines", wide.total()),
            File::Refused(why) => format!("refused: {why}"),
        };
        let Some(plan) = self.plan(shown) else { return format!("peek more: file {file}, no stretches\n") };
        let stretches: Vec<String> = plan
            .stretches
            .iter()
            .enumerate()
            .map(|(at, stretch)| {
                let row = match stretch.row {
                    Some(Row { rest: Some(rest), .. }) => format!("row of {rest}"),
                    Some(Row { rest: None, .. }) => "row of unknown length".to_string(),
                    None => "no row".to_string(),
                };
                format!("[{at}: {}+{}, {row}]", stretch.top.len(), stretch.bottom.len())
            })
            .collect();
        let said = plan.said.map(|said| format!(", says \"{said}\"")).unwrap_or_default();
        format!("peek more: file {file}, {} opened {}{said}\n", self.open.total(), stretches.join(" "))
    }
}

/// The piece that is being read: the one whose block is at the top of what is seen. The change is a list of blocks, one for each piece with
/// the stretch before it, and one more for what is under the last piece.
fn piece_in_view(scroll: &ScrollHandle, pieces: usize) -> usize {
    let top = scroll.bounds().top() - scroll.offset().y;
    let mut at = 0;
    for ix in 0..pieces {
        if scroll.bounds_for_item(ix).is_some_and(|bounds| bounds.top() <= top + px(1.0)) {
            at = ix;
        } else {
            break;
        }
    }
    at
}

impl Workspace {
    /// A row was pressed, or a key: the lines are opened. The first time, the file is read for it, and they are opened when it comes.
    pub(super) fn peek_more(&mut self, ask: Ask, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        if !peek.more.can_open(shown) {
            return;
        }
        match &mut peek.more.file {
            File::Held(_) => {
                peek.more.apply(ask, shown);
                cx.notify();
            }
            File::Reading { then, .. } => *then = Some(ask),
            File::Unread => self.peek_more_read(Some(ask), cx),
            File::Refused(_) => {}
        }
    }

    /// The keys of the change: `z` opens twenty more lines on each side of the piece that is being read, `shift-z` every stretch.
    pub(super) fn peek_more_key(&mut self, everything: bool, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        if shown.hunks.is_empty() {
            return;
        }
        let ask = if everything { Ask::Everything } else { Ask::Around(piece_in_view(&peek.scroll, shown.hunks.len()).min(shown.hunks.len() - 1)) };
        self.peek_more(ask, cx);
    }

    /// Whether the change that is looked at still hides lines that a key would open, which is when a row is drawn somewhere in it: the
    /// palette lists `Show more lines` for it. Not while a comment is typed (the keys are the field's), not in the kit's viewer, which has
    /// its own keys, and not when everything is open already, or the file is too long to open, or was refused.
    pub(in crate::workspace) fn peek_can_show_more(&self) -> bool {
        let Some(peek) = self.files.card.peek.as_ref() else { return false };
        if peek.kit.is_some() || peek.writing.is_some() {
            return false;
        }
        let Looked::Shown(shown) = &peek.state else { return false };
        peek.more.plan(shown).is_some_and(|plan| plan.said.is_none() && plan.stretches.iter().any(|stretch| stretch.row.is_some()))
    }

    /// The palette's `Show more lines`: what the key `z` does, twenty more lines on each side of the piece that is being read. The palette
    /// gave the keyboard to the pane when it went away, and the person is still in the change, so the keys of the change (`z` again, `]`,
    /// Esc) get it back; otherwise the next `z` would be typed into the shell.
    pub(in crate::workspace) fn peek_show_more_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.peek_can_show_more() {
            self.peek_more_key(false, cx);
            let focus = self.peek_focus_handle(cx);
            window.focus(&focus, cx);
        }
    }

    /// The whole file is asked for, where the project is (`cursio git diff --context`, so on another computer it is read there), and is
    /// taken when it comes.
    fn peek_more_read(&mut self, then: Option<Ask>, cx: &mut Context<Self>) {
        let place = self.ship_target().ok().map(|(place, _)| place);
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Some(place) = place else {
            peek.more.file = File::Refused(tr!("There is no folder to read the lines from.").to_string());
            cx.notify();
            return;
        };
        let (root, path) = (peek.root.clone(), peek.path.clone());
        let scope = peek.scope.unwrap_or(gitops::Scope::Head);
        // What differs from the base is read against the base that a person picked in the Branch view, where one was; no other part is.
        let against = self.files.card.ship.picked_base(&root).filter(|_| scope == gitops::Scope::BranchBase);
        let (kept_root, kept_path) = (root.clone(), path.clone());
        let task = cx.spawn(async move |this, cx| {
            let said = cx.background_executor().spawn(async move { ship::ask(&place, &root, &ship::Do::DiffWide { path, scope, against }) }).await;
            let _ = this.update(cx, |this, cx| this.peek_more_arrived(&kept_root, &kept_path, said, cx));
        });
        peek.more.file = File::Reading { then, _task: task };
    }

    /// The file came, or the reason that it did not. It is taken only if it is the file that the pieces on the screen were read of.
    fn peek_more_arrived(&mut self, root: &Path, path: &str, said: Result<serde_json::Value, gitops::Error>, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        if peek.root != root || peek.path != path {
            return;
        }
        let then = match std::mem::replace(&mut peek.more.file, File::Unread) {
            File::Reading { then, .. } => then,
            other => {
                peek.more.file = other;
                return;
            }
        };
        let Looked::Shown(shown) = &peek.state else { return };
        let text = match &said {
            Ok(value) => value.get("diff").and_then(|text| text.as_str()).unwrap_or_default(),
            Err(error) => {
                peek.more.file = File::Refused(tr_f!("The lines around the change could not be read: {error}.", error = error));
                cx.notify();
                return;
            }
        };
        match Wide::read(text) {
            Ok(wide) if wide.agrees_with(shown) => {
                peek.more.file = File::Held(wide);
                if let Some(ask) = then {
                    peek.more.apply(ask, shown);
                }
            }
            Ok(_) => {
                // The file changed between the two readings: the pieces are read again, and what was asked is asked again with them.
                peek.more.wanted = then.map(|ask| (ask, shown.hunks.len()));
                peek.stale = true;
                self.card_refresh_peek(true, cx);
            }
            Err(Why::TooLong) => peek.more.file = File::Refused(tr!(TOO_LONG).to_string()),
            Err(Why::Unreadable) => peek.more.file = File::Refused(tr!(UNREADABLE).to_string()),
        }
        cx.notify();
    }

    /// The pieces of the change were read again and are not the same. What was opened stays where the pieces are the same in number, and the
    /// file is read again where it is not the file of these pieces any more; what was refused is looked into again.
    pub(super) fn peek_more_follow(&mut self, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Looked::Shown(shown) = &peek.state else {
            peek.more = More::default();
            return;
        };
        let more = &mut peek.more;
        if more.pieces != shown.hunks.len() {
            more.open.clear();
        }
        let mut again = false;
        match &more.file {
            File::Held(wide) if wide.agrees_with(shown) => {}
            File::Held(_) => {
                again = !more.open.is_empty();
                more.file = File::Unread;
            }
            File::Refused(_) => more.file = File::Unread,
            File::Reading { .. } | File::Unread => {}
        }
        let pieces = shown.hunks.len();
        let wanted = more.wanted.take().filter(|(ask, then)| *ask == Ask::Everything || *then == pieces).map(|(ask, _)| ask);
        if again || wanted.is_some() {
            self.peek_more_read(wanted, cx);
        }
    }

    /// What is drawn of the stretch `at` of `plan`: the lines opened under the piece before it, the row that opens more, and the lines
    /// opened over the piece after it, with how many rows they take together (a line that goes on in more rows takes them all).
    pub(super) fn peek_stretch(
        &self,
        plan: &Plan,
        at: usize,
        split: bool,
        face: Face<'_>,
        cx: &mut Context<Self>,
    ) -> (Vec<gpui_kit::AnyElement>, usize) {
        let Some(stretch) = plan.stretches.get(at) else { return (Vec::new(), 0) };
        let mut rows = 0;
        let mut drawn: Vec<gpui_kit::AnyElement> = Vec::new();
        for line in &stretch.top {
            rows += wrap::count(&wrap::expand(&line.text), face.columns);
            drawn.push(self.opened_line(line, split, face, cx));
        }
        if let Some(row) = stretch.row {
            drawn.push(self.peek_more_row(row, at == 0, cx));
            rows += 1;
        }
        for line in &stretch.bottom {
            rows += wrap::count(&wrap::expand(&line.text), face.columns);
            drawn.push(self.opened_line(line, split, face, cx));
        }
        (drawn, rows)
    }

    /// A line of the file that the change left alone, as a line of a piece looks, with no click on it (it is in no piece, so a comment
    /// has nothing to be about).
    fn opened_line(&self, line: &diff::Line, split: bool, face: Face<'_>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let new = line.new.unwrap_or(0);
        if split {
            self.split_diff_line((new, true), new, Some((new, line)), Some((new, line)), face, cx)
        } else {
            probe::named(self.line_row(("peek-context", new), None, line, face, cx), move || format!("peek-context-{new}")).into_any_element()
        }
    }

    /// The row that stands for the lines that are still hidden: a quiet line that opens twenty more when pressed, with the way to open all
    /// of them beside it where they are not many. The whole row is the first of the two.
    fn peek_more_row(&self, row: Row, first: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let at = row.at;
        let (step, all) = (row.step_words(), row.all_words());
        let main = if step.is_some() { Ask::Step(at) } else { Ask::All(at) };
        let quiet = theme.text_faint;
        let words = step.clone().or_else(|| all.clone()).unwrap_or_default();
        let both = step.and(all);
        let element = div()
            .id(("peek-more", at))
            .flex_none()
            .w_full()
            .h(px(ROW))
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .overflow_hidden()
            .cursor_pointer()
            .text_size(px(SECOND))
            .text_color(quiet);
        // The pill under the pointer comes up and goes down over a tenth of a second or so, as Cursor's selectable cells do (the fill is laid before the row's children, under them).
        let element = controls::fade_hover_with(element, theme.pill_hover, |row| row.hover(|style| style.bg(theme.pill_hover)))
            .tooltip(widgets::tip(tr!("Show more lines"), Some(tr!("Shift-Z opens every stretch")), Some("Z".to_string()), theme))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.peek_more(main, cx)))
            .child(glyph(if first { assets::CHEVRONS_UP } else { assets::CHEVRONS_DOWN }, controls::ICON_SMALL, quiet))
            .child(div().min_w_0().truncate().child(SharedString::from(words)))
            .when_some(both, |row, all| {
                row.child(div().flex_none().child("\u{b7}")).child(probe::named(
                    div()
                        .id(("peek-more-all", at))
                        .flex_none()
                        .cursor_pointer()
                        .hover(|style| style.text_color(theme.text))
                        // The press is for this and not for the row that it lies on.
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.peek_more(Ask::All(at), cx);
                        }))
                        .child(SharedString::from(all)),
                    move || format!("peek-all-{at}"),
                ))
            });
        probe::named(element, move || format!("peek-more-{at}")).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing about the sizes of a stretch or its row changes with the cap: a plan with no stretch has no rows.
    #[test]
    fn a_plan_without_stretches_has_no_rows_and_the_reason_is_one_row_more_in_the_last_stretch() {
        let empty = Plan { stretches: Vec::new(), said: Some("x".to_string()) };
        assert!(empty.rows().is_empty());
        let one = Plan { stretches: vec![Shown::default(), Shown::default()], said: Some("x".to_string()) };
        assert_eq!(one.rows(), [0, 1]);
        let row = Shown { row: Some(Row { at: 0, rest: Some(6) }), ..Shown::default() };
        let two = Plan { stretches: vec![row, Shown::default()], said: None };
        assert_eq!(two.rows(), [1, 0]);
    }

    #[test]
    fn what_the_reasons_say_names_the_numbers_that_the_core_holds() {
        assert!(TOO_LONG.contains("5,000") && MOST_LINES == 5000);
        assert!(FULL.contains("600") && context::MOST_OPEN == 600);
    }
}
