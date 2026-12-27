//! Evidence for a lost result belongs to one send. Keep no copy of the answer.
#[derive(Default)]
pub(super) struct Receipt {
    visible: bool,
    warned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Loss {
    Unknown,
    Partial,
}

impl Receipt {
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
    replayed: Option<String>,
    latest: Option<String>,
}

// The outer option distinguishes an omitted field from a malformed value.
type Identity<'a> = (Option<Option<&'a str>>, Option<Option<&'a str>>);

impl ReplyTurns {
    pub(super) fn observe(&mut self, turn: Option<&str>) {
        self.latest = turn.map(str::to_owned);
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
                if self.replayed.as_deref() != Some(id) {
                    self.replayed = Some(id.to_owned());
                }
                true
            }
            Ok(Some(id)) => self.replayed.as_deref() != Some(id)
                && self.latest.as_deref() != Some(id)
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
            let Some(id) = id.map(str::trim).filter(|id| !id.is_empty()) else { return Err(()) };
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
