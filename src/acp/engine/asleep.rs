//! The engine's half of letting an idle Thread's agent go (`g_asleep`). `workspace/asleep.rs` is the window's half and says WHEN a Thread may
//! sleep; this says whether the agent can come back, lets its program go, and brings it back.
//!
//! The window asks (`Input::Sleep`) and the engine, which alone knows what the agent is doing, has the last word: it lets the program go
//! only when nothing is at work, nothing waits and the agent has said at its start that it can go back to a session. What the Thread is
//! stays: its rows, the id of its session, what the person chose for it and what is queued. A message, a report of a child that ended, or
//! a press on the chip (`Input::Wake`) begins the program again and asks it for that session by the way it went back to sessions
//! before (`session/load`, or `session/resume`), so a Thread that wakes is a Thread that was loaded, down to the card that says it is
//! loading and the card that says it did not open.
//!
//! What the agent tells of the session it loads is not shown: the window has every row, and what the agent tells again lacks the
//! footers, the notes and the checkpoints that only this window made (`updated`, `swallows`).

use super::*;

impl Engine {
    /// Whether this agent can be let go of and brought back with certainty: it said that it goes back to a session, and its card says
    /// that it does (`vendors::wake`). omp's own `--mode rpc` has no session to go back to by words of ours, and an agent with no card is
    /// not known to come back: neither is ever let go of.
    pub(super) fn can_wake(&self) -> bool {
        !self.opts.omp_rpc && (self.can_load || self.can_resume) && self.vendor().is_some_and(|card| card.wake.comes_back())
    }

    /// Tells a window whether the agent can come back, once for each connection and again to a window that comes later: it is what the
    /// window asks before it asks the agent to sleep.
    pub(super) fn tell_wakeable(&mut self, out: &mut Vec<Out>) {
        let can = self.can_wake();
        self.window(out, chat::Event::Wakeable { can });
    }

    /// Whether anything runs for the agent that its end would cut short. The window looks at the rows and at the programs of the pane before
    /// it asks; this is the engine's own look at what it knows, so that a request that came late, or from a window that saw less, is refused.
    fn busy(&self) -> bool {
        self.phase != Phase::Idle
            || self.waking
            || self.stays
            || self.input_ended
            || !self.queue.is_empty()
            || self.queue_paused
            || !self.asks.is_empty()
            || !self.held_wakes.is_empty()
            || self.opts.prompt.is_some()
            || !self.changes.is_empty()
            || !self.pending_steers.is_empty()
            || self.cancelling.is_some()
            || self.keep_waits()
            || self.signing.is_some()
            || self.retry_at.is_some()
            || self.at_work()
            || self.transcript.command_runs()
            // A program that a command of the agent left running is in the agent's group, and letting the agent go ends it.
            || self.tray.any()
            // A wakeup or a cron that the agent made lives in its program, and letting the agent go ends it: the turn that it was to begin would never come.
            || self.wakeups.pending(self.now)
            || self
                .chat
                .roster
                .agents()
                .iter()
                .any(|agent| matches!(agent.status, plan::AgentStatus::Running | plan::AgentStatus::Pending))
    }

    /// The window asks the agent to be let go of. A request that cannot be met is dropped without a word: the window asks again when it has
    /// its reasons (`workspace/asleep.rs`), and the Thread says nothing of what did not happen.
    pub(super) fn sleep(&mut self, out: &mut Vec<Out>) {
        if !self.chat.on || self.busy() || self.session.is_none() || !self.can_wake() {
            return;
        }
        let shown = self.look.dim(&format!("\u{b7} {}", tr!("the agent was let go to save memory: a message brings it back")));
        self.note(out, &shown);
        out.push(Out::Sleep);
        self.enter(Phase::Asleep);
        self.window(out, chat::Event::Asleep { on: true });
    }

