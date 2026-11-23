//! What the window does for a path that was asked for from outside it (build84, c2 to c4): `cursio .` and `cursio PATH` from a shell,
//! Finder's Open in Cursio, and a folder dropped on the Dock icon. A person asked, so the window does what it does for a folder that was
//! chosen in Open Folder...: a tab in it, the folder remembered as a project, and the first tab goes with it when nothing was done in it
//! (`start_in_folder`), so a Cursio that was started by a folder opens in that folder and not beside an empty tab. A file is shown in the
//! viewer. What is said back is one line for whoever asked (`open_door::Said`). A `cursio://` link that the system hands over (`deeplink`) is asked from outside too:
//! it opens a Thread of its own with its words on the line (`open_link`).

use super::project_follow::folder_trouble;
use super::*;
use crate::deeplink::{Handed, Link, Refusal};
use crate::open_door::Said;

impl Workspace {
    /// A folder to open as a tab, or a file to show.
    pub fn open_from_outside(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> Said {
        if self.machine.is_some() {
            return Said::Refused(format!("this window shows another Computer: a path of {} is not opened in it", crate::this_computer::in_a_sentence()));
        }
        let home = crate::procinfo::home();
        let shown = projects::shown(path, home.as_deref());
        match std::fs::metadata(path) {
            Err(error) => Said::Refused(format!("{shown}: {}", crate::io_words::why(&error))),
            Ok(meta) if meta.is_dir() => match folder_trouble(path) {
                Some(trouble) => Said::Refused(format!("{shown} {trouble}")),
                None => {
                    self.start_in_folder(path.to_path_buf(), window, cx);
                    Said::Opened
                }
            },
            Ok(_) => {
                self.preview_open(path, window, cx);
                // The viewer reads a file that lies in a folder it can name a project's; where it cannot, nothing is shown.
                if self.preview_subject().is_some_and(|(looked_at, _)| looked_at == path) {
                    Said::Shown
                } else {
                    Said::Refused(format!("{shown}: it cannot be shown in the viewer"))
                }
            }
        }
    }

    /// The tab that has the pane comes to the front, as a person asked for it (`cursio -e` typed by a person). It does not wait to be allowed:
    /// `agents_may_focus` is for what an agent opens. Not yet when the window has not heard of the tab, which it does a moment after the
    /// server has answered the one who opened it.
    pub fn go_to_pane(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Said {
        match self.tab_of_pane(pane) {
            Some(ix) => {
                self.select_tab_at(ix, window, cx);
                Said::Went
            }
            None => Said::NotYet,
        }
    }

    /// A `cursio://` link that the system handed over, read already (`deeplink`): a Thread of its own opens, in the agent that a new Thread takes, so that what the person was
    /// writing in another one is not touched, and the link's words go on its line when it is up. Nothing is sent: the person reads the words and sends them. A link that was
    /// refused says why in the corner of the pane in front, and opens nothing. The shell asks only this Mac's window (`Shell::link_handed_over`). A link of a Thread has no words: it goes back to
    /// the Thread (`open_thread_link`).
    pub fn open_link(&mut self, handed: Handed, window: &mut Window, cx: &mut Context<Self>) {
        let link = match handed {
            Ok(link) => link,
            Err(refusal) => return self.say_here(refusal_words(refusal).to_string(), true, cx),
        };
        if let Link::Thread { agent, session, message } = &link {
            return self.open_thread_link(agent, session, *message, window, cx);
        }
        let Some(line) = link.line() else { return };
        if let Some(pane) = self.open_thread_tab(false, window, cx) {
            self.put_on_line_when_up(pane, line, window, cx);
        }
    }
}

/// What a refused link is answered with: a sentence about the link, never what the stranger wrote in it.
fn refusal_words(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Malformed => tr!("That link is not whole, so nothing was opened."),
        Refusal::TooLong => tr!("That link is too long, so nothing was opened."),
        Refusal::Unknown => tr!("That link asks for something that Cursio does not do, so nothing was opened."),
        Refusal::NoText => tr!("That link has no words to put on a Thread."),
        Refusal::TooMuchText => tr!("That link has more words than Cursio takes from a link, so nothing was opened."),
        Refusal::Hidden => tr!("That link hides something in its words, so nothing was opened."),
        Refusal::NotAPullRequest => tr!("That link does not point at a pull request on GitHub."),
        Refusal::NoServer => tr!("That link does not say what the server is: one program to start, or one web address to reach."),
        Refusal::BadName => tr!("That link gives the server no name that the library can keep: lowercase letters, digits and hyphens."),
        Refusal::NotAThread => tr!("That link does not name an agent and a session that Cursio can go back to, so nothing was opened."),
    }
}
