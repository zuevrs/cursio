/// A live claim may remove the session key. That must never turn a known
/// conversation into an unnamed pane for the purpose of recovery.
pub(super) fn read_keys(keys: &[String], scoped: bool, known_session: bool) -> Vec<String> {
    if scoped {
        let prefix = if known_session { "chat-session:" } else { "chat-pane:" };
        return keys.iter().filter(|key| key.starts_with(prefix)).cloned().collect();
    }
    pane_first(keys)
}

pub(crate) fn pane_first(keys: &[String]) -> Vec<String> {
    let (own, others): (Vec<&String>, Vec<&String>) = keys.iter().partition(|key| key.starts_with("chat-pane:"));
    own.into_iter().chain(others).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recycled_number_cannot_replace_a_missing_conversation_claim() {
        let pane = String::from("chat-pane::3:ada:home");
        let session = String::from("chat-session::/ada:home/s");
        let both = [session.clone(), pane.clone()];
        assert_eq!(read_keys(&both, true, true), [session.clone()]);
        assert!(read_keys(&both[1..], true, true).is_empty());
        assert_eq!(read_keys(&both[1..], true, false), [pane.clone()]);
        assert_eq!(read_keys(&both, false, true), [pane, session]);
    }
}
