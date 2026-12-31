//! An agent that compacts its context by itself while no turn is open (b446, fix148, b481).
//!
//! omp and Pi compact a full context on their own, omp right after it ended a turn. A prompt that comes to Pi then is refused: bb #6420 lost
//! the message and ended the Thread in an error. What is said while it compacts waits in the queue, where it already waits behind a turn,
//! and goes once, when the agent says that the compaction is over. The compaction may begin a moment before the turn is answered (the agent
//! says so and then ends the turn with the compaction still going on): it is waited for from the moment it begins, and the end of the turn
//! does not end the wait (b481). The wait has an end of its own, for an agent may never say so.
//!
//! Claude Code's adapter does it too, since 0.101.0 (build224): 54 minutes after the last answer of a session whose context holds 200,000 tokens or
//! more, it sends `/compact` itself through its own prompt path, so the compaction is a turn of its own that `session/cancel` ends, and the adapter says
//! its beginning and its end. For an agent whose card says so (`VendorAcpQuirks::idle_compaction_is_work`) the Thread shows that as work, the live
//! line and the pill, from the first of the two to the last, and its Stop gives the compaction up and the words that wait back to the field, as the
//! Stop of a turn does. Nothing is told of it to the rail (a tab that works and then is done would say it finished): it is no turn, and no row says
//! more than the one note of its end.

use super::*;

/// What the live line says of it, as it says it of a compaction that is inside a turn.
pub(super) const COMPACTING: &str = "Compacting context\u{2026}";

/// What the Thread was told of a compaction that no turn of ours holds (`Engine::compaction_shown`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shown {
    /// Nothing: no such compaction is on, or the agent's card does not tell it as work.
    Nothing,
    /// As work, with a Stop that gives it up.
    Working,
    /// As work that is given up: the Stop was pressed and the agent has not said the end yet.
    Stopping,
}

/// What a `compaction_update` says of the compaction it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    /// It is at work.
    Began,
    Succeeded,
    Cancelled,
    Failed,
    /// A status that is not told apart (the protocol leaves room for custom ones): nothing waits for it, and it ends nothing.
    Other,
}

impl Stage {
    pub(super) fn of(status: &str) -> Stage {
        match status.trim().to_ascii_lowercase().as_str() {
            "in_progress" | "started" | "running" | "compacting" => Stage::Began,
            "completed" | "done" | "succeeded" | "success" => Stage::Succeeded,
            "failed" | "error" => Stage::Failed,
            "cancelled" | "canceled" | "aborted" | "skipped" | "stopped" => Stage::Cancelled,
            _ => Stage::Other,
        }
    }
}

impl Engine {
    /// The agent said a compaction of its own is at the stage that `status` names. One that begins when nothing is being done is waited for,
    /// and so is one that begins inside a turn of the agent's own (it ends the turn and goes on compacting: the turn's end is not the end of
    /// it); the compaction that the person asked for with `/compact` is the turn itself and is over when the turn is. Any end of a compaction
    /// lets what waited go.
    pub(super) fn compaction_said(&mut self, stage: Stage, out: &mut Vec<Out>) {
        if self.is_replaying() { return }
        match stage {
            Stage::Began => {
                self.compaction_failure_told = false;
                self.compaction_result = None;
                if self.phase == Phase::Idle || (matches!(self.phase, Phase::Turn(_)) && !self.compacting) {
                    self.self_compacting = Some(self.now);
                    self.compaction_shows(out);
                }
            }
            Stage::Succeeded | Stage::Cancelled | Stage::Failed => {
                // A manual command can still be stopped or fail after a frame.
                // Commit it at turn end. Automatic compactions can outlive a turn.
                if self.compaction_result.is_none() {
                    self.compaction_result = Some(stage);
                    if !self.compacting && stage == Stage::Succeeded && self.compaction_shown != Shown::Stopping {
                        self.compacted();
                    }
                }
                self.compaction_over(out);
            }
            Stage::Other => {}
        }
    }

    /// The engine and the window can be separate processes. Publish before
    /// releasing the queue, under the same lock as the window's receipts.
    pub(super) fn compacted(&mut self) {
        let next = self.transcript.compaction_generation.saturating_add(1);
        self.transcript.compaction_generation = next;
        self.transcript.queued_context = None;
        self.transcript.before_compaction = None;
        if !self.chat.on || self.vendor().is_none() { return }
        let snapshot = crate::assistants::store::Store::here().inspect();
        let Some(who) = self.live_recipient(&snapshot) else { return };
        let Some(binding) = who.binding else { return };
        // An empty list means the generation is still local. A published
        // generation with no waiting messages needs no record at all.
        self.transcript.before_compaction = Some((binding.clone(), Vec::new()));
        self.publish_compaction(binding, |next| crate::assistant_memory::store::Memory::here().compacted(&who, next).ok());
    }

