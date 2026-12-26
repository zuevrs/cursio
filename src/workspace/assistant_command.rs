//! Local action for a direct composer gesture. Never parse a transcript or a send queue.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub assistant: String,
    pub project: String,
    pub binding: Option<String>,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    NewChat,
}

pub fn intent(raw: &str) -> Option<Intent> {
    if raw.len() > 160 || raw.chars().any(char::is_control) {
        return None;
    }
    let lower = raw.trim_matches(' ').to_lowercase();
    if lower == "/new-chat" {
        return Some(Intent::NewChat);
    }
    let words = lower.strip_suffix(['.', '!']).unwrap_or(&lower);
    let words = words.strip_prefix("please ").or_else(|| words.strip_prefix("пожалуйста, ")).unwrap_or(words);
    // Only a standalone creation request belongs to the local UI. A longer message goes to the agent.
    let tokens: Vec<_> = words.split_whitespace().collect();
    match tokens.as_slice() {
        ["create" | "start", "a", "new", "chat" | "thread"]
        | ["create" | "start", "another" | "new", "chat" | "thread"]
        | ["еще" | "ещё", "чат", "сделай"]
        | ["сделай" | "создай", "еще" | "ещё", "чат" | "тред"]
        | ["сделай" | "создай" | "создать" | "начни", "новый" | "другой", "чат" | "тред"]
        | ["создай" | "сделай", "еще" | "ещё", "один", "чат" | "тред"] => Some(Intent::NewChat),
        _ => None,
    }
}

/// A click belongs to one particular offer, even after cancel and retry with identical text.
#[derive(Default)]
pub struct Confirmation {
    pending: Option<std::rc::Rc<Target>>,
}

impl Confirmation {
    pub fn offer(&mut self, draft: &str, target: Option<Target>, eligible: bool) -> bool {
        self.pending = target.filter(|_| eligible && intent(draft).is_some()).map(std::rc::Rc::new);
        self.pending.is_some()
    }

    pub fn pending(&self) -> Option<std::rc::Rc<Target>> {
        self.pending.clone()
    }

    pub fn cancel(&mut self) -> bool {
        self.pending.take().is_some()
    }

    pub fn accept(&mut self, press: &std::rc::Rc<Target>, current: Option<&Target>) -> Option<Target> {
        let pending = self.pending.as_ref()?;
        if !std::rc::Rc::ptr_eq(pending, press) {
            return None;
        }
        let taken = self.pending.take()?;
        (Some(taken.as_ref()) == current).then(|| (*taken).clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bot() -> Target {
        Target { assistant: "a".into(), project: "p".into(), binding: Some("b".into()), name: "One".into() }
    }

    #[test]
    fn standalone_only() {
        for request in ["еще чат сделай", "ещё чат сделай", "CREATE another chat!", "Please create a new chat.", "Создай ещё один чат", "Создай новый чат!", "/new-chat"] {
            assert_eq!(intent(request), Some(Intent::NewChat));
        }
        for prompt in ["new chat", "can you create another chat?", "write /new-chat", "“создай новый чат”",
            "создай чат и удали старый", "create another chat and summarize", "/new-chat x", "'/new-chat'",
            "create another chat\n", "`create another chat`", "> create another chat", "создай новый чат для теста"] {
            assert_eq!(intent(prompt), None);
        }
    }

    #[test]
    fn ordinary_or_ineligible_sends_pass_through() {
        let mut state = Confirmation::default();
        assert!(!state.offer("/new-chat", None, true));
        assert!(!state.offer("/new-chat", Some(bot()), false));
        assert!(state.pending().is_none());
    }

    #[test]
    fn cancel_retry_and_duplicate_click() {
        let mut state = Confirmation::default();
        let draft = " Создай новый чат! ";
        assert!(state.offer(draft, Some(bot()), true));
        let old = state.pending().unwrap();
        assert!(state.cancel());
        assert_eq!(state.accept(&old, Some(&bot())), None);
        assert!(state.offer(draft, Some(bot()), true));
        let fresh = state.pending().unwrap();
        assert_eq!(state.accept(&old, Some(&bot())), None);
        assert_eq!(state.accept(&fresh, Some(&bot())), Some(bot()));
        assert_eq!(state.accept(&fresh, Some(&bot())), None);
    }

    #[test]
    fn stale_binding_consumes_confirmation() {
        let mut state = Confirmation::default();
        for current in [None, Some(Target { assistant: "other".into(), ..bot() }), Some(Target { binding: None, ..bot() })] {
            state.offer("/new-chat", Some(bot()), true);
            let press = state.pending().unwrap();
            assert_eq!(state.accept(&press, current.as_ref()), None);
            assert!(state.pending().is_none());
        }
    }
}
