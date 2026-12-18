//! A file that a path in a pane's output names, opened in the viewer at the line the output named (`build100_g3`, t6). The view of the pane found
//! the file (`links::file_at`: there on this Mac, in the pane's folder or its project, one look at the disk) and said so in an event; the viewer
//! opens it as a row of the tree opens a file, and brings the line the path named into view and picks it (`Preview::go_to_line`, when the text
//! has been read). Nothing is sent to the program that printed the path.

use super::*;

impl Workspace {
    /// ⌘-click on a path in a pane's output (`TerminalViewEvent::OpenFile`). A window of another computer reads its files there, and the path that was
    /// found is a path of this Mac, so nothing is opened there. A file that the viewer cannot root (the Files panel shows another project than the
    /// pane's) is said in a line and not left as a click that did nothing.
    pub(in crate::workspace) fn preview_open_at_line(&mut self, path: &Path, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        self.preview_open_picking(path, line, window, cx);
    }

    /// A line of a file that the one search found in the text of the project's files (`%`, `Choice::Text`, b1620): the file is opened in the
    /// viewer as a row of the tree opens it, on this Mac or on the Computer the project is on (the path is the project's own: it came from
    /// the search of its files, and not from the output of a pane), and the line is brought into view and picked when the text has come.
    pub(in crate::workspace) fn preview_open_found_line(&mut self, path: &Path, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_open_picking(path, Some(line), window, cx);
    }

    /// A file that the one search found by its name (`Choice::File`, Enter on its row): opened in the viewer from its top, as a row of the tree opens it, on this Mac or on the Computer the
    /// project is on. The name goes to the prompt with the other key of the row (`mention_path`).
    pub(in crate::workspace) fn preview_open_found(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_open_picking(path, None, window, cx);
    }

    /// A file of a helper's Worktree that the result of its task names (`workspace/delegate/evidence.rs`): it is read from that Worktree, whichever project the Files panel shows, and the line where its
    /// change begins is picked in it when the text has been read. A file that is not below `root` is not opened, and a window of another computer opens nothing from here.
    pub(in crate::workspace) fn preview_open_in_tree(&mut self, root: &Path, path: &Path, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let Ok(rel) = path.strip_prefix(root) else { return };
        self.preview_open_under(root.to_path_buf(), rel.to_string_lossy().into_owned(), path, window, cx);
        match self.files.card.preview.as_mut().filter(|preview| preview.path == path) {
            Some(preview) => preview.line = line,
            None => self.say_here(tr!("That file is not in the project that the Files panel shows").to_string(), true, cx),
        }
    }

    /// The file is opened, and the line (from 1) is picked in it when the text has been read; a file that the viewer cannot root is said in a line.
    fn preview_open_picking(&mut self, path: &Path, line: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.preview_open(path, window, cx);
        match self.files.card.preview.as_mut().filter(|preview| preview.path == path) {
            // What a path or a search named is kept as it came: line 0 is no line, and `Preview::go_to_line` is the one place that says so (it picks from 1).
            Some(preview) => preview.line = line,
            None => self.say_here(tr!("That file is not in the project that the Files panel shows").to_string(), true, cx),
        }
    }
}
