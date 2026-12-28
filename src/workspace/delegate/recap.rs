//! The parent Thread owns the visible receipt. Revalidate the batch both
//! before starting a wake and when its final message comes back.
#![cfg(feature = "gui")]

use crate::assistant_tasks::recap::{RecapAttempt, RecapBatch, RecapOutcome};
use std::io;
use std::path::Path;

pub(crate) trait RecapThread {
    fn busy(&self) -> bool;
    fn visible(&self, batch: &str) -> bool;
    fn wake(&mut self, batch: &RecapBatch, key: &str) -> io::Result<()>;
    fn put_once(&mut self, key: &str, text: &str) -> io::Result<()>;
}

/// Call under the delegate's queue turn with a freshly gathered snapshot.
/// A model reply is staged until it passes the same check as the fallback.
pub(crate) fn deliver(
    folder: &Path, batch: &RecapBatch, current: &[RecapBatch], now: u64,
    event: RecapOutcome<'_>, thread: &mut impl RecapThread,
) -> io::Result<RecapAttempt> {
    if !current.iter().any(|item| item.key() == batch.key()) || matches!(event, RecapOutcome::Stop) {
        return batch.advance(folder, now, false, RecapOutcome::Stop);
    }
    if thread.visible(batch.key()) {
        return batch.advance(folder, now, false, RecapOutcome::Delivered(batch.key()));
    }
    let mut action = batch.advance(folder, now, thread.busy(), event)?;
    loop {
        match &action {
            RecapAttempt::Wake { key, .. } => {
                if thread.wake(batch, key).is_ok() {
                    return Ok(action);
                }
                action = batch.advance(folder, now, thread.busy(), RecapOutcome::Failed(key))?;
            }
            RecapAttempt::Publish { key, text } | RecapAttempt::Fallback { key, text } => {
                thread.put_once(key, text)?;
                return batch.advance(folder, now, false, RecapOutcome::Delivered(key));
            }
            _ => return Ok(action),
        }
    }
}