    /// The agent is brought back: its program is begun again, the window is told that the Thread is loading (the card of a Thread that
    /// is loaded, with its rows kept under it), and the session is asked for as soon as the agent has said who it is (`initialized`,
    /// `new_session`). What was typed while it slept waits in the queue and goes when the agent is up (`woke`).
    pub(super) fn wake(&mut self, out: &mut Vec<Out>) {
        if self.phase != Phase::Asleep {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        self.waking = true;
        if self.profile_blocked(out) {
            return;
        }
        // A wider access that was picked and that the agent never answered is not what the Thread had: it goes back before the chips are kept, and the new session is not asked for it (`scope.rs`).
        self.scope_drops_unanswered_pick(out);
        // What the chips show now is what the Thread had: the session that comes says its own, and may say it before it answers (`carry_chips`).
        self.carry_chips();
        // What was asked of the session that is left is not answered by the one that comes: nothing of it is taken back later.
        self.changes.clear();
        self.drop_waiting();
        self.replaying = false;
        self.replayed = 0;
        self.first_printed.clear();
        self.log.clear();
        self.retry_at = None;
        self.retries = 0;
        self.fetching_said = false;
        self.window(out, chat::Event::Asleep { on: false });
        let hello = chat::Event::Hello { who: self.who.clone(), cwd: tidy_home(&self.opts.cwd), ready: false, session: Some(session.clone()) };
        self.window(out, hello);
        let words = if self.begun_again { tr_f!("restarting {who}\u{2026}", who = self.who) } else { tr_f!("waking {who}\u{2026}", who = self.who) };
        let note = self.look.dim(&words);
        self.note(out, &note);
        out.push(Out::Wake { session });
        self.initialize(out);
    }

    /// The agent loaded the session it was woken for: what the person chose for the Thread (while it slept or woke, or before) is asked of
    /// the agent again where the agent says something else, for a session that loads comes up as the agent keeps it, and a Thread that
    /// wakes is to be what it was. The window is told that the Thread is ready, and the message that waited begins its turn.
    pub(super) fn woke(&mut self, result: Value, out: &mut Vec<Out>) {
        let wanted = self.carried_chips();
        // What the Thread may do is what it had before the session says its own; it is judged when what it was is asked again (`scope.rs`).
        self.scope_begin(true);
        self.waking = false;
        self.begun_again = false;
        self.replaying = false;
        self.learn_settings(&result, out);
        let folder = tidy_home(&self.opts.cwd);
        let known = self.session.clone();
        self.window(out, chat::Event::Hello { who: self.who.clone(), cwd: folder, ready: true, session: known });
        let tools = self.tools_quiet().map(|(_, state)| state);
        self.set_quiet(out, chat::QuietKey::Tools, tools);
        if self.told.as_ref().is_some_and(|told| told.state.is_some()) {
            self.tell(Told::default(), out);
        }
        let back = self.look.dim(&tr_f!("{who} is back", who = self.who));
        self.note(out, &back);
        self.enter(Phase::Idle);
        self.instructions_begin();
        for (id, value) in wanted {
            self.change_again(&id, &value, out);
        }
        self.scope_end(out);
        self.next(out);
    }

    /// Whether the agent's own words are not to be heard: the Thread is asleep, so what comes from the program that was let go of (a line
    /// that was on its way, its end) is nothing of the Thread.
    pub(super) fn deaf(&self, ev: &Ev) -> bool {
        self.phase == Phase::Asleep && matches!(ev, Ev::Agent(_) | Ev::Noise(_) | Ev::Log(_) | Ev::Gone(_))
    }

    /// What the chips show now, kept for the session that is asked for (a wake, `wake`; another account, `account.rs`): the new session says its own options, and where it says them before it answers
    /// the request for the session (Devin does, for the session that it loads and for one that it begins) the chips already show what the agent says when the answer comes, and what the Thread
    /// had is nowhere to be read. Kept once: a start that is asked for again (a session that another program holds) keeps what the first kept.
    pub(super) fn carry_chips(&mut self) {
        if self.carried.is_none() {
            self.carried = Some(self.settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect());
        }
    }

    /// A choice that is made while the session is asked for: the chip shows it at once (`change`), and it is asked of the agent when the session is up, as what the Thread had.
    pub(super) fn carry_choice(&mut self, id: &str, value: &str) {
        let Some(carried) = self.carried.as_mut() else {
            return;
        };
        match carried.iter_mut().find(|(own, _)| own == id) {
            Some(held) => held.1 = value.to_string(),
            None => carried.push((id.to_string(), value.to_string())),
        }
    }

    /// What the Thread had, to be asked of the session that is up: what was kept for it, or, where nothing was, what the chips show.
    pub(super) fn carried_chips(&mut self) -> Vec<(String, String)> {
        let kept = self.carried.take();
        let mut choices: Vec<_> = kept.unwrap_or_else(|| self.settings.iter().map(|setting| (setting.id.clone(), setting.current.clone())).collect());
        // A provider can list effort before model. Restore the model first on wake and account switch.
        choices.sort_by_key(|(id, _)| !self.settings.iter().any(|setting| setting.id == *id && (id == "model" || setting.category == "model")));
        choices
    }

    /// Whether an update of the session that is being loaded for a wake, or for a return to a session of which the window holds every row (`rows_held`), is dropped: all of what it tells
    /// again of the conversation is, and what describes the session as it is now (its settings, its commands, its usage, its title) is not, for the window has no other way to learn it.
    pub(super) fn swallows(&self, update: &Value) -> bool {
        (self.waking || (self.rows_held && self.replaying))
            && !matches!(
                text(update, "sessionUpdate"),
                Some("config_option_update" | "current_mode_update" | "available_commands_update" | "usage_update" | "session_info_update")
            )
    }
}

mod recovery;
pub(super) use recovery::Recovery;

impl Engine {
    /// Revalidate before lending the terminal and before starting a replacement.
    /// A rejected escape must not take the normal failed-login restart route.
    pub(crate) fn login_blocked(&mut self, same_installation: bool, out: &mut Vec<Out>) -> bool {
        let changed = self.profile_blocked(out);
        if !changed && same_installation {
            return false;
        }
        if self.signing.take().is_some() {
            self.window(out, chat::Event::Login { on: false });
        }
        if changed {
            return true;
        }
        self.retry_at = None;
        self.return_pending(out);
        self.fatal_offering(tr!("The agent program changed. Check the program in Settings and resume this Thread.").to_string(), None, false, out);
        true
    }

