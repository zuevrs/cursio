use super::*;
use crate::browser_protocol::annotate;

impl Engine {
    // ---- turns

    /// What is done next, when nothing is being done.
    pub(super) fn next(&mut self, out: &mut Vec<Out>) {
        // A side that has not yet been given its read-only setting by the agent says nothing to it (`hold_for_side`): what waits, waits.
        if self.side_wait || self.model_wait.is_some() {
            return;
        }
        // The row of the turn that was just over is not told yet: what comes next goes when it is, so that the row is right under the turn's line.
        if self.keep_waits() {
            self.enter(Phase::Idle);
            return;
        }
        // The access that the agent came up with waits for the person's word, or for the agent's answer to the one it was asked for again (`scope.rs`): what waits, waits.
        if self.scope_waits() {
            self.enter(Phase::Idle);
            return;
        }
        // `Restart agent` was pressed while the turn was at work: now that it is over the agent is begun again, and what waits goes to it when it is up (`woke`).
        if std::mem::take(&mut self.restart_after_stop) && self.restart_now(out) {
            return;
        }
        // A turn that waited for the agent to be begun again on another account goes before all else: it is the first of the new session.
        if self.begin_held(out) {
            return;
        }
        if let Some(prompt) = self.opts.prompt.take() {
            return self.begin_turn(Saying::words(prompt), true, true, out);
        }
        // What waited was told of when it was said; a queue that came back on `session/load` waits for the person to press send, and what was said
        // while the agent compacts by itself waits for the end of that (`compaction.rs`).
        let held = self.waits_for_compaction() && !self.queue.is_empty();
        if !self.queue_paused
            && !self.queue.is_empty()
            && let Some(shown) = self.folder_removed()
        {
            self.refuse_queue_in_removed_folder(&shown, out);
        }
        let next_profile = if !self.queue_paused && !held && !self.queue.is_empty() && self.session.is_some() {
            self.account_moved()
        } else {
            None
        };
        if !self.queue_paused && !held && self.transfer_changed(next_profile.as_deref()) {
            self.queue_paused = true;
            self.enter(Phase::Idle);
            self.window(out, chat::Event::Note { text: tr!("The account changed during startup. No messages were sent.").to_string(), bad: true });
            return;
        }
        if !self.queue_paused
            && !held
            && let Some(mut prompt) = self.queue.pop_front()
        {
            if prompt.wake {
                while self.queue.front().is_some_and(|next| next.wake) {
                    if let Some(next) = self.queue.pop_front() {
                        prompt.text.push_str("\n\n");
                        prompt.text.push_str(&next.text);
                    }
                }
            }
            let echo = !prompt.wake;
            // A transfer is still waiting for its destination. Keep the whole queue
            // recoverable across a crash, including the first message and its files.
            if next_profile.is_none() {
                self.save_queue();
            }
            // omp took the words of a message that waited behind its turn into a queue of its own (`omp/follow_up`), and a message with files is
            // sent as a prompt of its own, which carries them: the copy of its words is taken out first, or omp would run it again without them (b478).
            if prompt.owned && self.opts.omp_rpc && !prompt.files.is_empty() && !prompt.text.trim().is_empty() {
                out.push(Out::Agent(notice("omp/remove_queued_message", json!({"message": prompt.text}))));
            }
            if let Some(to) = next_profile {
                let Some(prompt) = self.scope_holds_back(prompt, false, out) else { return };
                return self.hold_for_account(prompt, echo, false, &to, out);
            }
            return self.begin_turn(prompt, echo, false, out);
        }
        if self.input_ended && !self.opts.interactive && !held {
            self.leave(0, out);
            return;
        }
        self.enter(Phase::Idle);
        if self.opts.interactive {
            self.draw_prompt(out);
        }
    }

    fn draw_prompt(&mut self, out: &mut Vec<Out>) {
        if self.page.fresh && self.page.last != Block::Nothing {
            // An empty line between what was said and what is to be.
            if self.page.last != Block::Prompt {
                self.put(out, "\n");
            }
        }
        let (shown, column) = self.line.view(self.width.saturating_sub(3));
        let drawn = format!("\r\x1b[K{}{}\r\x1b[{}C", self.look.bold("\u{203a} "), shown, column + 2);
        self.put(out, &drawn);
        self.page.fresh = false;
        self.page.last = Block::Prompt;
    }

    fn key_in_idle(&mut self, key: Key, out: &mut Vec<Out>) {
        match self.line.apply(&key) {
            Edit::Submit(prompt) => {
                // The line stays as it was typed, and what follows is below.
                self.put(out, "\n");
                if let Some(outcome) = self.vendor().and_then(|v| v.acp_quirks.try_slash_command(&prompt)) {
                    self.apply_vendor_slash_outcome(outcome, out);
                    if self.opts.interactive {
                        self.draw_prompt(out);
                    }
                    return;
                }
                self.begin_turn(Saying::words(prompt), false, true, out);
            }
            Edit::Changed => self.draw_prompt(out),
            Edit::End => self.leave(0, out),
            Edit::Interrupt | Edit::Same => {}
        }
    }

    /// `echo`: the prompt is written on the screen (it was not typed there).
    /// `announce`: a window is told what was said (it was not, as it was said).
    fn begin_turn(&mut self, prompt: Saying, echo: bool, announce: bool, out: &mut Vec<Out>) {
        // ACP: a client never sends an empty prompt. A message with no words and no file is let go of, and what is next goes. `said` takes none in, so this
        // is for an empty first prompt (`--prompt ''`) and for what a queue that came back holds.
        if prompt.text.trim().is_empty() && prompt.files.is_empty() {
            return self.next(out);
        }
        // Words that would begin while the access waits for the person's word wait with it, first in the queue (`scope.rs`).
        let Some(prompt) = self.scope_holds_back(prompt, announce, out) else {
            return;
        };
        // Every turn begins here, whatever sent it (a message, a retry, words that waited, a report of a helper), so this is the one place that
        // looks at the account in use. Where it is not the one the agent runs on, the agent is begun again first and the turn goes when it is up.
        if self.session.is_some()
            && let Some(to) = self.account_moved()
        {
            return self.hold_for_account(prompt, echo, announce, &to, out);
        }
        // The folders that the Thread was given besides its own are looked at again before each turn (`recheck_folders`).
        self.recheck_folders(out);
        self.start_turn(prompt, echo, announce, out);
    }

    /// Begins the turn, on the agent that runs: the same flags as `begin_turn`, which looks at the account first.
    pub(super) fn start_turn(&mut self, prompt: Saying, echo: bool, announce: bool, out: &mut Vec<Out>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        if !self.running_profile_intact() {
            if prompt.audio.is_some() {
                return self.audio_refused(prompt.text, prompt.files, out);
            }
            self.queue.push_front(prompt);
            self.profile_blocked(out);
            return;
        }
        // Past the limit on how many Threads work at once the turn does not begin: it waits for room, first in the queue (`room.rs`).
        if let Err(full) = self.takes_a_place() {
            if prompt.audio.is_some() {
                return self.audio_refused(prompt.text, prompt.files, out);
            }
            return self.hold_for_room(prompt, announce, full, out);
        }
        self.room_over(out);
        // A command that the agent answered with nothing and whose effect was waited for is let go of by a message that goes on from it (`late_state.rs`).
        self.late_over();
        // A card that asks to go on with a plan is of the Thread at rest: a turn that begins, whatever began it, puts it away (`plan_file`).
        self.plan_file_over(out);
        // The person's own instructions go before the words of the first turn of an agent that was not told them in its system prompt (`paragraph.rs`).
        let prompt = self.with_instructions_note(prompt);
        // What a turn that the person took back says goes with the next message that can carry it, once (`undone.rs`).
        let mut prompt = self.with_undone_note(prompt);
        let id = self.next_id();
        self.refresh_compacted_queue(id, &mut prompt);
        self.enter(Phase::Turn(id));
        self.turn_began = self.now;
        // What runs under the agent is recorded as the turn begins, for a card that ends the commands of a stopped turn (`command_end.rs`).
        self.command_end_begins(out);
        // The commands that an earlier turn put in the background and that nothing has told the end of are given up, for a card that says so (`background.rs`).
        self.background_given_up(out);
        // What is sent is kept as it is, for a turn that fails in a way that may pass to be sent again as it was (`retry`).
        self.again.begin(&prompt);
        if announce {
            let text = if prompt.audio.is_some() {
                format!("{}\n{}", prompt.text, tr!("Voice recording")).trim_start_matches('\n').to_owned()
            } else { prompt.text.clone() };
            self.window(out, chat::Event::User { text, queued: false, files: prompt.files.clone() });
        }
        self.instructions_look(out);
        self.window(out, chat::Event::Started);
        // What the agent predicted the person would write is spent by the message that is written (AIR `promptSuggestions`).
        self.air_prompt_sent(out);
        self.cancelling = None;
        self.stop_left_command = false;
        self.stop_cancelled_ask = false;
        self.cancel_said = false;
        // What omp said before of what could wake its session is spent by the turn that begins: it says it again at the end of this one (`omp_settle`).
        self.omp_unsettled = false;
        self.hurry = Hurry::default();
        self.thought_of = false;
        self.doing = None;
        self.steered.clear();
        self.omp_steering.clear();
        self.agent_turn_id = None;
        self.pending_steers.clear();
        self.compaction_result = None;
        self.compacting = dialect::is_compact_prompt(&prompt.text);
        // An agent that says nothing of its own compaction (its card names the command) has the live line put by the Thread for the turn's length, and the end said as one note (`own_compaction_end`).
        self.compacts_alone =
            self.vendor().and_then(|card| card.acp_quirks.compaction_without_frames()).is_some_and(|word| dialect::is_slash_command(&prompt.text, word));
        if self.compacts_alone {
            self.compacting = true;
            self.window_works(out, Some(compaction::COMPACTING.to_string()));
        }
        self.note_command_typed(&prompt.text);
        // The calls of the turn that ended are let go below, and a job that it began and nothing showed over is waited for in a later turn, which holds no call
        // that began it: the card is asked first which jobs go on, and the transcript keeps their ids (`stop_left_jobs`).
        if let Some(vendor) = self.vendor().filter(|vendor| vendor.acp_quirks.stop_leaves_commands()) {
            self.transcript.keep_jobs(vendor.acp_quirks);
        }
        self.transcript.began_turn();
        self.plan_hold.begin();
        let attached = if prompt.files.is_empty() {
            String::new()
        } else {
            self.look.dim(&format!("  [{}]", file_names(&prompt.files)))
        };
        if echo {
            let shown = format!("{}{}{attached}", self.look.bold("\u{203a} "), prompt.text.replace('\n', " "));
            self.line(out, Block::Prompt, &shown);
        } else {
            self.page.last = Block::Prompt;
            if !attached.is_empty() {
                self.line(out, Block::Prompt, attached.trim_start());
            }
        }
        // The files are kept as they are when the turn begins: what the agent does with them is what the checkpoint tells apart. They are kept on a
        // thread, so that the words above and the Stop button are out before the first file is read, and the agent is told at once: what waits for them
        // is what it asks of the window to carry out its first tool (`keep_start`, `keep_holds_ask`; fix156, b2160).
        let task = if prompt.text.trim().is_empty() { file_names(&prompt.files) } else { prompt.text.clone() };
        self.keep_start(id, session, prompt, out);
        self.tell(Told { state: Some(AgentState::Working), task: Some(task), ..Told::default() }, out);
    }

    /// A turn that is a compaction keeps what the agent says in it out of the Thread (`show`), and when it is over says it: a short status as one
    /// quiet note (returned), any other words as they were said. It is over too when the agent takes a message into it (`steer_answered`): what
    /// it says from then on is the answer to that message, and is not held back. A turn that is no compaction does nothing here.
    fn shut_compaction(&mut self, out: &mut Vec<Out>) -> Option<(String, bool)> {
        self.shut_compaction_saying(None, false, out)
    }

    /// The note that ends a compaction whose live line the Thread put itself (`compaction_without_frames`) when the agent ended the turn well and said either nothing or an amount that its card reads from its words
    /// (`compaction_amount`): `Context compacted`, and the amount after a colon. Any other words of the agent are said as they were, so that a refusal or a failure is never taken for a compaction.
    fn own_compaction_end(&self, answer: &str) -> Option<(String, bool)> {
        let amount = self.vendor().and_then(|card| card.acp_quirks.compaction_amount(answer));
        if !answer.trim().is_empty() && amount.is_none() {
            return None;
        }
        Some((amount.map_or_else(|| "Context compacted".to_string(), |amount| format!("Context compacted: {amount}")), false))
    }

    /// `shut_compaction` for a compaction that the agent refused with an error (`quiet_compaction_refusal`): the words of the refusal stand in for the answer that it never gave. `ended_well` is whether the
    /// turn ended as a turn does (not stopped, not failed): only then is a compaction that the Thread showed itself said to be done.
    fn shut_compaction_saying(&mut self, refused: Option<&str>, ended_well: bool, out: &mut Vec<Out>) -> Option<(String, bool)> {
        if !std::mem::replace(&mut self.compacting, false) {
            return None;
        }
        let alone = std::mem::replace(&mut self.compacts_alone, false);
        let answer = refused.map_or_else(|| self.transcript.answer().to_string(), str::to_string);
        let note = dialect::compaction_note(&answer).or_else(|| if alone && ended_well { self.own_compaction_end(&answer) } else { None });
        // Quiet refusals ("nothing to compact", "already compacted") are
        // successful turns, but leave the model's context unchanged.
        let confirmed = match self.compaction_result {
            Some(stage) => stage == compaction::Stage::Succeeded,
            None => note.as_ref().is_some_and(|(line, bad)| !bad
                && line != "Nothing to compact yet" && line != "Already compacted"),
        };
        if ended_well && self.cancelling.is_none() && refused.is_none() && confirmed {
            self.compaction_result = Some(compaction::Stage::Succeeded);
            self.compacted();
        }
        match note {
            Some((note, bad)) => {
                self.window(out, chat::Event::Note { text: note.clone(), bad });
                let line = if bad { self.look.red(&note) } else { self.look.dim(&note) };
                self.line(out, Block::Tool, &line);
                Some((note, bad))
            }
            None => {
                if !answer.is_empty() {
                    self.show(Draw::Said { text: answer, fresh: false }, out);
                }
                None
            }
        }
    }

    /// A `/compact` that the agent refused with an error whose words are the quiet kind of reply to one that has nothing to do is a turn that ended well, with that note: pi-acp
    /// answers the prompt with `Internal error (pi compact failed: Nothing to compact (session too small))`, where another agent says the same as an answer (`compaction_note`).
    /// The words ride on the result (`compactionSaid`) to the end of the turn, which says them as the note. Nothing here may pass, so nothing is sent again. Any other failure of
    /// a compaction stays a failure.
    fn quiet_compaction_refusal(&self, result: Result<Value, Failure>) -> Result<Value, Failure> {
        let Err(failure) = &result else { return result };
        let said = failure.said();
        if !self.compacting || !matches!(dialect::compaction_note(&said), Some((_, false))) {
            return result;
        }
        Ok(json!({"stopReason": "end_turn", "compactionSaid": said}))
    }

    pub(super) fn turn_over(&mut self, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        // A record of a failure that comes with the answer to the prompt (AIR `sessionFailure`) is a row of the Thread before the end of the turn is.
        if let Ok(value) = &result {
            self.air_answered(value, out);
        }
        let result = self.quiet_compaction_refusal(result);
        // The agent that answered the prompt asks nothing more of this turn: what it asked of the window and the files of the turn were being kept for
        // is answered as given up, whether the turn is over or is sent again (`retry`).
        self.keep_answers_held(out);
        // What the agent did in the turn is read before `try_again` lets go of it: a line that began with a command and that the agent ended well with no word, thought or call is one it answered with nothing.
        let answered_nothing = matches!(&result, Ok(value) if stop_reason_of(value) == "end_turn")
            && !self.again.did_something()
            && !self.compacting
            && self.cancelling.is_none();
        // A turn that failed in a way that may pass is not over: it waits, and is sent again (`retry`).
        let Some(result) = self.retry_unless_signed_out(result, out) else {
            return;
        };
        if answered_nothing && let Some(command) = self.turn_command.clone() {
            self.answered_nothing_to(&command, &result, out);
        }
        self.turn_ended(result, out);
    }

    /// The agent ended a turn that began with its command, `/context`, and sent no word, thought or call: the Thread has the person's line and the end of the turn and would say nothing of the line itself, so one quiet
    /// note says it, in the agent's name and with the command as it was typed (Grok answers `/context` in a few milliseconds with an end and no frame). A turn that is not a command ends as it always did, and a
    /// `/compact` says its own end (`shut_compaction`).
    pub(super) fn said_nothing_to(&mut self, command: &str, out: &mut Vec<Out>) {
        let who = if self.who.trim().is_empty() { "The agent" } else { self.who.trim() };
        let words = format!("{who} answered nothing to /{command}");
        self.window(out, chat::Event::Note { text: words.clone(), bad: false });
        let line = self.look.dim(&format!("  \u{b7} {words}"));
        self.note(out, &line);
    }

