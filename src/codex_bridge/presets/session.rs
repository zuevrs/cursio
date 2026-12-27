//! A catalog lives exactly as long as one checked WebRTC connection. The
//! settings window can request a read, but has no handle for launching Codex.
use super::Catalog;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum State {
    #[default]
    Offline,
    Connected,
    Loading,
    Ready(Catalog),
    Failed,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(crate) struct View {
    generation: u64,
    pub(crate) state: State,
}

#[derive(Default)]
struct Registry {
    view: View,
    connections: usize,
    queued: bool,
    expires: Option<Instant>,
}

static CALLS: Mutex<Registry> = Mutex::new(Registry {
    view: View { generation: 0, state: State::Offline }, connections: 0, queued: false, expires: None,
});

impl Registry {
    fn replace(&mut self, state: State) {
        self.view.generation += 1;
        self.view.state = state;
        self.queued = false;
        self.expires = match self.view.state {
            State::Loading => Some(Instant::now() + Duration::from_secs(10)),
            State::Ready(_) => Some(Instant::now() + Duration::from_secs(60)),
            _ => None,
        };
    }

    // A stalled call may never reach poll. Let the settings watcher release
    // the spinner, and retire a snapshot even without an account notification.
    fn expire(&mut self, now: Instant) {
        if self.expires.is_some_and(|until| now >= until) {
            self.replace(if self.view.state == State::Loading { State::Failed } else { State::Connected });
        }
    }

    fn attach(&mut self) {
        self.connections += 1;
        self.replace(if self.connections == 1 { State::Connected } else { State::Offline });
    }

    fn refresh(&mut self, shown: &View) -> Option<u64> {
        self.expire(Instant::now());
        if self.view == *shown && !matches!(shown.state, State::Offline | State::Loading) {
            self.replace(State::Loading);
            self.queued = true;
            return Some(self.view.generation)
        }
        None
    }

    fn finish(&mut self, ticket: u64, reply: Option<Catalog>) {
        if self.view.generation == ticket && self.view.state == State::Loading {
            self.replace(reply.map_or(State::Failed, State::Ready));
        }
    }

    fn detach(&mut self) {
        self.connections -= 1;
        self.replace(State::Offline);
    }
}

pub(crate) fn view() -> View {
    CALLS.lock().map(|mut calls| {
        calls.expire(Instant::now());
        calls.view.clone()
    }).unwrap_or_default()
}

pub(crate) fn refresh(shown: &View) {
    if let Ok(mut calls) = CALLS.lock() { calls.refresh(shown); }
}

// Only the settings window that picked a candidate owns this review.
// The intermediate read must be the immediate successor of that snapshot.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Review {
    generation: u64,
    pub(crate) target: String,
    saved: String,
    pub(crate) checked: bool,
}

impl View {
    pub(crate) fn choose(&self, index: usize, saved: &str) -> Option<Review> {
        let State::Ready(list) = &self.state else { return None };
        let target = list.voices.get(index)?;
        if target == saved || self != &view() { return None }
        Some(Review { generation: self.generation, target: target.clone(), saved: saved.into(), checked: false })
    }

    pub(crate) fn current(&self, review: &Review, saved: &str) -> bool {
        self.generation == review.generation && review.saved == saved
            && matches!(&self.state, State::Ready(list) if list.voices.contains(&review.target))
    }

    pub(crate) fn removed(&self, review: &Review, saved: &str) -> bool {
        self.generation == review.generation && review.saved == saved && review.checked
            && matches!(&self.state, State::Ready(list) if !list.voices.contains(&review.target))
    }

    pub(crate) fn verify(&self, review: &Review, saved: &str) -> Option<Review> {
        if !self.current(review, saved) { return None }
        let ticket = CALLS.lock().ok()?.refresh(self)?;
        Some(Review { generation: ticket + 1, checked: true, ..review.clone() })
    }

    pub(crate) fn verified(&self, review: &Review, saved: &str) -> bool {
        self.current(review, saved) && review.checked
            && matches!(&self.state, State::Ready(list) if list.selected == review.target)
    }
}

// The service resolves auth and routing anew per request. A read can be
// checked on both sides, but write has no expected owner or revision field.
// Keep the settings transport read-only until it can bind an edit to both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Read {
    Before,
    Voices,
    After,
}

