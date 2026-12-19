//! The lines `Open with TITLE` that the file viewers of plugins add to the menu of a file chip (`[[file_viewers]]`): DATA that the window gives (`ViewerLine`: whose viewer it is, and its words), asked for when the
//! menu opens (`set_viewer_source`, so that the Thread keeps no copy of the plugins and never offers a viewer that was turned off a moment ago), and a press goes back as `ChatEvent::OpenFileWith`, which the window
//! checks once more before it reads the file for the viewer. `Open`, `Add to the Thread` and `Copy path` are the menu as it was; a Thread with no viewer for the file has no line more, and one of another
//! computer has none at all, for its files are not on this one.

use super::*;
use std::rc::Rc;

/// A way that a running plugin offers to draw a file, as the window tells the Thread of it: whose viewer it is and the words of its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerLine {
    pub plugin: String,
    pub viewer: String,
    /// The words of the line, `Open with TITLE` (the plugin's name after the title where two lines carry one title).
    pub label: String,
}

/// How the Thread asks the window which viewers offer to draw the file at a path.
pub type ViewerSource = Rc<dyn Fn(&App, &Path) -> Vec<ViewerLine>>;

impl ChatView {
    /// The window tells the Thread how to ask for the viewers of a file. Without it a file chip's menu has only its own lines.
    pub fn set_viewer_source(&mut self, source: ViewerSource) {
        self.viewer_source = Some(source);
    }

    /// The lines of the viewers for the file at `path`, none in a Thread of another computer.
    pub(super) fn viewer_lines(&self, path: &Path, cx: &App) -> Vec<ViewerLine> {
        if !self.local {
            return Vec::new();
        }
        self.viewer_source.as_ref().map(|source| source(cx, path)).unwrap_or_default()
    }

    /// A line `Open with TITLE` of a chip's menu was pressed: the window is asked to open the file that the menu was opened for with that viewer. The words of the chip are not found again: the folder where the
    /// agent works can have changed since the menu was drawn, and the same words would name another file than the one whose viewers were offered. Nothing is read or sent here.
    pub(super) fn open_path_with(&mut self, path: &Path, line: &ViewerLine, cx: &mut Context<Self>) {
        if !self.local {
            return;
        }
        cx.emit(ChatEvent::OpenFileWith { path: path.to_path_buf(), plugin: line.plugin.clone(), viewer: line.viewer.clone() });
    }
}
