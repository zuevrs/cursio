//! A live send owns one opportunity to review an answer. Tokens are local to
//! this window and cannot be reconstructed from chat text or restored history.
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct Choice(Rc<str>);

#[derive(Default)]
pub struct Request {
    ready: Option<Choice>,
}

impl Request {
    pub fn finish(&mut self, digest: String) {
        self.ready = Some(Choice(digest.into()));
    }

    pub fn choice(&self) -> Option<Choice> {
        self.ready.clone()
    }

    pub fn matches(&self, press: &Choice, digest: &str) -> bool {
        self.ready.as_ref().is_some_and(|current| Rc::ptr_eq(&current.0, &press.0) && &*current.0 == digest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_answers_have_independent_choices() {
        let mut first = Request::default();
        first.finish("answer".into());
        let old = first.choice().unwrap();
        assert!(first.matches(&old, "answer"));
        assert!(!first.matches(&old, "edited"));
        let mut other = Request::default();
        other.finish("answer".into());
        assert!(!other.matches(&old, "answer"));
        first = Request::default();
        assert!(first.choice().is_none());
        first.finish("answer".into());
        assert!(!first.matches(&old, "answer"));
    }
}
