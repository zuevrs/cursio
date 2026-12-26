//! A second request id must still describe the first send. A Saying has
//! paths, not the embedded bytes, and a session id is local to an adapter.

use super::*;
use std::path::PathBuf;

pub(super) struct Delivery {
    session: String,
    run: u32,
    agent: String,
    folder: Option<PathBuf>,
    project: PathBuf,
    account: Option<PathBuf>,
    content: Value,
}

impl Engine {
    /// Capture the actual blocks at dispatch. In particular, never reopen a
    /// path that could have been replaced during a provider's backoff.
    pub(in crate::acp::engine) fn bind_prompt(&mut self, session: &str, prompt: &Saying) -> Value {
        let content = self.prompt_of(prompt);
        self.again.delivery = Some(Delivery {
            session: session.to_owned(),
            run: self.runs,
            agent: self.who.clone(),
            folder: self.watched_folder().map(PathBuf::from),
            project: self.opts.cwd.clone(),
            account: self.account_folder(),
            content: content.clone(),
        });
        content
    }

    pub(super) fn retry_prompt(&self) -> Option<(String, Value)> {
        let sent = self.again.delivery.as_ref()?;
        if self.session.as_deref()? != sent.session || self.runs != sent.run || self.who != sent.agent
            || self.opts.cwd != sent.project || self.watched_folder() != sent.folder.as_deref()
            || self.switching.is_some() || self.account_folder() != sent.account
            || self.account.as_ref().is_some_and(|watch| !watch.matches_selection(sent.account.as_deref()))
        {
            return None;
        }
        Some((sent.session.clone(), sent.content.clone()))
    }
}
