//! A pane that is started with the line of a Thread shows the Thread from its first frame.
//!
//! The line is typed into a login shell, and until the program that it starts has said its first word (a shell takes a third of a second to
//! most of a second to come up, the adapter after it) the pane used to be a bare shell: an empty screen with a cursor, and then the line that was
//! typed, echoed across it. A Thread opened in a new tab did that, and a switch from the agent's own screen hid it behind a card. Now the pane
//! is a Thread at once (`Terminal::begin_thread_view`): its field to write in, the words of the wait, and where it goes back to a session
//! of an agent whose file Cursio reads, the last of what was said in it, read here while the shell starts. What is written in the field waits
//! for the agent and goes when it is up (`chat_states::takes_words_while_starting`); nothing of it is lost and none of it is sent into a link
//! that is not there. The program's own first word says the same and takes the place of this one.

use super::*;
use crate::sessions::{self, Product};

impl Workspace {
    /// The pane `id`, which was just started with the line of a Thread, is a Thread. It runs after the code that made the pane has said all it
    /// is to say of it (the session it goes back to, what it carries from the pane it replaces), and before the first frame.
    pub(super) fn thread_at_once(&mut self, id: PaneId, cx: &mut Context<Self>) {
        let Some(pane) = self.panes.get(&id) else {
            return;
        };
        let local = self.machine.is_none();
        let (made, preview) = pane.terminal.update(cx, |terminal, cx| {
            let made = terminal.begin_thread_view(cx);
            let preview = if made && local { preview_source(terminal) } else { None };
            (made, preview)
        });
        if !made {
            return;
        }
        // The card of a switch to a Thread is there to keep a bare shell from being seen, and there is none: the Thread is what the pane shows.
        if let Some(held) = self.panes.get_mut(&id).and_then(|pane| pane.switching.as_mut())
            && held.to == Form::Chat
        {
            held.cardless = true;
        }
        let Some((product, cwd, session)) = preview else {
            return;
        };
        let read = cx.background_executor().spawn(async move { sessions::tail::preview_here(product, &cwd, &session) });
        cx.spawn(async move |this, cx| {
            let rows = read.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(pane) = this.panes.get(&id) {
                    pane.terminal.update(cx, |terminal, cx| terminal.show_preview(rows, cx));
                }
            });
        })
        .detach();
    }
}

/// What the file of the session that a Thread goes back to is read by: the agent (when Cursio reads its files), the folder it works in, and the session.
fn preview_source(terminal: &Terminal) -> Option<(Product, PathBuf, String)> {
    let session = terminal.thread_goes_back_to()?;
    let command = terminal.chat_command()?;
    let who = crate::chat_states::who_of_command(command).unwrap_or_default();
    let words: Vec<String> = crate::agents::acp_command_of(command)?.split_whitespace().map(str::to_string).collect();
    let product = crate::accounts::product_for_command(&words, &who).filter(|product| sessions::tail::has_preview(*product))?;
    Some((product, terminal.cwd.clone()?, session))
}
