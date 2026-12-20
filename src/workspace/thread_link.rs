//! The link of a Thread (b3588, b3634): Cursor's `copyAgentDeeplink` on Shift-Command-C and its `revealAgentMessage`. A Thread is told by its agent and its session, so its link is
//! `cursio://thread?agent=KEY&session=ID` (`deeplink::thread_link`), and one that names a message adds `&message=N`. It is copied from the pane that has the keyboard, in the
//! form that the agent is in (a Thread or the agent's own screen), as `Copy session ID` gives the session, and it is opened here as every link is (`Workspace::open_link`): the pane that
//! holds the session is taken to, or the session is gone back to as a row of the sessions is, and the message is shown when the Thread has them all. Nothing is sent to the agent.

use super::*;
use crate::deeplink;
use crate::sessions::{self, Product};

// A link of a Thread that is gone to while the Thread it names is still being read: Back, the answer that comes late and the hand on the list leave the words, the question and the place of the Thread that was read as they were.
#[cfg(all(test, feature = "offscreen"))]
#[path = "thread_link_return_tests.rs"]
mod thread_link_return_tests;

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

    /// A link of a Thread was opened (`Link::Thread`, read already: the agent is one of ours and the session is a plain number): the pane of this window that holds the session of that agent is taken
    /// to, any tab and either form; otherwise the session is gone back to as a row of the sessions does it (a tab in its folder, the agent told to carry on from it), as a Thread
    /// where the agent has one, so that the message can be shown. A session that this Mac does not have says so. `message` is the person's N-th (from 1): a Thread that is
    /// there shows it now, and one that is about to begin is told when it does (`Goto::message_waits`). A Thread that is still being read when the link comes shows it when it has them all, unless
    /// the reader has taken its list in his hand by then (`ChatView::hit_seek`). The way back is Back (`nav_history`): to the pane that the link was pressed in, or to where that Thread's list stood.
    pub(super) fn open_thread_link(&mut self, agent: &str, session: &str, message: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        // Where the person is as the link is gone to: a step from one pane of this tab to another is no place of the history, so Back is told where they were (`keep_the_way_back`).
        let from = self.tabs.get(self.active).map(|tab| (tab.id, tab.focused));
        // A session of another agent that has the same number is another Thread: the pane is the one only where its agent is the one that the link names (a pane that has not told its agent yet is
        // taken as it is), as for the chip of a quote (`open_quote_source`).
        let holder = self.holder_of_session(PaneId::MAX, session, cx).filter(|holder| self.product_of_pane(holder.pane, cx).is_none_or(|product| product.key() == agent));
        if let Some(holder) = holder {
            self.reveal(holder.pane, window, cx);
            if let Some(number) = message {
                let chat = self.panes.get(&holder.pane).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
                // The Thread that the person was reading is the one that the link names: its list is taken from where it stood, and Back puts it there again, once (`remember_place`).
                let reading_it = from.is_some_and(|(_, pane)| pane == holder.pane);
                if let Some(chat) = chat {
                    chat.update(cx, |chat, cx| {
                        if reading_it {
                            chat.show_message_keeping_place(number, cx);
                        } else {
                            chat.show_message(number, cx);
                        }
                    });
                }
            }
            self.keep_the_way_back(from);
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

    /// The chip of a quote of an earlier Thread was pressed in the pane `from` (`ChatEvent::QuoteSource`): the Thread is shown at the passage that was quoted, on THIS computer, by the agent and the
    /// session that the quote's record names and never by the Thread's name (two Threads may have one, and a name is changed): the pane that holds the session is taken to, or the session is gone
    /// back to as a row of the sessions is, and the passage is shown when the Thread has all its messages (`ChatView::show_passage`, `Goto::passage_waits`). Where the session is not here, or
    /// the agent keeps it where it is not shown as a Thread, nothing is opened in its place and the line says so. The way back is Back (`nav_history`): to the pane that the quote was pressed in.
    pub(super) fn open_quote_source(&mut self, from: PaneId, agent: &str, session: &str, name: &str, anchor: Box<crate::chat_ui::PassageAnchor>, window: &mut Window, cx: &mut Context<Self>) {
        // A session of another agent that has the same number is another Thread: the pane is the one only where its agent is the one that the record names (a pane that has not told its agent yet is taken as it is).
        let holder = self.holder_of_session(PaneId::MAX, session, cx).filter(|holder| self.product_of_pane(holder.pane, cx).is_none_or(|product| product.key() == agent));
        if let Some(holder) = holder {
            let chat = self.panes.get(&holder.pane).filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
            let Some(chat) = chat else {
                self.say_here(tr_f!("{name} is open as the agent's own screen, which cannot show a passage", name = name), true, cx);
                return;
            };
            self.reveal(holder.pane, window, cx);
            chat.update(cx, |chat, cx| chat.show_passage(anchor, name.to_string(), cx));
            self.nav.quote_return = Some((from, holder.pane));
            return;
        }
        let Some(product) = Product::all().iter().copied().find(|product| product.key() == agent) else {
            self.say_here(tr_f!("The agent that said {name} is not one that this version knows: nothing was opened", name = name), true, cx);
            return;
        };
        let Some(past) = sessions::past_here(product, Path::new("/"), session) else {
            self.say_here(tr_f!("{name} is not on {computer} any more, so the passage cannot be shown", name = name, computer = crate::this_computer::in_a_sentence()), true, cx);
            return;
        };
        if product.resume_as_chat(&past.id).is_none() {
            self.say_here(tr_f!("{name} can only be opened as the agent's own screen, which cannot show a passage", name = name), true, cx);
            return;
        }
        if let Some(pane) = self.resume_found_pane(&past, true, false, window, cx) {
            self.goto.passage_waits(pane, anchor, name.to_string());
            self.nav.quote_return = Some((from, pane));
        }
    }
}
