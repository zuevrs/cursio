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
            Some(Asked::Link(link)) => self.link_asked(&link, window, cx).line(),
            Some(Asked::Dock(number)) => self.dock_asked(number, window, cx).line(),
            Some(Asked::AssistantExtra(body)) => self.local().update(cx, |workspace, cx| {
                workspace.answer_assistant_extra(&body, window, cx)
            }),
            Some(Asked::HandScope(pane)) => {
                let scope = self.local().read(cx).hand_scope(pane, cx);
                serde_json::to_string(&scope).unwrap_or_else(|_| "null".into()) + "\n"
            }
            Some(Asked::Hand { pane, key }) => self.hand_asked(pane, &key, window, cx).line(),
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

    /// A `cursio://` link that the system handed over (`deeplink`), read already. The window comes to the front, as it does for a folder, and the link is done in this Mac's window: a
    /// server fills the form that adds one in Customize, which the person reads and presses; a link to a setting opens the settings at its row (`open_settings_link`, b3477), any other link opens a Thread of its own with the words on its line
    /// (`Workspace::open_link`), a link of a Thread goes back to it, and a link that was refused is said there in a sentence. Nothing is sent, run or saved by the link itself.
    pub fn link_handed_over(&mut self, handed: crate::deeplink::Handed, window: &mut Window, cx: &mut Context<Self>) {
        self.show_this_mac(window, cx);
        match handed {
            Ok(crate::deeplink::Link::Server { name, first, second }) => {
                // Asked on the servers' pill: the sheet that is open already stays open (asked with no pill, the key that opens it would put it away).
                self.open_customize(Some(crate::vendors::customize::Kind::Servers), None, window, cx);
                if let Some(sheet) = self.customize_view() {
                    sheet.update(cx, |sheet, cx| sheet.fill_server_form(&name, &first, &second, window, cx));
                }
            }
            Ok(crate::deeplink::Link::Settings(link)) => self.open_settings_link(&link, window, cx),
            handed => self.local().update(cx, |workspace, cx| workspace.open_link(handed, window, cx)),
        }
    }

    /// A `cursio://` link that a command line put to the window over its door (`cursio ADDRESS`, and the launcher of a PC for a link that was pressed in another program): the address is read as the system's
    /// hand-over is read (`deeplink::parse`) and done as that one is, and what came of it is told to the command: opened, or refused in a sentence that the window says in its own corner too. An address
    /// that is no link of ours opens nothing. A server and a setting open their sheets (`link_handed_over`); every other link is the workspace's (`Workspace::link_opened`).
    pub fn link_asked(&mut self, link: &str, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let Some(handed) = crate::deeplink::parse(link) else {
            return Said::Refused(tr!("That is not a link of Cursio's, so nothing was opened.").to_string());
        };
        if matches!(&handed, Ok(crate::deeplink::Link::Server { .. } | crate::deeplink::Link::Settings(_))) {
            self.link_handed_over(handed, window, cx);
            return Said::Opened;
        }
        self.show_this_mac(window, cx);
        self.local().update(cx, |workspace, cx| workspace.link_opened(handed, window, cx))
    }

    /// A link to a setting (`cursio://settings/terminal/line-height`, pressed in another program and handed over, `deeplink`): the window comes to the user with the settings open at the page and
    /// the row that the link names. What is not a link of the settings is let be.
    pub fn open_settings_link(&mut self, link: &str, window: &mut Window, cx: &mut Context<Self>) {
        // `cursio://settings` with no page opens the settings where they stand (b5156), as the menu's Settings does.
        if SettingsView::is_bare_link(link) {
            self.show_this_mac(window, cx);
            self.open_settings(window, cx);
            return;
        }
        if !SettingsView::is_link(link) {
            return;
        }
        self.show_this_mac(window, cx);
        self.show_in_settings(window, cx, |settings, window, cx| {
            settings.show_link(link, window, cx);
            settings.take_keyboard(window, cx);
        });
    }

    /// An assistant's tool asks that its person be shown work that it would hand to another agent (`cursio assistant hand`). It is an agent's call and not a person's: the window does not come
    /// forward, and the card stands over the field of that Thread, whichever tab is in front. Whether a spoken conversation is going on with that Thread is told to the card, because work that was
    /// asked for in speech is begun by a press on it and by nothing else. The call is one witness of it: the Thread's own turn is the other (`Workspace::hand_asked`), for the call may have
    /// ended before the agent's tool came and what was asked for in speech is still that.
    pub fn hand_asked(&mut self, pane: u32, key: &str, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let spoken = self.call_is_on(pane);
        self.local().update(cx, |workspace, cx| workspace.hand_asked(pane, key, spoken, window, cx))
    }

    /// The tab that has the pane to the front, in this Mac's window.
    pub fn go_to_pane_asked(&mut self, pane: u32, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let said = self.local().update(cx, |workspace, cx| workspace.go_to_pane(pane, window, cx));
        if said == Said::Went {
            self.show_this_mac(window, cx);
        }
        said
    }

    /// A second Cursio asks the window to come forward (Windows: it starts no window of its own, `open_door::start`). It does, as the icon in the notification area and the
    /// key do, unless it is leaving for a new build that is starting already: it says no then, and that one opens.
    pub fn show_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Said {
        let said = open_door::said_to_a_second(open_door::is_leaving());
        if said == Said::Forward {
            self.show(window, cx);
        }
        said
    }

    /// The window comes to the user with this Mac in it: the folders and the panes that are asked for are this Mac's.
    pub(super) fn show_this_mac(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(window, cx);
        if self.active != 0 {
            self.select(0, window, cx);
        }
    }
}