    /// The end of a turn, as it was said by the agent or as the last try failed: its footer, what is told of it, and the next in line.
    pub(super) fn turn_ended(&mut self, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        // What the agent said last is the answer of the turn. The rows that the held words of its helpers become below each begin a step, which clears it, though the agent took no step after its words
        // (OpenCode's parent says that it launched a helper and the helper's thought is told as a row of its card as the turn ends): it is read here and given back after them.
        let said_last = self.transcript.answer().to_string();
        // The words that Codex helpers had open are told before the end of the turn is, and their counts are final.
        self.child_words_over(out);
        // A prompt answered with `-32800` while a Stop (or a Send now) is on is the turn that the person stopped: ACP has an agent that was asked to stop answer the request that way as well as
        // with the stop reason `cancelled` (b3297), and the turn ends as that one does. With no Stop on, the same code is an error that the agent made, and is a failure.
        let result = match result {
            Err(failure) if failure.code == REQUEST_CANCELLED && self.cancelling.is_some() => Ok(json!({"stopReason": "cancelled"})),
            other => other,
        };
        // An agent that ended the turn well after it said only that it failed (Cursor's `Please sign in to continue`), or after its adapter said
        // that its tries were over (pi's `Retry finished, resuming.`), failed it (`failed.rs`).
        let result = self.ended_in_failure(result);
        if matches!(&result, Ok(value) if stop_reason_of(value) == "end_turn") && self.cancelling.is_none() {
            self.finish_context_reply(&said_last, out);
        }
        // A turn that ends before the snapshot of its start was made (the agent had no tool to ask the window for, or was stopped) has no start to
        // keep any more; what the agent asked meanwhile is answered as given up, and the snapshot is let go of.
        self.keep_start_over(out);
        // A helper that was saying something when the turn ended has no end of its own to be told: what it said is rows of its card now.
        self.helpers_said(out);
        self.transcript.keep_answer(said_last);
        // A question that was still asked is asked no more.
        if let Some(pending) = self.asks.front() {
            let erase = pending.choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        for pending in std::mem::take(&mut self.asks) {
            // The agent asked it and may be waiting still: it is answered as when the user gives the question up. The way to
            // sign in is the engine's own question, and there is no request of the agent's to answer.
            if !matches!(pending.what, What::SignIn { .. }) {
                out.push(Out::Agent(reply(&pending.id, pending.given_up())));
            }
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
        // A question that the agent did not wait for was of this turn too: it goes with it (`later_released`).
        self.later_released(out);
        // An answer of the tool that asks the person, kept for a call that never came back, is read by nobody now.
        self.drop_kept_answers(true, out);
        // A steer that was not answered before the turn ended. Claude Code's adapter answers `promptRequired` to one that comes after the turn is
        // settled, and the answer comes behind the end of the turn: a turn that ended by itself had nothing to take the message into, which is
        // no fault, and the message is the next in line. A turn that was stopped or failed may or may not have taken it: that is the plain note.
        let by_itself = matches!(&result, Ok(value) if stop_reason_of(value) == "end_turn");
        self.confirm_compacted_queue(by_itself && self.cancelling.is_none());
        for steer in std::mem::take(&mut self.pending_steers).into_iter().rev() {
            if steer.way == SteerWay::Session && by_itself {
                self.give_back_steer(steer, out);
            } else if steer.way == SteerWay::Prompt && by_itself {
                // The agent took the prompt into the turn that ended well and answers it with this one: its answer comes right after and is read by nobody (`answered` leaves an answer that nothing waits for), so
                // this is no message to give back and no fault to tell.
            } else {
                self.unanswered_steer(steer, "the turn ended before the agent took it", out);
            }
        }
        let refused = result.as_ref().ok().and_then(|value| text(value, "compactionSaid")).map(str::to_string);
        let compact_note = self.shut_compaction_saying(refused.as_deref(), by_itself, out);
        let took = self.now.saturating_sub(self.turn_began);
        // A model that reads text only ends a turn with a failure when the send carried a picture: the failure is told in the agent's name and the
        // message goes back to the field (`text_only`, b797). What the send carried is read once, here, and never at a later turn's end.
        let carried = self.text_only_took();
        let text_only = match &result {
            Err(failure) => self.text_only_refusal(&failure.said(), carried, out),
            Ok(_) => None,
        };
        let (reason, good) = match &result {
            Ok(value) => {
                // How full the context is after the turn, for the card that reads that from the answer (`learn_context`), comes before the sums that the answer says of the turn's calls: the ring
                // holds the highest count it was told, so a sum read first would stand over the context's own figure for good.
                self.learn_context(Some(value), out);
                if self.chat.usage.is_none()
                    && (value.get("usage").is_some() || value.get("_meta").and_then(|meta| meta.get("usage")).is_some())
                {
                    self.learn_usage(value, out);
                }
                let reason = stop_reason_of(value).to_string();
                // An agent that ends its turn as one that went well, after the Stop answered a request that waited for the person with `cancelled`, was stopped all the same: the turn is the
                // person's Stop, and what the agent said after the cancelled request (`Answers: cancelled.`) is not quoted as its answer.
                let reason = if reason == "end_turn" && self.stop_cancelled_ask && self.stopped_by_person() { "cancelled".to_string() } else { reason };
                let good = reason == "end_turn";
                (reason, good)
            }
            Err(_) => ("error".to_string(), false),
        };
        // The summary of the note that an agent gives after a turn does not come after a turn that was stopped or failed (`note_summary_after_turn`).
        self.note_summary_after_turn(matches!(reason.as_str(), "cancelled" | "error"));
        // What the answer says of the prompt cache goes to the window before the turn's end, so that a Thread that sees the turn over has it.
        self.learn_cache(result.as_ref().ok(), out);
        let cause = match &result {
            Err(failure) => self.cause_of(failure),
            Ok(_) => None,
        };
        let (mark, words, state, said) = match (&result, reason.as_str()) {
            // omp, with nothing signed in, says it in a few lines of its own: what to do about it is the line.
            (Err(failure), _) if crate::vendors::is_signed_out_error(failure.code, failure.data.as_ref()) => {
                let line = self.cause_words(Some(crate::vendors::FailureCause::SignedOut), "");
                (self.look.red("\u{2717}"), line.clone(), AgentState::Error, line)
            }
            // An adapter may attach a busy hint to a sign-in challenge. Keep the recovery offered by the Thread.
            // The agent was at work on a turn of its own and refused the message each time it was sent (`retry::BUSY_TRIES`, b849): what it said is a code
            // and a reason of the wire, and the person is told in the window's words what is the case and what to do.
            (Err(failure), _) if cause != Some(crate::vendors::FailureCause::SignedOut) && retry::is_busy_refusal(failure) => {
                let who = if self.who.trim().is_empty() { "The agent" } else { self.who.trim() };
                let line = format!("{who} is still busy with a turn of its own: try again in a moment");
                (self.look.red("\u{2717}"), line.clone(), AgentState::Error, line)
            }
            // An agent whose login ran out fails the prompt with ACP's own `Authentication required` (Claude Code, Codex, pi), and an agent that says
            // what the failure was in a field of its own (`errorKind`, `codexErrorInfo`, `httpStatus`) has it read by that and not by the words
            // of its message: the lead of the cause is put in front of them, so that the Thread reaches the state that the cause is (a sign-in
            // to offer, a limit, a model to switch, a service that failed) and not a bare sentence with Try again (`failed.rs`, b740 and b746).
            (Err(failure), _) if cause.and_then(|cause| cause.lead(&self.who)).is_some() => {
                let line = self.cause_words(cause, &failure.said());
                (self.look.red("\u{2717}"), line.clone(), AgentState::Error, line)
            }
            (Err(failure), _) => {
                // The agent's words about a shell that could not start are not the cause when the folder is gone.
                let said = self.removed_folder_failure(&failure.said()).unwrap_or_else(|| failure.said());
                // What the agent wrote is made ONE plain line here, before the footer, the screen and the pane's status take it (`error_line`, b781).
                // A model that reads text only has its own line (made by the same function) in place of the provider's words.
                let said = text_only.unwrap_or_else(|| crate::error_line::plain(&said));
                (self.look.red("\u{2717}"), format!("it failed: {said}"), AgentState::Error, said)
            }
            (_, "end_turn") => {
                let answer = compact_note
                    .as_ref()
                    .map(|(note, _)| note.clone())
                    // The first line of the answer that says words, as a person reads it: not a table, a fence or a rule, and no marks of Markdown. An answer
                    // that leads in with a colon (`The first line is:`) goes on with the line it leads to, for the lead-in alone says nothing of the answer.
                    .or_else(|| Some(crate::facts::lead_in_line(self.transcript.answer())).filter(|line| !line.is_empty()))
                    .unwrap_or_else(|| "Done".to_string());
                let words = result
                    .as_ref()
                    .ok()
                    .and_then(|v| text(v, "words"))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("done")
                    .to_string();
                (self.look.green("\u{2713}"), words, AgentState::Done, answer)
            }
            // A turn that was stopped so that a message could go first says so, and not that it was cancelled.
            (_, "cancelled") if self.hurry.cut() => (
                self.look.yellow("\u{25a0}"),
                "Stopped to send your message".to_string(),
                AgentState::Done,
                "Stopped to send your message".to_string(),
            ),
            // A Stop that met a command which the agent's Stop does not end: the turn is stopped, and the command may still be running (`fix192` t4).
            (_, "cancelled") if self.stop_left_command => (
                self.look.yellow("\u{25a0}"),
                chat::STOPPED_MAY_RUN.to_string(),
                AgentState::Done,
                "Cancelled".to_string(),
            ),
            (_, "cancelled") => (
                self.look.yellow("\u{25a0}"),
                "cancelled".to_string(),
                AgentState::Done,
                "Cancelled".to_string(),
            ),
            (_, "refusal") => (
                self.look.red("\u{2717}"),
                "it refused".to_string(),
                AgentState::Error,
                "It refused".to_string(),
            ),
            (_, "max_tokens") => (
                self.look.yellow("\u{2026}"),
                "stopped: out of tokens".to_string(),
                AgentState::Done,
                "Stopped: out of tokens".to_string(),
            ),
            (_, "max_turn_requests") => (
                self.look.yellow("\u{2026}"),
                "stopped: too many steps".to_string(),
                AgentState::Done,
                "Stopped: too many steps".to_string(),
            ),
            (_, other) => (
                self.look.yellow("\u{b7}"),
                format!("stopped: {other}"),
                AgentState::Done,
                format!("Stopped: {other}"),
            ),
        };
        let how = if good {
            chat::How::Fine
        } else if state == AgentState::Error {
            chat::How::Failed
        } else {
            chat::How::Stopped
        };
        // The person's Stop ended this turn: the commands that it started are ended a moment from now, for a card that says so (`command_end.rs`). A
        // Stop that no end follows says the note that was kept for it now.
        self.command_end_stopped(&reason, out);
        // What the agent's own log said of its provider is no account of ours to rotate: the sentence is the agent's, and the card says it.
        let mut account_moved = false;
        if state == AgentState::Error
            && !result.as_ref().is_err_and(|failure| self.expired_login(failure))
            && crate::accounts::is_rate_limit_error(&said) && crate::vendors::own_log::words_of(&said).is_none() {
            account_moved = self.note_rate_limit(&said, out);
        }
        // Where an MCP server is signed in to, when the turn was the person's asking for it (`mcp_sign_in.rs`).
        self.say_mcp_sign_in(out);
        // The plan that was held back while the agent worked is its last, and the turn's row of the plan is what it was left as (`plan_hold`).
        if let Some(steps) = self.plan_hold.ends() {
            self.window(out, chat::Event::Plan { steps });
        }
        // The helpers that an agent keeps at work apart from its turns and says no end of are closed by the turns (`held_helpers.rs`), before the Thread is told that the turn is over.
        // A Stop of an agent that leaves its helpers at work closes none of them, and keeps them as a turn that went well does (`stop_leaves_helpers`).
        if how == chat::How::Stopped && self.stop_leaves_helpers() {
            self.keep_helpers_through_a_stop();
        } else {
            self.close_held_helpers(how == chat::How::Fine, out);
        }
        self.window(out, chat::Event::Done { how, words: words.clone(), secs: took.as_secs() });
        // The row under the turn comes when the files are kept, and what comes next waits for it (`keep_end`).
        self.keep_end(out);
        self.begin(out, Block::Footer, true);
        let footer = format!("{mark} {}", self.look.dim(&format!("{words} \u{b7} {}", crate::elapsed::took(took))));
        self.put(out, &format!("{footer}\n"));
        // A turn that failed with the refusal of a closed folder that the start let by is told what to do about it, after the agent's own words (`folder.rs`).
        if state == AgentState::Error {
            self.say_closed_after(&[said.as_str()], out);
        }
        // A turn that ends while background tasks of the agent still run is done for now: they will wake it, and the Manager is told so with the Done.
        let background = (state == AgentState::Done).then(|| self.background_tasks()).filter(|count| *count > 0);
        self.tell(Told { state: Some(state), message: Some(said), background, ..Told::default() }, out);
        self.doing = None;
        self.cancelling = None;
        self.stop_left_command = false;
        self.stop_cancelled_ask = false;
        self.hurry = Hurry::default();
        self.agent_turn_id = None;
        if self.opts.once {
            self.leave(if good { 0 } else { 1 }, out);
            return;
        }
        self.flush_held_wakes(out);
        // A limit that the rotation mended is the one failure whose follow-ups are meant to go on: they begin the agent again on the account
        // that was chosen (`account_restart`).
        if state == AgentState::Error && self.chat.on && result.as_ref().is_err_and(|failure| self.expired_login(failure)) {
            self.drop_queue_to_composer(out);
        } else if state == AgentState::Error && !account_moved {
            self.hold_queue_after_failure(out);
        }
        self.next(out);
        // A plan that the agent saved as a file in this turn is asked about once the turn is over and nothing else begins (`plan_file`).
        self.plan_file_card(good, out);
    }

    /// A turn that failed leaves the messages said behind it waiting (b854). They used to go one after the other into the session that had just
    /// failed, and to fail there too, a card and the words of each spent. They wait now as a queue that came back from the disk waits
    /// (`restore_queue`), and the Thread says so once. The ways out are the ones a queue has: Send now (`send_now` sets it going), Take it back, and a
    /// new message, which sets the whole queue going again in the order it was said (`said`). Only a Thread has anyone to tell, and not where omp keeps
    /// the follow-ups in a queue of its own; the messages that Cursio itself wakes the agent with are not the person's and go on as they did.
    fn hold_queue_after_failure(&mut self, out: &mut Vec<Out>) {
        let waiting = self.queue.iter().filter(|queued| !queued.wake).count();
        if waiting == 0 || self.queue_paused || !self.chat.on || !self.opts.interactive || self.opts.omp_rpc {
            return;
        }
        self.queue_paused = true;
        let text = if waiting == 1 {
            "1 message is waiting. Send it now or take it back.".to_string()
        } else {
            format!("{waiting} messages are waiting. Send them now or take them back.")
        };
        self.window(out, chat::Event::Note { text, bad: false });
    }

    /// When a turn fails with a rate-limit or quota-exhaustion error, records the exhaustion against the
    /// active account profile, rotates the active profile when `auto_rotate` is enabled, and emits an
    /// actionable note naming the exhausted profile and the next ready profile.
    fn note_rate_limit(&mut self, error_text: &str, out: &mut Vec<Out>) -> bool {
        // The profiles that the engine looks at when a turn begins are the ones that a rotation switches: one folder, which a test names.
        let base = self.accounts_base();
        self.note_rate_limit_in(&base, error_text, out)
    }

    /// Notes the limit and rotates the account where that is asked. True when the account in use was switched to another.
    pub(super) fn note_rate_limit_in(&mut self, base: &Path, error_text: &str, out: &mut Vec<Out>) -> bool {
        if !self.accepts_usage() {
            return false;
        }
        let now = crate::limits::now();
        let product = crate::accounts::product_for_command(&self.opts.command, &self.who);
        // The limit is the account's that the agent was begun on: the account in use, or the one the project has, may be another by now (`accounts::on_rate_limit_of_in`, `accounts::note_limit_of_project_in`).
        let ran_on = product.zip(self.account_folder()).and_then(|(product, folder)| crate::accounts::profile_of_folder_in(base, product, &folder));
        // A watched login that no longer resolves must not charge the newly selected account.
        if ran_on.is_none() && self.account.as_ref().is_some_and(|watch| watch.verified_selection() != Some(None)) {
            return false;
        }
        // A project that works on an account of its own: the limit is that account's and nothing is rotated. The account in use did not run into it, and the project stays on the account it was given.
        let of_project = product.and_then(|product| crate::accounts::note_limit_of_project_in(base, product, self.watched_folder(), ran_on.as_deref(), error_text, now));
        // A limit of one model is told by the model's name; the account is not written off for it (`accounts::model_limit_of`).
        let model = crate::accounts::model_limit_of(error_text);
        let limit = model.as_deref().map_or_else(|| "Rate limit".to_string(), |model| format!("{model} limit"));
        if let Some((account, not_saved)) = of_project {
            let note = match not_saved {
                Some(why) => format!("{limit} reached on profile {account}; {}", crate::accounts::could_not_save(&why)),
                None => format!("{limit} reached on profile {account}; this project works on it and stays on it"),
            };
            let shown = self.look.yellow(&format!("  {note}"));
            self.note(out, &shown);
            return false;
        }
        // The account in use may be another by now, moved by the limit that another Thread on the same account met first.
        let outcome = product.and_then(|product| crate::accounts::on_rate_limit_of_in(base, product, ran_on.as_deref(), error_text, now));
        let rotated = outcome.as_ref().is_some_and(|outcome| outcome.auto_rotated);
        let note = outcome
            .map(|outcome| match &model {
                Some(model) => outcome.note_of_model(model),
                None => outcome.note(),
            })
            .unwrap_or_else(|| format!("{limit} reached on profile default; next ready profile: none (add one with `cursio account add`)"));
        // The window shows the rate limit in `turn_error_line` (no second copy of the error as a Note row).
        let shown = self.look.yellow(&format!("  {note}"));
        self.note(out, &shown);
        rotated
    }

    /// Ctrl-C: stop what is being done. A second time, leave.
    pub(super) fn cancel(&mut self, out: &mut Vec<Out>) {
        self.cancel_turn(true, out);
    }

    /// Stops the active turn. When `drop_waiting` is true (a normal Stop), drops all queued follow-ups;
    /// when false ("Send now", see `send_now`), preserves the queue so `next()` immediately begins the front item.
    pub(super) fn cancel_turn(&mut self, drop_waiting: bool, out: &mut Vec<Out>) {
        // The way to sign in that is asked is no work of the agent's to stop: it is given up.
        if self.asks.front().is_some_and(|pending| matches!(pending.what, What::SignIn { .. })) {
            return self.settle(Picked::Dismissed, out);
        }
        // The agent is being begun again for the account in use, and the turn that waits for it is the first of what waits: a Stop gives it up
        // with the rest, and the agent comes up on the new account with nothing to do.
        if drop_waiting && self.held.take().is_some() {
            let dropped = self.drop_queue_to_composer(out);
            self.dropped_note(dropped, out);
            return;
        }
        let Phase::Turn(_) = self.phase else {
            // A message that waits for room is given up with the rest of what waits: a Stop is to stop, and the Thread goes on with nothing to do.
            if drop_waiting && self.waits_for_room() {
                self.room_over(out);
                let dropped = self.drop_queue_to_composer(out);
                self.dropped_note(dropped, out);
                return;
            }
            // No turn to stop: what the Thread says is at work may be a compaction that the agent does by itself, which a Stop asks it to give up
            // (`compaction.rs`), or the goal of the agent, which a Stop pauses (`goal.rs`).
            if drop_waiting && self.phase == Phase::Idle && !self.stop_compaction(out) {
                self.stop_goal(out);
            }
            // The helpers that the Thread shows at work, which nothing says the end of, are given up with it (`held_helpers.rs`).
            if drop_waiting && self.phase == Phase::Idle && !self.stop_leaves_helpers() && self.close_held_helpers(false, out) {
                self.retell_background(out);
            }
            return;
        };
        // A turn that waits to be sent again has nothing at the agent to stop: the wait ends, with the card that it would have ended with.
        if self.again.waiting.is_some() {
            return self.stop_waiting(drop_waiting, out);
        }
        if self.cancelling.is_some() {
            if drop_waiting {
                // A turn that is being stopped for a message sent now is not yet one that the person stopped: this Stop is their first,
                // and drops what waits (that message too). The next one leaves, as it does.
                if self.hurry.cutting() {
                    let dropped = self.drop_queue_to_composer(out);
                    self.hurry = Hurry::default();
                    self.dropped_note(dropped, out);
                } else {
                    // The agent never answered the first Stop and is let go of: nothing is at work after that, and the rail is told so as it is for a turn that was cancelled.
                    self.tell(Told { state: Some(AgentState::Done), message: Some("Cancelled".to_string()), ..Told::default() }, out);
                    self.leave(130, out);
                }
            }
            return;
        }
        self.cancelling = Some(self.now);
        // What waited for its turn is not wanted after a Stop: the turn that ends is not followed by the next at once.
        let dropped = if drop_waiting { self.withdraw_held_steers(out) + self.drop_queue_to_composer(out) } else { 0 };
        // The agent is told to stop BEFORE what it asked is answered (b1794, as the protocol has it: the cancel, then the `cancelled` outcome of each request that
        // waits): an agent that is answered first reads a `cancelled` outcome as a refusal and may end its turn as one that went well, and a Stop was then told as
        // `fine`.
        if let Some(session) = &self.session {
            out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
        }
        // What was asked of the user is answered: with nothing.
        if let Some(pending) = self.asks.front() {
            let erase = pending.choice.erase();
            self.put(out, &erase);
            self.page.fresh = true;
        }
        self.stop_cancelled_ask = !self.asks.is_empty();
        for pending in std::mem::take(&mut self.asks) {
            out.push(Out::Agent(reply(&pending.id, pending.given_up())));
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
        // The questions that the agent does not wait for are of the turn that was stopped, and are answered the same way (`later_released`).
        self.later_released(out);
        // What the agent asked while the files of the turn were being kept was never put to the user, and is answered the same way, after the cancel.
        self.keep_answers_held(out);
        // What the tool that asks the person kept for a call that has not come back goes with the turn that was stopped, and said nothing of it.
        self.drop_kept_answers(false, out);
        // What the card says of the commands that this Stop leaves running, if it says anything: asked before the calls are ended, for the note
        // under the Stop (below).
        let command_note = self.vendor().and_then(|vendor| {
            let turn = crate::vendors::StoppedTurn { command_ran: self.transcript.command_runs(), command_results: self.transcript.command_results() };
            vendor.acp_quirks.stop_leaves_commands_note(&turn)
        });
        // Asked before the calls are ended, as the note is: a card whose agent leaves a running command running has the line that ends this turn say so. A job that
        // the agent ran in the background is left too, though no call of it is open any more (`stop_left_jobs`: the card reads the calls of the turn, and the ids of
        // the jobs that the turns before began).
        self.stop_left_command = self.vendor().is_some_and(|vendor| {
            vendor.acp_quirks.stop_leaves_commands()
                && (self.transcript.command_runs() || vendor.acp_quirks.stop_left_jobs(&self.transcript.stopped_calls(), &self.transcript.jobs))
        });
        // The calls that began the helpers that this agent's Stop leaves at work stay at work with them (`stop_leaves_helpers`).
        let kept_calls = self.calls_kept_through_a_stop();
        for draw in self.transcript.cancel_all_but(&kept_calls) {
            self.window_draws(&draw, true, out);
        }
        self.window_works(out, Some(chat::CANCELLING.to_string()));
        let shown = self.look.dim("\u{25a0} cancelling\u{2026}");
        self.line(out, Block::Tool, &shown);
        // A card that ends the commands of a stopped turn says what became of them when the end has looked, and not before (`command_end.rs`).
        let command_note = self.command_end_holds(drop_waiting, command_note);
        self.command_goes_on_note(command_note, out);
        // The helpers that this agent's Stop leaves at work are said to go on, under the Stop (`stop_leaves_helpers`).
        self.helpers_go_on_note(out);
        self.dropped_note(dropped, out);
    }

    /// A note under a Stop about the command that the turn had running: an agent whose card says that its Stop leaves a running command running
    /// (`stop_leaves_commands_note`: Codex, and Claude Code for a command that Send now moved to the background) is said to have left it, once, and one
    /// whose commands were ended says that (`chat::COMMAND_ENDED`, `command_end.rs`). The Thread keeps the note (the agent is up: `ChatLog` drops
    /// only what was said while it started), and the screen says it as it says what else a Stop did.
    pub(super) fn command_goes_on_note(&mut self, note: Option<&'static str>, out: &mut Vec<Out>) {
        let Some(words) = note else {
            return;
        };
        self.window(out, chat::Event::Note { text: words.to_string(), bad: false });
        let shown = self.look.dim(&format!("  {words}"));
        self.line(out, Block::Tool, &shown);
    }

    /// Drops the waiting queue on Stop and tells the window the texts that waited, and the files that went along with each, so it can return
    /// them to the composer.
    pub(super) fn drop_queue_to_composer(&mut self, out: &mut Vec<Out>) -> usize {
        let (texts, files): (Vec<String>, Vec<Vec<String>>) = self
            .queue
            .iter()
            .filter(|queued| !queued.wake)
            .map(|queued| (queued.text.clone(), queued.files.clone()))
            .unzip();
        // No file in any of them: nothing is said of files, which is what was told before there were any.
        let files = if files.iter().all(Vec::is_empty) { Vec::new() } else { files };
        let dropped = self.drop_queue(out);
        if !texts.is_empty() {
            self.window(out, chat::Event::QueueDropped { texts, files, part: None });
        }
        dropped
    }

    /// What a Stop does with the messages that Send now moved into the turn of omp and that omp has not taken in: they are taken out of its steering queue, before
    /// the turn is aborted, and go back to the field as what waited does. omp's `abort` leaves a steer where it is, and a steer that is left may begin a run of its own
    /// when the stopped one has settled: the words that a Stop was to stop would be sent after it. What omp no longer lists was taken in, and is part of the turn that was
    /// stopped. Every other agent answers its steer, and one that a Stop overtakes is given back when it does (`give_back_steer`). How many were given back.
    fn withdraw_held_steers(&mut self, out: &mut Vec<Out>) -> usize {
        if !self.opts.omp_rpc || self.steered.is_empty() {
            return 0;
        }
        let mut held = std::mem::take(&mut self.omp_steering);
        let mut back = Vec::new();
        for text in std::mem::take(&mut self.steered) {
            match held.iter().position(|line| line.as_str() == text.trim()) {
                Some(at) => {
                    held.remove(at);
                    back.push(text);
                }
                None => self.steered.push(text),
            }
        }
        self.omp_steering = held;
        for text in &back {
            out.push(Out::Agent(notice("omp/remove_queued_message", json!({"message": text}))));
        }
        let count = back.len();
        if count > 0 {
            self.window(out, chat::Event::QueueDropped { part: None, texts: back, files: Vec::new() });
        }
        count
    }

    /// What the screen says of the messages that waited and were dropped by a Stop.
    pub(super) fn dropped_note(&mut self, dropped: usize, out: &mut Vec<Out>) {
        if dropped > 0 {
            let words = if dropped == 1 { "1 message that waited was dropped".to_string() } else { format!("{dropped} messages that waited were dropped") };
            let shown = self.look.dim(&format!("  {words}"));
            self.note(out, &shown);
        }
    }

    /// "Send now": the message that waits at `at` (or the first with these `text` words, if the queue has moved) goes before the others
    /// that wait, and the turn that goes on is asked to stop for it. The others stay queued, in their order. A turn that is at work is
    /// asked to stop once, by the first press; a message pressed after it goes behind the ones that were pressed before it, and the
    /// same message pressed twice is one press. When the turn ends (stopped, or by itself, whichever comes first) the front of the queue
    /// is what goes next, which is how this is no queue of its own.
    pub(super) fn send_now(&mut self, at: usize, text: &str, out: &mut Vec<Out>) {
        self.send_now_by(at, text, true, out);
    }

    /// "Send now" that stops the turn (`Input::SendNowStopping`, the choice `interrupt` of `queue_send_now`): all that `send_now` does, but an agent that could take the message
    /// into the turn (`steer_in_agent`) is not asked to. The turn is asked to stop and the message goes first, as a turn of its own, as it does for an agent that cannot be steered.
    pub(super) fn send_now_stopping(&mut self, at: usize, text: &str, out: &mut Vec<Out>) {
        self.send_now_by(at, text, false, out);
    }

    /// `send_now` and `send_now_stopping`: the one rule, with `steer` saying whether an agent that takes a message into a turn is given it so.
    fn send_now_by(&mut self, at: usize, text: &str, steer: bool, out: &mut Vec<Out>) {
        let Some(place) = self.queued_at(at, text) else { return };
        // The person pressed it: a queue that was brought back from the disk and waits for them goes on, and so does what waits for their word on the access (`scope.rs`).
        self.queue_paused = false;
        self.scope_accepted();
        if steer && matches!(self.phase, Phase::Turn(_)) && !self.scope_waits() && self.again.waiting.is_none() && self.steer_in_agent(place, out) {
            return;
        }
        let Pressed::Moved { to, stop } = self.hurry.press(place, self.queue.len(), self.now) else {
            // The same press twice is one press at work. At rest it may be the second of a message whose first went nowhere (it came before the window said what omp holds, or while a change of the access
            // waited for the agent) and whose hold has just been let go of by this one: nothing else would begin it, so it is begun, if nothing holds it still.
            if self.phase == Phase::Idle {
                self.next(out);
            }
            return;
        };
        self.lift(place, to, out);
        self.save_queue();
        // The message goes when the turn has ended or at once, whatever the agent does with its context: a compaction that began inside the turn
        // (b481) is waited for after the turn, and the message of a person who pressed Send now is not held for it.
        self.compaction_given_up();
        // A message that waits for room goes whatever the limit says: the person pressed it (`room.rs`).
        self.room_beyond();
        match self.phase {
            Phase::Turn(_) if stop && self.cancelling.is_some() => {
                // It was asked to stop and has not: it is asked again.
                if let Some(session) = &self.session {
                    out.push(Out::Agent(notice("session/cancel", json!({"sessionId": session}))));
                }
                self.cancelling = Some(self.now);
            }
            Phase::Turn(_) if stop => self.cancel_turn(false, out),
            // Nothing is at work: it is what comes next, and is begun, also when the agent compacts by itself: it is the person's word.
            Phase::Idle => self.next(out),
            // The agent is starting, or the person is signing in: it waits where it is, first in line.
            _ => {}
        }
    }

    /// The one place where an agent's own way to take a message while it is at work plugs in: omp's steer (`omp --mode rpc` takes the
    /// message into the turn that is at work: `promote_queued_message`), Codex's `turn/steer` request, and the steering request of an
    /// agent that said in `initialize` that it has one (Claude Code's `_session/steering`: `fix137`). It returns true when the
    /// agent was given the message that way: the turn then goes on, and the message leaves the queue and is told to the window as begun.
    /// False, which it is for every other agent, is the way that every ACP agent has: the turn is cancelled (`session/cancel`)
    /// and the message goes first when it ends.
    fn steer_in_agent(&mut self, place: usize, out: &mut Vec<Out>) -> bool {
        let Phase::Turn(turn_id) = self.phase else { return false };
        // A message for the next account must start a new turn, never interrupt
        // the previous account with its words or files.
        if self.account_moved().is_some() || self.queue.get(place).is_some_and(|saying| saying.for_replacement) {
            return false;
        }
        let Some(vendor) = self.vendor().filter(|_| place < self.queue.len()) else {
            return false;
        };
        let Some(saying) = self.queue.get(place).cloned() else { return false };
        let expected_turn = self.agent_turn_id.clone().unwrap_or_else(|| turn_id.to_string());
        let session = self.session.clone().unwrap_or_default();
        // omp's own queue holds the words of a message and nothing else (`omp/follow_up`), and what it moves into the turn are those words: a
        // message that has files goes the way that every agent has, as Codex's does below (b478, b441 looked at the other two agents only).
        let notice_msg = if saying.owned && saying.files.is_empty() { vendor.acp_quirks.promote_queued_notice(self.opts.omp_rpc, &saying.text) } else { None };
        // Codex's request carries the words of a message and nothing else: a message that has files goes the way that every agent has (the turn is
        // stopped, and the message goes as a prompt, with its files), and never as a steer that drops them while the Thread shows it as sent with them.
        let request_msg = if self.opts.omp_rpc || !saying.files.is_empty() || self.refuses_steer() {
            None
        } else {
            vendor.acp_quirks.steer_turn_request(&session, &expected_turn, &saying.text)
        };
        // An agent that said it takes a message into the turn that runs is given it so, as the blocks that a prompt of it would carry. One that
        // did not say so keeps the stop-and-send way whatever its card says. So does one whose steer sits behind a shell command that runs: it reads the message at its next step, which
        // for OpenCode 2 is after the command (its own recording of 2.4.4: `injected` at 5 s, the message acted on after the command of 12 s; a real 2.4.5 with a command of 91 s did not
        // say the word it was asked for in a minute), and a person who pressed Send now meant now. Claude Code's adapter moves the command to the background, so it is steered.
        let steer_sits_behind_command = self.transcript.command_runs() && !vendor.acp_quirks.steer_moves_command_to_background();
        let into_turn_msg = if notice_msg.is_none() && request_msg.is_none() && self.steering && !self.opts.omp_rpc && !steer_sits_behind_command && !self.refuses_steer() {
            vendor.acp_quirks.steer_into_turn_request(&session, &self.prompt_of(&saying))
        } else {
            None
        };
        // An agent that said it takes a second prompt into the turn that runs (`prompt_in_turn`: Droid, Devin) is sent the message at once as the `session/prompt` that it is. Nothing is stopped and no command is
        // moved to the background, whatever runs: the agent reads the message at its next step, which is after a command that runs, and answers it at the end of the turn together with the first prompt.
        let prompt_msg = if notice_msg.is_none() && request_msg.is_none() && into_turn_msg.is_none() && self.prompt_in_turn && !self.opts.omp_rpc {
            Some(("session/prompt", json!({"sessionId": session, "prompt": self.prompt_of(&saying)})))
        } else {
            None
        };
        if notice_msg.is_none() && request_msg.is_none() && into_turn_msg.is_none() && prompt_msg.is_none() {
            return false;
        }
        let (request_msg, way) = match (request_msg, into_turn_msg) {
            (Some(request), _) => (Some(request), SteerWay::Turn),
            (None, Some(request)) => (Some(request), SteerWay::Session),
            (None, None) => (prompt_msg, SteerWay::Prompt),
        };
        // It goes first, as the window has the queue, and then it leaves it, as the agent has it.
        self.lift(place, 0, out);
        let Some(saying) = self.queue.pop_front() else { return false };
        self.save_queue();
        if let Some((method, params)) = notice_msg {
            self.steered.push(saying.text.clone());
            out.push(Out::Agent(notice(method, params)));
        } else if let Some((method, params)) = request_msg {
            let id = self.next_id();
            self.steered.push(saying.text.clone());
            let attached = if saying.files.is_empty() {
                String::new()
            } else {
                self.look.dim(&format!("  [{}]", file_names(&saying.files)))
            };
            let shown = format!("{}{}{attached}", self.look.bold("\u{203a} "), saying.text.replace('\n', " "));
            self.line(out, Block::Prompt, &shown);
            self.pending_steers.push(PendingSteer { id, saying: saying.clone(), asked_at: self.now, way });
            out.push(Out::Agent(request(id, method, params)));
            // What the agent says from here on answers the message, as it does where the agent says that it took one (`steer_taken`): the answer of a prompt that went into the turn has no word to say so.
            if way == SteerWay::Prompt {
                self.transcript.stepped();
            }
        }
        self.window(out, chat::Event::Started);
        self.window_works(out, self.doing.clone());
        true
    }

    /// Whether this agent takes a message into the turn that is at work by the request that it said it has (Claude Code's `_session/steering`):
    /// it said so in `initialize` and its card has the request; or by a second prompt that it said it takes while its turn runs (Droid, Devin).
    /// Codex and omp are steered in other ways and are not asked here.
    pub(super) fn takes_in_turn(&self) -> bool {
        !self.opts.omp_rpc
            && (self.prompt_in_turn
                || self.steering
                    && self.vendor().is_some_and(|vendor| vendor.acp_quirks.steer_into_turn_request("s", &serde_json::json!([{"type": "text", "text": "."}])).is_some()))
    }

    /// Tells a window whether this agent takes a message into the turn that is at work (`Event::TakesInTurn`), when that is not what it was last
    /// told. A window takes it as no until it hears, so an agent that does not say it is told nothing, and a program that is begun again
    /// takes back what the one before it said.
    pub(super) fn tell_takes_in_turn(&mut self, out: &mut Vec<Out>) {
        let can = self.takes_in_turn();
        let told = matches!(self.chat.takes_in_turn, Some(chat::Event::TakesInTurn { can: true }));
        if can != told {
            self.window(out, chat::Event::TakesInTurn { can });
        }
    }

    /// The message of a steer that the agent did not take goes back to the front of the queue, and its row returns to the queued strip: the turn
    /// that is at work is followed by it. A turn that the person stopped is followed by nothing that they had said into it: a Stop is to stop, and
    /// not to go on to the next message at once, so the message goes back to the field, as what waited in the queue did when the Stop was pressed.
    /// (A stop that a Send now made is not the person's: the message that pressed it is what goes next.)
    fn give_back_steer(&mut self, steer: PendingSteer, out: &mut Vec<Out>) {
        let stopped = self.stopped_by_person();
        self.return_steer(steer, stopped, out);
        if stopped {
            self.dropped_note(1, out);
        }
    }

    /// The relay may already have handed a Codex follow-up to the running turn. Neither the turn ending nor a lost
    /// acknowledgment is a refusal. Give the message back to the person without ever saving it for automatic replay.
    pub(super) fn unanswered_steer(&mut self, steer: PendingSteer, why: &str, out: &mut Vec<Out>) {
        if steer.way != SteerWay::Turn {
            self.fail_pending_steer(steer, why, out);
            return;
        }
        self.return_steer(steer, true, out);
        let words = format!("{}. {}", tr!("Message may not have arrived"), tr!("Look in its Thread before sending this again"));
        let shown = self.look.red(&format!("  {words}"));
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words, bad: true });
    }

    fn return_steer(&mut self, steer: PendingSteer, to_field: bool, out: &mut Vec<Out>) {
        if let Some(pos) = self.steered.iter().position(|t| *t == steer.saying.text) {
            self.steered.remove(pos);
        }
        let back = steer.saying;
        if !to_field {
            self.queue.push_front(back.clone());
            self.save_queue();
        }
        // Move the existing row back before taking it off the strip. A second queued message may have identical words.
        self.window(out, chat::Event::SteerGivenBack { text: back.text.clone(), files: back.files.clone() });
        if to_field {
            self.window(out, chat::Event::Unqueued { at: 0 });
            let files = if back.files.is_empty() { Vec::new() } else { vec![back.files] };
            self.window(out, chat::Event::QueueDropped { part: None, texts: vec![back.text], files });
        }
    }

    /// Whether the turn is ending because of a Stop that the person pressed, and not the one that a Send now made to put its message first.
    fn stopped_by_person(&self) -> bool {
        self.cancelling.is_some() && !self.hurry.cutting()
    }

    /// The agent's answer to a steer that it did not refuse. Codex's `turn/steer` names the turn. Claude Code's `_session/steering` says what
    /// became of the message: `injected` (it is in the turn that goes on: nothing to do), `promptRequired` (no turn was at work after all, the
    /// agent kept nothing: the message is first in line and begins the next turn, which is no fault and no note) and `startedNewTurn` (the agent
    /// began a turn of its own with it, which an agent that read the opt-in never says: the message is the agent's now, and is not sent again).
    pub(super) fn steer_answered(&mut self, steer: PendingSteer, result: &Value, out: &mut Vec<Out>) {
        match steer.way {
            SteerWay::Turn => {
                if let Some(turn_id) = text(result, "turnId").map(str::trim).filter(|s| !s.is_empty()) {
                    self.agent_turn_id = Some(turn_id.to_string());
                }
                self.steer_taken(out);
            }
            SteerWay::Session => match text(result, "outcome") {
                Some("promptRequired") => self.give_back_steer(steer, out),
                Some("startedNewTurn") => {
                    let who = if self.who.trim().is_empty() { "The agent" } else { self.who.trim() };
                    let words = format!("{who} began your message as a new turn of its own.");
                    let shown = self.look.dim(&format!("  {words}"));
                    self.note(out, &shown);
                    self.window(out, chat::Event::Note { text: words, bad: false });
                }
                // `injected`: the message is in the turn that goes on.
                _ => self.steer_taken(out),
            },
            // The answer of a prompt that went into the turn: it comes with the answer that ends the turn, which is told once, by the first prompt's own answer. This one is no end of a turn, and the message is
            // the agent's (`SteerWay::Prompt`).
            SteerWay::Prompt => {}
        }
    }

    /// The agent took the message into the turn that goes on. If that was a compaction, what it says now answers the message; and for any turn, what
    /// was said before the message is not the answer to it: an agent that names no message (`messageId`) has no other mark between the two halves of
    /// a reply that the message cut, and what is told at the end of the turn ran the two together.
    fn steer_taken(&mut self, out: &mut Vec<Out>) {
        self.shut_compaction(out);
        self.transcript.stepped();
    }

    /// A steer the agent refused, or an unanswered request for which another try is safe, goes back to
    /// the front of the queue and its row returns to the queued strip with a note saying why.
    pub(super) fn fail_pending_steer(&mut self, steer: PendingSteer, why: &str, out: &mut Vec<Out>) {
        let stopped = self.stopped_by_person();
        self.give_back_steer(steer, out);
        // After a Stop the message is in the field with what waited, and the Stop said so: it is not back in the queue, and nothing is owed to the person about why.
        if stopped {
            return;
        }
        let who = if self.who.trim().is_empty() { "The agent" } else { self.who.trim() };
        // What became of the message first, and in the words of a person (`steer` is the protocol's, not a thing that a person does); what the agent said of why is
        // the second line, which the Thread keeps behind `Details` (build240's sweep: it was a raw reason in brackets in the middle of the first line).
        let why = why.trim();
        let reason = if why.is_empty() { ".".to_string() } else { format!(": {why}") };
        let words = format!("{}\n{who} did not take it while it works{reason}", chat::STEER_BACK);
        let shown = self.look.red(&format!("  {}", words.replace('\n', " ")));
        self.note(out, &shown);
        self.window(out, chat::Event::Note { text: words, bad: true });
    }

    /// Handles a wake event from a child subagent pane (`Waiting` / `Done` / `Error`), surfacing any
    /// child ask on the parent's `asked` entry and emitting a structured note to the parent conversation.
    pub(super) fn on_subagent_wake(&mut self, wake: crate::wire::SubagentWake, out: &mut Vec<Out>) {
        if wake.waited {
            self.drop_wake_for_child(wake.child_pane);
            if wake.child_name.is_none()
                && wake.message.is_none()
                && wake.ask.is_none()
                && wake.report.is_none()
            {
                return;
            }
        }
        match wake.state {
            AgentState::Working => {
                self.ended_children.remove(&wake.child_pane);
                // A helper that has shown nothing for a quarter of an hour (`server_quiet`): the one Working wake that carries a report. Its
                // Thread keeps the sentence as a note and the model is told, as for a helper that asks or finishes.
                if let (Some(report), Some(note), false) = (wake.report.clone(), wake.message.as_deref(), wake.waited) {
                    let note = cut(note.trim(), 300);
                    self.window(out, chat::Event::Note { text: note.clone(), bad: false });
                    let shown = self.look.yellow(&format!("  {note}"));
                    self.note(out, &shown);
                    self.deliver_wake_report(report, out);
                }
                return;
            }
            AgentState::Waiting => {
                self.ended_children.remove(&wake.child_pane);
            }
            AgentState::Done | AgentState::Error => {
                if let Some(prev_msg) = self.ended_children.get(&wake.child_pane).cloned() {
                    if crate::server::better_end_message(prev_msg.as_deref(), wake.message.as_deref()) {
                        self.ended_children.insert(wake.child_pane, wake.message.clone());
                        crate::asked::record_subagent_wake(&wake);
                        if !wake.waited {
                            let report = crate::server::format_wake_fallback(&wake);
                            self.upgrade_wake_for_child(wake.child_pane, report);
                        }
                    }
                    return;
                }
                self.ended_children.insert(wake.child_pane, wake.message.clone());
            }
        }
        crate::asked::record_subagent_wake(&wake);
        let who = wake.child_name.as_deref().unwrap_or("subagent");
        let Some(note) = crate::manager::wake_note(who, wake.state, crate::manager::wake_said(&wake)) else {
            return;
        };
        let bad = wake.state == AgentState::Error;
        let note = cut(note.trim(), 300);
        // The Thread draws the helper's end as a row it can press (`chat::Item::Report`): the name opens the helper's pane and a chevron folds out
        // what it said, whole (secrets taken out, at most `REPORT_MAX_CHARS` letters). The one line above is still what the pane's own screen
        // prints and what the person is told while the turn waits.
        let said = crate::manager::wake_said(&wake).map(crate::server::clean_report_excerpt).unwrap_or_default();
        self.window(out, chat::Event::Report { pane: wake.child_pane, name: who.to_string(), state: wake.state, said });
        let shown = if bad {
            self.look.red(&format!("  {note}"))
        } else if wake.state == AgentState::Waiting {
            self.look.yellow(&format!("  {note}"))
        } else {
            self.look.dim(&format!("  {note}"))
        };
        self.note(out, &shown);
        // A helper that is done for now says so under its row: its turn ended, and background tasks of its own still run and will wake it.
        if wake.state == AgentState::Done && wake.background > 0 {
            let words = crate::manager::background_note(who, wake.background);
            self.window(out, chat::Event::Note { text: words.clone(), bad: false });
            let shown = self.look.dim(&format!("  {words}"));
            self.note(out, &shown);
        }
        let report = crate::server::format_wake_fallback(&wake);
        if wake.state == AgentState::Waiting && self.phase == Phase::Idle {
            self.tell(
                Told {
                    state: Some(AgentState::Waiting),
                    message: Some(note),
                    ..Told::default()
                },
                out,
            );
        }
        if !wake.waited {
            self.deliver_wake_report(report, out);
        }
    }

    /// How many background tasks of the agent still run: the ones that it began apart from a call (`detached`) and that have not ended. When they end
    /// they wake the agent by themselves, so a turn that ends with some left is done for now and not finished (`hooks::Told::background`). The roster is
    /// the engine's own account of them (`async_task_spawned` and the updates after it), and what `at_work` says of the agent does not look at it.
    pub(super) fn background_tasks(&self) -> u32 {
        let live = self.chat.roster.agents().iter().filter(|agent| agent.detached && !agent.wakes_nobody && !agent.status.is_over()).count();
        // omp keeps no row for what keeps its session awake: it says that something could wake it (`omp_settle`), and that is one thing at least.
        u32::try_from(live).unwrap_or(u32::MAX).max(u32::from(self.omp_unsettled))
    }

    /// omp says whether anything could still wake its session (`omp_rpc.rs`: `sessionSettled` on the frame that ends a prompt, then the frame `session_settled` when it goes quiet).
    /// False is a background job or a queued message that will wake it, so the end of the turn that comes is done for now (`background_tasks`); true after false is the end of what
    /// was left, and the Done that said it was waiting is told again as the Done it is (b4798). A Thread that has begun a turn since, or whose turn failed, is not told a Done.
    pub(super) fn omp_settle(&mut self, settled: bool, out: &mut Vec<Out>) {
        if !settled {
            self.omp_unsettled = true;
            return;
        }
        if !std::mem::take(&mut self.omp_unsettled) || self.phase != Phase::Idle {
            return;
        }
        let Some(told) = self.told.clone().filter(|told| told.state == Some(AgentState::Done) && told.background.is_some()) else {
            return;
        };
        self.tell(Told { background: None, ..told }, out);
    }

    fn upgrade_wake_for_child(&mut self, child_pane: u32, report: String) {
        let prefix = format!("[cursio] pane {child_pane} ");
        if let Some(held) = self.held_wakes.iter_mut().rev().find(|r| r.starts_with(&prefix)) {
            *held = report;
            return;
        }
        if let Some(item) = self.queue.iter_mut().rev().find(|item| item.wake && item.text.starts_with(&prefix)) {
            item.text = report;
            self.save_queue();
        }
    }

    fn drop_wake_for_child(&mut self, child_pane: u32) {
        let prefix = format!("[cursio] pane {child_pane} ");
        self.held_wakes.retain(|r| !r.starts_with(&prefix));
        let before = self.queue.len();
        self.queue.retain(|item| !(item.wake && item.text.starts_with(&prefix)));
        if self.queue.len() != before {
            self.save_queue();
        }
    }

    pub(super) fn deliver_wake_report(&mut self, report: String, out: &mut Vec<Out>) {
        if !self.asks.is_empty() {
            // The box holds as many as a Terminal Manager's does, the newest of them; the ones let go are counted and said (`flush_held_wakes`),
            // where they used to leave without a word, so that the model never knew a helper had finished.
            if self.held_wakes.len() >= crate::server::INBOX_CAPACITY {
                self.held_wakes.pop_front();
                self.held_wakes_dropped += 1;
            }
            self.held_wakes.push_back(report);
            return;
        }
        if self.phase == Phase::Idle && self.queue.is_empty() && !self.queue_paused && !self.waits_for_compaction() && !self.keep_waits() && !self.scope_waits() {
            self.begin_turn(Saying::wake(report), false, false, out);
        } else {
            // Queue behind the current turn without steering (`omp/follow_up` or `session/cancel`) and without
            // announcing a user bubble (`announce = false`): only the one-line Note appears in the transcript.
            self.queue.push_back(Saying::wake(report));
            self.save_queue();
            // A Thread that sleeps is brought back by what a child of it reports: the report is what it was waiting for.
            if self.phase == Phase::Asleep {
                self.wake(out);
            }
        }
    }

    pub(super) fn flush_held_wakes(&mut self, out: &mut Vec<Out>) {
        if !self.asks.is_empty() {
            return;
        }
        // What was let go is said ONCE, at the end of the last of the reports that stay, in the words of a Terminal Manager's box
        // (`ParentReportBox`): the reports go to the model as one prompt, and it hears there that it was not told of every helper.
        let dropped = std::mem::take(&mut self.held_wakes_dropped);
        if let Some(last) = self.held_wakes.back_mut() {
            *last = crate::server::append_dropped_notice(std::mem::take(last), dropped);
        }
        while let Some(report) = self.held_wakes.pop_front() {
            self.deliver_wake_report(report, out);
        }
    }

    // ---- the user

    pub(super) fn key(&mut self, key: Key, out: &mut Vec<Out>) {
        // What a window says is not a key: it does not wait for the list to be
        // looked at, and is not taken for an answer by being there.
        if let Key::Chat(json) = &key {
            return self.window_says(json, out);
        }
        if !self.asks.is_empty() {
            if let Key::Paste(text) = &key
                && let Some(chosen) = self.asks.front().filter(|p| !p.choice.is_text()).and_then(|p| pasted_ask_choice(p, text))
            {
                self.no_return_until = Some(self.now + PASTE_THEN_RETURN);
                return self.settle(Picked::Option(chosen), out);
            }
            return self.key_in_ask(key, out);
        }
        match self.phase {
            Phase::Idle => self.key_in_idle(key, out),
            // A line typed at the screen of a Thread that sleeps is a message that wakes it; Ctrl-D leaves, as it does at rest.
            Phase::Asleep => match self.line.apply(&key) {
                Edit::Submit(prompt) => {
                    self.put(out, "\n");
                    self.said(prompt, Vec::new(), out);
                }
                Edit::Changed => self.draw_prompt(out),
                Edit::End => self.leave(0, out),
                Edit::Interrupt | Edit::Same => {}
            },
            Phase::Turn(_) => match key {
                Key::Ctrl('c') | Key::Esc => self.cancel(out),
                Key::Paste(_) => {
                    let _ = self.line.apply(&key);
                }
                Key::Enter => {
                    if let Edit::Submit(prompt) = self.line.apply(&Key::Enter) {
                        self.said(prompt, Vec::new(), out);
                    }
                }
                _ => {}
            },
            Phase::Init(_) | Phase::Auth(_) | Phase::Session(_) | Phase::Login => match key {
                Key::Ctrl('c') | Key::Ctrl('d') => {
                    // The keys let go of a program that stays to show why a session could not be gone back to (see `fatal`).
                    self.stays = false;
                    self.leave(130, out);
                }
                Key::Paste(_) if self.phase != Phase::Login => {
                    let _ = self.line.apply(&key);
                }
                Key::Enter if self.phase != Phase::Login => {
                    if let Edit::Submit(prompt) = self.line.apply(&Key::Enter) {
                        self.said(prompt, Vec::new(), out);
                    }
                }
                // A plain character is dropped until the agent is up: the first one of a start says so (b73). A sign-in at the terminal is
                // the program's own, and the card that asks for it says what waits.
                Key::Char(_) if self.phase != Phase::Login => self.still_starting(out),
                _ => {}
            },
        }
    }

    /// The first plain character that is dropped while the agent starts says so, once for each start (`enter` begins it again): the terminal's
    /// own screen, as the launcher's `still starting` line does (`tick`). The Thread is told nothing, for any row of the log takes away its
    /// line of the start (`Starting NAME...` is drawn while the log is empty) and its field keeps what is typed there and cannot send until the
    /// agent is usable: the text that is lost is only what is typed at this screen (the Terminal face of the pane, or `cursio acp` by hand).
    fn still_starting(&mut self, out: &mut Vec<Out>) {
        if self.still_starting_said {
            return;
        }
        self.still_starting_said = true;
        let shown = self.look.dim("Still starting. Type again in a moment.");
        self.note(out, &shown);
    }

    /// Splits what goes along with a message from what this agent cannot be given: a picture for an agent that takes none, and a file
    /// that is too large for any message. The window says so before it comes to this where it knows what the agent takes; this keeps
    /// a message that was written before it knew from going without its file and saying nothing.
    pub(super) fn sendable(&self, files: Vec<String>) -> (Vec<String>, Vec<String>) {
        let (kept, left, _) = self.sendable_at(files);
        (kept, left)
    }

    /// `sendable`, and the places among `files` (counted from 0) of the ones that are left out: the words that name files by their number say them (`said_with`).
    pub(super) fn sendable_at(&self, files: Vec<String>) -> (Vec<String>, Vec<String>, Vec<usize>) {
        let takes = self.takes();
        let (mut kept, mut left, mut left_at) = (Vec::new(), Vec::new(), Vec::new());
        for (at, path) in files.into_iter().enumerate() {
            let file = Path::new(&path);
            let name = file.file_name().map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
            // A file that is not there stays in the list as it was written: the row of the Thread has its name, `file_block` gives it no block, and a message that is left with none says its path
            // in words. Nothing is said here, for nothing can be mended from this side.
            let Some(size) = std::fs::metadata(file).ok().filter(|meta| meta.is_file()).map(|meta| meta.len()) else {
                kept.push(path);
                continue;
            };
            match dialect::shape_of(mime_of(&name), size, false, takes) {
                dialect::Shape::Left => {
                    left.push(dialect::left_words(&name, size, &self.who));
                    left_at.push(at);
                }
                // A picture that would go as one, to a model that was found to read text only (`text_only`): left out as for an agent that takes none.
                dialect::Shape::Image => match self.text_only_left(&name) {
                    Some(words) => {
                        left.push(words);
                        left_at.push(at);
                    }
                    None => kept.push(path),
                },
                _ => kept.push(path),
            }
        }
        (kept, left, left_at)
    }

    pub(super) fn said(&mut self, line: String, files: Vec<String>, out: &mut Vec<Out>) {
        self.said_with(line, files, Vec::new(), out);
    }

    /// `said`, for a message that is a combination that was taken back and comes back (`parts`: what it was made of, kept by `Engine::said_again`), or a plain one (none).
    pub(super) fn said_with(&mut self, line: String, files: Vec<String>, parts: Vec<joined::Part>, out: &mut Vec<Out>) {
        // Words whose labels stand out of order (two paragraphs that changed places in the box that edits a message) are said as the order they stand in makes them: each picture stays with the paragraph
        // that its label stands in, whatever the agent keeps of the order of what it is sent (`inline_media::in_order`).
        let (line, files) = match crate::inline_media::in_order(&line, &files) {
            Some(put) => (put.text, put.files),
            None => (line, files),
        };
        let total = files.len();
        let (files, left, left_at) = self.sendable_at(files);
        for text in left {
            self.window(out, chat::Event::Note { text, bad: true });
        }
        // A picture that the words place and that is left out says so where it stood, and the labels of the ones that go count them again: no label names a file that did not go.
        let line = if left_at.is_empty() { line } else { crate::inline_media::not_sent(&line, total, &left_at) };
        if line.trim().is_empty() && files.is_empty() {
            return;
        }
        if files.is_empty()
            && self.phase != Phase::Asleep
            && let Some(outcome) = self.vendor().and_then(|v| v.acp_quirks.try_slash_command(&line))
        {
            self.apply_vendor_slash_outcome(outcome, out);
            return;
        }
        // A message that comes while a failed turn waits to be sent again ends the wait, and goes before the try (`retry`).
        self.stop_waiting_for_message(out);
        // A Thread whose folder was removed from outside has nowhere for the agent to work: the message is given back, not shown as sent.
        if matches!(self.phase, Phase::Idle | Phase::Asleep)
            && self.queue.is_empty()
            && let Some(shown) = self.folder_removed()
        {
            self.refuse_in_removed_folder(&shown, Saying { text: line, files, parts, ..Saying::default() }, out);
            return;
        }
        // A fork at rest that nobody has judged yet is judged by what these words would begin, so that they are shown waiting where they were said if the fork holds them (`scope.rs`).
        if self.phase == Phase::Idle {
            self.scope_judges_first(out);
        }
        // A window is told of it as it is said: what has to wait is shown waiting (and so does what is said to a side before it reads only). So are words that find the agent on another account than the
        // one in use: it is begun again first (`begin_turn`), and the note of the change is put above the words that wait for it (`ChatLog::tail`).
        let idle = self.phase == Phase::Idle && self.queue.is_empty() && !self.waits_for_compaction() && !self.keep_waits();
        let free = idle && !self.scope_waits();
        let replacement = self.replacement();
        let moved = free && self.session.is_some() && replacement.is_some();
        // A message that would begin finds out first whether there is room for it under the limit on how many Threads work at once: where there is
        // none it is shown waiting, as every message is that has to wait, and the place that it takes otherwise is the one its turn begins in (`room.rs`).
        let full = if free && !moved && !self.side_wait && self.model_wait.is_none() { self.takes_a_place().err() } else { None };
        let waits = !free || moved || self.side_wait || self.model_wait.is_some() || full.is_some();
        let mut message = Saying { text: line, files, parts, ..Saying::default() };
        // Do this before telling the window that the message is waiting, or handing a copy to an agent.
        // An edited combination carries its original parts too. They must fit alongside the edit.
        if waits && !self.queue_fits(self.queue.iter().chain(std::iter::once(&message))) {
            let text = tr!("The queue is full. Your message is back in the field.").to_string();
            self.window(out, chat::Event::Note { text, bad: true });
            self.window(out, dropped_event(vec![message.text], vec![message.files]));
            return;
        }
        if waits && self.transfer_changed(replacement.as_deref()) {
            self.window(out, chat::Event::Note { text: tr!("The account changed during startup. No messages were sent.").to_string(), bad: true });
            self.window(out, dropped_event(vec![message.text], vec![message.files]));
            return;
        }
        let save = |engine: &mut Self, message: &mut Saying| {
            if let Some(to) = &replacement {
                message.for_replacement = engine.reserve_transfer(to)?;
            }
            engine.write_waiting(engine.queue.iter().chain(std::iter::once(&*message)))
        };
        if waits && let Err(error) = save(self, &mut message) {
            if !self.queue.iter().any(|item| item.for_replacement) {
                self.transfer = None;
            }
            let text = tr_f!("Could not save the queue. Your message is back in the field. {why}", why = crate::io_words::why(&error));
            self.window(out, chat::Event::Note { text, bad: true });
            self.window(out, dropped_event(vec![message.text], vec![message.files]));
            return;
        }
        // A pending access change blocks sending, not leaving the old account.
        if idle && !free && !self.side_wait && self.model_wait.is_none() && self.session.is_some()
            && self.access_change_waits()
            && let Some(to) = replacement.as_deref()
        {
            self.queue_paused = false;
            let message = self.named(message);
            return self.hold_for_account(message, true, true, to, out);
        }
        self.window(out, chat::Event::User { text: message.text.clone(), queued: waits, files: message.files.clone() });
        if !waits {
            self.begin_turn(message, true, false, out);
        } else {
            if matches!(self.phase, Phase::Turn(_))
                && !self.scope_waits()
                && let Some((method, params)) = self.vendor().and_then(|v| v.acp_quirks.follow_up_notice(self.opts.omp_rpc, &message.text))
                // This notification carries the words before begin_turn can check the account.
                && replacement.is_none()
                && self.running_profile_intact()
            {
                out.push(Out::Agent(notice(method, params)));
                // The agent keeps its own copy of the words now: the message is not this queue's alone (`joined.rs`).
                message.owned = true;
            }
            let message = self.named(message);
            self.queue.push_back(message);
            if let Some(full) = full {
                self.waits_on(full, out);
            }
            if self.phase == Phase::Idle && (self.queue_paused || moved) {
                self.queue_paused = false;
                self.next(out);
            }
            // The agent was let go of: a message brings it back, and goes to it when it is up (`woke`).
            if self.phase == Phase::Asleep {
                self.wake(out);
            }
        }
    }

    /// What the agent says it takes in a prompt (see `dialect::Takes`).
    fn takes(&self) -> dialect::Takes {
        dialect::Takes { image: self.can_image, embedded: self.can_embed, link_keeps_address: dialect::link_keeps_address(&self.opts.command) }
    }

    /// What goes to the agent of what the user said: the words, and each file as the agent can take it (`dialect::shape_of` says
    /// which way). A picture goes in itself where the agent takes pictures; what an `@` mention read goes in the message as text where the
    /// agent takes that; any other file, and a picture that is too large, goes as a link to it, which every agent takes, and the agent
    /// opens as it opens any file; to an agent whose link loses its address (omp) the path goes in words.
    pub(super) fn prompt_of(&self, message: &Saying) -> Value {
        // A combination of messages that waited goes as each of them was said, in its own place, unless its words were changed since (`joined.rs`).
        if message.parts.len() >= 2 && !message.edited() {
            return self.prompt_of_parts(message);
        }
        let mut blocks = self.blocks_of(message, 0).0;
        if let Some(data) = &message.audio {
            blocks.push(serde_json::json!({"type": "audio", "mimeType": "audio/wav", "data": data}));
        }
        Value::Array(blocks)
    }

    /// The blocks of one message (`prompt_of`), and how many of its files went as blocks of their own. `before` is how many files went ahead of it in the same request (the messages of a combination that
    /// stand before it, `prompt_of_parts`): the labels of the pictures in words that are given whole count on from there, so that a label names one file of the request and no two messages say `[Attachment 1]`.
    pub(super) fn blocks_of(&self, message: &Saying, before: usize) -> (Vec<Value>, usize) {
        let mut blocks = Vec::new();
        // A line of the agent's own screen that the Thread asks of the model in words goes as them; the window shows what the person typed (`VendorAcpQuirks::typed_as_words`).
        let words = self.vendor().and_then(|card| card.acp_quirks.typed_as_words(&message.text, &self.commands));
        let takes = self.takes();
        let context = chat::context_dir();
        // The pictures that the words place (`inline_media`): each is where its label stands. They are made first, in the order that they stand in, because they share what a message
        // holds of pictures (`dialect::MOST_PICTURES`) in the order that the person sees them; a picture that cannot go says so where it stood, and the words do not claim that it reached the agent.
        let mut pictures = dialect::PictureBudget::default();
        let mut gone: Vec<&str> = Vec::new();
        let spots: Vec<(std::ops::Range<usize>, usize)> = if words.is_some() {
            Vec::new()
        } else {
            crate::inline_media::spots(&message.text, message.files.len())
                .into_iter()
                .filter(|(_, file)| self.is_placed_picture(&message.files[*file], &context))
                .collect()
        };
        let mut placed: std::collections::HashMap<usize, Option<Value>> = std::collections::HashMap::new();
        for (_, file) in &spots {
            let path = message.files[*file].as_str();
            let block = self.file_block(path, takes, &mut pictures);
            if block.is_none() && !Path::new(path).is_file() {
                gone.push(path);
            }
            placed.insert(*file, block);
        }
        let left: Vec<usize> = placed.iter().filter(|(_, block)| block.is_none()).map(|(file, _)| *file).collect();
        // The files that go as blocks of their own are counted, for the labels of the message that comes after this one in the same request: the pictures that the words place here, the others below.
        let mut went = placed.values().filter(|block| block.is_some()).count();
        // Only an agent whose adapter keeps the order of what it is sent is given the words and the pictures in that order; to any other the words go whole, with the label of each picture in them,
        // and the pictures follow in the order that the labels count.
        let interleaved = !spots.is_empty() && dialect::interleaves_media(&self.opts.command);
        if let Some(words) = words {
            blocks.push(json!({"type": "text", "text": words}));
        } else if interleaved {
            let say = |blocks: &mut Vec<Value>, words: &str| {
                if !words.trim().is_empty() {
                    blocks.push(json!({"type": "text", "text": words}));
                }
            };
            let mut at = 0;
            for (range, file) in &spots {
                say(&mut blocks, &message.text[at..range.start]);
                match placed.get(file) {
                    Some(Some(block)) => blocks.push(block.clone()),
                    _ => blocks.push(json!({"type": "text", "text": crate::inline_media::NOT_SENT})),
                }
                at = range.end;
            }
            say(&mut blocks, &message.text[at..]);
        } else if !message.text.trim().is_empty() {
            // The words go whole: the labels of the pictures that did not go say so, and the labels of the ones that did count on from the files that went before this message in the request.
            let told = crate::inline_media::not_sent(&message.text, message.files.len(), &left);
            let told = crate::inline_media::shifted(&told, message.files.len() - left.len(), before);
            blocks.push(json!({"type": "text", "text": told}));
        }
        // The elements that the person picked on a page of the browser are no files for the agent: they are told in ONE block of words right
        // after the person's own, as data that a page wrote and no instruction (`annotate::block_of`), whatever the agent takes of files.
        let picked: Vec<_> = message.files.iter().filter(|path| annotate::is_file(path, &context)).filter_map(|path| annotate::read_file(path)).collect();
        if !picked.is_empty() {
            blocks.push(json!({"type": "text", "text": annotate::block_of(&picked)}));
        }
        // The comments that were put on lines of a change are a chip for the person (`Review`), and for the agent the very words that they always were
        // (`diff::review_for_agent`), in ONE block of text after the others: what the agent reads is the same whatever the chip says. The file is read
        // again, bounded, and is a review only if its words are (`diff::review_text_of_file`); any other file with such a name goes as a file does.
        let reviews: Vec<(&String, String)> =
            message.files.iter().filter(|path| crate::diff::is_review_file(path, &context)).filter_map(|path| crate::diff::review_text_of_file(path).map(|text| (path, text))).collect();
        blocks.extend(reviews.iter().map(|(_, text)| json!({"type": "text", "text": text})));
        // The passages of the Thread that the person picked and wrote something about are chips for the person (`cited`), and for the agent ONE block after the others: each excerpt with its own
        // comment, in the order of the chips. The files are read again here, bounded, and are citations only if their words are; any other file with such a name goes as a file does.
        let cites: Vec<(&String, crate::cited::Cited)> =
            message.files.iter().filter(|path| crate::cited::is_file(path, &context)).filter_map(|path| crate::cited::read_file(path).map(|one| (path, one))).collect();
        if !cites.is_empty() {
            let all: Vec<crate::cited::Cited> = cites.iter().map(|(_, one)| one.clone()).collect();
            let block = crate::cited::block_of(&all);
            // Where it was sent from is written down with the block, so that the session told again from the agent's own record puts the chips back where the block stands (`cited::sent`).
            let made_of: Vec<&str> = cites.iter().take(crate::cited::MOST_BLOCK).map(|(path, _)| path.as_str()).collect();
            crate::cited::sent::remember(&made_of, &block, &context);
            blocks.push(json!({"type": "text", "text": block}));
        }
        // The pictures of one message share what a message holds of them (`dialect::MOST_PICTURES`): the first that fit go inside, the rest as links.
        for (at, path) in message.files.iter().enumerate().filter(|(_, path)| !annotate::is_file(path, &context) && !reviews.iter().any(|(told, _)| told == path) && !cites.iter().any(|(told, _)| told == path)) {
            // A picture that the words place was made above: it went in its place where the words are cut, and goes after them, in its turn, where they are not.
            if let Some(block) = placed.remove(&at) {
                if !interleaved {
                    blocks.extend(block);
                }
                continue;
            }
            let block = self.file_block(path, takes, &mut pictures);
            // A file that is not there any more (taken away while the message waited) leaves no block: where the words are not blank the agent is told which file it was (`gone_files`).
            if block.is_none() && !Path::new(path).is_file() {
                gone.push(path);
            }
            went += usize::from(block.is_some());
            blocks.extend(block);
        }
        if blocks.is_empty() {
            // The words are blank and every file is gone by now (taken away while the message waited). The prompt is not sent empty: the agent is told which
            // files the person meant, in the words that an agent whose links lose their address is given, and can say that they are not there.
            blocks.extend(message.files.iter().map(|path| json!({"type": "text", "text": format!("Attached file: {path}")})));
        } else if let Some(note) = super::gone_files::gone_note(&gone) {
            blocks.push(note);
        }
        // The person's own instructions come first, in a block of their own: the first turn of an agent that was not told them in its system prompt.
        if !message.note.is_empty() {
            blocks.insert(0, json!({"type": "text", "text": message.note}));
        }
        (blocks, went)
    }

    /// Whether the file at `path` is a picture that a label of the words may place: one that goes along as itself (not what a mention read, a review, a passage that was cited or the
    /// elements of a page), which an `image` block or a link stands for.
    fn is_placed_picture(&self, path: &str, context: &Path) -> bool {
        let named = Path::new(path).file_name().map(|name| name.to_string_lossy().into_owned());
        named.is_some_and(|name| mime_of(&name).is_some_and(|mime| mime.starts_with("image/")))
            && !annotate::is_file(path, context)
            && !crate::diff::is_review_file(path, context)
            && !crate::cited::is_file(path, context)
    }

    fn file_block(&self, path: &str, takes: dialect::Takes, pictures: &mut dialect::PictureBudget) -> Option<Value> {
        let file = Path::new(path);
        let name = file.file_name()?.to_string_lossy().into_owned();
        let size = std::fs::metadata(file).ok().filter(|meta| meta.is_file())?.len();
        let mime = mime_of(&name);
        // An adapter that opens the address of a link as the path after `file://` (`VendorAcpQuirks::plain_link_address`) is given the path as it is: the escaped spelling is a name that is not on its disk. A path that
        // no address tells as it is (`plain_file_uri`, `file_uri`: a volume that has no letter, a name that only the long prefix keeps) has none and goes in words, as it does to an agent whose link loses its address,
        // and never as the address of a computer that is not there or of another file.
        let plain = self.vendor().is_some_and(|card| card.acp_quirks.plain_link_address());
        let link = |takes: dialect::Takes, mime: Option<&str>| {
            let address = match (takes.link_keeps_address, plain) {
                (false, _) => None,
                (true, true) => plain_file_uri(file),
                (true, false) => escaped_file_uri(file),
            };
            link_block(path, address, &name, size, mime)
        };
        match dialect::shape_of(mime, size, file.starts_with(chat::context_dir()), takes) {
            dialect::Shape::Left => None,
            dialect::Shape::Image if !pictures.take(size) => Some(link(takes, mime)),
            dialect::Shape::Image => match std::fs::read(file) {
                Ok(bytes) => {
                    // What the bytes are decides, and not the name: a file that is called a picture and is none (a pointer of Git LFS, a page of an error that a download saved under the name
                    // of a picture, an empty file) goes as the file that it is, for a service behind an agent can refuse the whole request for one picture that it cannot read, and a message
                    // that is kept in the history is sent again with every turn after it. A picture that is of another kind than its name says goes as the kind that it is.
                    let Some(kind) = dialect::picture_mime(&bytes) else { return Some(link(takes, None)) };
                    // One large picture must not fail the whole turn: a picture over what is sent as it is (`dialect::MOST_PICTURE_SENT`) goes as a smaller copy of itself, in this request only.
                    // The file, and what the window shows of it, are the picture that the person sent. A picture that cannot be made smaller goes as it is.
                    let smaller = if bytes.len() as u64 > dialect::MOST_PICTURE_SENT { dialect::smaller_picture(&bytes, dialect::MOST_PICTURE_SENT) } else { None };
                    let (bytes, mime) = match smaller {
                        Some(smaller) => (smaller, "image/png"),
                        None => (bytes, kind),
                    };
                    Some(json!({"type": "image", "data": crate::mcp::base64(&bytes), "mimeType": mime}))
                }
                Err(_) => Some(link(takes, mime)),
            },
            // The text of a file goes under the address of the file. Where no address tells the path, it goes in words as a link does, and the file is not read for a block that has no address to stand under.
            dialect::Shape::Embedded => match escaped_file_uri(file) {
                None => Some(link(takes, mime)),
                Some(uri) => match std::fs::read_to_string(file) {
                    Ok(text) => Some(json!({"type": "resource", "resource": {"uri": uri, "mimeType": mime.unwrap_or("text/plain"), "text": text}})),
                    Err(_) => Some(link(takes, mime)),
                },
            },
            dialect::Shape::Link | dialect::Shape::Path => Some(link(takes, mime)),
        }
    }

    // ---- time

    pub(super) fn tick(&mut self, out: &mut Vec<Out>) {
        if let Some(at) = self.retry_at
            && self.now >= at
        {
            self.retry_at = None;
            self.new_session(out);
        }
        // A failed turn that waits is sent again when its time comes, and is told how long is left (`retry`).
        self.again_tick(out);
        self.compaction_tick(out);
        // A turn that the agent began by itself is over when it has been quiet (`own_turn.rs`).
        self.own_turn_tick(out);
        // A message that waits for room looks for a place again (`room.rs`).
        self.room_tick(out);
        // Nothing is written while the terminal is somebody else's: not even what a window does not show.
        if self.chat.on && self.phase != Phase::Login && self.now.saturating_sub(self.chat.beat) + super::ticks::BEAT_LEEWAY >= self.beat_every() {
            self.chat.beat = self.now;
            // Not kept: it is not of the conversation.
            out.push(Out::Chat(chat::Event::Beat));
        }
        self.fetching_tick(out);
        self.preparing_tick(out);
        self.printing_tick(out);
        self.restart_tick(out);
        self.late_tick(out);
        match self.phase {
            // An agent whose card says that its first start is long, and whose program is there and shows signs of life, is not given up on at the card's number (`start_goes_on`).
            Phase::Init(_) if self.start_given_up() => {
                // Where the card says that the first start is long and the program is still there, the words say what is true of it: it was getting itself ready, or it was slow (`slow_start_words`), and not that it may not speak the
                // protocol. Else what it printed first says why better than a question does: that it died on a stack trace, say. A launcher that printed
                // nothing is told by what it is: the agent has not been run yet, so there is nothing to ask whether it speaks the protocol.
                let words = match (self.slow_start_words(), self.first_printed.first(), self.launcher()) {
                    (Some(words), _, _) => words,
                    (None, Some(first), _) => format!("the agent did not answer when Cursio started it; the first it printed was: {}", cut(first.trim(), 200)),
                    (None, None, Some(program)) => self.launcher_words(program),
                    (None, None, None) => self.quiet_start_words(),
                };
                self.fatal(words, out);
            }
            // A launcher is past the window of a program on the disk and is given more: the terminal's own screen says so, once. The Thread is
            // told nothing, for any row of the log takes away its line of the start (`Starting NAME...` is drawn while the log is empty).
            // The same for an agent whose card says that its start is long (`initialize_within_secs`): it is given more than the 30 s and says so at the 30th. The wait that a busy computer adds
            // is not counted here (`start_window(1)`): it has its own line in the Thread, and the screen says nothing new of it.
            Phase::Init(_) if !self.fetching_said && self.start_window(1) > START_WITHIN && self.now.saturating_sub(self.since) > START_WITHIN => {
                self.fetching_said = true;
                let name = self.opts.command.first().map(|program| base_name(program)).unwrap_or_default();
                let why = if self.launcher().is_some() { "it may be downloading a new release" } else { "a first start can take minutes" };
                let shown = self.look.dim(&format!("still starting `{name}`: {why}"));
                self.note(out, &shown);
            }
            // Past its first minute the same is said once for each minute, with what the agent last printed (`start_minute_tick`): the wait of such an agent may go on for as long as it shows signs of life.
            Phase::Init(_) if self.start_minute_due() => self.start_minute_tick(out),
            // Nobody is waited for, and the agent is silent: not a person who is choosing a way to sign in, and not an agent that
            // goes on saying things (loading a session tells all of it). The agent's own sign-in (`Phase::Auth`) is waited for
            // by a rule of its own: it may be one that is gone through in a browser.
            Phase::Session(_) if self.asks.is_empty() && self.now.saturating_sub(self.since) > self.session_within() => {
                let words = self.session_lapsed_words();
                // A session that is opened in a Thread that is up is let go of, and the Thread is as it was.
                if self.swap.is_some() {
                    self.swap_failed(Failure { code: INTERNAL_ERROR, message: words, data: None }, out);
                } else {
                    self.fatal(words, out);
                }
            }
            // For as long as there are signs of life of it (see `Engine::on`), and not while the person is asked which way.
            Phase::Auth(_) if self.asks.is_empty() && self.now.saturating_sub(self.since) > SIGN_IN_WITHIN => self.sign_in_lapsed(out),
            Phase::Turn(_) => {
                // A Stop that the agent does not answer ends the Thread's own work after a short grace, for a pane that a window shows (`waits.rs`).
                if self.stop_unheard_tick(out) {
                    return;
                }
                if let Some(since) = self.cancelling
                    && !self.cancel_said && self.now.saturating_sub(since) > CANCEL_TAKES {
                        self.cancel_said = true;
                        let shown = self.look.dim("  it is not stopping: Ctrl-C again leaves");
                        self.note(out, &shown);
                    }
                if self.hurry.late(self.now) {
                    let who = if self.who.trim().is_empty() { "The agent" } else { self.who.trim() };
                    let words = format!("{who} has not stopped. Your message stays in the queue and goes when the turn ends.");
                    self.window(out, chat::Event::Note { text: words, bad: true });
                }
                if !self.pending_steers.is_empty() {
                    let now = self.now;
                    let mut late = Vec::new();
                    self.pending_steers.retain(|s| {
                        // A prompt that went into the turn is answered when the turn ends, which may be minutes off: it is not late for that.
                        if s.way != SteerWay::Prompt && now.saturating_sub(s.asked_at) > SEND_NOW_WITHIN {
                            late.push(s.clone());
                            false
                        } else {
                            true
                        }
                    });
                    for steer in late {
                        self.unanswered_steer(steer, "no answer in time", out);
                    }
                }
                if self.opts.interactive && self.asks.is_empty() && self.page.fresh {
                    let frame = SPIN[(self.now.as_millis() / 120) as usize % SPIN.len()];
                    let doing = self
                        .doing
                        .as_deref()
                        .map(|doing| cut(doing, self.room().saturating_sub(16)))
                        .unwrap_or_else(|| "working".to_string());
                    let secs = crate::elapsed::took(self.now.saturating_sub(self.turn_began));
                    let shown = self.look.dim(&format!("{frame} {doing} \u{b7} {secs}"));
                    out.push(Out::Screen(format!("\r\x1b[K{shown}")));
                    self.spinner = true;
                }
                // The agent has said nothing for longer than it may, while nothing else is waited for: the Thread says so and leaves the choice to the person (`waits.rs`).
                self.silence_tick(out);
                // Last, for it may end the turn: an agent that fails its provider's request and says so only in its own log (`own_log`).
                self.own_log_tick(out);
            }
            _ => {}
        }
    }

    /// The program that starts the agent, when that one fetches what it runs (`npx`, `bunx` ...: `asked::fetches`); none for a program on the
    /// disk, and for a command with no program in it.
    fn launcher(&self) -> Option<&str> {
        self.opts.command.first().map(String::as_str).filter(|program| crate::asked::fetches(program))
    }

    /// How long the agent has to answer `initialize`: a launcher is given longer, for it asks the registry and downloads before it runs it, and so is an agent whose card says that its start is long
    /// (`VendorSpec::initialize_within_secs`, b3472: one that syncs a new data root first), and the computer that the agent starts on, when it is busy, lengthens the wait of a program on the disk
    /// and of a card (`Options::start_factor`, from `computer_load::start_factor`: the load for each core, rounded up). The engine names no agent and reads no load: a card that says nothing keeps
    /// `START_WITHIN`, and options that say no factor are the usual wait.
    pub(super) fn start_within(&self) -> Duration {
        self.start_window(self.opts.start_factor)
    }

    /// `start_within` for a computer that lengthens a start `factor` times: the wait of the card or the program on the disk times it, held between 1 and `MOST_START_FACTOR` (a factor of
    /// none would end a start in its first tick), and a launcher's own wait where that is longer, since what it waits for is mostly the network. 1 is the wait as it was before the load had a say.
    fn start_window(&self, factor: u32) -> Duration {
        let own = self.vendor().and_then(|card| card.initialize_within_secs).map_or(START_WITHIN, |secs| Duration::from_secs(secs).max(START_WITHIN));
        let own = own.saturating_mul(factor.clamp(1, crate::acp::computer_load::MOST_START_FACTOR));
        if self.launcher().is_none() {
            return own;
        }
        // A download that the card of the Thread has been saying, with its Stop (`fetching_tick`), is not given up on at two minutes: the person sees it and decides, and a slow link
        // that cannot bring a big package in two minutes would otherwise end every start the same way (`FETCHING_ADAPTER_START_WITHIN`). A launcher that told the card nothing keeps its two.
        let told = self.fetching_told.is_some_and(|(since, _)| since == self.since);
        let fetching = if told { FETCHING_ADAPTER_START_WITHIN } else { FETCHING_START_WITHIN };
        fetching.max(own)
    }

    /// The person pressed Stop on the card of a start that `npx` is fetching the adapter for (`by_npx`, before the agent answered `initialize`): the wait ends here, the launcher is let go of with
    /// all it started, and the Thread says it was stopped as a start that Cursio fetched for says it (`adapters::Reason::Stopped`: the window reads the note and says it in its own words).
    pub(super) fn stop_the_fetch(&mut self, out: &mut Vec<Out>) {
        self.fatal(crate::adapters::not_put_in_place_note(crate::adapters::Reason::Stopped), out);
    }

    /// The person pressed `Stop waiting` on the line of a start that goes on past ten seconds (`chat::Input::StopWaiting`): the first start is given up here, as it is when its own time runs
    /// out (`start_given_up`, `session_within`), and the Thread says it was the person's. It ends only a wait for the agent's first answers, `initialize` and the first session: a press that comes
    /// after them (the agent answered while the press was on its way), or in a Thread that is up and opening a session in its place (`swap`), ends nothing. `stop_the_start` (`waits.rs`) is the
    /// same act from the other place a person can press it, the Stop of the line over the rows (`chat::Input::Cancel`): it also ends a start that waits in the sign-in of the protocol
    /// (`Phase::Auth`), which this one leaves alone, and keeps other words in the Thread. Both end the start through `fatal`.
    pub(super) fn stop_waiting_for_start(&mut self, out: &mut Vec<Out>) {
        if !matches!(self.phase, Phase::Init(_) | Phase::Session(_)) || self.swap.is_some() {
            return;
        }
        let name = self.vendor().map_or_else(|| self.who.clone(), |card| card.display_name.to_string());
        let name = if name.trim().is_empty() { tr!("the agent").to_string() } else { name };
        self.fatal(tr_f!("you stopped waiting for {name} to start", name = name), out);
    }

    /// How long the agent may say nothing after it is asked for a session: `SESSION_WITHIN`, and for the first session of a run that is made from nothing (the Thread has no session and
    /// is not opening one in another: a swap, and a session that is gone back to, are of a home that has been used) as long as the card says its first start takes, where that is more
    /// (`VendorSpec::first_session_within_secs`, b2793). The engine names no agent: a card that says nothing keeps `SESSION_WITHIN`.
    fn session_within(&self) -> Duration {
        let wait = Self::session_wait(self.vendor().and_then(|card| card.first_session_within_secs), self.session.is_none() && self.swap.is_none());
        // The server of an agent that is read through its SDK boots inside this wait (the bridge holds the session until it is open), where the other route boots inside `initialize`: it is given what that is given,
        // the card's number and the load of the computer (`start_within`).
        if self.first_boot_over_sdk() { wait.max(self.start_within()) } else { wait }
    }

    /// Whether the session that is asked for is the first of a run of an agent that is read through its SDK, made from nothing: its server starts from the cold, which nothing answers `initialize` for (`session_within`).
    fn first_boot_over_sdk(&self) -> bool {
        self.session.is_none() && self.swap.is_none() && self.on_sdk_bridge()
    }

    /// What the Thread is told when the agent has said nothing for `session_within` after it was asked for a session. The cold first boot of an agent whose card says that its first start is long is a start that was
    /// given up on, and is told as one (`slow_start_words`: what a Thread reads such a start by, the load of the computer in the wait, and the last line that the agent printed behind `Details`).
    fn session_lapsed_words(&self) -> String {
        if self.first_boot_over_sdk()
            && let Some(words) = self.slow_start_words()
        {
            return words;
        }
        format!("the agent said nothing for {} after it was asked for a session", crate::elapsed::span(self.session_within().as_secs()))
    }

    /// `session_within` from its two facts: what the card says (seconds) and whether this is the first session of a run, made from nothing. A card lengthens that wait and shortens none.
    fn session_wait(says: Option<u64>, first: bool) -> Duration {
        match says {
            Some(secs) if first => Duration::from_secs(secs).max(SESSION_WITHIN),
            _ => SESSION_WITHIN,
        }
    }

    /// A launcher that fetches an agent is silent while it does: an agent with no card of ours (`npx -y @alpha/agent@1.2.3`, as one from the
    /// registry is added), and the adapter of a card that is started through `npx` as it was given (`starts_by_npx`: Cursio had none of its own to
    /// start it from, and the first start fetches it, which is the longest wait of a Thread that nobody saw, build226). The Thread says what it
    /// says for an adapter that Cursio puts on the computer itself (`adapters::preparing_line`), from the third second of the wait and once for each
    /// second, and the log takes the line away when the agent answers (`ChatLog::apply`, `Takes`). It is no row (`Event::Preparing` is kept for no
    /// one), so the `Starting NAME...` that it stands in the place of is not taken away by it. Told only where a version is named: what is fetched
    /// at one version is fetched once, so `first time only` is true of it, and a package that follows the newest asks the registry at every start
    /// and is told as before. An adapter that Cursio put on the computer itself is told by `direct::prepare` before the engine begins and never
    /// by this, a program on the disk fetches nothing, a package that `npx` has in its own cache fetches nothing either (`adapters::npx_has_it`), and a terminal has the screen's own line (`tick`).
    fn fetching_tick(&mut self, out: &mut Vec<Out>) {
        let card = crate::adapters::adapter_for(&self.opts.command);
        if !self.chat.on
            || !matches!(self.phase, Phase::Init(_))
            || self.launcher().is_none()
            || !pinned(&self.opts.command)
            || (card.is_some() && !self.by_npx)
        {
            return;
        }
        let secs = u32::try_from(self.now.saturating_sub(self.since).as_secs()).unwrap_or(u32::MAX);
        if secs < crate::adapters::COUNT_FROM || self.fetching_told == Some((self.since, secs)) {
            return;
        }
        // A package that `npx` has already is not fetched: a start of it that is slow waits for Node and for the agent, as any slow start does, and says it in the quiet line of the start. It is looked at
        // once for a start, with its first count (the package that `npx` puts there as the wait goes on is not there yet at that count, and a card that was told is not taken back).
        if self.npx_had_it != Some(self.since) && self.fetching_told.is_none_or(|(since, _)| since != self.since) && crate::adapters::npx_has_it(&self.opts.command) {
            self.npx_had_it = Some(self.since);
        }
        if self.npx_had_it == Some(self.since) {
            return;
        }
        // What is fetched is said once, with the first count: how big, for an adapter that a card knows; the card of the Thread says no size for another launcher's agent.
        let first = self.fetching_told.is_none_or(|(since, _)| since != self.since);
        self.fetching_told = Some((self.since, secs));
        if first {
            let plan = crate::adapters::npx_fetch_plan(&crate::adapters::Where::here(), &self.opts.command);
            self.window(out, chat::Event::Fetching { mb: plan.map_or(0, |plan| plan.mb), whole: plan.is_none_or(|plan| plan.whole) });
        }
        // The card's own name for the agent, as the Thread's line of an install says it, where there is a card.
        let who = card.map_or_else(|| self.who.clone(), |(adapter, _)| adapter.display.to_string());
        self.window(out, chat::Event::Preparing { who, secs });
    }

    /// An agent that said on its error output that it is getting itself ready (`says_it_is_preparing`: Hermes Agent syncing the dependencies of a data root that has none, which
    /// is 20 to 82 s with nothing else said) is told to the Thread as an adapter that Cursio puts on the computer is, `Starting NAME` becoming `Getting NAME ready (first time only)` with
    /// the seconds, once for each second from the first such line and until the agent answers (`ChatLog::apply`, `Takes`). It is no row (`Event::Preparing` is kept for no one).
    fn preparing_tick(&mut self, out: &mut Vec<Out>) {
        let Some((from, told)) = self.preparing else { return };
        if !self.chat.on || !self.initializing() {
            return;
        }
        let secs = u32::try_from(self.now.saturating_sub(from).as_secs()).unwrap_or(u32::MAX);
        if told == Some(secs) {
            return;
        }
        self.preparing = Some((from, Some(secs)));
        let who = self.vendor().map_or_else(|| self.who.clone(), |card| card.display_name.to_string());
        self.window(out, chat::Event::Preparing { who, secs });
    }

    /// Tells the Thread's line of the start the line that the agent's program printed last, as the start goes on (`chat::Event::Printing`): the seconds that the line counts say nothing of whether the agent
    /// is at work, and what a program that is quiet for half a minute prints (Hermes Agent's launcher, dsh in a new home, Antigravity) is the one sign of it. Told once the wait has gone on for
    /// `PRINTING_FROM`, so that a start that is quick tells nothing, and again only when the line changes, at the first tick after it came. The wait is the first one of the Thread: for `initialize`, or for the
    /// session that opens the Thread (a session that replaces one in a Thread that is up is no start, and nothing here is shown for it). It is no row, and the first `Hello` takes it away.
    fn printing_tick(&mut self, out: &mut Vec<Out>) {
        let starting = self.chat.on && (self.initializing() || (matches!(self.phase, Phase::Session(_)) && self.session.is_none() && self.swap.is_none()));
        if !starting {
            // The start is over, and the window's `Hello` ended the line.
            self.printing_told = None;
            return;
        }
        if self.now.saturating_sub(self.since) < PRINTING_FROM {
            return;
        }
        let line = self.last_printed_line();
        if line.is_none() || line == self.printing_told {
            return;
        }
        self.printing_told = line.clone();
        self.window(out, chat::Event::Printing { line });
    }

    /// Whether the wait for `initialize` is over: the number of the card is past (`start_within`, a busy computer's factor in it) and the start does not go on (`start_goes_on`), or the start of an agent whose card says that
    /// it is long has gone on for `LONG_START_MOST`, which no factor of a busy computer lengthens.
    fn start_given_up(&self) -> bool {
        let waited = self.now.saturating_sub(self.since);
        (waited > self.start_within() && !self.start_goes_on()) || (self.has_long_start() && waited > LONG_START_MOST)
    }

    /// Whether the card of this agent says that its first start is long (`VendorSpec::initialize_within_secs`) and a program on the disk starts it (a launcher has the wait of its own, `start_window`).
    fn has_long_start(&self) -> bool {
        self.launcher().is_none() && self.vendor().is_some_and(|card| card.initialize_within_secs.is_some())
    }

    /// Whether the wait for `initialize` goes on past the number of the card (`start_within`): the card says that this agent's first start is long (dsh in a new home, Hermes Agent's launcher syncing the dependencies of a data root
    /// that has none, which took minutes), the program is still there (the end of one is `gone`, which ends the wait at once) and it shows a sign of life: it said that it is getting itself ready (`preparing`: Hermes prints that
    /// ONE line and then nothing for minutes), or it printed a line within the last `START_SIGN_OF_LIFE`. It is given up on at `LONG_START_MOST` whatever it prints. An agent whose card says nothing of a long start keeps the
    /// number that a program on the disk always had, and one that prints nothing is given up on at the card's number.
    fn start_goes_on(&self) -> bool {
        if !self.has_long_start() || self.now.saturating_sub(self.since) > LONG_START_MOST {
            return false;
        }
        self.preparing.is_some() || self.printed_at.is_some_and(|at| self.now.saturating_sub(at) <= START_SIGN_OF_LIFE)
    }

    /// What a start that was given up on is told by where `has_long_start` and the program is still there: that it did not answer in the time that it was given, and what is true of it, not a question about the protocol. It
    /// was getting itself ready (it said so, and what Hermes Agent's launcher does with a data root that has none is kept where it stopped: a start that is begun again was answered after 151 s when the two before it had been ended at
    /// 240 s), or its first start takes minutes and it had not finished (dsh answered after 60.7 s the first time in a home and after 2.1 s the second), with the last that it printed where it printed anything. The first words are the ones
    /// that a Thread reads a start that was given up on by (`thread_states::is_start_timeout`), and what the agent printed is behind `Details` of the card, as for every start. None for a launcher, and for a card that says nothing of a long start.
    fn slow_start_words(&self) -> Option<String> {
        if !self.has_long_start() {
            return None;
        }
        let waited = crate::elapsed::took(self.now.saturating_sub(self.since));
        let last = self.last_printed_line();
        let how = if self.preparing.is_some() {
            "it was still getting itself ready, and starting it again picks up where it stopped"
        } else if last.is_some() {
            "its first start can take minutes, a later one is quick, and it had not finished"
        } else {
            "its first start can take minutes, a later one is quick, and it had printed nothing"
        };
        Some(match last {
            Some(last) => format!("the agent did not answer when Cursio started it, after {waited}: {how}; the last it printed was: {last}"),
            None => format!("the agent did not answer when Cursio started it, after {waited}: {how}"),
        })
    }

    /// The last line that the agent printed, as the terminal's own screen and the words of a start that was given up on say it: cut by whole characters of a person's text to `START_LINE_MOST`, none where it printed none.
    fn last_printed_line(&self) -> Option<String> {
        self.log.back().map(|line| cut(line.trim(), START_LINE_MOST)).filter(|line| !line.is_empty())
    }

    /// Whether the terminal's own screen is due the line of a whole minute of the wait for `initialize` (`start_minute_tick`): from the first minute of an agent whose card says that its first start is long, once for each.
    fn start_minute_due(&self) -> bool {
        if !self.has_long_start() {
            return false;
        }
        let minute = self.now.saturating_sub(self.since).as_secs() / 60;
        minute >= 1 && self.start_told != Some((self.since, minute))
    }

    /// Says on the terminal's own screen that the start is still going on, for each whole minute of it: how long it has been and the last line that the agent printed. The Thread has the seconds in its own line
    /// (`Starting NAME... 3m 5s`, and `Getting NAME ready` for Hermes Agent), which is no row of the log and so has no place for a line of the agent's; a pane of a Thread shows this screen with its Terminal.
    fn start_minute_tick(&mut self, out: &mut Vec<Out>) {
        let minute = self.now.saturating_sub(self.since).as_secs() / 60;
        self.start_told = Some((self.since, minute));
        let name = self.opts.command.first().map(|program| base_name(program)).unwrap_or_default();
        let so_far = crate::elapsed::took(Duration::from_secs(minute * 60));
        let words = match self.last_printed_line() {
            Some(last) => format!("still starting `{name}`: {so_far} so far; the last it printed was: {last}"),
            None => format!("still starting `{name}`: {so_far} so far, and it has printed nothing"),
        };
        let shown = self.look.dim(&words);
        self.note(out, &shown);
    }

    /// What an agent that was started, printed nothing and never answered is told by (`fix193`, b819): the words of its card where the card knows
    /// why that agent is silent (`silent_start_note`: OpenCode with no provider says nothing, not even an error, and the Thread's line of the wait
    /// already says so), and else the question that is true of every agent. The way to the agent's own screen is the failure's own button
    /// (`chat_states::state_buttons_of`), whatever the words are.
    fn quiet_start_words(&self) -> String {
        match self.vendor().and_then(|card| card.acp_quirks.silent_start_note()) {
            Some(note) => note.to_string(),
            None => "the agent did not answer when Cursio started it: does it speak the Agent Client Protocol?".to_string(),
        }
    }

    /// What a launcher that had its whole window and printed nothing is told by: its name, what usually holds it up, and the one thing to
    /// press, which is the window's own button for how this Thread ended (`chat_states::state_buttons_of`: since `build240` the card of a
    /// Thread that was asked for a session and the band of one that was not both say `Try again` for a start that was given up on; the band
    /// says `Resume Thread` only for a program that stopped after it was up). A terminal has neither, and a Thread that was to fork a session
    /// has its own way out (`stays`), so they say no more.
    fn launcher_words(&self, program: &str) -> String {
        let press = match (self.chat.on, self.opts.resume.is_some(), self.opts.fork.is_some()) {
            (true, true, _) | (true, false, false) => " Try again starts it once more.",
            _ => "",
        };
        launcher_silent_words_within(program, press, self.start_within())
    }

    pub(super) fn gone(&mut self, code: Option<i32>, out: &mut Vec<Out>) {
        // EOF carries no receipt. A refused prompt still in backoff was never accepted.
        if matches!(self.phase, Phase::Turn(_)) && self.again.sent_words().is_some() && self.again.waiting.is_none() && self.cancelling.is_none() {
            self.warn_uncertain(out);
        }
        // Permission ids belong to the dead process. Retire the cards without
        // writing a decision to a broken pipe or carrying it into a later load.
        for pending in std::mem::take(&mut self.asks) {
            self.window(out, chat::Event::Answered { id: pending.chat_id, label: None, ok: false });
        }
        for pending in std::mem::take(&mut self.later) {
            self.window(out, chat::Event::LaterGone { id: pending.chat_id });
        }
        // A start that was being counted was the ended process's.
        self.restarting = None;
        // The door was for the process that ended, and what the tool that asks the person held for it is no longer asked for.
        self.doorway.shut();
        // So are the commands that it asked this program to run: nothing is left that could ask after them.
        self.end_terminals();
        self.end_held(true, out);
        // omp 19.1.0 on a Bun that is older than it needs says so on its error output and ends at once: the Thread says the least version, the one found and the way, and that line is not shown under them.
        if let Some(words) = self.bun_upgrade_words() {
            self.log.clear();
            self.first_printed.clear();
            self.fatal(words, out);
            return;
        }
        // omp that was started in a session it does not have says so on its error output and ends within a tenth of a second: the Thread says it in plain
        // words, once, and that line of omp's is not shown under them.
        if let Some(words) = self.session_missing_words() {
            self.log.clear();
            self.first_printed.clear();
            self.fatal(words, out);
            return;
        }
        let words = match code {
            Some(code) => format!("the agent ended (exit code {})", crate::acp::exit_words(code)),
            None => "the agent ended".to_string(),
        };
        let words = self.with_first_printed(words);
        self.fatal(words, out);
    }
}

/// Why the agent says that the turn is over: `end_turn` where its answer names no reason, or a blank one, which is what an agent that leaves the field unset writes. A turn that
/// it ended is not a stopped one for that.
fn stop_reason_of(result: &Value) -> &str {
    text(result, "stopReason").map(str::trim).filter(|reason| !reason.is_empty()).unwrap_or("end_turn")
}

/// Whether the package that a launcher is told to run is ONE version: `@alpha/agent@1.2.3` for `npx`, `kimi-cli==1.9.0` for `uvx`. The package is the
/// first word after the program that does not begin with a dash, as `acp_registry::same_command` finds it; a name alone, `@latest` and a range
/// (`@^1.2.0`) follow the newest, and a version that does not begin with a digit is one of those.
fn pinned(command: &[String]) -> bool {
    let Some(package) = command.iter().skip(1).find(|word| !word.starts_with('-')) else {
        return false;
    };
    let version = crate::vendors::npm_spec::split(package).1.or_else(|| package.split_once("==").map(|(_, version)| version));
    version.is_some_and(|version| version.starts_with(|ch: char| ch.is_ascii_digit()))
}

/// Matches a pasted answer from the parent's subagent bar (`Answer…` + `Send`) to an option index of a non-text `Pending` ask:
/// accepts a 1-based option number, an exact case-insensitive option label, or `yes`/`allow` vs `no`/`reject` for a permission,
/// plan, link, or yes/no form ask.
fn pasted_ask_choice(pending: &Pending, raw: &str) -> Option<usize> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(num) = trimmed.parse::<usize>()
        && (1..=pending.choice.options.len()).contains(&num)
    {
        return Some(num - 1);
    }
    let lower = trimmed.to_lowercase();
    if let Some(at) = pending
        .choice
        .options
        .iter()
        .position(|opt| opt.trim().to_lowercase() == lower)
    {
        return Some(at);
    }
    let yes = matches!(lower.as_str(), "y" | "yes" | "allow" | "ok" | "accept" | "open");
    let no = matches!(lower.as_str(), "n" | "no" | "reject" | "deny" | "cancel");
    match &pending.what {
        What::Permission => {
            if yes {
                return pending.ask.allowing();
            }
            if no {
                return pending.ask.rejecting();
            }
        }
        What::Plan | What::Link { .. } => {
            if yes && !pending.choice.options.is_empty() {
                return Some(0);
            }
            if no && pending.choice.options.len() > 1 {
                return Some(pending.choice.options.len() - 1);
            }
        }
        What::Form { form, at, stage: Stage::Field, .. }
            if matches!(form.fields.get(*at).map(|field| &field.kind), Some(elicit::Kind::Yes { .. })) =>
        {
            if yes {
                return Some(0);
            }
            if no {
                return Some(1);
            }
        }
        _ => {}
    }
    None
}

