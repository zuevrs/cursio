//! How the sessions of this process stand, for the connections of the Diagnostics page (b1708; `diag_live::links`). Each session that is made enters here by a pointer that does not keep it
//! alive (`enter`), and when its condition changes it says so (`changed`, `quiet`), which keeps the moment of the change and puts one line in the event stream. The page asks for the rows
//! with `links_now`: a session that is gone is not listed, nor one that the window let go of, and what is read of one is read from its own fields, so that nothing here talks to a server.

use super::*;
use crate::diag_live::{events, links};
use std::sync::{Mutex, MutexGuard, PoisonError, Weak};

/// A session, and since when it has been in the condition it is in.
struct Entry {
    shared: Weak<Shared>,
    since: Instant,
}

static BOOK: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn book() -> MutexGuard<'static, Vec<Entry>> {
    BOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A session was made: it is listed from now on, as up.
pub(super) fn enter(shared: &Arc<Shared>) {
    let mut book = book();
    book.retain(|entry| entry.shared.strong_count() > 0);
    book.push(Entry { shared: Arc::downgrade(shared), since: Instant::now() });
}

/// What a session is called in a line of the stream: the Computer's name, or this Mac's own.
fn called(shared: &Shared) -> String {
    lock(&shared.machine).clone().unwrap_or_else(|| crate::this_computer::in_a_list().to_string())
}

/// The condition of a session is another: the moment is kept, and the stream says it.
pub(super) fn changed(shared: &Shared, condition: &Condition) {
    {
        let mut book = book();
        for entry in book.iter_mut().filter(|entry| std::ptr::eq(entry.shared.as_ptr(), shared)) {
            entry.since = Instant::now();
        }
    }
    let name = called(shared);
    let line = match condition {
        Condition::Up => format!("{name}: the link is up\n"),
        Condition::Mending { tries } => format!("{name}: the link broke and is being picked up again, try {tries}\n"),
        Condition::Stuck { said, .. } => format!("{name}: the link is stuck: {said}\n"),
    };
    events::record(events::Kind::Link, &line);
}

/// A computer that is up stopped answering, or answers again.
pub(super) fn quiet(shared: &Shared, quiet: bool) {
    let name = called(shared);
    let line = if quiet { format!("{name}: does not answer\n") } else { format!("{name}: answers again\n") };
    events::record(events::Kind::Link, &line);
}

/// How long the computer takes to answer, as `Session::round_trip` says it: none for a server on this Mac and for a measure more than a minute old.
fn round_trip_of(shared: &Shared) -> Option<Duration> {
    if !matches!(shared.reach, Some(Reach { pace: Pace::Far { .. }, .. })) {
        return None;
    }
    lock(&shared.feel.trip).fresh(Instant::now())
}

/// The sessions that are open, as rows of the page: this Mac first, then each Computer.
pub(crate) fn links_now() -> Vec<links::Row> {
    let open: Vec<(Arc<Shared>, Instant)> = {
        let mut book = book();
        book.retain(|entry| entry.shared.strong_count() > 0);
        book.iter().filter_map(|entry| Some((entry.shared.upgrade()?, entry.since))).collect()
    };
    let rows = open
        .into_iter()
        .filter(|(shared, _)| !shared.closed.load(Ordering::Acquire))
        .map(|(shared, since)| links::Row {
            computer: lock(&shared.machine).clone(),
            persistent: shared.persistent,
            condition: lock(&shared.condition).clone(),
            held: since.elapsed(),
            round_trip: round_trip_of(&shared),
            quiet: shared.feel.quiet.load(Ordering::Acquire),
            panes: lock(&shared.sinks).len(),
        })
        .collect();
    links::listed(rows)
}

/// A session of a test that is open and listed under the name of a computer, for the tests of the page that lists the connections.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn stand_in_session(computer: &str) -> Session {
    let session = Session::from_panes_for_test(1, Vec::new());
    session.set_machine_for_test(computer);
    session.shared.closed.store(false, Ordering::Release);
    enter(&session.shared);
    session
}

