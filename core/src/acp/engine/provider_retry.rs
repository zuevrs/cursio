//! The wait before an agent asks its model's provider again.
//!
//! OpenCode 2 retries a request that its provider refused, and says each wait in a `session_info_update` (`VendorAcpQuirks::provider_retry`). The window is told it as it is told omp's: a
//! thought in brackets that the Thread reads as the notice of a wait (`ChatLog::retry`) and says on its working line, with the reason as the tooltip. The next word or call of the agent, or the end of the
//! turn, takes the line away, so the end of a wait is no news of its own.

use super::*;

impl Engine {
    /// An update that may say that the agent waits to ask its provider again: told to the window, where the agent's card reads it.
    pub(super) fn learn_provider_retry(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.chat.on || !matches!(self.phase, Phase::Turn(_)) || self.is_replaying() {
            return;
        }
        let Some(card) = self.vendor() else {
            return;
        };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
        let Some(Some(wait)) = card.acp_quirks.provider_retry(update, now) else {
            return;
        };
        self.again.provider_wait();
        let text = format!("[Retrying ({}/{}) in {}ms: {}]", wait.attempt, wait.of, wait.delay_ms, wait.reason);
        self.window(out, chat::Event::Thought { text });
    }
}