impl Read {
    pub(crate) fn method(self) -> &'static str {
        match self {
            Self::Before | Self::After => "account/read",
            Self::Voices => "account/voiceSettings/read",
        }
    }
}

struct Pending {
    ticket: u64,
    until: Instant,
    sent: Option<i64>,
    step: Read,
    result: Option<Catalog>,
}

pub(crate) struct Connection {
    v3: Vec<String>,
    pending: Option<Pending>,
    sequence: u64,
}

impl Connection {
    pub(crate) fn new(v3: Vec<String>) -> Self {
        if let Ok(mut calls) = CALLS.lock() { calls.attach(); }
        Self { v3, pending: None, sequence: 0 }
    }

    // Negative ids cannot acknowledge startup, barge-in or speech. Never
    // recycle one after timeout, even on an immediate retry.
    pub(crate) fn poll(&mut self, now: Instant) -> Option<(i64, Read)> {
        let mut calls = CALLS.lock().ok()?;
        calls.expire(now);
        if let Some(request) = &self.pending {
            if calls.view.generation != request.ticket || now >= request.until {
                calls.finish(request.ticket, None);
                self.pending = None;
            }
        }
        if std::mem::take(&mut calls.queued) {
            self.pending = Some(Pending {
                ticket: calls.view.generation,
                until: calls.expires?,
                sent: None,
                step: Read::Before,
                result: None,
            });
        }
        let request = self.pending.as_mut()?;
        if request.sent.is_some() { return None }
        self.sequence += 1;
        let id = -(self.sequence as i64);
        request.sent = Some(id);
        Some((id, request.step))
    }

