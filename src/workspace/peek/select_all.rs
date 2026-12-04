//! Command-A in the change that is looked at (the `select-all` row in the viewer's own context): every line of the change is picked, so that Command-L (`add-to-prompt`) and the pill
//! of the bar under the head hand an agent all of it. The change is marked as picked (`Peek::all`) and the bar under the head says how many lines,
//! with the way to let them go (`Clear`, or Escape before it puts the change away).

use super::*;

/// Every line of the change that is a line of a file, as (piece, line): the notes that stand between lines (`\ No newline at end of file`) are no lines.
pub(super) fn every_line(shown: &diff::Diff) -> Vec<(usize, usize)> {
    shown
        .hunks
        .iter()
        .enumerate()
        .flat_map(|(hunk, piece)| piece.lines.iter().enumerate().filter(|(_, line)| line.side != diff::Side::Note).map(move |(at, _)| (hunk, at)))
        .collect()
}

impl Workspace {
    /// Command-A: all the lines of the change are picked. Where there is nothing to pick (the change is not read yet, or says why it has no lines) it does nothing.
    pub(super) fn peek_select_all(&mut self, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        if every_line(shown).is_empty() {
            return;
        }
        peek.all = true;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_change() -> diff::Diff {
        diff::parse("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n@@ -9,2 +9,3 @@\n nine\n+nine and a half\n ten\n\\ No newline at end of file\n")
    }

    #[test]
    fn every_line_of_every_piece_is_a_line_and_a_note_is_not() {
        let shown = a_change();
        let lines = every_line(&shown);
        assert_eq!(lines.len(), 7, "{lines:?}");
        assert_eq!(lines.first(), Some(&(0, 0)));
        assert_eq!(lines.last().map(|(hunk, _)| *hunk), Some(1));
        assert!(lines.iter().all(|&(hunk, at)| shown.hunks[hunk].lines[at].side != diff::Side::Note));
        assert!(every_line(&diff::Diff::default()).is_empty());
    }
}