/// The condition of a test's session is told as the session's own thread tells it.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn stand_in_condition(session: &Session, condition: Condition) {
    tell(&session.shared, condition);
}

/// Whether a test's session was asked to try to reach its computer at once (`Session::reconnect_now`) and has not gone to do it yet: the bell that its connection waits on has been rung.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn was_asked_to_reconnect(session: &Session) -> bool {
    *lock(&session.shared.nudge.rung)
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;

    fn session(computer: Option<&str>) -> Session {
        let session = Session::from_panes_for_test(1, Vec::new());
        if let Some(name) = computer {
            session.set_machine_for_test(name);
        }
        session
    }

    /// The row of the session that this test made, by the name it gave it: the list is one for the whole process, and other tests make sessions too.
    fn row_of(name: &str) -> Option<links::Row> {
        links_now().into_iter().find(|row| row.computer.as_deref() == Some(name))
    }

    #[test]
    fn a_session_that_was_entered_is_listed_with_its_condition_and_a_session_that_is_gone_is_not() {
        let session = session(Some("standing-listed-computer"));
        enter(&session.shared);
        // `from_panes_for_test` makes a session that is closed, as a test's session is; the window lets go of those, so it is not listed until it is open.
        assert!(row_of("standing-listed-computer").is_none(), "a closed session is not listed");
        session.shared.closed.store(false, Ordering::Release);
        let row = row_of("standing-listed-computer").expect("an open session is listed");
        assert_eq!(row.condition, Condition::Up);
        assert!(!row.persistent);
        drop(session);
        assert!(row_of("standing-listed-computer").is_none(), "a session that was dropped is no more");
    }

    #[test]
    fn the_moment_of_a_change_is_kept_and_the_stream_says_it() {
        let session = session(Some("standing-changes-computer"));
        session.shared.closed.store(false, Ordering::Release);
        enter(&session.shared);
        std::thread::sleep(Duration::from_millis(30));
        let before = row_of("standing-changes-computer").expect("listed").held;
        assert!(before >= Duration::from_millis(30), "{before:?}");
        tell(&session.shared, Condition::Mending { tries: 2 });
        let after = row_of("standing-changes-computer").expect("listed");
        assert_eq!(after.condition, Condition::Mending { tries: 2 });
        assert!(after.held < before, "the time stood so starts again at a change: {:?} then {:?}", before, after.held);
        let said = events::recent();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].words.contains("standing-changes-computer") && said[0].words.contains('2'), "the stream names the computer and the try: {:?}", said[0]);
        assert_eq!(said[0].kind, events::Kind::Link);
        tell(&session.shared, Condition::Mending { tries: 2 });
        assert_eq!(events::recent().len(), 1, "a condition that is the same as it was is no change and no event");
        tell(&session.shared, Condition::Up);
        assert_eq!(events::recent().len(), 2, "the next change is the next event");
    }

    #[test]
    fn a_computer_that_stops_answering_is_listed_as_quiet_and_the_stream_says_when() {
        let session = session(Some("standing-quiet-computer"));
        session.shared.closed.store(false, Ordering::Release);
        enter(&session.shared);
        assert!(!row_of("standing-quiet-computer").expect("listed").quiet);
        say_quiet(&session.shared, true);
        assert!(row_of("standing-quiet-computer").expect("listed").quiet);
        say_quiet(&session.shared, false);
        let said: Vec<String> = events::recent().into_iter().map(|event| event.words).collect();
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said.iter().all(|words| words.contains("standing-quiet-computer")), "{said:?}");
        assert_ne!(said[0], said[1], "stopping and answering again are told apart");
        say_quiet(&session.shared, false);
        assert_eq!(events::recent().len(), 2, "no change, no event");
    }

    #[test]
    fn a_session_with_a_server_on_this_mac_says_no_answer_time() {
        let session = session(Some("standing-trip-computer"));
        session.shared.closed.store(false, Ordering::Release);
        enter(&session.shared);
        assert_eq!(row_of("standing-trip-computer").expect("listed").round_trip, None);
    }
}
