//! What the window does for a path that was asked for from outside it (build84, c2 to c4): `cursio .` and `cursio PATH` from a shell,
//! Finder's Open in Cursio, and a folder dropped on the Dock icon. A person asked, so the window does what it does for a folder that was
//! chosen in Open Folder...: a tab in it, the folder remembered as a project, and the first tab goes with it when nothing was done in it
//! (`start_in_folder`), so a Cursio that was started by a folder opens in that folder and not beside an empty tab. A file is shown in the
//! viewer. What is said back is one line for whoever asked (`open_door::Said`). A `cursio://` link that the system hands over (`deeplink`) is asked from outside too:
//! it opens a Thread of its own with its words on the line, a folder as a tab, or a Thread of the agent that it names (`open_link`).
//! The words that another program's Services menu hands over (`Ask the agent in Cursio`) do the same, and the files that it picks (`Attach to a Cursio Thread`) open a Thread with the files along.

use super::project_follow::folder_trouble;
use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::controls::{no_agent_found_line, AgentKind, Host};
use crate::deeplink::{Handed, Link, Refusal};
use crate::open_door::Said;
use crate::sessions::Product;

impl Workspace {
    /// A folder to open as a tab, or a file to show.
    pub fn open_from_outside(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> Said {
        if self.machine.is_some() {
            return Said::Refused(tr_f!("this window shows another Computer: a path of {} is not opened in it", crate::this_computer::in_a_sentence()));
        }
        let home = crate::procinfo::home();
        let shown = projects::shown(path, home.as_deref());
        // What the path is is asked of its disk as a click asks (`folder_asked`): a path on a mount that does not answer is refused as one that is not answering.
        let asked = path.to_path_buf();
        let is_dir = crate::stuck_disk::within(path, crate::stuck_disk::PATIENCE_ASKED, move || std::fs::metadata(&asked).map(|meta| meta.is_dir()));
        match is_dir {
            None => Said::Refused(format!("{shown} {}", tr!("is not answering"))),
            Some(Err(error)) => Said::Refused(format!("{shown}: {}", crate::io_words::why(&error))),
            Some(Ok(true)) => match folder_trouble(path) {
                Some(trouble) => Said::Refused(format!("{shown} {trouble}")),
                None => {
                    self.start_in_folder(path.to_path_buf(), window, cx);
                    Said::Opened
                }
            },
            Some(Ok(false)) => {
                self.preview_open(path, window, cx);
                // The viewer reads a file that lies in a folder it can name a project's; where it cannot, nothing is shown.
                if self.preview_subject().is_some_and(|(looked_at, _)| looked_at == path) {
                    Said::Shown
                } else {
                    Said::Refused(tr_f!("{shown}: it cannot be shown in the viewer", shown = shown))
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
        let _ = self.link_opened(handed, window, cx);
    }

    /// `open_link`, saying what came of it for whoever asked over the door (`cursio ADDRESS`, `Shell::link_asked`): opened, or refused in the very sentence that the corner of the pane says. A server
    /// and a setting are the shell's (`Shell::link_handed_over`) and are not asked of this. A link of a folder opens a tab in it as Open Folder... does, and one of an agent opens a Thread of that agent.
    pub fn link_opened(&mut self, handed: Handed, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let link = match handed {
            Ok(link) => link,
            Err(refusal) => return self.link_refused(refusal_words(refusal).to_string(), cx),
        };
        match &link {
            Link::Thread { agent, session, message } => {
                self.open_thread_link(agent, session, *message, window, cx);
                return Said::Opened;
            }
            Link::Folder(path) => return self.open_folder_link(path, window, cx),
            Link::AgentPrompt { agent, text } => return self.open_agent_prompt(agent, text, window, cx),
            Link::Files(paths) => {
                self.attach_to_new_thread(paths.clone(), window, cx);
                return Said::Opened;
            }
            _ => {}
        }
        let Some(line) = link.line() else { return Said::Opened };
        match self.open_thread_tab(false, window, cx) {
            Some(pane) => {
                self.put_on_line_when_up(pane, line, window, cx);
                Said::Opened
            }
            // The window said why in the corner of the pane (`open_thread_tab`); the door is told the same line.
            None => Said::Refused(no_agent_found_line(AgentKind::Thread, Host::ThisMac)),
        }
    }

    /// A link that cannot be done: its sentence is said in the corner of the pane in front (a window with no tab says it on the line at its foot), and it is what whoever asked over the door is told.
    fn link_refused(&mut self, words: String, cx: &mut Context<Self>) -> Said {
        self.say_here(words.clone(), true, cx);
        Said::Refused(words)
    }

    /// `cursio://open?folder=PATH`, read already (`deeplink`: a path written in full that hides nothing and is no share): a tab in the folder, as Open Folder... makes it. Only a folder that is there is
    /// opened: a link never makes one and never shows a file. What the folder says of itself (a path that cannot be read) is told as it is for a folder that was dropped on the Dock.
    fn open_folder_link(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let path = PathBuf::from(path);
        // A folder that does not answer is not known to be gone: `open_from_outside` below says what it is.
        if super::project_follow::folder_asked(&path) == Some(false) {
            return self.link_refused(tr!("That link names a folder that is not there, so nothing was opened.").to_string(), cx);
        }
        match self.open_from_outside(&path, window, cx) {
            Said::Refused(words) => self.link_refused(format!("{words}."), cx),
            said => said,
        }
    }

    /// `cursio://prompt?agent=KEY&text=WORDS`, read already (the key is one that `Product` knows): a new Thread of that agent, in the folder of the pane in front and started as a New Thread starts it (the line
    /// of its card and of the settings: a link adds no flag and no power), with the words on its line when it is up. Nothing is sent. An agent that the window has no Thread for, or that cannot be started
    /// here now, opens nothing and says so.
    fn open_agent_prompt(&mut self, agent: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let cannot = tr!("That link names an agent that cannot be started here, so nothing was opened.");
        let merged = catalogue::merged(&self.config);
        let dirs = crate::agents::search_dirs_within();
        let entry = merged.entries.iter().find(|entry| {
            entry.kind == EntryKind::Acp
                && Product::named(&entry.name).is_some_and(|product| product.key() == agent)
                && catalogue::standing(entry, &dirs, &self.found).can_start()
        });
        let Some(entry) = entry.cloned() else {
            return self.link_refused(cannot.to_string(), cx);
        };
        let line = entry.start_line_with_starts(&self.config);
        let cwd = self.current_directory(cx);
        match self.start_thread_tab(cwd, &entry, line, window, cx) {
            Some(pane) => {
                self.put_on_line_when_up(pane, text.to_string(), window, cx);
                Said::Opened
            }
            None => self.link_refused(cannot.to_string(), cx),
        }
    }

    /// Files that the Services menu of another program handed over: a Thread of its own opens, as for a link's words, and they go along with its next message when it is up. Nothing is sent.
    fn attach_to_new_thread(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pane) = self.open_thread_tab(false, window, cx) else { return };
        self.when_thread_up(
            pane,
            tr!("The Thread did not start, so the files were not attached"),
            move |this, chat, _, cx| {
                let before = chat.read(cx).attached().len();
                chat.update(cx, |chat, cx| chat.attach(&paths, cx));
                if chat.read(cx).attached().len() > before {
                    this.say_for(pane, tr!("Files added to the prompt: say what about them, then send").to_string(), false, SETTLED, cx);
                }
            },
            window,
            cx,
        );
    }
}

/// What a refused link, or selection of another program's, is answered with: a sentence about it, never what the stranger wrote in it.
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
        Refusal::NotAFolder => tr!("That link does not give a folder written in full, so nothing was opened."),
        Refusal::NotAnAgent => tr!("That link names an agent that Cursio does not know, so nothing was opened."),
        Refusal::NoSelection => tr!("Nothing but blanks was selected, so nothing was opened."),
        Refusal::TooMuchSelection => tr!("That selection has more words than Cursio takes from another program, so nothing was opened."),
        Refusal::HiddenSelection => tr!("That selection hides something in its words, so nothing was opened."),
        Refusal::NoFiles => tr!("Nothing that Cursio can attach was handed over, so nothing was opened."),
    }
}