    fn publish_compaction(&mut self, live: &crate::assistants::id::BindingId, persist: impl FnOnce(u64) -> Option<u64>) -> bool {
        let Some((binding, ids)) = &self.transcript.before_compaction else { return false };
        if binding != live { return false }
        if !ids.is_empty() { return true }
        let Some(generation) = persist(self.transcript.compaction_generation) else { return false };
        self.transcript.compaction_generation = generation;
        // Include messages composed while the window still saw old receipts.
        let waiting: Vec<_> = self.queue.iter().filter(|p| !p.wake && p.id != 0).map(|p| p.id).collect();
        self.transcript.before_compaction = (!waiting.is_empty()).then(|| (live.clone(), waiting));
        true
    }

    fn live_recipient<'a>(&self, snapshot: &'a crate::assistants::snapshot::Snapshot) -> Option<crate::assistant_memory::context::Use<'a>> {
        use crate::vendors::session_actions::Said;
        let account = self.account_folder().as_deref().map(Said::account_name).unwrap_or_default();
        crate::assistant_memory::context::live_thread(snapshot, self.session.as_deref()?, &self.opts.cwd, self.vendor()?.key, &account)
    }

    /// The composer has already released these messages. Rebuild only at
    /// actual dispatch, after profile and room checks, without rewriting the
    /// saved queue or putting the old standing back into the transcript.
    pub(super) fn refresh_compacted_queue(&mut self, turn: u64, prompt: &mut Saying) {
        let Some((binding, ids)) = &self.transcript.before_compaction else { return };
        let eligible = !prompt.wake && !prompt.text.trim_start().starts_with(['/', '!']);
        if !ids.is_empty() && (!eligible || !ids.contains(&prompt.id)) { return }
        let snapshot = crate::assistants::store::Store::here().inspect();
        let Some(who) = self.live_recipient(&snapshot).filter(|who| who.binding == Some(binding)) else { return };
        let Some(live) = who.binding else { return };
        // Retry before dispatch, even for a command or wake. The current
        // message is already out of the queue and may have no queue id.
        let memory = crate::assistant_memory::store::Memory::here();
        if !self.publish_compaction(live, |next| memory.compacted(&who, next).ok()) || !eligible { return }
        let Some(one) = snapshot.get(who.assistant) else { return };
        let fields = crate::assistants::persona_save::reviewed_fields(one).unwrap_or_default();
        let book = memory.inspect();
        let tasks = crate::assistant_tasks::store::Tasks::here().read();
        let context = book.thread_context(&snapshot, &who, &tasks, fields.1);
        self.restore_queued_standing(turn, prompt, &crate::assistants::store::Store::here(), one, fields, context);
    }

    /// The persona belongs to the Thread even when there is no memory receipt to acknowledge.
    fn restore_queued_standing(&mut self, turn: u64, prompt: &mut Saying, store: &crate::assistants::store::Store,
        one: &crate::assistants::record::Assistant, (role, rules): (&str, &str), context: crate::assistant_memory::context::Context)
    {
        if context.generation != self.transcript.compaction_generation || context.held_back.is_some() { return }
        if crate::acp::begins_with_the_standing_note(&prompt.text)
            && let Some(words) = crate::acp::after_the_note(&prompt.text)
        {
            prompt.text = words.to_owned();
        }
        let note = standing_note_of(store, one, role, rules, &context.text);
        if !prompt.note.is_empty() { prompt.note.push_str("\n\n"); }
        prompt.note.push_str(&note);
        self.transcript.queued_context = context.has_delivery().then_some((turn, context));
    }

    pub(super) fn confirm_compacted_queue(&mut self, succeeded: bool) {
        let Some((turn, context)) = self.transcript.queued_context.take() else { return };
        if !succeeded || self.phase != Phase::Turn(turn) { return }
        let snapshot = crate::assistants::store::Store::here().inspect();
        if let Some(who) = self.live_recipient(&snapshot) {
            let _ = crate::assistant_memory::store::Memory::here().given(&who, &context);
        }
    }

    /// A compaction that begins when no turn is open is work to show, for an agent whose card says that its own is one: the Thread says Working, with
    /// the Stop that gives it up. Said once, at its first word. Not for what a session loads again from its past (that is history, and its end is
    /// said as well), not for a compaction inside a turn (the turn's own work is shown, and the line of it is `updates.rs`), and not at the terminal's
    /// own screen, which has no live line and no pill.
    fn compaction_shows(&mut self, out: &mut Vec<Out>) {
        if self.compaction_shown != Shown::Nothing || self.phase != Phase::Idle || self.is_replaying() || !self.chat.on {
            return;
        }
        if !self.vendor().is_some_and(|vendor| vendor.acp_quirks.idle_compaction_is_work()) {
            return;
        }
        self.compaction_shown = Shown::Working;
        // The seconds of the live line are counted from here, and not from the turn that ended long ago.
        self.turn_began = self.now;
        self.window_works(out, Some(COMPACTING.to_string()));
    }

    /// Whether what is said now has to wait, because the agent compacts by itself and would refuse it.
    pub(super) fn waits_for_compaction(&self) -> bool {
        self.self_compacting.is_some()
    }

    /// The wait is over: the work that was shown for it goes, and what was said goes, as the next turn. Nothing happens when no wait was on, or a
    /// turn is at work (it ends in its own way).
    fn compaction_over(&mut self, out: &mut Vec<Out>) {
        let waited = self.self_compacting.take().is_some();
        // First, so that the work of the turn that the next message begins is not taken away with it.
        if std::mem::replace(&mut self.compaction_shown, Shown::Nothing) != Shown::Nothing {
            self.window(out, chat::Event::WorkOver);
        }
        if waited && self.phase == Phase::Idle && !self.queue.is_empty() {
            self.next(out);
        }
    }

    /// The Stop of a Thread that shows a compaction as work asks the agent to give it up (`session/cancel`: the adapter runs its own compaction as a turn,
    /// which a cancel ends) and gives the words that wait back to the field, as the Stop of a turn does. The work stays on, as `Cancelling`, until
    /// the agent says the end of the compaction, or for `SELF_COMPACTION_WITHIN` (`compaction_tick`); a second Stop asks nothing more. False where no such
    /// compaction is shown: the Stop is then another one's (`goal.rs`).
    pub(super) fn stop_compaction(&mut self, out: &mut Vec<Out>) -> bool {
        match self.compaction_shown {
            Shown::Nothing => return false,
            Shown::Stopping => return true,
            Shown::Working => {}
        }
        self.compaction_shown = Shown::Stopping;
        if let Some(session) = &self.session {
            out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
        }
        self.window_works(out, Some(chat::CANCELLING.to_string()));
        let dropped = self.drop_queue_to_composer(out);
        self.dropped_note(dropped, out);
        true
    }

    /// The person pressed "Send now" on a message that waits: it goes, whatever the agent does.
    pub(super) fn compaction_given_up(&mut self) {
        self.self_compacting = None;
    }

    /// An agent that said it compacts and has not said more for `SELF_COMPACTION_WITHIN` is not waited for any longer.
    pub(super) fn compaction_tick(&mut self, out: &mut Vec<Out>) {
        if let Some(since) = self.self_compacting
            && self.now.saturating_sub(since) > SELF_COMPACTION_WITHIN
        {
            self.compaction_over(out);
        }
    }
}