/// How long the agent has to stop for a message that was sent now, before the person is told that it has not and that the message
/// waits for the turn to end.
const SEND_NOW_WITHIN: Duration = Duration::from_secs(10);

/// How a steer went to the agent, which is how its answer is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerWay {
    /// `turn/steer` (Codex): the answer names the turn.
    Turn,
    /// The steering request of an agent that said it has one (`_session/steering`, Claude Code): the answer says what became of the message.
    Session,
    /// A `session/prompt` of its own, for an agent that said it takes a second prompt into the turn that runs (Droid, Devin): the agent reads it at its next step and answers it at the end of the turn,
    /// together with the first prompt. That answer is the steer's, no end of a turn, and it is waited for as long as the turn runs.
    Prompt,
}

/// A steer request (`turn/steer`, `_session/steering`) sent to the agent whose answer has not arrived yet.
#[derive(Clone, Debug)]
pub struct PendingSteer {
    pub(super) id: u64,
    pub(super) saying: Saying,
    pub(super) asked_at: Duration,
    pub(super) way: SteerWay,
}

/// What is known of the messages that were asked to go first ("Send now"): how many of those that wait are such, at the front of the
/// queue and in the order they were asked, and since when the turn is being stopped for them. The place in the queue is what says
/// which messages they are, so one that the person moves or takes back is simply where it is, and there is no second queue.
#[derive(Debug, Default)]
pub struct Hurry {
    first: usize,
    since: Option<Duration>,
    told_late: bool,
}

