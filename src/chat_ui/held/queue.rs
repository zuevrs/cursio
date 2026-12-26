//! The destination travels with the message across a restart. Startup may
//! supply missing facts, but a failed handoff must remember them on retry.
use crate::send_policy::Who;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pub(crate) words: String,
    pub(crate) files: Vec<String>,
    pub(crate) owner: Who,
}

/// A named account disappearing during a reconnect is not permission to
/// deliver to whichever account happens to answer next.
pub(crate) fn matches_owner(owner: &Who, now: &Who) -> bool {
    owner.moved_to(now).is_none() && (owner.account.is_empty() || owner.account == now.account)
}

pub(super) fn bind(queue: &mut [Held], now: &Who) {
    // Bind the entire suffix before the first write. Even rows behind a
    // refused write belong to this conversation on the next ready event.
    for row in queue.iter_mut() {
        bind_owner(&mut row.owner, now);
    }
}

/// An open edit is temporarily outside the queue, but learns the same
/// destination as its neighbours when startup completes.
pub(super) fn bind_owner(owner: &mut Who, now: &Who) {
    let mut candidate = owner.clone();
    if candidate.project.is_empty() {
        candidate.project.clone_from(&now.project);
    }
    if candidate.agent.is_empty() {
        candidate.agent.clone_from(&now.agent);
    }
    if matches_owner(&candidate, now) {
        owner.clone_from(now);
    }
}

/// Expose the unsent suffix at every handoff so the draft can be
/// checkpointed before attempting the next row.
pub(super) fn deliver(queue: &mut Vec<Held>, now: &Who, mut send: impl FnMut(&Held, &mut Vec<Held>) -> bool) {
    bind(queue, now);
    while queue.first().is_some_and(|row| row.owner == *now) {
        let row = queue.remove(0);
        if !send(&row, queue) {
            queue.insert(0, row);
            break;
        }
    }
}

pub(super) fn reposition(queue: &mut Vec<Held>, from: usize, to: usize) -> bool {
    if from >= queue.len() || to >= queue.len() || from == to {
        return false;
    }
    let moved = queue.remove(from);
    queue.insert(to, moved);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending(owner: &Who, path: &str) -> Held {
        Held { words: String::new(), files: vec![path.into()], owner: owner.clone() }
    }

    #[test]
    fn a_partial_write_binds_the_unsent_tail_before_a_retry() {
        let starting = Who { agent: "north".into(), project: "/sandbox".into(), ..Who::default() };
        let ready = Who { account: "amber".into(), session: Some("leaf".into()), ..starting.clone() };
        let mut rows = vec![pending(&starting, "a b"), pending(&starting, "a"), pending(&starting, "β")];
        assert!(!reposition(&mut rows, usize::MAX, 0));
        assert!(reposition(&mut rows, 2, 0));
        rows.remove(1);
        rows[1].words = "revised".into();
        let mut checkpoint = Vec::new();
        let mut replies = [true, false].into_iter();
        let mut sent = Vec::new();
        deliver(&mut rows, &ready, |row, tail| {
            if !replies.next().unwrap() {
                return false;
            }
            checkpoint = tail.clone();
            sent.push(row.clone());
            true
        });
        assert_eq!(sent[0].files, ["β"]);
        assert_eq!(checkpoint, rows);
        let restored = checkpoint;
        for other in [
            Who { agent: "west".into(), ..ready.clone() },
            Who { project: "/sandbox/sub".into(), ..ready.clone() },
            Who { account: String::new(), ..ready.clone() },
            Who { account: "jade".into(), ..ready.clone() },
            Who { host: "remote".into(), ..ready.clone() },
            Who { session: None, ..ready.clone() },
            Who { session: Some("twig".into()), ..ready.clone() },
        ] {
            deliver(&mut rows, &other, |_, _| panic!("unexpected handoff"));
            assert_eq!(rows, restored);
        }
        deliver(&mut rows, &ready, |row, _| {
            sent.push(row.clone());
            true
        });
        deliver(&mut rows, &ready, |_, _| panic!("duplicate"));
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[1].words, "revised");
        assert_eq!(sent[1].files, ["a"]);
    }

    #[test]
    fn a_ready_event_while_paused_binds_without_sending_or_retargeting() {
        let home = Who { agent: "oak".into(), project: "/work".into(), ..Who::default() };
        let open = Who { session: Some("window".into()), account: "one".into(), ..home.clone() };
        let mut rows = vec![pending(&home, "x"), pending(&home, "y")];
        bind(&mut rows, &open);
        let mut restored = rows.clone();
        let other = Who { session: Some("separate".into()), account: "two".into(), ..open.clone() };
        restored.push(pending(&other, "z"));
        deliver(&mut restored, &other, |_, _| panic!("skipped the blocked head"));
        deliver(&mut restored, &open, |_, _| false);
        assert_eq!(&restored[..2], &rows);
        let mut sent = Vec::new();
        deliver(&mut restored, &open, |message, _| {
            sent.push(message.files.clone());
            true
        });
        assert_eq!(sent, [vec!["x".to_string()], vec!["y".to_string()]]);
        assert_eq!(restored, [pending(&other, "z")]);
        deliver(&mut restored, &other, |_, _| true);
        assert!(restored.is_empty());
    }

    #[test]
    fn an_open_attachment_edit_cannot_follow_a_second_session_on_cancel() {
        let start = Who { agent: "elm".into(), project: "/tree".into(), ..Who::default() };
        let first = Who { session: Some("left".into()), ..start };
        let next = Who { session: Some("right".into()), ..first.clone() };
        let mut edit = pending(&Who::default(), "δ/a b");
        bind_owner(&mut edit.owner, &first);
        bind_owner(&mut edit.owner, &next);
        assert!(!matches_owner(&edit.owner, &next));
        let mut restored = vec![edit.clone()];
        deliver(&mut restored, &next, |_, _| panic!("retargeted cancel"));
        deliver(&mut restored, &first, |_, _| false);
        assert_eq!(restored, [edit]);
        deliver(&mut restored, &first, |_, _| true);
        assert!(restored.is_empty());
    }
}
