//! A session id is not an acknowledgement of its first turn. Accept only
//! the engine's nonqueued echo in the session we actually sent to.
pub(super) struct Brief {
    text: String,
    sent: Option<String>,
}

#[derive(PartialEq, Debug)]
pub(super) enum Step { Waiting, Received, Changed }

impl Brief {
    pub(super) fn new(text: String) -> Self { Self { text, sent: None } }

    pub(super) fn submitted(&self) -> bool { self.sent.is_some() }

    pub(super) fn advance<'a>(
        &mut self, session: &str, ready: bool, mut turns: impl Iterator<Item = &'a str>,
        send: impl FnOnce(&str) -> Result<bool, String>,
    ) -> Result<Step, String> {
        if let Some(sent) = &self.sent {
            if sent != session { return Ok(Step::Changed) }
            return Ok(match turns.next() {
                Some(text) if text == self.text => Step::Received,
                Some(_) => Step::Changed,
                None => Step::Waiting,
            });
        }
        if turns.next().is_some() { return Ok(Step::Changed) }
        if ready && send(&self.text)? {
            self.sent = Some(session.to_string());
        }
        Ok(Step::Waiting)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_not_delivery_and_a_slow_receipt_never_duplicates_a_brief() {
        let mut brief = Brief::new("change".into());
        let idle = || std::iter::empty();
        assert_eq!(brief.advance("one", false, idle(), |_| panic!()), Ok(Step::Waiting));
        assert_eq!(brief.advance("one", true, idle(), |_| Ok(false)), Ok(Step::Waiting));
        assert!(!brief.submitted());
        assert_eq!(brief.advance("one", true, idle(), |s| Ok(s == "change")), Ok(Step::Waiting));
        assert!(brief.submitted());
        assert_eq!(brief.advance("one", true, idle(), |_| panic!()), Ok(Step::Waiting));
        assert_eq!(brief.advance("one", false, ["change"].into_iter(), |_| panic!()), Ok(Step::Received));
    }

    #[test]
    fn refusal_an_existing_turn_and_a_foreign_receipt_cannot_start_the_task() {
        let mut brief = Brief::new("change".into());
        let denied = Err("changed".to_string());
        assert_eq!(brief.advance("one", true, std::iter::empty(), |_| denied.clone()), Err("changed".to_string()));
        assert!(!brief.submitted());
        assert_eq!(brief.advance("one", true, ["change"].into_iter(), |_| panic!()), Ok(Step::Changed));
        brief.advance("one", true, std::iter::empty(), |_| Ok(true)).unwrap();
        assert_eq!(brief.advance("two", true, ["change"].into_iter(), |_| panic!()), Ok(Step::Changed));
        assert_eq!(brief.advance("one", true, ["other"].into_iter(), |_| panic!()), Ok(Step::Changed));
    }
}
