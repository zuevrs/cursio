//! What the arrow up of a new Thread brings back from the project's earlier sessions. The agent's own screen brings back what was typed in the project's earlier
//! sessions (Claude Code keeps it per working directory), and a Thread that was just opened has said nothing yet, so the arrow had nothing to bring. The prompts are
//! read from the agent's own files (`sessions::earlier_prompts`: Claude Code's and Codex's, read and never written), off the window's thread, as soon as the Thread
//! is shown and again when its rows are replaced by the session's, and go below what the Thread said itself (`Recall::seed_older`). Gemini CLI's chats are read the same way.

use super::*;
use crate::sessions::{self, Homes, Product, SessionFormat};

#[cfg(test)]
thread_local! {
    /// Where a test says the agents keep their sessions: a window test reads no folder of the person's own, so without it nothing is read.
    static TEST_HOMES: RefCell<Option<Homes>> = const { RefCell::new(None) };
}

/// Runs `run` with the agents' folders being `homes`, for a window test of the arrow up.
#[cfg(test)]
pub(crate) fn with_test_homes<R>(homes: Homes, run: impl FnOnce() -> R) -> R {
    TEST_HOMES.with(|slot| *slot.borrow_mut() = Some(homes));
    let done = run();
    TEST_HOMES.with(|slot| *slot.borrow_mut() = None);
    done
}

/// The agents' folders for the project in `folder`: the ones of this person.
#[cfg(not(test))]
pub(in crate::chat_ui) fn homes_for(folder: &Path) -> Option<Homes> {
    Homes::here_for(Some(folder))
}

#[cfg(test)]
pub(in crate::chat_ui) fn homes_for(_folder: &Path) -> Option<Homes> {
    TEST_HOMES.with(|slot| slot.borrow().clone())
}

impl ChatView {
    /// The agent of this Thread and the folder it works in, when the agent keeps its sessions in files that the prompts are read from (Claude Code, Codex, Gemini CLI) and
    /// they are on this computer (a Thread on another computer has none of them here).
    pub(in crate::chat_ui) fn earlier_source(&self, cx: &App) -> Option<(Product, PathBuf)> {
        if !self.local || self.machine.is_some() || self.terminal.read(cx).draft_scope().is_some() {
            return None;
        }
        let terminal = self.terminal.read(cx);
        let product = Product::try_from(crate::vendors::by_name(&terminal.chat()?.who)?).ok()?;
        if !matches!(product.spec().session.format, Some(SessionFormat::Claude | SessionFormat::Codex)) && product != Product::Gemini {
            return None;
        }
        Some((product, terminal.cwd.clone().or_else(|| std::env::current_dir().ok())?))
    }

    /// Reads the prompts of the project's earlier sessions off the window's thread and puts them below what this Thread said, in the list that the arrow up walks.
    pub(super) fn read_earlier_prompts(&mut self, cx: &mut Context<Self>) {
        let Some((product, folder)) = self.earlier_source(cx) else { return };
        let Some(homes) = homes_for(&folder) else { return };
        let expected = (product, folder.clone());
        let before = homes.clone();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let context = crate::chat::context_dir();
                    let prompts = sessions::earlier_prompts(product, &folder, &homes, MOST_RECALLED);
                    prompts.into_iter().map(|prompt| brought_back(prompt.text, &context)).collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // A slow read for the old agent or profile may finish after the switch.
                if this.earlier_source(cx).as_ref() != Some(&expected) || homes_for(&expected.1).as_ref() != Some(&before) {
                    return;
                }
                // They came newest first; the list is oldest first.
                let oldest_first: Vec<(String, Vec<String>)> = found.into_iter().rev().collect();
                this.recall.seed_older_with(&oldest_first);
            });
        })
        .detach();
    }
}

/// What an earlier prompt brings back to the draft: its words and no files. Where the record of the session also holds the block that told the
/// agent of passages cited on this computer (`cited::sent`), the person's own words come back with the chips of those passages as files, as the
/// message was before it was sent, and so match the Thread's own copy of it, which is then not listed twice.
pub(in crate::chat_ui) fn brought_back(text: String, context: &Path) -> (String, Vec<String>) {
    match crate::cited::sent::restore(&text, context) {
        Some(back) => (back.words, back.files),
        None => (text, Vec::new()),
    }
}
