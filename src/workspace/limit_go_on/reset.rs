//! A manual request belongs to one deadline. Consume it before entering the send path,
//! including on transport failure. A new press can retry a rejected send.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Action {
    Retry,
    Continue,
}

pub(super) fn claim(
    armed: Option<(usize, i64)>,
    automatic: bool,
    row: usize,
    deadline: i64,
    now: i64,
    unanswered: bool,
) -> Option<Action> {
    if now < deadline {
        return None;
    }
    match armed {
        Some(stop) if stop != (row, deadline) => None,
        Some(_) if unanswered => Some(Action::Retry),
        Some(_) => Some(Action::Continue),
        None if automatic => Some(Action::Continue),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn manual_reset_once() {
        let mut pending = HashMap::new();
        let mut sent = Vec::new();
        let mut tick = |pending: &mut HashMap<&str, (usize, i64)>, key: &'static str, connected: bool| {
            let action = claim(pending.remove(key), false, 3, 10, 10, true)?;
            connected.then(|| sent.push((key, action)))
        };
        pending.insert("a", (3, 10));
        pending.insert("b", (3, 10));
        assert!(tick(&mut pending, "a", false).is_none());
        assert!(tick(&mut pending, "a", true).is_none());
        pending.insert("a", (3, 10));
        assert!(tick(&mut pending, "a", true).is_some());
        assert!(tick(&mut pending, "a", true).is_none());
        pending.remove("b");
        assert!(tick(&mut pending, "b", true).is_none());
        assert_eq!(sent, [("a", Action::Retry)]);
    }

    #[test]
    fn changed_reset_and_partial_turn() {
        assert_eq!(claim(Some((3, 10)), true, 4, 10, 10, true), None);
        assert_eq!(claim(Some((3, 10)), true, 3, 11, 11, true), None);
        assert_eq!(claim(Some((3, 10)), false, 3, 10, 9, true), None);
        assert_eq!(claim(Some((3, 10)), false, 3, 10, 10, false), Some(Action::Continue));
        assert_eq!(claim(None, true, 3, 10, 10, true), Some(Action::Continue));
    }
}
