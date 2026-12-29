//! Evidence for a lost result belongs to one send. Keep no copy of the answer.
#[derive(Default)]
pub(super) struct Receipt {
    visible: bool,
    warned: bool,
    uncertain: bool,
    reopened: bool,
    retried: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Loss {
    Unknown,
    Partial,
}

impl Receipt {
    pub(super) fn opened(&mut self, reopened: bool) {
        self.reopened = reopened;
    }

    pub(super) fn begin(&mut self) {
        *self = Self { reopened: self.reopened, ..Self::default() };
    }

    pub(super) fn resent(&mut self) {
        *self = Self { reopened: self.reopened, retried: true, ..Self::default() };
    }

    pub(super) fn reopened(&self) -> bool {
        self.reopened
    }

    // Busy and service refusals share the same recovery budget.
    pub(super) fn exhausted(&self) -> bool {
        self.reopened && self.retried
    }

    // A card can already be answered by the time the adapter reports a
    // refusal. Keep the boundary even when the pending list is empty.
    pub(super) fn interaction(&mut self) {
        self.uncertain = true;
    }

    // Only unparsed stdout arrives here. A broken object may have carried
    // a request or result. Never reconstruct it or retain the payload.
    pub(super) fn unread(&mut self, line: &str) {
        self.uncertain |= line.trim_start().starts_with(['{', '[']);
    }

    pub(super) fn blocks_replay(&self) -> bool {
        self.uncertain || self.visible
    }

    pub(super) fn visible(&self) -> bool {
        self.visible
    }

    pub(super) fn observe(&mut self, words: &str) {
        self.visible |= !words.trim().is_empty();
    }

    pub(super) fn loss(&mut self) -> Option<Loss> {
        if self.warned {
            return None;
        }
        self.warned = true;
        Some(if self.visible { Loss::Partial } else { Loss::Unknown })
    }
}

/// The interrupted reply can surface again even after a subsequent cancel.
/// Scope both ids to this adapter connection and retain no transcript bytes.
#[derive(Default)]
pub(super) struct ReplyTurns {
    recent: std::collections::VecDeque<String>,
}

// The outer option distinguishes an omitted field from a malformed value.
type Identity<'a> = (Option<Option<&'a str>>, Option<Option<&'a str>>);

impl ReplyTurns {
    pub(super) fn observe(&mut self, turn: Option<&str>) {
        // Bound both the count and the bytes retained from an untrusted adapter.
        const HISTORY: usize = 256;
        if let Some(id) = turn {
            if let Some(index) = self.recent.iter().position(|old| old == id) {
                if index + 1 == self.recent.len() {
                    return;
                }
                self.recent.remove(index);
            } else if self.recent.len() == HISTORY {
                self.recent.pop_front();
            }
            self.recent.push_back(id.to_owned());
        }
    }

    pub(super) fn accepts<'a>(
        &mut self,
        session: Option<&str>,
        active: Option<&str>,
        replay: bool,
        sources: impl IntoIterator<Item = Identity<'a>>,
    ) -> bool {
        match chunk_turn(session, sources) {
            Err(()) => false,
            Ok(None) => true,
            Ok(Some(id)) if replay => {
                self.observe(Some(id));
                true
            }
            Ok(Some(id)) => !self.recent.iter().any(|old| old == id)
                && active.is_none_or(|current| current == id),
        }
    }
}

