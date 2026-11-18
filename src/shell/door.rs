//! The questions that the window answers on its door (`window.sock`, `railstatus`) besides the rail's (build84, c2 to c4): to open a folder
//! or a file that a person asked for from outside (`cursio .`, `cursio PATH`), to go to the tab that has a pane (`cursio -e` typed by a
//! person), and to come forward for a second Cursio that is started on Windows while this one runs (`show`, b1929). What comes from the
//! system itself, a folder that Finder or the Dock handed to the app (`open_paths`), is opened the same way.
//! Everything here is a person's act, so the window comes to the front with it and does not wait to be allowed (`agents_may_focus` is for
//! what an agent opens).

use super::*;
use crate::open_door::{self, Asked, Said};
use std::path::Path;

impl Shell {
    /// What the door answers to a line: to a question of this kind, its answer; to any other, the rail's.
    pub fn door_answer(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) -> String {
        match open_door::parse(question) {
            Some(Asked::Open(path)) => self.open_path_asked(&path, window, cx).line(),
            Some(Asked::Go(pane)) => self.go_to_pane_asked(pane, window, cx).line(),
            Some(Asked::Show) => self.show_asked(window, cx).line(),
            None => self.rail_answer(question),
        }
    }

    /// A folder to open as a tab, or a file to show, in this Mac's window.
    pub fn open_path_asked(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> Said {
        self.show_this_mac(window, cx);
        self.local().update(cx, |workspace, cx| workspace.open_from_outside(path, window, cx))
    }

    /// A path that the system handed over, with no command line to tell what came of it: what cannot be opened is told in the window, as
    /// Open Folder... tells it.
    pub fn open_path_handed_over(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Said::Refused(words) = self.open_path_asked(path, window, cx) {
            self.local().update(cx, |_, cx| cx.emit(WorkspaceEvent::Tell(format!("{words}."))));
        }
    }

    /// The tab that has the pane to the front, in this Mac's window.
    pub fn go_to_pane_asked(&mut self, pane: u32, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let said = self.local().update(cx, |workspace, cx| workspace.go_to_pane(pane, window, cx));
        if said == Said::Went {
            self.show_this_mac(window, cx);
        }
        said
    }

    /// A second Cursio asks the window to come forward (Windows: it starts no window of its own, `open_door::first_comes_forward`). It does, as the icon in the notification area and the
    /// key do, unless it is leaving for a new build that is starting already: it says no then, and that one opens.
    pub fn show_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let said = open_door::said_to_a_second(open_door::is_leaving());
        if said == Said::Forward {
            self.show(window, cx);
        }
        said
    }

    /// The window comes to the user with this Mac in it: the folders and the panes that are asked for are this Mac's.
    fn show_this_mac(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(window, cx);
        if self.active != 0 {
            self.select(0, window, cx);
        }
    }
}
