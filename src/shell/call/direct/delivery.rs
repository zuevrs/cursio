use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// Once attached, only the window route can supply new work. A disconnected
/// window must never fall back to a phrase queued before attachment.
pub(super) fn next<T>(thread: Option<&Receiver<T>>, window: Option<&Receiver<T>>) -> Option<T> {
    window.or(thread)?.try_recv().ok()
}

#[derive(Debug, PartialEq)]
pub(super) enum Admission {
    Retire,
    Wait,
    Send,
}

pub(super) fn admit(current: bool, tools_pending: bool, working: Option<bool>) -> Admission {
    if !current {
        Admission::Retire
    } else if tools_pending || working.is_none() {
        Admission::Wait
    } else {
        Admission::Send
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Place { Send, Stop, Wait, Refuse }

pub(super) fn place(facts: &crate::voice::turns::Facts, words: &str, stopping: bool) -> Place {
    use crate::voice::turns::{Delivery, Refusal, live_delivery};
    match live_delivery(facts, words) {
        Err(Refusal::NotReady) if !facts.over && !facts.ask_waits => Place::Wait,
        Err(_) => Place::Refuse,
        Ok(Delivery::Steer) if stopping => Place::Wait,
        Ok(Delivery::Steer) if !facts.at_work.steers => Place::Stop,
        Ok(_) => Place::Send,
    }
}

/// Bound the reply subscription even if the worker vanishes without an end
/// event. Expiry releases the reader, never retries the accepted operation.
pub(super) fn stale(sent: Instant, now: Instant) -> bool {
    now.saturating_duration_since(sent) >= Duration::from_secs(180)
}

use crate::codex_bridge::subscription::assignment::Status;
use crate::session::Outcome;
use crate::chat::Event;
use crate::voice::turns::{How, ReplyTap, Seen, TurnId};

/// A steer is echoed as queued, then promoted by Started. Allow that one
/// exact echo through the queued path without relaxing direct matching.
#[derive(Default)]
enum Echo {
    #[default]
    Waiting,
    Steer(String),
    Queued,
    Active,
}

#[derive(Default)]
pub(super) struct Reply {
    tap: ReplyTap,
    echo: Echo,
    progress: Option<Instant>,
    tools: std::collections::BTreeSet<String>,
    ended: std::collections::BTreeSet<String>,
    speech_tools: std::collections::BTreeSet<String>,
    spoken: bool,
}

fn voice_tool(title: &str) -> bool {
    title == "voice_speak" || crate::chat_tools::server_and_tool(title) == Some((crate::mcp_setup::NAME, "voice_speak"))
}

impl Reply {
    pub(super) fn new(turn: TurnId, words: &str, steer: bool) -> Self {
        let mut reply = Self::default();
        reply.arm(turn, words);
        if steer { reply.echo = Echo::Steer(words.to_owned()); }
        reply
    }

    fn arm(&mut self, turn: TurnId, words: &str) {
        self.tap.arm(turn, words);
        self.echo = Echo::Waiting;
        self.progress = None;
        self.tools.clear();
        self.ended.clear();
        self.speech_tools.clear();
        self.spoken = false;
    }

    pub(super) fn speaking(&self) -> bool { !self.speech_tools.is_empty() }

    fn observe(&mut self, event: &Event, now: Instant) -> Vec<Seen> {
        match (&self.echo, event) {
            (Echo::Steer(words), Event::User { text, queued: true, files })
                if files.is_empty() && crate::chat_restart::displayed_user_text(text) == words =>
            {
                self.echo = Echo::Queued;
                self.progress = Some(now);
                return self.tap.observe(event);
            }
            (Echo::Queued, Event::Started) => {
                self.echo = Echo::Active;
                self.progress = Some(now);
            }
            (Echo::Queued, Event::User { .. }) | (_, Event::SteerGivenBack { .. }) =>
                return self.tap.observe_direct(&Event::Reset),
            _ => {}
        }
        let seen = self.tap.observe_direct(event);
        if seen.iter().any(|s| matches!(s, Seen::Took { .. })) { self.echo = Echo::Active; }
        if !matches!(self.echo, Echo::Active) { return seen }
        if seen.iter().any(|s| matches!(s, Seen::Took { .. } | Seen::Asks { .. })) {
            self.progress = Some(now);
        }
        match event {
            Event::ToolBegan { id, title, .. } => {
                if self.ended.contains(id) { return seen }
                if self.tools.insert(id.clone()) { self.progress = Some(now); }
                if voice_tool(title) {
                    self.speech_tools.insert(id.clone());
                } else {
                    // A spoken progress update before more work is not the result.
                    self.spoken = false;
                }
            }
            Event::Retrying { .. } => self.spoken = false,
            Event::Said { text, .. } | Event::Thought { text } if !text.trim().is_empty() => self.progress = Some(now),
            Event::ToolEnded { id, title, ok, stopped, .. } if self.ended.insert(id.clone()) => {
                if self.tools.contains(id) { self.progress = Some(now); }
                if self.speech_tools.remove(id) || voice_tool(title) {
                    self.spoken = *ok && !*stopped;
                }
            }
            Event::Done { how, .. } => {
                self.echo = Echo::Waiting;
                self.spoken &= *how == crate::chat::How::Fine;
            }
            _ => {}
        }
        seen
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Response {
    Wait,
    Signal(Status),
    Stream(String),
    Withdraw,
    Read(String),
}

/// Keep tool output and provider errors out of the reader. A shortened
/// answer needs an audible boundary even when its first sentence sounds complete.
pub(super) fn line(text: &str) -> String {
    let reply = crate::voice::turns::speakable(text, 180);
    if reply.text.is_empty() {
        tr!("The answer is in the Thread. There is no text to read aloud.").to_string()
    } else if reply.cut || reply.left_out.any() {
        format!("{} {}", reply.text, tr!("The rest is in the Thread."))
    } else {
        reply.text
    }
}

fn terminal(how: How) -> Response {
    let notice = match how {
        How::Failed => tr!("The agent failed or declined the request. Check the Thread for details."),
        How::Stopped => tr!("The agent stopped before finishing. Check the Thread for partial results."),
        How::Empty => tr!("The agent finished without a written answer."),
    };
    Response::Read(notice.to_string())
}

/// The bridge also observes the disposable voice Thread. Its activity and
/// a persistent working or approval flag cannot extend the destination's
/// deadline. Only the matching echo and its subsequent progress count.
pub(super) fn batch(
    tap: &mut Reply,
    events: &[crate::chat::Event],
    outcome: Option<Outcome>,
    last: &mut Instant,
    now: Instant,
    pending_approval: bool,
    _live_turn: impl FnOnce() -> bool,
) -> Response {
    tap.progress.get_or_insert(*last);
    let mut seen = Vec::new();
    for event in events {
        seen.extend(tap.observe(event, now));
        if !tap.tap.armed() { break }
    }
    *last = tap.progress.unwrap_or(*last);
    let expired = stale(*last, now);
    let response = decide(outcome, seen.into_iter(), expired, pending_approval);
    if expired && response == Response::Signal(Status::Check) {
        tap.tap.disarm();
        tap.speech_tools.clear();
        tap.echo = Echo::Waiting;
    }
    match response {
        // After a tool, a complete sentence can still be followed by
        // voice_speak. Let the completion decide who owns the answer.
        Response::Stream(_) if !tap.tools.is_empty() => Response::Withdraw,
        Response::Read(_) if tap.spoken => Response::Signal(Status::Spoken),
        response => response,
    }
}

/// Drain one UI beat before announcing an approval. It may have closed
/// already, or the same batch may contain the final answer.
fn decide(outcome: Option<Outcome>, events: impl Iterator<Item = Seen>, expired: bool, mut approval: bool) -> Response {
    if outcome == Some(Outcome::NotSent) {
        return Response::Signal(Status::Refused);
    }
    // A broken write acknowledgement is inconclusive. The matching turn
    // can still arrive on the event stream. Never submit the request again.
    let mut speech = Response::Wait;
    for event in events {
        match event {
            Seen::Asks { open, .. } => approval = open,
            Seen::Early { text, .. } => speech = Response::Stream(text),
            Seen::Withdrawn { .. } => speech = Response::Withdraw,
            Seen::Replied { text, .. } => return Response::Read(text),
            Seen::Ended { how, .. } => return terminal(how),
            Seen::Lost { .. } => return Response::Signal(Status::Check),
            _ => {}
        }
    }
    if expired {
        Response::Signal(Status::Check)
    } else if approval {
        Response::Signal(Status::Approval)
    } else {
        speech
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{AskKind, Event, How as Ended};
    use crate::voice::turns::Call;
    use std::sync::mpsc::sync_channel;

    fn response(outcome: Option<Outcome>, events: impl Iterator<Item = Seen>, expired: bool) -> Response {
        decide(outcome, events, expired, false)
    }

    fn listener(call: u64, words: &str) -> Reply {
        Reply::new(TurnId::for_direct(Call(call), 1), words, false)
    }

    fn user(text: &str) -> Event {
        Event::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn said(text: &str, fresh: bool) -> Event {
        Event::Said { text: text.into(), fresh }
    }

    fn done(how: Ended) -> Event {
        Event::Done { how, words: String::new(), secs: 0 }
    }

    fn tool(id: &str) -> Event {
        Event::ToolBegan {
            id: id.into(), title: String::new(), kind: "read".into(), parent: None, agent: None, args: None,
        }
    }

    fn closed(id: &str, ok: bool) -> Event {
        Event::ToolEnded { id: id.into(), title: String::new(), ok, stopped: false, details: Vec::new() }
    }

    #[test]
    fn only_a_matching_steer_follows_the_queued_echo_and_waits_for_promotion() {
        let words = super::super::voice_message("forecast");
        let mut last = Instant::now();
        for (steer, echoed, accepted) in [(true, words.as_str(), true), (true, "other", false), (false, words.as_str(), false)] {
            let mut tap = Reply::new(TurnId::for_direct(Call(9), 1), &words, steer);
            let queued = Event::User { text: echoed.into(), queued: true, files: vec![] };
            let events = [queued, said("Previous answer.", true), done(Ended::Fine), Event::Started,
                tool("weather"), closed("weather", true), said("Sunny.", true), done(Ended::Fine)];
            let expected = if accepted { Response::Read("Sunny.".into()) } else { Response::Signal(Status::Check) };
            assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false), expected);
        }
    }

    #[test]
    fn spoken_progress_before_more_work_does_not_silence_the_result() {
        let mut tap = listener(2, "forecast");
        let mut last = Instant::now();
        let events = [
            user("forecast"), Event::ToolBegan { id: "v".into(), title: "mcp__cursio__voice_speak".into(),
                kind: "other".into(), parent: None, agent: None, args: None },
            closed("v", true), tool("weather"), closed("weather", true), said("Sunny.", true), done(Ended::Fine),
        ];
        assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false), Response::Read("Sunny.".into()));
    }

    #[test]
    fn ordinary_assignments_do_not_wait_for_a_window_or_answer_an_approval() {
        use crate::voice::turns::Facts;
        let task = "Create a file and check it";
        let mut facts = Facts::open();
        assert_eq!(place(&facts, task, false), Place::Send);
        facts.ready = false;
        assert_eq!(place(&facts, task, false), Place::Wait);
        facts.ready = true;
        facts.working = true;
        assert_eq!(place(&facts, task, false), Place::Stop);
        assert_eq!(place(&facts, task, true), Place::Wait);
        facts.working = false;
        assert_eq!(place(&facts, task, true), Place::Send);
        facts.ask_waits = true;
        assert_eq!(place(&facts, "yes", false), Place::Refuse);
        facts.ask_waits = false;
        assert_eq!(place(&facts, "!delete", false), Place::Refuse);
    }

    #[test]
    fn native_stream_can_start_and_be_withdrawn_before_done() {
        let mut tap = listener(5, "check");
        let mut last = Instant::now();
        let start = [user("check"), said("Checked", true), said(" twice.", false)];
        assert_eq!(batch(&mut tap, &start, None, &mut last, Instant::now(), false, || false),
            Response::Stream("Checked twice.".into()));
        assert_eq!(batch(&mut tap, &[tool("read")], None, &mut last, Instant::now(), false, || false), Response::Withdraw);
    }

    #[test]
    fn tools_and_deferred_permission_across_ticks_deliver_only_the_last_message_once() {
        let mut clock = Instant::now();
        let mut last = clock;
        let mut tap = listener(9, "compare revisions");
        let question = Event::Ask {
            id: 45, what: AskKind::Permission, title: String::new(), details: vec![], offers: vec![], shape: Default::default(),
        };
        let start = [
            user("compare  revisions"), Event::Started,
            said("Collecting the entries. ", true), said("Opening both sets.", false),
            tool("a"), tool("b"), closed("b", false), question,
        ];
        assert_eq!(batch(&mut tap, &start, Some(Outcome::Heard), &mut last, clock, false, || false), Response::Signal(Status::Approval));
        clock += Duration::from_secs(110);
        let resume = [
            Event::Answered { id: 45, label: None, ok: true }, closed("a", true),
            said("Reviewing changes", true), Event::Thought { text: "private".into() }, tool("c"),
        ];
        assert_eq!(batch(&mut tap, &resume, None, &mut last, clock, true, || false), Response::Wait);
        clock += Duration::from_secs(100);
        let finish = [
            closed("c", false), said("One record ", true), said("differs.", false),
            Event::Plan { steps: vec![] }, done(Ended::Fine), Event::Over,
        ];
        assert_eq!(batch(&mut tap, &finish, Some(Outcome::Unsure), &mut last, clock, false, || false),
            Response::Read("One record differs.".into()));
        assert_eq!(batch(&mut tap, &finish, None, &mut last, clock, false, || false), Response::Wait);
    }

    #[test]
    fn stuck_working_and_unrelated_heartbeats_release_only_the_reader() {
        let start = Instant::now();
        for working in [true, false] {
            let mut last = start;
            let mut tap = listener(7, "inspect");
            let begin = [user("inspect"), said("progress", true), tool("x")];
            assert_eq!(batch(&mut tap, &begin, None, &mut last, start, false, || unreachable!()), Response::Wait);
            // Working, a duplicate tool header and temporary Thread activity
            // are no longer evidence that this task has progressed.
            for secs in [90, 179, 180] {
                let now = start + Duration::from_secs(secs);
                last = now;
                let noise = [Event::Working { doing: None, secs }, tool("x")];
                let reply = batch(&mut tap, &noise, None, &mut last, now, false, || working);
                assert_eq!(reply, if secs == 180 { Response::Signal(Status::Check) } else { Response::Wait });
                assert_eq!(last, start);
            }
            assert!(!tap.tap.armed() && !tap.speaking());
        }
    }

    #[test]
    fn a_real_tool_completion_extends_the_deadline_only_once() {
        let start = Instant::now();
        let mut last = start;
        let mut tap = listener(8, "inspect");
        let begin = [user("inspect"), tool("x")];
        assert_eq!(batch(&mut tap, &begin, None, &mut last, start, false, || true), Response::Wait);
        let at = start + Duration::from_secs(170);
        assert_eq!(batch(&mut tap, &[closed("x", true)], None, &mut last, at, false, || true), Response::Wait);
        let end = at + Duration::from_secs(180);
        assert_eq!(batch(&mut tap, &[closed("x", true)], None, &mut last, end, true, || true),
            Response::Signal(Status::Check));
        assert_eq!(last, at);
    }

    #[test]
    fn reasoning_breaks_a_stream_and_a_retry_cannot_repeat_the_previous_reading() {
        let mut tap = listener(2, "reconcile");
        let mut last = Instant::now();
        for call in [2, 5] {
            tap.arm(TurnId::for_direct(Call(call), 1), "reconcile");
            let events = [
                user("reconcile"), Event::Started, said("Progress", true),
                Event::Thought { text: "hidden".into() }, said("Only the difference.", false),
                said("Only the difference.", true), done(Ended::Fine), done(Ended::Failed),
            ];
            assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false),
                Response::Read("Only the difference.".into()));
            assert!(!tap.tap.armed());
        }
    }

    #[test]
    fn unreadable_and_shortened_answers_have_an_audible_notice() {
        let code = "```\ninternal_only\n```";
        let notice = line(code);
        assert!(!notice.is_empty() && !notice.contains("internal_only"));
        let answer = "A data point. ".repeat(80);
        let short = crate::voice::turns::speakable(&answer, 180);
        assert!(short.cut);
        let spoken = line(&answer);
        assert!(spoken.starts_with(&short.text) && spoken.len() > short.text.len());
    }

    #[test]
    fn unrelated_echo_and_history_cannot_supply_an_answer_after_interruption() {
        for first in [user("recalculate totals"), user("different request\n\ncalculate"), Event::Reset, Event::Over] {
            let mut tap = listener(3, "calculate");
            let mut last = Instant::now();
            let events = [first, user("calculate"), said("unrelated", true), done(Ended::Fine)];
            assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false), Response::Signal(Status::Check));
            assert!(!tap.tap.armed());
        }
    }

    #[test]
    fn no_footer_or_tool_details_are_read_as_an_answer() {
        let mut last = Instant::now();
        let events = [user("inventory"), Event::Started, said("Starting", true), tool("x"), closed("x", false)];
        for how in [Ended::Failed, Ended::Stopped, Ended::Fine] {
            let mut tap = listener(4, "inventory");
            let end = Event::Done { how, words: "private diagnostic".into(), secs: 9 };
            assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false), Response::Wait);
            let Response::Read(text) = batch(&mut tap, &[end], None, &mut last, Instant::now(), true, || false) else { panic!() };
            assert!(!text.is_empty() && !text.contains("private diagnostic") && !text.contains("Starting"));
        }
    }

    #[test]
    fn only_a_successful_turn_confirms_the_message_and_the_reader_can_be_rearmed() {
        let mut tap = listener(1, "inspect");
        let mut last = Instant::now();
        for (number, how, expected) in [
            (1, Ended::Failed, terminal(How::Failed)),
            (2, Ended::Stopped, terminal(How::Stopped)),
            (3, Ended::Fine, Response::Read(String::from("result"))),
        ] {
            tap.arm(TurnId::for_direct(Call(number), 1), "inspect");
            let events = [user("inspect"), said("result", true), done(how)];
            assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false), expected);
            assert_eq!(batch(&mut tap, &events, None, &mut last, Instant::now(), false, || false), Response::Wait);
        }
    }

    #[test]
    fn completion_in_the_last_batch_wins_over_timeout_and_old_approval() {
        let turn = TurnId::for_direct(Call(1), 1);
        let ask = |open| Seen::Asks { turn, open };
        let reply = Seen::Replied { turn, text: String::from("result") };
        assert_eq!(response(None, [ask(true), ask(false)].into_iter(), false), Response::Wait);
        assert_eq!(response(None, [ask(true)].into_iter(), false), Response::Signal(Status::Approval));
        assert_eq!(response(Some(Outcome::Heard), [ask(true), ask(false), reply.clone()].into_iter(), true),
            Response::Read(String::from("result")));
        assert_eq!(response(Some(Outcome::NotSent), [reply.clone()].into_iter(), false), Response::Signal(Status::Refused));
        assert_eq!(response(Some(Outcome::Unsure), std::iter::empty(), false), Response::Wait);
        assert_eq!(response(Some(Outcome::Unsure), [reply].into_iter(), true), Response::Read(String::from("result")));
        assert_eq!(response(None, std::iter::empty(), true), Response::Signal(Status::Check));
    }

    #[test]
    fn attachment_isolates_inboxes_even_on_disconnect() {
        let (old, thread) = sync_channel(1);
        let (new, window) = sync_channel(1);
        old.send("other assistant").unwrap();
        for _ in 0..3 {
            new.send("inspect selection").unwrap();
            assert_eq!(next(Some(&thread), Some(&window)), Some("inspect selection"));
            assert_eq!(next(Some(&thread), Some(&window)), None);
        }
        drop(new);
        assert_eq!(next(Some(&thread), Some(&window)), None);
        assert_eq!(next(Some(&thread), None), Some("other assistant"));
    }

    #[test]
    fn cancellation_during_overlap_does_not_replay_when_idle() {
        use Admission::*;
        // A busy Thread now takes a steer. An unknown binding must still wait.
        assert_eq!(admit(true, false, Some(true)), Send);
        assert_eq!(admit(true, false, None), Wait);
        assert_eq!(admit(true, true, Some(false)), Wait);
        assert_eq!(admit(false, false, Some(false)), Retire);
        assert_eq!(admit(true, false, Some(false)), Send);
    }

    #[test]
    fn replacement_has_its_own_deadline() {
        let start = Instant::now();
        let later = start + Duration::from_secs(180);
        assert!(stale(start, later));
        assert!(!stale(later, later));
    }
}