    pub(crate) fn receive(&mut self, id: i64, now: Instant, same_owner: impl Fn() -> bool,
                          read: impl FnOnce(&[String]) -> Option<Catalog>) -> bool {
        if id >= 0 || id.unsigned_abs() > self.sequence { return false }
        let Some(request) = &mut self.pending else { return true };
        if request.sent != Some(id) { return true }
        request.sent = None;
        let ticket = request.ticket;
        let mut result = None;
        if now < request.until && view().generation == ticket {
            match request.step {
                Read::Before if same_owner() => {
                    request.step = Read::Voices;
                    return true
                }
                Read::Voices => {
                    request.result = read(&self.v3);
                    if request.result.is_some() {
                        request.step = Read::After;
                        return true
                    }
                }
                Read::After if same_owner() => result = request.result.take(),
                _ => {}
            }
        }
        self.pending = None;
        if let Ok(mut calls) = CALLS.lock() { calls.finish(ticket, result) }
        true
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        if let Ok(mut calls) = CALLS.lock() { calls.detach() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(channel: &mut Connection, selected: &str, ids: &[&str], owner: bool) {
        for step in [Read::Before, Read::Voices, Read::After] {
            let now = Instant::now();
            let (id, method) = channel.poll(now).unwrap();
            assert_eq!(method, step);
            assert!(matches!(method.method(), "account/read" | "account/voiceSettings/read"));
            assert!(channel.receive(id, now, || step == Read::Before || owner, |live| {
                Catalog::read(live, selected, ids.iter().copied().map(Some))
            }));
            assert!(channel.receive(id, now, || panic!(), |_| panic!()));
        }
    }

    fn review_on(channel: &mut Connection) {
        let options = ["dawn", "dusk"];
        refresh(&view());
        answer(channel, "dawn", &options, true);
        let snapshot = view();
        let index = |shown: &View, id: &str| {
            let State::Ready(list) = &shown.state else { panic!() };
            list.voices.iter().position(|v| v == id).unwrap()
        };
        assert!(snapshot.choose(usize::MAX, "").is_none());
        assert!(snapshot.choose(index(&snapshot, "dawn"), "dawn").is_none());
        let candidate = snapshot.choose(index(&snapshot, "dusk"), "").unwrap();
        assert!(!snapshot.verified(&candidate, ""));
        assert!(channel.poll(Instant::now()).is_none());
        assert!(snapshot.verify(&candidate, "changed").is_none());
        let attempt = snapshot.verify(&candidate, "").unwrap();
        assert!(!view().verified(&attempt, ""));
        assert!(snapshot.verify(&candidate, "").is_none());
        answer(channel, "dawn", &options, true);
        assert!(!view().verified(&attempt, ""));
        let retry = view().verify(&attempt, "").unwrap();
        answer(channel, "dusk", &options, false);
        assert_eq!(view().state, State::Failed);
        assert!(!view().verified(&retry, ""));
        refresh(&view());
        answer(channel, "dusk", &options, true);
        assert!(!view().verified(&retry, ""));
        let latest = view();
        let selected = latest.choose(index(&latest, "dusk"), "dawn").unwrap();
        let checked = view().verify(&selected, "dawn").unwrap();
        answer(channel, "dusk", &["dusk"], true);
        assert!(view().verified(&checked, "dawn"));
        assert!(!view().verified(&checked, ""));
        let gone = view().verify(&checked, "dawn").unwrap();
        answer(channel, "dusk", &["dawn"], true);
        assert!(!view().verified(&gone, "dawn"));
        assert!(view().removed(&gone, "dawn"));
        assert!(view().verify(&gone, "dawn").is_none());
        let visible = view();
        let draft = visible.choose(index(&visible, "dawn"), "").unwrap();
        let busy = visible.verify(&draft, "").unwrap();
        let (late, _) = channel.poll(Instant::now()).unwrap();
        let other = Connection::new(vec!["dawn".into()]);
        assert!(channel.receive(late, Instant::now(), || panic!(), |_| panic!()));
        assert!(!view().verified(&busy, ""));
        assert!(visible.verify(&draft, "").is_none());
        assert!(view().choose(0, "").is_none());
        assert!(view().verify(&checked, "dawn").is_none());
        drop(other);
    }

    #[test]
    fn simulated_connection_retries_and_isolates_overlapping_calls() {
        let now = Instant::now();
        let mut first = Connection::new(vec!["dawn".into(), "dusk".into()]);
        refresh(&view());
        assert!(first.poll(now + Duration::from_secs(20)).is_none());
        assert_eq!(view().state, State::Failed);
        let initial = view();
        refresh(&initial);
        refresh(&initial);
        let (id, step) = first.poll(now).unwrap();
        assert_eq!(step, Read::Before);
        assert!(first.poll(now).is_none());
        assert!(!first.receive(8, now, || panic!(), |_| panic!()));
        first.receive(id, now, || false, |_| panic!());
        assert_eq!(view().state, State::Failed);
        refresh(&view());
        let (lost, _) = first.poll(now).unwrap();
        let later = now + Duration::from_secs(11);
        assert!(first.poll(later).is_none());
        assert_eq!(view().state, State::Failed);
        let later = Instant::now();
        for owner_matches in [false, true] {
            refresh(&view());
            let (before, _) = first.poll(later).unwrap();
            assert!(first.receive(lost, later, || panic!(), |_| panic!()));
            first.receive(before, later, || true, |_| panic!());
            let (read, step) = first.poll(later).unwrap();
            assert_eq!(step, Read::Voices);
            first.receive(read, later, || panic!(), |live| Catalog::read(live, "dusk", [Some("dusk")].into_iter()));
            assert_eq!(view().state, State::Loading);
            let (after, step) = first.poll(later).unwrap();
            assert_eq!(step, Read::After);
            first.receive(after, later, || owner_matches, |_| panic!());
            assert_eq!(matches!(view().state, State::Ready(_)), owner_matches);
        }
        assert!(first.poll(later + Duration::from_secs(90)).is_none());
        assert_eq!(view().state, State::Connected);
        refresh(&view());
        let (before, _) = first.poll(later).unwrap();
        first.receive(before, later, || true, |_| panic!());
        let (read, _) = first.poll(later).unwrap();
        first.receive(read, later, || panic!(), |live| Catalog::read(live, "other", [Some("other")].into_iter()));
        assert_eq!(view().state, State::Failed);
        let shown = view();
        refresh(&shown);
        let (late, _) = first.poll(later).unwrap();
        let second = Connection::new(vec!["elsewhere".into()]);
        first.receive(late, later, || panic!(), |_| panic!());
        assert_eq!(view().state, State::Offline);
        drop(first);
        drop(second);
        let mut next = Connection::new(vec!["north".into()]);
        refresh(&shown);
        assert!(next.poll(later).is_none());
        refresh(&view());
        let (new_id, _) = next.poll(later).unwrap();
        next.receive(new_id, later, || true, |_| panic!());
        drop(next);
        let mut call = Connection::new(vec!["dawn".into(), "dusk".into()]);
        review_on(&mut call);
        drop(call);
        assert_eq!(view().state, State::Offline);
    }
}