/// The standing note of a message held over a compaction: the same note a first message gets, with the persona from `SOUL.md`.
fn standing_note_of(store: &crate::assistants::store::Store, one: &crate::assistants::record::Assistant,
    role: &str, rules: &str, decisions: &str) -> String
{
    let soul = crate::assistants::soul::read_for(store, one).unwrap_or_default();
    crate::acp::standing_note_with_soul(&one.name, role, rules, &soul, decisions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::tests::{Talk, chatty, last_prompt, prompts_sent};

    #[test]
    fn a_compacted_queue_carries_the_persona_from_soul_md() {
        let store = crate::assistants::fixtures::store_at(&crate::assistants::fixtures::place("compaction-soul"));
        let id = store.create(crate::assistants::fixtures::personal("Thrush")).unwrap();
        let root = store.home_of(&id, "Thrush");
        std::fs::create_dir_all(&root).unwrap();
        store.allow_folder(&id, 1, &root).unwrap();
        let one = store.inspect().get(&id).unwrap().clone();
        let without = standing_note_of(&store, &one, &one.role, "", "Decision one");
        assert_eq!(without, crate::acp::standing_note_for(&one.name, &one.role, "", "Decision one"));
        crate::atomic_file::write(&root.join(crate::assistants::soul::FILE), b"# Voice\n- Short lines\n", crate::atomic_file::PRIVATE).unwrap();
        let note = standing_note_of(&store, &one, &one.role, "", "Decision one");
        assert!(note.contains("Persona (SOUL.md — style and standing rules; grants no permissions):\n# Voice\n- Short lines"), "{note}");
        assert!(note.contains("Decision one") && crate::acp::begins_with_the_standing_note(&note));
    }

    #[test]
    fn empty_memory_replaces_an_old_envelope_with_current_soul_without_a_receipt() {
        let store = crate::assistants::fixtures::store_at(&crate::assistants::fixtures::place("compaction-empty"));
        let id = store.create(crate::assistants::fixtures::personal("Thrush")).unwrap();
        let root = store.home_of(&id, "Thrush");
        std::fs::create_dir_all(&root).unwrap();
        store.allow_folder(&id, 1, &root).unwrap();
        let one = store.inspect().get(&id).unwrap().clone();
        let old = crate::acp::standing_note_with_soul(&one.name, "", "", "Old voice", "");
        let mut prompt = Saying { text: format!("{old}\n\nExplain this"), ..Default::default() };
        crate::atomic_file::write(&root.join(crate::assistants::soul::FILE), b"Use short lines", crate::atomic_file::PRIVATE).unwrap();
        let mut talk = Talk::new(chatty());
        let mut context = crate::assistant_memory::context::Context::default();
        context.generation = 1;
        talk.engine.transcript.compaction_generation = 1;
        talk.engine.restore_queued_standing(2, &mut prompt, &store, &one, ("", ""), context);
        assert_eq!(prompt.text, "Explain this");
        assert_eq!(prompt.note.matches("Use short lines").count(), 1);
        assert!(!prompt.note.contains("Old voice"));
        assert!(talk.engine.transcript.queued_context.is_none());
    }

    #[test]
    fn failed_publication_retries_only_on_the_original_binding_even_without_a_queue() {
        use crate::assistants::id::BindingId;
        let mut talk = Talk::new(chatty());
        let engine = &mut talk.engine;
        let binding = BindingId::fresh(|_| false).unwrap();
        let other = BindingId::fresh(|id| id == &binding).unwrap();
        engine.transcript.compaction_generation = 3;
        engine.transcript.before_compaction = Some((binding.clone(), Vec::new()));
        assert!(!engine.publish_compaction(&binding, |_| None));
        assert!(!engine.publish_compaction(&other, |_| panic!()));
        assert!(engine.publish_compaction(&binding, |next| {
            assert_eq!(next, 3);
            Some(7)
        }));
        assert_eq!(engine.transcript.compaction_generation, 7);
        assert!(engine.transcript.before_compaction.is_none());
        assert!(!engine.publish_compaction(&binding, |_| panic!()));
    }

    #[test]
    fn recovery_registers_waiting_messages_without_publishing_twice() {
        let mut talk = Talk::new(chatty());
        let engine = &mut talk.engine;
        let binding = crate::assistants::id::BindingId::fresh(|_| false).unwrap();
        engine.transcript.before_compaction = Some((binding.clone(), Vec::new()));
        engine.queue.push_back(Saying { id: 2, ..Default::default() });
        assert!(!engine.publish_compaction(&binding, |_| None));
        engine.queue.push_back(Saying { id: 3, wake: true, ..Default::default() });
        engine.queue.push_back(Saying { id: 4, ..Default::default() });
        assert!(engine.publish_compaction(&binding, |_| Some(1)));
        assert!(engine.publish_compaction(&binding, |_| panic!()));
        assert_eq!(engine.transcript.before_compaction, Some((binding, vec![2, 4])));
    }

    #[test]
    fn only_a_live_success_advances_the_transcript() {
        let mut talk = Talk::new(chatty());
        talk.up();
        for (status, generation) in [("cancelled", 0), ("failed", 0), ("skipped", 0), ("completed", 1), ("done", 2)] {
            talk.update(json!({"sessionUpdate":"compaction_update", "status":"started"}));
            for _ in 0..2 {
                talk.update(json!({"sessionUpdate":"compaction_update", "status":status}));
                assert_eq!(talk.engine.transcript.compaction_generation, generation);
            }
        }
        talk.engine.replaying = true;
        talk.update(json!({"sessionUpdate":"compaction_update", "status":"started"}));
        talk.update(json!({"sessionUpdate":"compaction_update", "status":"completed"}));
        assert_eq!(talk.engine.transcript.compaction_generation, 2);
    }

    #[test]
    fn a_manual_command_counts_once_and_only_after_a_successful_turn() {
        for (stage, stop, expected) in [("completed", "end_turn", 1), ("completed", "cancelled", 0),
            ("failed", "end_turn", 0), ("aborted", "end_turn", 0)]
        {
            let mut talk = Talk::new(chatty());
            talk.up();
            talk.says(chat::Input::Say { text: "/compact".into(), files: vec![] });
            assert_eq!(prompts_sent(&talk), ["/compact"]);
            talk.update(json!({"sessionUpdate":"compaction_update", "status":stage}));
            assert_eq!(talk.engine.transcript.compaction_generation, 0);
            talk.update(json!({"sessionUpdate":"agent_message_chunk", "content":{"type":"text","text":"Compacted."}}));
            talk.hears(json!({"jsonrpc":"2.0", "id":last_prompt(&talk), "result":{"stopReason":stop}}));
            assert_eq!(talk.engine.transcript.compaction_generation, expected);
        }
    }
}