/// Missing identifiers are legal ACP. An explicit null or conflicting id
/// cannot identify a live reply. Never deduplicate by the words of a chunk.
fn chunk_turn<'a>(
    session: Option<&str>,
    sources: impl IntoIterator<Item = Identity<'a>>,
) -> Result<Option<&'a str>, ()> {
    let mut turn = None;
    for (owner, id) in sources {
        if let Some(owner) = owner && (owner.is_none() || owner != session) {
            return Err(());
        }
        if let Some(id) = id {
            let Some(id) = id.filter(|id| !id.trim().is_empty() && id.len() <= 1024) else { return Err(()) };
            if turn.is_some_and(|current| current != id) {
                return Err(());
            }
            turn = Some(id);
        }
    }
    Ok(turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_boundary_survives_cancel_and_is_local_to_the_connection() {
        let session = Some("shared");
        let mut turns = ReplyTurns::default();
        let mut parallel = ReplyTurns::default();
        let prior = [(Some(session), Some(Some("archived")))];
        assert!(turns.accepts(session, None, true, prior));
        for next in ["inspect", "revise"] {
            assert!(!turns.accepts(session, None, false, prior));
            assert!(parallel.accepts(session, None, false, prior));
            let live = [(Some(session), Some(Some(next)))];
            assert!(turns.accepts(session, None, false, live));
            assert!(!turns.accepts(session, Some(next), false, prior));
            assert!(turns.accepts(session, Some(next), false, live));
            turns.observe(Some(next));
            assert!(!turns.accepts(session, None, false, live));
        }
    }

    #[test]
    fn late_history_cannot_claim_a_new_prompt_after_multiple_replies() {
        let session = Some("local");
        let mut turns = ReplyTurns::default();
        for id in ["first", "second", "first"] {
            assert!(turns.accepts(session, None, true, [(Some(session), Some(Some(id)))]));
        }
        turns.observe(Some("third"));
        turns.observe(None);
        turns.observe(Some("fourth"));
        for id in ["second", "first", "third", "fourth"] {
            assert!(!turns.accepts(session, None, false, [(Some(session), Some(Some(id)))]));
        }
        assert!(turns.accepts(session, None, false, [(Some(session), None)]));
    }

    #[test]
    fn wire_identity_must_agree_across_envelopes() {
        let session = Some("branch/δ");
        let sender = (Some(session), None);
        let chunk = (None, Some(Some("run-b")));
        assert_eq!(chunk_turn(session, [sender, chunk, chunk]), Ok(Some("run-b")));
        assert_eq!(chunk_turn(session, [sender]), Ok(None));
        for other in [Some("run-a"), Some(" "), None] {
            assert!(chunk_turn(session, [sender, chunk, (None, Some(other))]).is_err());
        }
        for other in [Some("branch/δ2"), None] {
            assert!(chunk_turn(session, [sender, chunk, (Some(other), None)]).is_err());
        }
    }

    #[test]
    fn only_a_fresh_send_can_clear_uncertainty() {
        for line in [" {", "\t[", r#"{"id":7,"result":{"content":"#, r#"{"method":"session/request_permission""#] {
            let mut receipt = Receipt::default();
            receipt.unread(line);
            receipt.unread("adapter starting");
            assert!(receipt.blocks_replay());
            assert!(!receipt.visible());
            receipt.begin();
            receipt.unread("waiting for input");
            assert!(!receipt.blocks_replay());
            receipt.interaction();
            assert!(receipt.blocks_replay());
        }
    }

    #[test]
    fn one_recovery_send_per_reopened_first_turn() {
        let mut receipt = Receipt::default();
        for reopened in [true, false, true] {
            receipt.opened(reopened);
            receipt.begin();
            assert!(!receipt.exhausted());
            receipt.resent();
            assert_eq!(receipt.exhausted(), reopened);
            assert_eq!(receipt.reopened(), reopened);
            receipt = Receipt::default();
            receipt.begin();
            receipt.resent();
            assert!(!receipt.exhausted());
        }
    }

    #[test]
    fn one_loss_per_send() {
        let mut receipt = Receipt::default();
        receipt.observe(" \n");
        assert_eq!(receipt.loss(), Some(Loss::Unknown));
        assert_eq!(receipt.loss(), None);
        let mut next = Receipt::default();
        next.observe("62");
        next.observe(" ");
        assert_eq!(next.loss(), Some(Loss::Partial));
        assert_eq!(next.loss(), None);
    }
}
