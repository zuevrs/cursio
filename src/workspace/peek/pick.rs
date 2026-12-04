//! Picking lines of the usual view of a change by their numbers, and copying them (b5175). A person who reads what an agent did wants to take a line out of it: to paste a name or a
//! command into a message, a search or a file. The change was a picture that nothing could be taken from (only the kit's viewer, which is not the default, picked lines), so a
//! press on the numbers of a line picks it, Shift picks the lines between that one and another, moving over the lines with the press down goes on with the pick, and Command-C
//! (or `Copy` in the bar that says how many are picked) puts their text on the clipboard. The lines that are picked are the same that Command-L and the pill of the bar hand to the
//! agent, so the bar under the head is the one place that says how many there are (`selection_bar`).

use super::*;

/// The lines that were picked: from the one that was pressed to the one that the pick goes on to, each told by its piece and its place in the piece (`find::At`), so that the lines
/// between are the ones whose places lie between the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Pick {
    anchor: (usize, usize),
    head: (usize, usize),
}

impl Pick {
    /// One line is picked.
    pub(super) fn at(line: (usize, usize)) -> Pick {
        Pick { anchor: line, head: line }
    }

    /// The pick goes on to another line, from the line it began at.
    pub(super) fn to(self, head: (usize, usize)) -> Pick {
        Pick { head, ..self }
    }

    /// Whether a line is among the picked: it is between the line that was pressed and the one that the pick goes on to, whichever of them is first.
    pub(super) fn has(&self, at: (usize, usize)) -> bool {
        let (first, last) = if self.anchor <= self.head { (self.anchor, self.head) } else { (self.head, self.anchor) };
        first <= at && at <= last
    }
}

/// The keys that copy the lines that are picked, as the window says them: Command-C on a Mac and Ctrl+C on a PC (a key that is no command of the table, so `chord_or` says it).
pub(super) fn copy_keys() -> &'static str {
    crate::keymap::live::chord_or("\u{2318}C", "ctrl-c")
}

/// Whether a keystroke is the one that copies, with no other modifier: Command-C on a Mac, Ctrl-C on a PC.
pub(super) fn is_copy(modifiers: gpui_kit::Modifiers, key: &str) -> bool {
    let (held, other) = if crate::keymap::windows::windows_keys() { (modifiers.control, modifiers.platform) } else { (modifiers.platform, modifiers.control) };
    held && !(other || modifiers.alt || modifiers.shift) && key == "c"
}

/// The text of the lines `lines` of `shown`, a line to a line, as the file has it: what Copy puts on the clipboard. A place that is not a line of the change is left out.
pub(super) fn text_of(shown: &diff::Diff, lines: &[(usize, usize)]) -> String {
    lines
        .iter()
        .filter_map(|&(piece, at)| shown.hunks.get(piece).and_then(|hunk| hunk.lines.get(at)))
        .map(|line| line.text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

impl Workspace {
    /// A press on the numbers of a line: it is the line that is picked, or, with Shift and a line picked, the lines from that one to this. Command-A's pick of all lines is let go of:
    /// the press picks from where it is.
    pub(super) fn peek_pick(&mut self, at: (usize, usize), shift: bool, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        peek.all = false;
        peek.draw.pick = Some(match peek.draw.pick.filter(|_| shift) {
            Some(pick) => pick.to(at),
            None => Pick::at(at),
        });
        peek.draw.dragging = true;
        cx.notify();
    }

    /// The pointer moves over the line `at` with the press that picked a line still down: the pick goes on to it.
    pub(super) fn peek_pick_over(&mut self, at: (usize, usize), cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        if let Some(pick) = peek.draw.pick.filter(|pick| peek.draw.dragging && pick.head != at) {
            peek.draw.pick = Some(pick.to(at));
            cx.notify();
        }
    }

    /// The press is let go: moving over other lines does not go on with the pick.
    pub(super) fn peek_pick_up(&mut self) {
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.draw.dragging = false;
        }
    }

    /// Command-C, and the button `Copy` of the bar: the text of the lines that are picked goes on the clipboard, and a note says how many. Whether any line was picked: with none the key is
    /// left to what is behind the change.
    pub(super) fn peek_copy(&mut self, cx: &mut Context<Self>) -> bool {
        let lines = self.kit_selection();
        if lines.is_empty() {
            return false;
        }
        let Some(Looked::Shown(shown)) = self.files.card.peek.as_ref().map(|peek| &peek.state) else { return false };
        let text = text_of(shown, &lines);
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
        cx.emit(WorkspaceEvent::Tell(tr_n!(lines.len(), "Copied {n} line", "Copied {n} lines")));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_change() -> diff::Diff {
        diff::parse("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n three\n@@ -9,2 +9,3 @@\n nine\n+nine and a half\n ten\n")
    }

    #[test]
    fn a_pick_is_every_line_between_where_it_began_and_where_it_goes_on_to_in_whichever_order() {
        let pick = Pick::at((0, 1));
        assert!(pick.has((0, 1)) && !pick.has((0, 0)) && !pick.has((0, 2)));
        let down = pick.to((1, 0));
        assert!([(0, 1), (0, 2), (0, 3), (1, 0)].iter().all(|&at| down.has(at)));
        assert!(!down.has((0, 0)) && !down.has((1, 1)));
        // From a line further on to one before it picks the same lines, and the line it began at stays the first end.
        let up = Pick::at((1, 0)).to((0, 1));
        assert!([(0, 1), (0, 2), (0, 3), (1, 0)].iter().all(|&at| up.has(at)));
        assert!(!up.to((1, 2)).has((0, 3)), "going on from the line pressed first: the lines before it are no longer between");
        assert!(up.to((1, 2)).has((1, 1)));
    }

    #[test]
    fn what_is_copied_is_the_text_of_the_lines_a_line_to_a_line_and_nothing_of_a_place_that_is_not_a_line() {
        let shown = a_change();
        assert_eq!(text_of(&shown, &[(0, 1), (0, 2)]), "two\nTWO");
        assert_eq!(text_of(&shown, &[(1, 1)]), "nine and a half");
        assert_eq!(text_of(&shown, &[(0, 0), (7, 0), (0, 99)]), "one", "places that are not in the change are left out");
        assert_eq!(text_of(&shown, &[]), "");
        // A line is copied as the file has it: its tabs and trailing spaces stay.
        let tabbed = diff::parse("diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n+\tindented \n");
        assert_eq!(text_of(&tabbed, &[(0, 0)]), "\tindented ");
    }

    #[test]
    fn the_key_that_copies_is_command_c_on_a_mac_and_ctrl_c_on_a_pc_and_with_no_other_modifier() {
        let held = |platform: bool, control: bool, shift: bool| gpui_kit::Modifiers { platform, control, shift, ..Default::default() };
        assert!(is_copy(held(true, false, false), "c") && !is_copy(held(false, true, false), "c"), "a Mac: Command, not Control");
        assert!(!is_copy(held(true, false, true), "c") && !is_copy(held(true, false, false), "v"), "Shift makes it another key, and another letter is another key");
        crate::keymap::windows::as_a_pc(|| {
            assert!(is_copy(held(false, true, false), "c") && !is_copy(held(true, false, false), "c"), "a PC: Control, not the Windows key");
            assert!(!is_copy(held(false, true, true), "c"));
        });
    }
}
