//! The link of a Thread (b3588, b3634): Cursor's `copyAgentDeeplink` on Shift-Command-C and its `revealAgentMessage`. A Thread is told by its agent and its session, so its link is
//! `cursio://thread?agent=KEY&session=ID` (`deeplink::thread_link`), and one that names a message adds `&message=N`. It is copied from the pane that has the keyboard, in the
//! form that the agent is in (a Thread or the agent's own screen), as `Copy session ID` gives the session, and it is opened here as every link is (`Workspace::open_link`): the pane that
//! holds the session is taken to, or the session is gone back to as a row of the sessions is, and the message is shown when the Thread has them all. Nothing is sent to the agent.

use super::*;
use crate::deeplink;
use crate::sessions::{self, Product};

impl Workspace {
    /// The agent that is in the pane `id`, in either form of the pane: whose Thread it shows, or whose program it runs. None where it has none, or one that is not known.
    pub(super) fn product_of_pane(&self, id: PaneId, cx: &gpui_kit::App) -> Option<Product> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        let said = terminal.status.as_ref().and_then(|status| status.agent.as_deref());
        forms::switchable_form(false, false, terminal.chat().map(|log| log.who.as_str()), terminal.process.as_deref(), said).map(|(product, _)| product)
    }

    /// The link of what the pane `id` is in: the agent in it and its session, in either form of the pane. None where the pane has no agent or the agent has said no session.
    pub(super) fn thread_link_of(&self, id: PaneId, cx: &gpui_kit::App) -> Option<String> {
        let pane = self.panes.get(&id)?;
        let session = pane_view::pane_session_id(pane.shows_chat(), pane.terminal.read(cx))?;
        deeplink::thread_link(self.product_of_pane(id, cx)?.key(), &session)
    }

    /// `Copy link to this Thread`: the link of the pane that has the keyboard goes on the clipboard, and the pane says so; a pane with no link says why.
    pub(super) fn copy_thread_link(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) else { return };
        match self.thread_link_of(id, cx) {
            Some(link) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(link));
                self.say(id, tr!("Link copied").to_string(), false, cx);
                cx.emit(WorkspaceEvent::Tell(tr!("Link copied").to_string()));
            }
            None => self.say(id, tr!("No link yet: this pane has not told which session it is in").to_string(), true, cx),
        }
    }

    /// A link of a Thread was opened (`Link::Thread`, read already: the agent is one of ours and the session is a plain number): the pane of this window that holds the session is taken
    /// to, any tab and either form; otherwise the session is gone back to as a row of the sessions does it (a tab in its folder, the agent told to carry on from it), as a Thread
    /// where the agent has one, so that the message can be shown. A session that this Mac does not have says so. `message` is the person's N-th (from 1): a Thread that is
    /// there shows it now, and one that is about to begin is told when it does (`Goto::message_waits`).
    pub(super) fn open_thread_link(&mut self, agent: &str, session: &str, message: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(holder) = self.holder_of_session(PaneId::MAX, session, cx) {
            self.reveal(holder.pane, window, cx);
            if let Some(number) = message {
                let chat = self.panes.get(&holder.pane).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
                if let Some(chat) = chat {
                    chat.update(cx, |chat, cx| chat.show_message(number, cx));
                }
            }
            return;
        }
        let Some(product) = Product::all().iter().copied().find(|product| product.key() == agent) else { return };
        let Some(past) = sessions::past_here(product, Path::new("/"), session) else {
            self.say_here(tr_f!("{} has no session with that number, so nothing was opened.", crate::this_computer::in_a_list()), true, cx);
            return;
        };
        let as_chat = product.resume_as_chat(&past.id).is_some();
        if let Some(pane) = self.resume_found_pane(&past, as_chat, false, window, cx)
            && let Some(number) = message
            && as_chat
        {
            self.goto.message_waits(pane, number);
        }
    }
}