/// What a press of "Send now" comes to.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Pressed {
    /// There is no such message, or it is among the first already: the same press twice is one (and a press after the agent was late is
    /// another).
    Nothing,
    /// The message goes to place `to` of the queue, behind those that were pressed before it. `stop`: the turn is asked to stop, which
    /// the first press does, and a press after the agent was told to be late does again.
    Moved { to: usize, stop: bool },
}

impl Hurry {
    /// A press on the message at `place` of a queue of `len` messages, at `now`.
    pub(super) fn press(&mut self, place: usize, len: usize, now: Duration) -> Pressed {
        if place >= len {
            return Pressed::Nothing;
        }
        if place < self.first {
            // The same press again is nothing, unless the agent was told to be late: then it is the person asking it once more.
            if !self.told_late {
                return Pressed::Nothing;
            }
            self.since = Some(now);
            self.told_late = false;
            return Pressed::Moved { to: place, stop: true };
        }
        let to = self.first;
        self.first += 1;
        let stop = self.since.is_none() || self.told_late;
        if stop {
            self.since = Some(now);
            self.told_late = false;
        }
        Pressed::Moved { to, stop }
    }

    /// How many of the first messages of the queue were asked to go first: they are on their way, and no part of the queue that is combined or split.
    pub(super) fn hurried(&self) -> usize {
        self.first
    }

