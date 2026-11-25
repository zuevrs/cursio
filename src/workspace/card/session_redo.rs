//! Shift-Command-Z after an undo of an archive (b3604, Rex Beta's `Redo`): the archive that the undo took back is put away again, the one that was taken back last first, so that two undos
//! are put away again in the order the other way round. It is the step straight after an undo and nothing more: a press of Archive in between empties what can be redone, and so do the
//! seven seconds that the key has, which begin again with each undo and each redo (`session_archive_history`). The row `Redo` of the palette is listed only while there is a step to redo.
//!
//! A redo is a press of Archive like the first one: the same write of the marks, the same line with its Undo, and an entry in the history that Command-Z takes back (`archive_press`), so that
//! undo, redo and undo again go to and fro. It asks nothing first: the person said yes when the archive was made, and took it back a moment ago.

use super::*;

impl Workspace {
    /// Shift-Command-Z, and the row `Redo` of the palette: the archive that an undo took back last is put away again. A session that something was done to since the undo (it stands in the fold
    /// again, or its archiving is not what the undo left) is passed over, and a press none of whose sessions is as the undo left it is passed over whole, so that the key is not spent on a row that
    /// has nothing to take away. Whether it did anything is told, so that a key that has no undo to put away again goes on to whatever would have had it (a pane, the field of a Thread).
    pub(in crate::workspace) fn redo_last_archive(&mut self, cx: &mut Context<Self>) -> bool {
        let now = widgets::now();
        while let Some(group) = self.files.card.archived_lately.forward(now) {
            let keys: Vec<String> =
                group.into_iter().filter(|(key, before)| self.files.card.marks.archiving(key) == *before).map(|(key, _)| key).collect();
            if keys.is_empty() {
                continue;
            }
            self.archive_press(keys, true, cx);
            return true;
        }
        false
    }
}