    /// Check both the program that actually started and the current project selection.
    /// Keep the old queue key until the unsent messages have gone back to the field.
    pub(super) fn profile_blocked(&mut self, out: &mut Vec<Out>) -> bool {
        let Some(watch) = self.account.as_ref() else { return false };
        let original = self.account_folder();
        if watch.verified_selection().is_some_and(|selected| self.recovery.accepts(original.as_deref(), selected)) {
            return false;
        }
        self.retry_at = None;
        self.return_pending(out);
        self.fatal_offering(tr!("The account changed. Switch back to the original account and resume this Thread.").to_string(), None, false, out);
        true
    }

    /// The replacement never owned the old agent's follow-ups. Removing one by
    /// text over RPC would itself send the draft to the wrong agent.
    pub(super) fn return_pending(&mut self, out: &mut Vec<Out>) -> bool {
        if !self.chat.on {
            return false;
        }
        let pending = self.opts.prompt.is_some() || self.queue.iter().any(|message| !message.wake);
        self.held = None;
        for message in &mut self.queue {
            message.owned = false;
            message.listed = false;
        }
        if !self.queue.is_empty() {
            self.drop_queue_to_composer(out);
        }
        if let Some(text) = self.opts.prompt.take() {
            self.window(out, chat::Event::QueueDropped { texts: vec![text], files: Vec::new(), part: None });
        }
        pending
    }

    /// Authentication can interrupt a load, a wake or a held first turn. Give
    /// back the draft before cancellation is possible and again for later input.
    pub(super) fn login_required(&mut self, out: &mut Vec<Out>) {
        // Retire the rejected load id before the card is shown. A second
        // reply to that request can otherwise complete it behind the card.
        self.enter(Phase::Auth(0));
        self.recovery.require_review();
        self.retry_at = None;
        let pending = self.return_pending(out);
        self.recovery.draft |= pending;
    }

    pub(super) fn recovered_login(&mut self, out: &mut Vec<Out>) {
        if !self.recovery.finish() {
            return;
        }
        let earlier = std::mem::take(&mut self.recovery.draft);
        if self.return_pending(out) || earlier {
            self.window(out, chat::Event::Note {
                text: tr!("Review your draft and send it when ready.").to_string(),
                bad: false,
            });
        }
    }

    /// Check before learning settings or releasing drafts. A wake also loads
    /// the current session when it was originally created in this process.
    /// omp may redirect a file to its successor (resume_began_another).
    pub(super) fn wrong_return(&self, result: &Value) -> bool {
        // A failed load can stay on screen. Its request id is still in
        // Phase::Session, but a second reply must not reopen it.
        if self.stays {
            return true;
        }
        let loading = self.opts.resume.is_some() && !self.opts.omp_rpc && self.opts.fork.is_none() && self.swap.is_none();
        if !self.recovery.reviewing && !self.waking && !loading {
            return false;
        }
        let expected = if self.waking { self.session.as_deref() } else { self.opts.resume.as_deref().or(self.forked.as_deref()) };
        let returned = result.get("sessionId").map(Value::as_str);
        !result.is_object() || !crate::agents::recovery::login::accepts_session(expected, returned)
    }
}

#[cfg(test)]
mod login_tests {
    use super::*;
    use crate::acp::tests::{Talk, ask_of, chatty, last_id, pi_hello, wants_signing_in};

