//! `Show git blame` in the viewer of a file: a column between the numbers and the text that says who wrote each line and how long ago, on the first line of each run of one commit, with what
//! the commit said as the tip of the cell. Git is asked out of the way of the window, for the file as the folder has it, and asked again when the file is read again; a file that git has no
//! history of is said in a line and leaves the column off. The facts come from `gitops::blame_of`; what is decided here is only where they are shown.

use super::*;
use crate::gitops::{self, Facts};
use gpui_kit::{AnyElement, Task};

/// How wide the column is: a name and how long ago, in a size a little under the text's.
const WIDTH: f32 = 176.0;

/// The longest name that a cell makes room for; a longer one is cut at a whole letter.
const NAME: usize = 24;

/// The column of a file in the viewer while it is on.
pub(super) struct Blame {
    /// What git said of each line, once it has said it: one entry for each line of the file, the lines of one commit sharing theirs.
    pub(super) lines: Option<Arc<Vec<Arc<Facts>>>>,
    /// How many lines the text had when `lines` was asked for. A file that has more or fewer lines now is not what `lines` is of, and the column waits for the new answer.
    of: usize,
    /// The asking: dropped, it ends.
    _reading: Task<()>,
}

/// Asks git who wrote each line of the file that `preview` shows. What was said before stays to be drawn until the new answer comes, while the file has as many lines as it had, so a file that is
/// written to does not blink; a text that is not lines (the file went, or is another kind now) puts the column away.
pub(super) fn ask(preview: &mut Preview, cx: &mut Context<Workspace>) {
    let Shown::Text { rows, .. } = preview.file() else {
        preview.aids.blame = None;
        return;
    };
    let drawn = rows.len();
    let (root, rel, path) = (preview.root.clone(), preview.rel.clone(), preview.path.clone());
    let (lines, of) = preview.aids.blame.take().map_or((None, 0), |blame| (blame.lines, blame.of));
    let reading = cx.spawn(async move |this, cx| {
        let said = cx.background_executor().spawn(async move { gitops::blame_of(&root, &rel) }).await;
        let _ = this.update(cx, |this, cx| this.preview_blame_read(path, drawn, said, cx));
    });
    preview.aids.blame = Some(Blame { lines, of, _reading: reading });
}

/// The seconds since 1970 that ages are counted from.
pub(super) fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

/// How long ago a commit was written, in the words of the app (`3d ago`, `yesterday`); none for a time that git did not say or that is yet to come.
fn ago(time: i64, now: i64) -> Option<String> {
    (time > 0 && now >= time).then(|| crate::elapsed::ago(now - time))
}

/// What the cell of line `ix` says: who wrote it and how long ago on the first line of a run of one commit, and nothing on the lines that follow it.
fn words(lines: &[Arc<Facts>], ix: usize, now: i64) -> Option<String> {
    let facts = lines.get(ix)?;
    if ix > 0 && lines[ix - 1].oid == facts.oid {
        return None;
    }
    if facts.uncommitted {
        return Some(tr!("Not committed yet").to_string());
    }
    let who = crate::graphemes::head(&facts.author, NAME);
    Some(match ago(facts.time, now) {
        Some(ago) => format!("{who} \u{b7} {ago}"),
        None => who.to_string(),
    })
}

/// The tip of a cell: the commit's subject and, under it, what names it.
fn tip(facts: &Facts, now: i64) -> (String, String) {
    if facts.uncommitted {
        return (tr!("Not committed yet").to_string(), tr!("This line is in the folder only; no commit has it").to_string());
    }
    let mut hint = vec![facts.short().to_string(), crate::graphemes::head(&facts.author, 80).to_string()];
    hint.extend(ago(facts.time, now));
    (crate::graphemes::head(&facts.summary, 120).to_string(), hint.join(" \u{b7} "))
}

/// The cell of line `ix` (counted from 0), as wide as the column.
pub(super) fn cell(lines: &[Arc<Facts>], ix: usize, now: i64, size: f32, theme: Theme) -> AnyElement {
    let said = words(lines, ix, now);
    let tip = said.is_some().then(|| tip(&lines[ix], now));
    let cell = div()
        .id(("preview-blame", ix))
        .w(px(WIDTH))
        .flex_none()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px((size - 1.5).max(9.0)))
        .text_color(theme.text_faint)
        .when_some(tip, |cell, (title, hint)| cell.tooltip(widgets::tip_with(title, hint, theme)))
        .child(SharedString::from(said.unwrap_or_default()));
    probe::named(cell, move || format!("file-preview-blame-{}", ix + 1)).into_any_element()
}

/// The line that the harness says of the column: how many lines and whose, each person once in the order they come.
pub(super) fn describe(lines: &[Arc<Facts>]) -> String {
    let mut who: Vec<&str> = Vec::new();
    for facts in lines {
        let name = if facts.uncommitted { "uncommitted" } else { facts.author.as_str() };
        if !who.contains(&name) {
            who.push(name);
        }
    }
    format!("preview blame: {} lines by {}\n", lines.len(), who.join(", "))
}

impl Preview {
    /// Whether there is a column to fill: the lines of a file of this computer, as the folder has it, with their numbers drawn.
    pub(super) fn can_blame(&self) -> bool {
        !self.far
            && self.at.is_none()
            && self.page == Page::Raw
            && self.on_file()
            && matches!(self.file(), Shown::Text { rows, .. } if !rows.is_empty())
    }