    /// The message at `place` of the queue was taken back.
    pub(super) fn taken_back(&mut self, place: usize) {
        if place < self.first {
            self.first -= 1;
        }
    }

    /// All that waited is gone (Stop): the turn that ends is cancelled, and is not said to have been stopped for a message.
    pub(super) fn emptied(&mut self) {
        self.first = 0;
    }

    /// Whether the turn that ends now was stopped for a message that waits.
    pub(super) fn cut(&self) -> bool {
        self.first > 0 && self.since.is_some()
    }

    /// Whether the turn is being stopped for a message at all: the agent was asked to, and the turn has not ended.
    pub(super) fn cutting(&self) -> bool {
        self.since.is_some()
    }

    /// Whether the agent has had its time to stop and has not, said once for each press that asked it to.
    pub(super) fn late(&mut self, now: Duration) -> bool {
        match self.since {
            Some(since) if self.first > 0 && !self.told_late && now.saturating_sub(since) > SEND_NOW_WITHIN => {
                self.told_late = true;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;

    /// b2793: what a card says lengthens the wait for the first session of a run and nothing else; no number of a card shortens the wait that every agent has.
    #[test]
    fn a_card_lengthens_the_wait_for_the_first_session_of_a_run_and_shortens_no_wait() {
        assert_eq!(Engine::session_wait(None, true), SESSION_WITHIN, "a card that says nothing");
        assert_eq!(Engine::session_wait(None, false), SESSION_WITHIN);
        assert_eq!(Engine::session_wait(Some(300), true), Duration::from_secs(300), "the first session of a run, as the card says");
        assert_eq!(Engine::session_wait(Some(300), false), SESSION_WITHIN, "a session that is not the first one from nothing");
        assert_eq!(Engine::session_wait(Some(30), true), SESSION_WITHIN, "a number below the usual wait is no shorter wait");
    }

    #[test]
    fn turn_rate_limit_error_emits_actionable_note_and_rotates_when_enabled() {
        let base = std::env::temp_dir().join(format!("cursio-turns-rl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let now = crate::limits::now();
        crate::accounts::add_in(&base, Product::Claude, "alpha", now).unwrap();
        crate::accounts::add_in(&base, Product::Claude, "beta", now).unwrap();

        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);

        let mut out = Vec::new();
        engine.note_rate_limit_in(&base, "Error: rate_limit_error: 5-hour limit reached", &mut out);
        assert!(out.iter().any(|item| matches!(
            item,
            Out::Screen(text)
                if text.contains("Rate limit reached on profile alpha; next ready profile: beta")
        )));
        assert!(!out.iter().any(|item| matches!(item, Out::Chat(chat::Event::Note { .. }))));
        assert_eq!(
            crate::accounts::active_profile_in(&base, Product::Claude, now).unwrap().profile,
            "alpha"
        );

        // Enable auto-rotate and verify active profile switches to beta on rate-limit error.
        crate::accounts::set_status_in(&base, Product::Claude, "alpha", crate::accounts::QuotaStatus::Ok, now).unwrap();
        crate::accounts::set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
        out.clear();
        engine.note_rate_limit_in(&base, "HTTP 429: exceeded your current quota", &mut out);
        assert!(out.iter().any(|item| matches!(
            item,
            Out::Screen(text)
                if text.contains("Rate limit reached on profile alpha; next ready profile: beta")
        )));
        assert!(!out.iter().any(|item| matches!(item, Out::Chat(chat::Event::Note { .. }))));
        assert_eq!(
            crate::accounts::active_profile_in(&base, Product::Claude, now).unwrap().profile,
            "beta"
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn send_now_promotes_queued_message_and_cancels_turn_without_dropping_remaining_queue() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-steer".into());
        engine.enter(Phase::Turn(1));
        engine.queue.push_back(Saying::words("first".into()));
        engine.queue.push_back(Saying::words("second".into()));
        engine.queue.push_back(Saying::words("third".into()));

        let mut out = Vec::new();
        engine.send_now(1, "second", &mut out);
        // "second" is promoted to the front of the queue, and "first" and "third" are preserved.
        let texts: Vec<&str> = engine.queue.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["second", "first", "third"]);
        assert!(engine.cancelling.is_some(), "active turn should be cancelling");
        assert!(!out.iter().any(|o| matches!(o, Out::Chat(chat::Event::Unqueued { .. }))), "must not drop queued items");
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn hurry_a_press_moves_the_message_behind_those_pressed_before_and_asks_once() {
        let mut hurry = Hurry::default();
        assert!(!hurry.cut(), "nothing was asked yet");
        // The third of four that wait is pressed: it goes to the front, and the turn is asked to stop.
        assert_eq!(hurry.press(2, 4, secs(1)), Pressed::Moved { to: 0, stop: true });
        // Another is pressed while the agent is stopping: it goes behind the first, and the agent is not asked again.
        assert_eq!(hurry.press(3, 4, secs(2)), Pressed::Moved { to: 1, stop: false });
        assert!(hurry.cut());
    }

    #[test]
    fn hurry_the_same_message_pressed_twice_is_one_press() {
        let mut hurry = Hurry::default();
        assert_eq!(hurry.press(1, 3, secs(0)), Pressed::Moved { to: 0, stop: true });
        // It is at the front now: a second press finds it there and does nothing.
        assert_eq!(hurry.press(0, 3, secs(1)), Pressed::Nothing);
        // A place that is not there is nothing either.
        assert_eq!(hurry.press(3, 3, secs(1)), Pressed::Nothing);
    }

    #[test]
    fn hurry_queue_edits_while_it_stops_keep_the_count_of_those_that_go_first() {
        let mut hurry = Hurry::default();
        hurry.press(2, 3, secs(0));
        hurry.press(2, 3, secs(0));
        // One of those that go first is taken back: one is left. One that goes later is nothing to it.
        hurry.taken_back(0);
        assert_eq!(hurry.press(1, 2, secs(1)), Pressed::Moved { to: 1, stop: false });
        hurry.taken_back(2);
        assert!(hurry.cut());
        // Stop drops all that waited: what ends is cancelled, not stopped for a message.
        hurry.emptied();
        assert!(!hurry.cut());
    }

    #[test]
    fn hurry_an_agent_that_is_slow_is_told_of_once_and_asked_again_by_the_next_press() {
        let mut hurry = Hurry::default();
        hurry.press(1, 3, secs(0));
        assert!(!hurry.late(secs(10)), "its time is not over yet");
        assert!(hurry.late(secs(11)));
        assert!(!hurry.late(secs(30)), "said once");
        // A press after that asks it again, and its time begins again.
        assert_eq!(hurry.press(2, 3, secs(31)), Pressed::Moved { to: 1, stop: true });
        assert!(!hurry.late(secs(40)));
        assert!(hurry.late(secs(42)));
        // The message that was hurried first is pressed once more, with the agent late again: it asks once more, and does not move it.
        assert_eq!(hurry.press(0, 3, secs(50)), Pressed::Moved { to: 0, stop: true });
        assert!(!hurry.late(secs(55)), "its time begins again");
        // While it is being asked, the same press is nothing.
        assert_eq!(hurry.press(0, 3, secs(56)), Pressed::Nothing);
    }

    #[test]
    fn subagent_wake_surfaces_ask_and_emits_note_and_status() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-sub".into());
        engine.enter(Phase::Idle);

        let mut out = Vec::new();
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                background: 0,
                parent_pane: 901,
                child_pane: 902,
                child_name: Some("worker-a".into()),
                state: AgentState::Waiting,
                message: Some("Needs approval".into()),
                ask: Some("Allow bash tool?".into()),
                report: None,
                waited: false,
            },
            &mut out,
        );
        // The end of a helper is a `Report`, which the Thread draws as a row (it was a `Note` that said `worker-a needs you: Allow bash tool?`).
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Chat(chat::Event::Report { pane: 902, name, state: AgentState::Waiting, said })
                if name == "worker-a" && said == "Allow bash tool?"
        )));
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Told(Told { state: Some(AgentState::Waiting), .. })
        )));
        assert_eq!(
            crate::asked::subagent_ask_for(901).as_deref(),
            Some("pane 902 (worker-a): Allow bash tool?")
        );
        crate::asked::clear_subagent_asks_for(901);
    }

    #[test]
    fn persisted_chat_queue_restores_on_session_load_without_auto_sending_until_user_sends() {
        let cwd = std::env::temp_dir().join(format!("cursio-qrestore-{}", std::process::id()));
        let session_id = format!("s-qrestore-{}", std::process::id());

        // 1. First run: turn is active and two follow-ups are queued -> saved to disk.
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        opts.cwd = cwd.clone();
        let mut engine = Engine::new(opts);
        engine.session = Some(session_id.clone());
        engine.enter(Phase::Turn(1));
        let mut out = Vec::new();
        engine.said("queued one".into(), Vec::new(), &mut out);
        engine.said("queued two".into(), vec!["/tmp/file.rs".into()], &mut out);
        assert_eq!(engine.queue.len(), 2);

        // 2. Simulate crash and restart with `--resume <session_id>`.
        let mut resumed_opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        resumed_opts.chat = true;
        resumed_opts.cwd = cwd;
        resumed_opts.resume = Some(session_id.clone());
        let mut engine2 = Engine::new(resumed_opts);
        out.clear();
        engine2.session_ready(json!({"sessionId": session_id}), &mut out);

        // Queue is restored and announced to the window as queued User events, but NOT sent automatically.
        assert_eq!(engine2.phase, Phase::Idle);
        assert_eq!(engine2.queue.len(), 2);
        assert!(engine2.queue_paused, "restored queue must wait for the user to press send");
        assert!(!out.iter().any(|o| matches!(o, Out::Agent(line) if line.contains("session/prompt"))));
        let announced: Vec<(&str, bool)> = out
            .iter()
            .filter_map(|o| match o {
                Out::Chat(chat::Event::User { text, queued, .. }) => Some((text.as_str(), *queued)),
                _ => None,
            })
            .collect();
        assert_eq!(announced, vec![("queued one", true), ("queued two", true)]);

        // 3. User presses Send now on the first (`Input::SendNow`) -> the front queued item starts a turn.
        out.clear();
        engine2.send_now(0, "queued one", &mut out);
        assert!(!engine2.queue_paused);
        assert_eq!(engine2.queue.len(), 1);
        assert!(matches!(engine2.phase, Phase::Turn(_)));
        assert!(out.iter().any(|o| matches!(o, Out::Agent(line) if line.contains("queued one"))));

        // Clean up persisted queue files.
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine2.queue_keys());
    }

    #[test]
    fn chat_parent_wake_starts_turn_when_idle_queues_without_steering_when_busy_and_holds_during_ask() {
        let mut opts = parse_args(&["claude".to_string()], true, false, 80).unwrap();
        opts.chat = true;
        opts.omp_rpc = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-chat-parent".into());
        engine.enter(Phase::Idle);

        // 1. Idle -> begins a turn with the `[cursio]` report over ACP, emits the plain-words Note,
        // and does NOT emit `chat::Event::User` to the window (`announce = false`).
        let mut out = Vec::new();
        let report1 = "[cursio] pane 7 (codex) finished in 12s. Its last answer: \"Done 1\" (read all of it: cursio read 7)";
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                background: 0,
                parent_pane: 1,
                child_pane: 7,
                child_name: Some("codex".into()),
                state: AgentState::Done,
                message: Some("Done 1".into()),
                ask: None,
                report: Some(report1.into()),
                waited: false,
            },
            &mut out,
        );
        assert!(matches!(engine.phase, Phase::Turn(_)), "should start a turn when idle");
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Chat(chat::Event::Report { pane: 7, name, state: AgentState::Done, said }) if name == "codex" && said == "Done 1"
        )), "the Thread is told the helper's end as a report: {out:?}");
        assert!(
            !out.iter().any(|o| matches!(o, Out::Chat(chat::Event::User { .. }))),
            "wake report must not emit a User bubble when starting a turn from idle: {out:?}"
        );
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Agent(line) if line.contains("session/prompt") && line.contains("pane 7 (codex) finished in 12s")
        )));

        // 2. Turn running (even with omp_rpc = true) -> queues behind the current turn WITHOUT steering
        // and WITHOUT emitting `chat::Event::User { queued: true }` (`announce = false`).
        out.clear();
        let report2 = "[cursio] pane 8 (claude) finished in 20s. Its last answer: \"Done\" (read all of it: cursio read 8)";
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                background: 0,
                parent_pane: 1,
                child_pane: 8,
                child_name: Some("claude".into()),
                state: AgentState::Done,
                message: Some("Done".into()),
                ask: None,
                report: Some(report2.into()),
                waited: false,
            },
            &mut out,
        );
        assert_eq!(engine.queue.len(), 1);
        assert_eq!(engine.queue[0].text, report2);
        assert!(engine.queue[0].wake);
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Chat(chat::Event::Report { pane: 8, name, state: AgentState::Done, said }) if name == "claude" && said.is_empty()
        )), "a bare `Done` says nothing more than the state: {out:?}");
        assert!(
            !out.iter().any(|o| matches!(o, Out::Chat(chat::Event::User { .. }))),
            "wake report must not emit a queued User bubble: {out:?}"
        );
        assert!(
            !out.iter().any(|o| matches!(
                o,
                Out::Agent(line) if line.contains("omp/follow_up")
                    || line.contains("omp/promote_queued_message")
                    || line.contains("session/cancel")
            )),
            "must never steer or cancel an active parent turn: {out:?}"
        );

        // 3. Pending Ask (`!self.asks.is_empty()`) -> held in `held_wakes` until the Ask is answered.
        out.clear();
        engine.permission(
            json!(99),
            &json!({
                "toolCall": {"toolCallId": "tc-1", "title": "Run git status"},
                "options": [
                    {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                    {"optionId": "deny", "name": "Deny", "kind": "reject_once"}
                ]
            }),
            &mut out,
        );
        assert_eq!(engine.asks.len(), 1);

        out.clear();
        let report3 = "[cursio] pane 9 (pi) failed in 5s: \"exit 1\" (read all of it: cursio read 9)";
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                background: 0,
                parent_pane: 1,
                child_pane: 9,
                child_name: Some("pi".into()),
                state: AgentState::Error,
                message: Some("exit 1".into()),
                ask: None,
                report: Some(report3.into()),
                waited: false,
            },
            &mut out,
        );
        // The report is still emitted immediately, but the user-role message is held in `held_wakes`.
        assert!(out.iter().any(|o| matches!(
            o,
            Out::Chat(chat::Event::Report { pane: 9, name, state: AgentState::Error, said }) if name == "pi" && said == "exit 1"
        )));
        assert_eq!(engine.held_wakes.len(), 1);
        assert_eq!(engine.queue.len(), 1, "report3 must not enter queue while Ask is open");

        // Answering the Ask flushes `held_wakes` into the queue behind the running turn without emitting `Event::User`.
        out.clear();
        engine.key(Key::Enter, &mut out);
        assert!(engine.asks.is_empty());
        assert!(engine.held_wakes.is_empty());
        assert_eq!(engine.queue.len(), 2);
        assert_eq!(engine.queue[1].text, report3);
        assert!(engine.queue[1].wake);
        assert!(
            !out.iter().any(|o| matches!(o, Out::Chat(chat::Event::User { .. }))),
            "flushing held_wakes must not emit Event::User: {out:?}"
        );
    }

    #[test]
    fn stop_emits_dropped_queue_texts_in_order_once() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-stop-queue".into());
        engine.enter(Phase::Turn(1));

        let mut out = Vec::new();
        engine.said("first waiting".into(), Vec::new(), &mut out);
        engine.said("second waiting".into(), Vec::new(), &mut out);
        assert_eq!(engine.queue.len(), 2);

        out.clear();
        engine.cancel(&mut out);
        assert!(engine.queue.is_empty());
        let dropped_events: Vec<Vec<String>> = out
            .iter()
            .filter_map(|o| match o {
                Out::Chat(chat::Event::QueueDropped { texts, .. }) => Some(texts.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            dropped_events,
            vec![vec!["first waiting".to_string(), "second waiting".to_string()]],
            "Stop must emit QueueDropped once with both waiting texts in order"
        );
        let unqueued = out.iter().filter(|o| matches!(o, Out::Chat(chat::Event::Unqueued { at: 0 }))).count();
        assert_eq!(unqueued, 2);
        assert!(out.iter().any(|o| matches!(o, Out::Screen(s) if s.contains("2 messages that waited were dropped"))));
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    /// What a window is told at a Stop, as it is on the wire: the words of the messages that waited, and beside them the files that went along with
    /// each (b221). A Stop that gives no file back tells it as it always did, so that a window of an older build reads it.
    fn dropped_on_the_wire(out: &[Out]) -> Vec<serde_json::Value> {
        out.iter()
            .filter_map(|o| match o {
                Out::Chat(event @ chat::Event::QueueDropped { .. }) => Some(serde_json::to_value(event).unwrap()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn stop_gives_back_the_files_of_the_messages_that_waited_beside_their_words() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-stop-queue-files".into());
        engine.enter(Phase::Turn(1));

        let mut out = Vec::new();
        engine.said("first waiting".into(), Vec::new(), &mut out);
        engine.said("with a picture".into(), vec!["/p/shot.png".into(), "/p/note.md".into()], &mut out);
        engine.said(String::new(), vec!["/p/alone.png".into()], &mut out);
        assert_eq!(engine.queue.len(), 3);

        out.clear();
        engine.cancel(&mut out);
        assert!(engine.queue.is_empty());
        assert_eq!(
            dropped_on_the_wire(&out),
            vec![serde_json::json!({
                "t": "queue_dropped",
                "texts": ["first waiting", "with a picture", ""],
                "files": [[], ["/p/shot.png", "/p/note.md"], ["/p/alone.png"]],
            })],
            "one list of files for each message that waited, in the order of the words"
        );
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    #[test]
    fn a_stop_with_no_file_in_the_queue_tells_no_files_at_all() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-stop-queue-no-files".into());
        engine.enter(Phase::Turn(1));

        let mut out = Vec::new();
        engine.said("first waiting".into(), Vec::new(), &mut out);
        engine.said("second waiting".into(), Vec::new(), &mut out);
        out.clear();
        engine.cancel(&mut out);
        assert_eq!(
            dropped_on_the_wire(&out),
            vec![serde_json::json!({"t": "queue_dropped", "texts": ["first waiting", "second waiting"]})],
            "it is the message that was told before the files were: the same bytes"
        );
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    /// The texts that a Stop gave back, in the order the events told them, and the files that went with each.
    fn given_back(out: &[Out]) -> (Vec<String>, Vec<Vec<String>>) {
        let (mut texts, mut files) = (Vec::new(), Vec::new());
        for o in out {
            if let Out::Chat(chat::Event::QueueDropped { texts: more, files: with, .. }) = o {
                files.extend((0..more.len()).map(|n| with.get(n).cloned().unwrap_or_default()));
                texts.extend(more.iter().cloned());
            }
        }
        (texts, files)
    }

    #[test]
    fn a_stop_that_gives_back_more_than_a_window_takes_tells_it_in_several_events_and_loses_none() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-stop-queue-big".into());
        engine.enter(Phase::Turn(1));

        let big = |letter: &str| letter.repeat(30 * 1024);
        let mut out = Vec::new();
        engine.said(big("a"), Vec::new(), &mut out);
        engine.said(big("b"), vec!["/p/shot.png".into()], &mut out);
        engine.said(big("c"), Vec::new(), &mut out);
        engine.said("last".into(), Vec::new(), &mut out);
        assert_eq!(engine.queue.len(), 4);

        out.clear();
        engine.cancel(&mut out);
        let events = dropped_on_the_wire(&out);
        assert!(events.len() >= 2, "three messages of 30 KB are more than one event holds: {} event(s)", events.len());
        for event in &events {
            // What a window takes is `osc::REPORT_LIMIT` bytes for the whole report: the event is well inside it.
            assert!(event.to_string().len() < crate::osc::REPORT_LIMIT, "{} bytes", event.to_string().len());
        }
        let (texts, files) = given_back(&out);
        assert_eq!(texts, [big("a"), big("b"), big("c"), "last".to_string()], "every message, whole, in the order they waited");
        assert_eq!(files, [vec![], vec!["/p/shot.png".to_string()], vec![], vec![]], "the files stay with their message");
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    #[test]
    fn one_message_that_is_more_than_an_event_by_itself_is_given_back_whole_in_pieces() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-stop-queue-monster".into());
        engine.enter(Phase::Turn(1));

        // Quotes and new lines take two bytes each as JSON: the text is more than 64 KiB there although it is 90,000 characters.
        let monster = "say \"it\"\nagain ".repeat(6000);
        let mut out = Vec::new();
        engine.said(monster.clone(), vec!["/p/note.md".into()], &mut out);
        out.clear();
        engine.cancel(&mut out);
        let mut log = chat::ChatLog::default();
        for event in dropped_on_the_wire(&out) {
            assert!(event.to_string().len() < crate::osc::REPORT_LIMIT, "{} bytes", event.to_string().len());
            log.apply(serde_json::from_value(event).unwrap());
        }
        let drafts: Vec<_> = log.dropped_queue.iter().flat_map(|(_, messages)| messages).collect();
        assert_eq!(drafts.len(), 1, "the composer inserts a blank line between messages, never between pieces");
        assert_eq!(drafts[0].text, monster);
        assert_eq!(drafts[0].files, ["/p/note.md"]);
        let (texts, files) = given_back(&out);
        assert!(texts.len() > 1, "it is told in more than one text");
        assert_eq!(texts.concat(), monster, "no word of it is lost");
        assert_eq!(files[0], ["/p/note.md"], "its file stays with the first of them");
        assert!(files[1..].iter().all(Vec::is_empty));
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    #[test]
    fn what_a_stop_gave_back_is_not_kept_to_be_told_again_to_a_window_that_comes_later() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-stop-queue-late".into());
        engine.enter(Phase::Turn(1));
        let mut out = Vec::new();
        engine.said("first".into(), Vec::new(), &mut out);
        engine.said("second".into(), Vec::new(), &mut out);
        out.clear();
        engine.cancel(&mut out);
        let (texts, _) = given_back(&out);
        assert_eq!(texts, ["first", "second"], "the window that is there is told what came back");
        // A window that is told the Thread again (one that comes later, or this one after its link was cut) would put the words into its field a second time.
        assert!(!engine.chat.kept.iter().any(|event| matches!(event, chat::Event::QueueDropped { .. })), "it is no part of what is kept");
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    #[test]
    fn words_that_an_extension_put_in_the_field_are_not_kept_to_be_told_again_to_a_window_that_comes_later() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        let mut out = Vec::new();
        engine.window(&mut out, chat::Event::EditorText { text: "/review ".into() });
        assert!(
            out.iter().any(|o| matches!(o, Out::Chat(chat::Event::EditorText { text }) if text == "/review ")),
            "the window that is there is told the words"
        );
        // A window that is told the Thread again would set the field to them a second time, over what the person has written since.
        assert!(!engine.chat.kept.iter().any(|event| matches!(event, chat::Event::EditorText { .. })), "they are no part of what is kept");
    }

    #[test]
    fn thread_child_takes_pasted_prompts_escape_cancel_and_pasted_permission_answers() {
        let mut opts = parse_args(&["pi".to_string()], true, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);

        // 1. Pasted prompt while session is still opening queues and starts once ready.
        let mut out = Vec::new();
        engine.start(&mut out);
        out.clear();
        engine.key(Key::Paste("Inspect Cargo.toml".into()), &mut out);
        engine.key(Key::Enter, &mut out);
        assert_eq!(engine.queue.len(), 1);
        assert_eq!(engine.queue[0].text, "Inspect Cargo.toml");

        out.clear();
        engine.session_ready(json!({"sessionId": "s-child"}), &mut out);
        assert!(matches!(engine.phase, Phase::Turn(_)));
        assert!(out.iter().any(|o| matches!(o, Out::Agent(line) if line.contains("Inspect Cargo.toml"))));

        // 2. Pasted follow-up while working queues behind the active turn.
        out.clear();
        engine.key(Key::Paste("Follow up".into()), &mut out);
        engine.key(Key::Enter, &mut out);
        assert_eq!(engine.queue.len(), 1);
        assert_eq!(engine.queue[0].text, "Follow up");

        // 3. Permission ask answered by pasted option number or label from family_bar (`reply_to`).
        out.clear();
        engine.permission(
            json!(77),
            &json!({
                "toolCall": {"toolCallId": "tc-perm", "title": "Read Cargo.toml"},
                "options": [
                    {"optionId": "allow", "name": "Allow once", "kind": "allow_once"},
                    {"optionId": "deny", "name": "Reject", "kind": "reject_once"}
                ]
            }),
            &mut out,
        );
        assert_eq!(engine.asks.len(), 1);

        out.clear();
        engine.key(Key::Paste("1".into()), &mut out);
        engine.key(Key::Enter, &mut out);
        assert!(engine.asks.is_empty(), "pasted option number should settle the ask");
        assert!(out.iter().any(|o| matches!(o, Out::Agent(line) if line.contains("\"optionId\":\"allow\""))));
        assert!(out.iter().any(|o| matches!(o, Out::Chat(chat::Event::Answered { ok: true, .. }))));

        // 4. Escape in Phase::Turn cancels the active turn (used by `FamilyStop` / `interrupt_pane`).
        out.clear();
        engine.key(Key::Esc, &mut out);
        assert!(engine.cancelling.is_some());
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    /// A pasted `yes` answers a permission with the offer that allows just this, as `--approve all` does (`Ask::allowing`), wherever the agent lists it: an
    /// agent that lists `Always Allow` first (Claude Code's adapter does) is not answered with the grant that stays for good by a word that meant this once. Where
    /// the only offer that allows is the one for good, it is that one; a pasted `no` takes the refusal of this one before the refusal for good.
    #[test]
    fn a_pasted_yes_allows_once_wherever_the_agent_lists_that_offer() {
        let mut opts = parse_args(&["pi".to_string()], true, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        let mut out = Vec::new();
        engine.start(&mut out);
        engine.session_ready(json!({"sessionId": "s-yes"}), &mut out);
        let offer = |id: &str, name: &str, kind: &str| json!({"optionId": id, "name": name, "kind": kind});
        let cases = [
            ("yes", vec![offer("always", "Always Allow", "allow_always"), offer("once", "Allow", "allow_once"), offer("deny", "Reject", "reject_once")], "once"),
            ("allow", vec![offer("always", "Always Allow", "allow_always"), offer("once", "Allow", "allow_once"), offer("deny", "Reject", "reject_once")], "once"),
            ("yes", vec![offer("always", "Always Allow", "allow_always"), offer("deny", "Reject", "reject_once")], "always"),
            ("no", vec![offer("never", "Always Reject", "reject_always"), offer("deny", "Reject", "reject_once"), offer("once", "Allow", "allow_once")], "deny"),
        ];
        for (at, (pasted, options, taken)) in cases.into_iter().enumerate() {
            out.clear();
            engine.permission(json!(90 + at), &json!({"toolCall": {"toolCallId": format!("tc-yes-{at}"), "title": "Read Cargo.toml"}, "options": options}), &mut out);
            assert_eq!(engine.asks.len(), 1, "case {at}: the permission is put to the person");
            out.clear();
            engine.key(Key::Paste(pasted.into()), &mut out);
            assert!(engine.asks.is_empty(), "case {at}: a pasted {pasted} settles the ask");
            assert!(
                out.iter().any(|o| matches!(o, Out::Agent(line) if line.contains(&format!("\"optionId\":\"{taken}\"")))),
                "case {at}: a pasted {pasted} is answered with the offer {taken}"
            );
        }
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }

    #[test]
    fn waited_subagent_wake_emits_note_and_status_without_delivering_wake_prompt() {
        let mut opts = parse_args(&["claude".to_string()], false, false, 80).unwrap();
        opts.chat = true;
        let mut engine = Engine::new(opts);
        engine.session = Some("s-waited".into());
        engine.enter(Phase::Idle);

        // 1. `waited: true` on `Waiting` emits the Note and updates `Waiting` status, but does NOT start a turn or queue a report.
        let mut out = Vec::new();
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                background: 0,
                parent_pane: 50,
                child_pane: 51,
                child_name: Some("worker-w".into()),
                state: AgentState::Waiting,
                message: Some("Needs approval".into()),
                ask: Some("Allow bash?".into()),
                report: Some("[cursio] pane 51 (worker-w) needs input".into()),
                waited: true,
            },
            &mut out,
        );
        assert_eq!(engine.phase, Phase::Idle, "waited wake must not start a turn");
        assert!(engine.queue.is_empty(), "waited wake must not queue a prompt");
        assert!(out.iter().any(|o| matches!(o, Out::Chat(chat::Event::Report { .. }))));
        assert!(out.iter().any(|o| matches!(o, Out::Told(Told { state: Some(AgentState::Waiting), .. }))));
        assert!(!out.iter().any(|o| matches!(o, Out::Agent(line) if line.contains("session/prompt"))));

        // 2. `waited: true` on `Done` while parent is in a turn emits the Note and does NOT queue a wake report.
        engine.enter(Phase::Turn(1));
        out.clear();
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                background: 0,
                parent_pane: 50,
                child_pane: 51,
                child_name: Some("worker-w".into()),
                state: AgentState::Done,
                message: Some("All done".into()),
                ask: None,
                report: Some("[cursio] pane 51 (worker-w) finished in 4s".into()),
                waited: true,
            },
            &mut out,
        );
        assert!(engine.queue.is_empty(), "waited Done wake must not queue behind active turn");
        assert!(out.iter().any(|o| matches!(o, Out::Chat(chat::Event::Report { .. }))));

        // 3. `waited: false` on `Done` queues the wake report as before.
        out.clear();
        engine.on_subagent_wake(
            crate::wire::SubagentWake {
                background: 0,
                parent_pane: 50,
                child_pane: 52,
                child_name: Some("worker-u".into()),
                state: AgentState::Done,
                message: Some("Unwaited done".into()),
                ask: None,
                report: Some("[cursio] pane 52 (worker-u) finished in 5s".into()),
                waited: false,
            },
            &mut out,
        );
        assert_eq!(engine.queue.len(), 1, "unwaited Done wake should queue wake report");
        crate::asked::clear_subagent_asks_for(50);
        crate::scrollsave::clear_queue_in(&crate::config::data_dir(), &engine.queue_keys());
    }
}
