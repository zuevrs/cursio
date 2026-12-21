//! A Thread that the window found at the stop of its limit when it took its pane up, after Cursio was started again (or a computer was found again). How long it had stood there is not known to the window
//! (`Terminal::status_found`: the clock of its state begins at the moment the pane was taken up), so what its rows and cards say of when the limit ends, and the `Resume at` that its own limit line offers
//! (`ResumeState::FreeAt`), is the time that the window kept for THAT Thread in the table of waits (`config::LimitWait`, kept in the layout file and read again at the start) and never a count from the moment
//! the window found it. A Thread that the table has no wait for says `Limit` and no time, and its limit line offers none.
//! The table is read by the conversation's own id: another Thread's wait is never taken for it, whatever its agent, its name or its place in the order.

use super::*;

/// The reset that the table kept for the Thread of `log`, when it is still ahead of `now` and the Thread still stands at the stop that it was kept for (`limit_resume::stands_at`): the wait of the
/// conversation with this very id, and of no other. None for a Thread that has no id to be known by, and for one that has no wait.
pub(super) fn kept_reset(waits: &[crate::config::LimitWait], log: &crate::chat::ChatLog, now: i64) -> Option<i64> {
    let thread = log.session.as_deref().filter(|session| !session.is_empty())?;
    let wait = waits.iter().find(|wait| wait.thread == thread)?;
    (wait.resets_at > now && limit_resume::stands_at(log, wait.row)).then_some(wait.resets_at)
}

impl Workspace {
    /// What the window knows of the limit that the pane of `terminal` stands at, for a pane that it found there when it took it up (`Terminal::status_found`): when the table kept that Thread's limit to reset,
    /// where it did. None for a pane that the window saw come to its stop, whose rows count from the stop as they did (`limit_mark::words_since`).
    pub(super) fn limit_found_of(&self, terminal: &Terminal, now: i64) -> Option<rail::LimitFound> {
        terminal.status_found().then(|| rail::LimitFound { resets_at: terminal.chat().and_then(|log| kept_reset(self.limit_waits.waiting(), log, now)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{ChatLog, Event, How};
    use crate::config::LimitWait;

    const NOW: i64 = 1_800_000_000;
    const LIMIT: &str = "rate_limit_error: 5-hour limit reached \u{b7} resets in 2h";

    /// A Thread of the conversation `session` that was asked something and whose last turn ended in `words`.
    fn thread(session: &str, words: &str) -> ChatLog {
        let mut log = ChatLog::default();
        for event in [
            Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some(session.into()) },
            Event::User { text: "run the tests".into(), queued: false, files: Vec::new() },
            Event::Done { how: How::Failed, words: words.into(), secs: 3 },
        ] {
            log.apply(event);
        }
        log
    }

    fn wait(thread: &str, resets_at: i64) -> LimitWait {
        LimitWait { thread: thread.into(), name: "Tests".into(), resets_at, row: None }
    }

    #[test]
    fn a_thread_takes_the_wait_that_was_kept_for_its_own_conversation_and_no_other() {
        let log = thread("thread-a", LIMIT);
        let waits = [wait("thread-b", NOW + 600), wait("thread-a", NOW + 3_000), wait("thread-c", NOW + 9_000)];
        assert_eq!(kept_reset(&waits, &log, NOW), Some(NOW + 3_000));
        // Only another Thread's wait is in the table: it is not this one's, however near its reset is and whatever order it was kept in.
        assert_eq!(kept_reset(&waits[..1], &log, NOW), None);
        assert_eq!(kept_reset(&waits[2..], &log, NOW), None);
        assert_eq!(kept_reset(&[], &log, NOW), None);
    }

    #[test]
    fn a_wait_that_is_by_or_is_for_a_thread_with_no_id_is_no_time() {
        let log = thread("thread-a", LIMIT);
        assert_eq!(kept_reset(&[wait("thread-a", NOW)], &log, NOW), None, "a reset that is this very second is by");
        assert_eq!(kept_reset(&[wait("thread-a", NOW - 5)], &log, NOW), None);
        assert_eq!(kept_reset(&[wait("thread-a", NOW + 1)], &log, NOW), Some(NOW + 1));
        // A Thread that no session has told an id of is known by none, so an entry with an empty id is never its own.
        let nameless = thread("", LIMIT);
        assert_eq!(kept_reset(&[wait("", NOW + 3_000)], &nameless, NOW), None);
    }

    #[test]
    fn a_thread_that_no_longer_stands_at_a_limit_takes_no_wait() {
        // Its last turn ended well after the wait was kept: the wait is not of what it says now.
        let mut log = thread("thread-a", LIMIT);
        log.apply(Event::User { text: "never mind".into(), queued: false, files: Vec::new() });
        log.apply(Event::Working { doing: Some("thinking".into()), secs: 0 });
        log.apply(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
        assert_eq!(kept_reset(&[wait("thread-a", NOW + 3_000)], &log, NOW), None);
        // And a failure that is no limit is not the stop that a limit's wait was kept for.
        let broken = thread("thread-a", "Connection refused");
        assert_eq!(kept_reset(&[wait("thread-a", NOW + 3_000)], &broken, NOW), None);
    }
}