    /// What was said of each line, if it is of the text that is drawn: a file that has as many lines as when git was asked, and fewer said than drawn for a file so long that git's answer was cut.
    pub(super) fn blame_lines(&self, drawn: usize) -> Option<Arc<Vec<Arc<Facts>>>> {
        let blame = self.aids.blame.as_ref()?;
        blame.lines.clone().filter(|_| blame.of == drawn)
    }
}

impl Workspace {
    /// Whether the palette offers `Show git blame`: a file is read in the viewer and its lines are drawn.
    pub(in crate::workspace) fn preview_can_blame(&self) -> bool {
        self.files.card.preview.as_ref().is_some_and(Preview::can_blame)
    }

    /// Whether the column is on for the file that is looked at: the row of the palette says `Hide` while it is.
    pub(in crate::workspace) fn preview_blame_on(&self) -> bool {
        self.files.card.preview.as_ref().is_some_and(|preview| preview.aids.blame.is_some())
    }

    /// `Show git blame`, or `Hide git blame` while it is on: the column goes away when it is on, and is asked for when it is not.
    pub(in crate::workspace) fn preview_blame_toggle(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut() else { return };
        if preview.aids.blame.take().is_some() {
            cx.notify();
        } else if preview.can_blame() {
            ask(preview, cx);
            cx.notify();
        }
    }

    /// What git said of `path`, for a text of `drawn` lines. It is put beside the lines if that file is still the one that is read and the column is still on; a refusal is said in a line and
    /// puts the column off.
    fn preview_blame_read(&mut self, path: PathBuf, drawn: usize, said: Result<Vec<Arc<Facts>>, gitops::Error>, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_mut().filter(|preview| preview.path == path) else { return };
        let Some(blame) = preview.aids.blame.as_mut() else { return };
        match said {
            Ok(lines) => {
                blame.lines = Some(Arc::new(lines));
                blame.of = drawn;
            }
            Err(error) => {
                preview.aids.blame = None;
                let line = format!("{} {}", tr!("No blame for this file:"), crate::graphemes::head(&error.to_string(), 160));
                self.say_here(line, true, cx);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(oid: &str, author: &str, time: i64) -> Arc<Facts> {
        Arc::new(Facts { oid: oid.to_string(), author: author.to_string(), time, summary: "a subject".to_string(), uncommitted: false })
    }

    fn loose() -> Arc<Facts> {
        Arc::new(Facts { oid: "0".repeat(40), author: "Not Committed Yet".to_string(), uncommitted: true, ..Facts::default() })
    }

    #[test]
    fn the_first_line_of_a_run_says_who_and_when_and_the_rest_of_the_run_says_nothing() {
        let (ann, bo) = (facts("a1", "Ann Lee", 1_000), facts("b2", "Bo", 2_000));
        let lines = [ann.clone(), ann.clone(), bo.clone(), ann];
        let now = 1_000 + 3 * 86_400;
        let first = words(&lines, 0, now).expect("the first line of a run");
        assert!(first.contains("Ann Lee") && first.contains(&crate::elapsed::ago(3 * 86_400)), "{first}");
        assert_eq!(words(&lines, 1, now), None, "the second line of a run of one commit");
        let second = words(&lines, 2, now).expect("another commit");
        assert!(second.contains("Bo") && second.contains(&crate::elapsed::ago(3 * 86_400 - 1_000)), "{second}");
        assert!(words(&lines, 3, now).is_some(), "a commit that comes again after another is named again");
        assert_eq!(words(&lines, 4, now), None, "a line that is not there");
    }

    #[test]
    fn a_time_that_git_did_not_say_or_that_is_yet_to_come_is_left_out_and_a_long_name_is_cut_whole() {
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} Zo\u{eb}".repeat(20);
        let lines = [facts("a1", "Ann", 0), facts("b2", &family, 5_000)];
        assert_eq!(words(&lines, 0, 9_000).as_deref(), Some("Ann"), "no time, no age");
        let cut = words(&lines, 1, 100).expect("a name");
        assert_eq!(cut, crate::graphemes::head(&family, NAME), "a commit from the future has no age, and the name is cut to what a cell holds");
        assert!(!cut.ends_with('\u{200d}'), "never in the middle of a family of emoji: {cut}");
    }

    #[test]
    fn a_line_that_no_commit_has_is_told_so_in_the_cell_and_in_the_tip_alike() {
        let lines = [loose()];
        let cell = words(&lines, 0, 10).expect("a line that is told");
        assert!(!cell.is_empty() && !cell.contains("Not Committed Yet"), "the words are the window's, not git's: {cell}");
        assert_eq!(tip(&loose(), 10).0, cell);
    }

    #[test]
    fn the_tip_has_the_subject_and_what_names_the_commit() {
        let (title, hint) = tip(&facts("0123456789abcdef", "Ann Lee", 1_000), 1_000 + 7 * 86_400);
        assert_eq!(title, "a subject");
        assert!(hint.contains("0123456") && !hint.contains("01234567"), "the commit as a person names it: {hint}");
        assert!(hint.contains("Ann Lee") && hint.contains(&crate::elapsed::ago(7 * 86_400)), "{hint}");
    }

    #[test]
    fn the_harness_names_the_lines_and_the_people_once_each_in_the_order_they_come() {
        let (ann, bo) = (facts("a1", "Ann Lee", 1), facts("b2", "Bo Chen", 2));
        assert_eq!(describe(&[ann.clone(), bo, ann, loose()]), "preview blame: 4 lines by Ann Lee, Bo Chen, uncommitted\n");
    }
}
