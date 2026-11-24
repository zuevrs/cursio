//! The questions that plugins ask a person (`ui.input`, `ui.pick`, b2918), as the server routes them between the plugin host and the windows.
//!
//! The host decides WHEN a question is asked and how it ends (`plugin_host::prompts`: one at a time, the timeout, the six reasons). The server knows the windows, so it decides WHO is asked and
//! which answer counts:
//!
//! - A question is drawn only by a window that said it can (`Request::PluginPrompts`, which a window sends after the welcome and again on a new connection): a window of an older build is never sent
//!   a reply that it cannot read. No window attached at all is `no_client`; windows attached and none of them able is `unsupported`.
//! - The question is told to every such window at once, and the FIRST answer that reaches the server is the answer: the others are told to close theirs (`Reply::PluginPromptClosed`), and an answer
//!   that comes after is dropped. A window that closes the question closes it for all, as an answer does.
//! - A window that joins while a question is open is told it, and the last window that could answer going away ends the question with `no_client`.
//!
//! Frames go to the windows with no lock of the server held: a window that takes nothing from its line is waited for by `Client::send`, and the lists that every other path needs must not wait with it.

use super::*;
use crate::plugin_proto::prompt::{PromptAnswer, PromptReason, PromptSpec};

/// The question that is open, as the windows were told it.
struct Open {
    number: u64,
    plugin: String,
    spec: PromptSpec,
}

/// What the server keeps of the questions of plugins.
#[derive(Default)]
pub(super) struct PromptBook {
    /// The windows (by `Client::id`) that said `Request::PluginPrompts` on the connection that they have now.
    readers: std::collections::HashSet<u64>,
    /// The question that is open, if one is; the host lets one question be open at a time.
    open: Option<Open>,
}

impl Server {
    /// A window said that it draws the questions of plugins: it is asked from now on, and told the one that is open now, if there is one (it may be the only window, and a question that nobody
    /// sees waits for its timeout).
    pub(super) fn plugin_prompts_declared(&self, client: &Arc<Client>) {
        let open = {
            let mut book = lock(&self.prompt_book);
            book.readers.insert(client.id);
            book.open.as_ref().map(|open| (open.number, open.plugin.clone(), open.spec.clone()))
        };
        if let Some((prompt, plugin, spec)) = open {
            client.reply(&Reply::PluginPrompt { prompt, plugin, spec });
        }
    }

    /// A window answered question `prompt`. The first answer of a window that was asked is the answer and is passed to the host; the other windows are told to close the question. An answer to
    /// a question that is not open (another window was first, it timed out) and one from a connection that was never asked are dropped.
    pub(super) fn plugin_prompt_answered(&self, client: &Arc<Client>, prompt: u64, answer: PromptAnswer) {
        {
            let mut book = lock(&self.prompt_book);
            if !book.readers.contains(&client.id) || book.open.as_ref().is_none_or(|open| open.number != prompt) {
                return;
            }
            book.open = None;
        }
        self.tell_prompt_closed(prompt, Some(client.id));
        if let Some(host) = lock(&self.plugins).clone() {
            host.prompt_answer(prompt, answer);
        }
    }

    /// The host asks the windows question `number` of `plugin`. `Err` says why no one can be asked, and the host answers the plugin with it.
    pub(super) fn plugin_prompt_open(&self, plugin: &str, number: u64, spec: &PromptSpec) -> Result<(), PromptReason> {
        let windows: Vec<Arc<Client>> = lock(&self.clients).iter().filter(|client| client.outside).cloned().collect();
        if windows.is_empty() {
            return Err(PromptReason::NoClient);
        }
        let asked: Vec<Arc<Client>> = {
            let mut book = lock(&self.prompt_book);
            let asked: Vec<Arc<Client>> = windows.into_iter().filter(|client| book.readers.contains(&client.id)).collect();
            if asked.is_empty() {
                return Err(PromptReason::Unsupported);
            }
            book.open = Some(Open { number, plugin: plugin.to_string(), spec: spec.clone() });
            asked
        };
        let frame = Arc::new(wire::control(&Reply::PluginPrompt { prompt: number, plugin: plugin.to_string(), spec: spec.clone() }));
        for client in asked {
            client.send(frame.clone());
        }
        Ok(())
    }

    /// Question `number` ended with no answer from a window (it timed out, its plugin stopped): the windows that were asked close it.
    pub(super) fn plugin_prompt_close(&self, number: u64) {
        let was_open = {
            let mut book = lock(&self.prompt_book);
            let was_open = book.open.as_ref().is_some_and(|open| open.number == number);
            if was_open {
                book.open = None;
            }
            was_open
        };
        if was_open {
            self.tell_prompt_closed(number, None);
        }
    }

    /// A window is gone: it is no longer asked, and when it was the last that could answer the open question the plugin is told that no window is attached.
    pub(super) fn forget_prompts_of(&self, client: u64) {
        let orphaned = {
            let mut book = lock(&self.prompt_book);
            book.readers.remove(&client);
            if book.readers.is_empty() { book.open.take().map(|open| open.number) } else { None }
        };
        if let Some(number) = orphaned
            && let Some(host) = lock(&self.plugins).clone()
        {
            host.prompt_unasked(number, PromptReason::NoClient);
        }
    }

    /// Tells the windows that were asked question `number` that it is over, all but `except`, which is the one that answered it.
    fn tell_prompt_closed(&self, number: u64, except: Option<u64>) {
        let windows = lock(&self.clients).clone();
        let asked: Vec<Arc<Client>> = {
            let book = lock(&self.prompt_book);
            windows.into_iter().filter(|client| client.outside && book.readers.contains(&client.id) && Some(client.id) != except).collect()
        };
        let frame = Arc::new(wire::control(&Reply::PluginPromptClosed { prompt: number }));
        for client in asked {
            client.send(frame.clone());
        }
    }
}