    fn hello(talk: &mut Talk) {
        let mut hello = pi_hello(last_id(talk));
        hello["result"]["agentCapabilities"] = json!({"loadSession": true});
        talk.hears(hello);
    }

    fn expired() -> Talk {
        let mut talk = Talk::new(Options { resume: Some("old".into()), ..chatty() });
        talk.ev(Ev::Start);
        hello(&mut talk);
        assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "old");
        talk.says(chat::Input::Say { text: "pending".into(), files: Vec::new() });
        let load = last_id(&talk);
        let mut denied = wants_signing_in(load);
        denied["error"]["message"] = json!("Authentication required: synthetic-private-detail");
        talk.hears(denied);
        let events = talk.heard();
        assert_eq!(events.iter().filter(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts.len() == 1 && texts[0] == "pending")).count(), 1);
        assert!(!format!("{events:?}").contains("synthetic-private-detail"));
        talk.hears(json!({"jsonrpc":"2.0", "id": load, "result":{}}));
        assert!(talk.engine.phase == Phase::Auth(0));
        let (ask, ..) = ask_of(&events);
        talk.says(chat::Input::Answer { ask, choice: Some(0) });
        assert_eq!(talk.logins.len(), 1);
        talk
    }

    #[test]
    fn external_reauth_reloads_only_the_requested_session_without_a_second_login() {
        let mut talk = expired();
        talk.ev(Ev::LoginDone(Err("cancelled".into())));
        assert!(talk.engine.phase == Phase::Auth(0));
        talk.heard();
        talk.says(chat::Input::RestartAgent);
        talk.says(chat::Input::RestartAgent);
        hello(&mut talk);
        assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "old");
        let id = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0", "id":id, "result":{"sessionId":"old"}}));
        assert!(talk.engine.phase == Phase::Idle);
        assert_eq!(talk.logins.len(), 1);
        assert!(!talk.sent_methods().iter().any(|method| method == "session/prompt"));
        assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/load").count(), 2);
    }

    #[test]
    fn a_confirmed_session_can_expire_again_without_automatically_repeating_login() {
        let mut talk = expired();
        talk.ev(Ev::LoginDone(Ok(())));
        hello(&mut talk);
        let id = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0", "id":id, "result":{}}));
        assert!(talk.engine.phase == Phase::Idle);
        talk.heard();
        talk.engine.waking = true;
        talk.engine.new_session(&mut Vec::new());
        let Phase::Session(load) = talk.engine.phase else { panic!("expected a load") };
        talk.hears(wants_signing_in(load));
        assert!(talk.engine.phase == Phase::Auth(0));
        assert_eq!(talk.logins.len(), 1);
        let _ = ask_of(&talk.heard());
    }

    #[test]
    fn late_load_and_duplicate_login_do_not_send_a_restored_draft() {
        let mut talk = expired();
        let stale = last_id(&talk);
        talk.ev(Ev::LoginDone(Ok(())));
        talk.ev(Ev::LoginDone(Ok(())));
        hello(&mut talk);
        let current = last_id(&talk);
        assert_ne!(current, stale);
        talk.hears(json!({"jsonrpc":"2.0", "id": stale, "result":{"sessionId":"other"}}));
        talk.hears(json!({"jsonrpc":"2.0", "id": current, "result":{}}));
        assert_eq!(talk.engine.session.as_deref(), Some("old"));
        assert!(talk.engine.phase == Phase::Idle);
        assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/load").count(), 2);
        assert!(!talk.sent_methods().iter().any(|method| method == "session/prompt"));
        talk.says(chat::Input::Say { text: "pending".into(), files: Vec::new() });
        assert_eq!(talk.sent_methods().iter().filter(|method| *method == "session/prompt").count(), 1);
    }

    #[test]
    fn a_different_session_cannot_consume_input_during_reconnect() {
        let mut talk = expired();
        talk.ev(Ev::LoginDone(Ok(())));
        hello(&mut talk);
        talk.says(chat::Input::Say { text: "later".into(), files: Vec::new() });
        let id = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0", "id": id, "result":{"sessionId":"another"}}));
        assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::QueueDropped { texts, .. } if texts.iter().any(|text| text == "later"))));
        assert!(!talk.sent_methods().iter().any(|method| method == "session/prompt"));
        assert_ne!(talk.engine.session.as_deref(), Some("another"));
    }

    #[test]
    fn reusing_the_selected_profile_name_during_login_rejects_the_late_result() {
        let scratch = crate::testkit::scratch::Scratch::new("login-same-name");
        let base = scratch.create().join("profiles");
        let product = crate::sessions::Product::Codex;
        crate::accounts::add_in(&base, product, "lab", 0).unwrap();
        crate::accounts::use_profile_in(&base, product, "lab", 0).unwrap();
        let original = crate::accounts::profile_dir_in(&base, product, "lab");
        std::fs::create_dir_all(&original).unwrap();
        let mut talk = expired();
        talk.engine.watch_account(base.clone(), product, Some(original.clone()));
        std::fs::rename(&original, base.join("moved")).unwrap();
        std::fs::create_dir(&original).unwrap();
        let before = talk.sent.len();
        talk.ev(Ev::LoginDone(Ok(())));
        assert_eq!(talk.sent.len(), before);
        assert!(talk.engine.queue.is_empty());
    }

    #[test]
    fn a_replacement_during_login_receives_no_session_or_prompt() {
        let mut talk = expired();
        let scratch = crate::testkit::scratch::Scratch::new("login-replacement");
        let base = scratch.create();
        talk.engine.watch_account(base.to_path_buf(), crate::sessions::Product::Codex, None);
        talk.engine.began_with(Some(base.join("another")));
        let before = talk.sent.len();
        talk.ev(Ev::LoginDone(Ok(())));
        assert_eq!(talk.sent.len(), before);
        assert!(talk.engine.queue.is_empty());
    }
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    use crate::acp::tests::{Talk, chatty, in_session, last_id, last_prompt, prompts_sent, said, up_with, user_said};

    fn send(talk: &mut Talk, text: &str) {
        talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
        talk.settle();
    }

    #[test]
    fn disconnect_retires_permission_without_answering_or_repeating_a_turn() {
        use crate::acp::tests::{ALLOW_OR_NOT, ask_of, permission_request};
        let mut talk = Talk::new(chatty());
        talk.up();
        send(&mut talk, "check the tree");
        talk.update(said("partial output"));
        talk.update(json!({"sessionUpdate":"tool_call","toolCallId":"read-tree","title":"Inspect","kind":"read","status":"pending"}));
        talk.hears(permission_request(712, "read-tree", &ALLOW_OR_NOT));
        let (card, ..) = ask_of(&talk.heard());
        let before = talk.sent.len();
        talk.ev(Ev::Gone(Some(9)));
        assert!(talk.asks_is_empty());
        assert_eq!(talk.sent.len(), before);
        assert!(talk.heard().iter().any(|e| matches!(e, chat::Event::Answered { id, ok: false, .. } if *id == card)));
        assert_eq!(prompts_sent(&talk), ["check the tree"]);
    }

    #[test]
    fn delayed_creation_returns_input_on_eof_or_invalid_identity() {
        for answer in [None, Some(json!({})), Some(json!({"sessionId":"  "}))] {
            let mut talk = Talk::new(chatty());
            up_with(&mut talk, json!({}));
            let id = last_id(&talk);
            talk.says(chat::Input::Say { text: "unsent".into(), files: Vec::new() });
            assert!(prompts_sent(&talk).is_empty());
            if let Some(result) = answer {
                talk.hears(json!({"jsonrpc":"2.0","id":id,"result":result}));
            } else {
                talk.ev(Ev::Gone(None));
            }
            assert!(prompts_sent(&talk).is_empty());
            assert!(talk.engine.session.is_none());
            assert!(talk.heard().iter().any(|e| matches!(e, chat::Event::QueueDropped { texts, .. }
                if texts.len() == 1 && texts[0] == "unsent")));
        }
    }

    #[test]
    fn held_resume_remembers_hidden_history_before_the_delayed_result() {
        let mut back = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
        back.engine.rows_held = true;
        up_with(&mut back, json!({"sessionCapabilities":{"resume":{}}}));
        assert_eq!(back.sent.last().unwrap()["method"], "session/resume");
        let id = last_id(&back);
        let mut old = said("previous fragment");
        old["turnId"] = json!("interrupted");
        back.update(old.clone());
        back.hears(json!({"jsonrpc":"2.0","id":id,"result":{}}));
        assert!(prompts_sent(&back).is_empty());
        send(&mut back, "continue explicitly");
        back.update(old);
        let mut fresh = said("new fragment");
        fresh["turnId"] = json!("live");
        back.update(fresh);
        let events = back.heard();
        assert!(!events.iter().any(|e| matches!(e, chat::Event::Said { text, .. } if text == "previous fragment")));
        assert!(events.iter().any(|e| matches!(e, chat::Event::Said { text, .. } if text == "new fragment")));
        assert_eq!(prompts_sent(&back), ["continue explicitly"]);
    }

    #[test]
    fn lost_turn_reopens_only_in_the_requested_session() {
        let mut talk = Talk::new(chatty());
        talk.up();
        send(&mut talk, "inspect");
        talk.update(said("fragment"));
        talk.update(crate::acp::tests::call("read-path", "Inspect", "read", "in_progress"));
        send(&mut talk, "review later");
        assert_eq!(talk.engine.queued_words(), ["review later"]);
        talk.ev(Ev::Gone(None));
        assert_eq!(talk.engine.queued_words(), ["review later"]);
        let events = talk.heard();
        assert!(events.iter().any(|e| matches!(e, chat::Event::Said { text, .. } if text == "fragment")));
        assert!(!events.iter().any(|e| matches!(e, chat::Event::Done { how: chat::How::Fine, .. })));

        for result in [json!({"sessionId":"s10"}), json!({"sessionId":null}), json!({}), json!({"sessionId":"s1"})] {
            let mut back = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
            up_with(&mut back, json!({"loadSession":true}));
            let load = last_id(&back);
            assert_eq!(back.sent.last().unwrap()["params"]["sessionId"], "s1");
            in_session(&mut back, "s1", user_said("prior", "inspect"));
            in_session(&mut back, "s1", said("fragment"));
            back.hears(json!({"jsonrpc":"2.0","id":load,"result":result}));
            assert!(prompts_sent(&back).is_empty());
            if result.get("sessionId").is_some() && result["sessionId"] != "s1" {
                assert!(!back.engine.is_at_rest());
                back.hears(json!({"jsonrpc":"2.0","id":load,"result":{"sessionId":"s1"}}));
                assert!(!back.engine.is_at_rest());
                assert!(prompts_sent(&back).is_empty());
                continue;
            }
            assert!(back.engine.is_at_rest());
            let log = crate::testkit::small::log_of(back.heard());
            assert_eq!(log.items.iter().filter(|row| matches!(row, chat::Item::Said(text) if text == "fragment")).count(), 1);
            assert_eq!(log.items.iter().filter(|row| matches!(row, chat::Item::User { text, .. } if text == "inspect")).count(), 1);
            send(&mut back, "continue");
            let current = last_prompt(&back);
            let end = json!({"jsonrpc":"2.0","id":current,"result":{"stopReason":"end_turn"}});
            back.hears(end.clone());
            back.hears(end);
            assert_eq!(back.heard().iter().filter(|e| matches!(e, chat::Event::Done { .. })).count(), 1);
            assert_eq!(prompts_sent(&back), ["continue"]);
            assert!(back.engine.is_at_rest());
        }
        assert_eq!(prompts_sent(&talk), ["inspect"]);
    }

    #[test]
    fn a_rejected_load_cannot_release_input_while_waiting_for_its_replacement() {
        let mut talk = Talk::new(Options { resume: Some("atlas".into()), ..chatty() });
        up_with(&mut talk, json!({"loadSession":true}));
        let old = last_id(&talk);
        talk.says(chat::Input::Say { text: "measure".into(), files: Vec::new() });
        talk.hears(json!({"jsonrpc":"2.0","id":old,"error":{"code":-32600,"message":"session is in use"}}));
        assert!(talk.engine.retry_at.is_some());
        talk.heard();
        in_session(&mut talk, "atlas", said("obsolete fragment"));
        let mut permission = crate::acp::tests::permission_request(990, "obsolete", &crate::acp::tests::ALLOW_OR_NOT);
        permission["params"]["sessionId"] = json!("atlas");
        talk.hears(permission);
        assert!(talk.asks_is_empty());
        assert!(!talk.heard().iter().any(|e| matches!(e, chat::Event::Said { .. })));
        talk.hears(json!({"jsonrpc":"2.0","id":old,"result":{}}));
        talk.hears(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"session not found"}}));
        assert!(prompts_sent(&talk).is_empty());
        assert_eq!(talk.engine.queued_words(), ["measure"]);
        talk.later(HELD_RETRY_AFTER);
        talk.ev(Ev::Tick);
        let fresh = last_id(&talk);
        assert_ne!(old, fresh);
        assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "atlas");
        talk.hears(json!({"jsonrpc":"2.0","id":old,"result":{"sessionId":"other"}}));
        assert!(prompts_sent(&talk).is_empty());
        talk.hears(json!({"jsonrpc":"2.0","id":fresh,"result":{}}));
        talk.settle();
        assert_eq!(prompts_sent(&talk), ["measure"]);
        assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "atlas");
        assert!(!talk.sent_methods().iter().any(|method| method == "session/new"));
    }

    #[test]
    fn missing_session_cannot_be_retried_by_a_duplicate_error() {
        let mut talk = Talk::new(Options { resume: Some("absent".into()), ..chatty() });
        up_with(&mut talk, json!({"loadSession":true}));
        let load = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":load,"error":{"code":-32602,"message":"session not found"}}));
        assert!(talk.engine.stays);
        let sent = talk.sent.len();
        talk.hears(json!({"jsonrpc":"2.0","id":load,"error":{"code":-32600,"message":"locked by another process"}}));
        talk.later(HELD_RETRY_AFTER);
        talk.ev(Ev::Tick);
        assert_eq!(talk.sent.len(), sent);
        assert!(talk.engine.stays);
        assert!(talk.engine.retry_at.is_none());
    }

    #[test]
    fn late_replay_cannot_take_the_first_chunk_of_a_fresh_send() {
        let mut back = Talk::new(Options { resume: Some("s1".into()), ..chatty() });
        up_with(&mut back, json!({"loadSession":true}));
        let load = last_id(&back);
        let chunk = |turn: &str, words: &str| {
            let mut update = said(words);
            update["turnId"] = json!(turn);
            update
        };
        in_session(&mut back, "s1", chunk("previous", "partial"));
        in_session(&mut back, "s1", chunk("later", "another"));
        back.hears(json!({"jsonrpc":"2.0","id":load,"result":{}}));
        assert!(prompts_sent(&back).is_empty());
        back.heard();
        send(&mut back, "resume work");
        for id in [load, u64::MAX] {
            back.hears(json!({"jsonrpc":"2.0","id":id,"result":{"turnId":"previous"}}));
            assert!(back.engine.agent_turn_id.is_none());
        }
        let mut thought = chunk("previous", "late thought");
        thought["sessionUpdate"] = json!("agent_thought_chunk");
        back.update(thought);
        back.update(chunk("previous", "late answer"));
        back.update(chunk("current", "fresh"));
        assert_eq!(back.engine.agent_turn_id.as_deref(), Some("current"));
        let events = back.heard();
        assert!(events.iter().any(|e| matches!(e, chat::Event::Said { text, .. } if text == "fresh")));
        assert!(!events.iter().any(|e| matches!(e, chat::Event::Said { text, .. } if text == "late answer")));
        assert_eq!(prompts_sent(&back), ["resume work"]);
    }

    #[test]
    fn wake_cannot_release_a_draft_into_another_session() {
        let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() });
        up_with(&mut talk, json!({"loadSession":true}));
        let new = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":new,"result":{"sessionId":"origin"}}));
        talk.says(chat::Input::RestartAgent);
        let init = last_id(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":init,"result":{
            "protocolVersion":1,"agentCapabilities":{"loadSession":true},"authMethods":[]
        }}));
        let load = last_id(&talk);
        assert_eq!(talk.sent.last().unwrap()["params"]["sessionId"], "origin");
        talk.says(chat::Input::Say { text: "draft".into(), files: Vec::new() });
        talk.hears(json!({"jsonrpc":"2.0","id":load,"result":{"sessionId":"elsewhere"}}));
        assert!(talk.heard().iter().any(|e| matches!(e, chat::Event::QueueDropped { texts, .. } if texts.len() == 1 && texts[0] == "draft")));
        assert!(prompts_sent(&talk).is_empty());
    }
}
