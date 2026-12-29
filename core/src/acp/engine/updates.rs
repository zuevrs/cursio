use super::*;
use crate::vendors::reword::{Earlier, HelperFrame};

/// What the engine made of the words that a card said of a frame (`Engine::helper_frame_taken`).
enum Taken {
    /// The frame is told as it is, or as this one (the card worded it in the shape that every agent's is), and the card of its call has this quiet fact where the card said one.
    Told(Option<Value>, Option<String>),
    /// The frame was a word of a helper's life and no call: it is told in the roster and in the card of the call that began the helper, and says nothing more.
    Spent,
}

/// Where an agent that names an exchange from Cursio's own note (Hermes Agent, Devin) is with the summary that it gives of the exchange (`learn_title`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum NoteSummary {
    /// The agent has not shown that it names from the note, or its summary has come, or none will: the next name is a name.
    #[default]
    NotDue,
    /// The agent gave the start of the note as the name of the turn that is at work, or before any turn of this session has ended. Whether a summary follows is known when that turn ends
    /// (`note_summary_after_turn`); a name that comes before is held, as one that comes after a good end is.
    Naming,
    /// The turn ended well: the summary is on its way, and the next name, whenever it comes, is that and names no work.
    Due,
}

/// How many of the messages that the agent says it holds behind its turn (omp's `queue_update`) are read from one list and kept in the Thread's queue. A
/// person has a few waiting; a list of thirty thousand was five seconds of work, each message compared with every one before it, and a Thread of rows that
/// nobody had written. What is past the bound is left out, as the asks that wait past `MOST_WAITING_ASKS` are.
const MOST_AGENT_QUEUED: usize = 100;

/// How many names of the commands that a person began a turn with are kept to tell a title that is only a command (`note_command_typed`).
const MOST_TYPED_COMMANDS: usize = 16;

impl Engine {
    // ---- what the agent sends

    pub(super) fn agent(&mut self, message: Message, out: &mut Vec<Out>) {
        // A rejected load still owns the wire until the next request.
        // Late history and tool requests cannot belong to that next attempt.
        if self.stays || self.retry_at.is_some() {
            match &message {
                Message::Notice { method, .. } if method == "session/update" => return,
                Message::Request { id, .. } => {
                    out.push(Out::Agent(refuse(id, REQUEST_CANCELLED, "session unavailable")));
                    return;
                }
                _ => {}
            }
        }
        // Whether the agent has said or done anything since the turn was sent: a turn that has is not sent again (`retry`).
        self.note_what_agent_did(&message);
        self.own_log_heard(&message);
        if let Message::Request { id, method, .. } = &message {
            crate::host::strict_heard(id, method);
        }
        // What the agent asks of the window to carry out a tool of its turn waits for the snapshot of the turn's start, if it is still being made:
        // it is read below when the snapshot is made (`keep_holds_ask`, `start_polled`).
        let Some(message) = self.keep_holds_ask(message) else {
            return;
        };
        self.agent_said(message, out);
    }

    /// What the agent said, read: the answers, the updates, and what it asks of the window.
    pub(super) fn agent_said(&mut self, message: Message, out: &mut Vec<Out>) {
        match message {
            Message::Response { id, result } => self.answered(&id, result, out),
            Message::Notice { method, params } => match method.as_str() {
                "session/update" => self.updated(&params, out),
                // The bridge of the process that a Stop of a Thread of dsh over its SDK began says that it starts, and that its server is open or was given up on (`second_start.rs`).
                crate::acp::dsh_sdk::RESTARTING => self.restart_began(out),
                crate::acp::dsh_sdk::OPEN => self.restart_over(),
                // The agent took a request of its own back (a question it no longer waits for): its card is taken away (`withdrawn.rs`).
                "$/cancel_request" => self.request_withdrawn(&params, out),
                // An agent that says it stopped in the middle of a turn that the person began with its sign-out (`logout_note.rs`).
                super::logout_note::STOPPED => self.learn_stopped(&params),
                // An agent that tries again to reach its server says so once for each try (`reconnect.rs`).
                super::reconnect::RETRY => self.learn_retry(&params, out),
                _ => {
                    if let Some(action) = crate::vendors::handle_custom_rpc(self.vendor(), &method, None, &params) {
                        self.handle_vendor_rpc_action(None, &params, action, out);
                    }
                }
            },
            // An id that begins as the ids of the Thread's own questions do is the Thread's: the replies that go under one are given to a call of the
            // tool, so an agent's request under it would have its answer taken by a call, or be taken away in place of the card that has the id.
            Message::Request { id, .. } if id.as_str().is_some_and(|id| id.starts_with(super::tool_ask::ID_PREFIX)) => {
                out.push(Out::Agent(refuse(&id, crate::acp::wire::INVALID_REQUEST, "that id is the Thread's own: make the request under another")));
            }
            Message::Request { id, method, params } => match method.as_str() {
                "session/request_permission" => self.permission(id, &params, out),
                // What agents ask by the standard way of asking a user for words: a form.
                "elicitation/create" => self.elicit(id, &params, out),
                // The commands that the agent asks this program to run: refused as any method that is not done, unless the Thread told the agent that it runs them.
                "terminal/create" | "terminal/output" | "terminal/wait_for_exit" | "terminal/kill" | "terminal/release" => {
                    self.terminal_request(id, &method, &params, out)
                }
                other => {
                    if let Some(action) = crate::vendors::handle_custom_rpc(self.vendor(), other, Some(&id), &params) {
                        self.handle_vendor_rpc_action(Some(id), &params, action, out);
                    } else {
                        out.push(Out::Agent(refuse(
                            &id,
                            NO_SUCH_METHOD,
                            &format!("{other}: this client does not do that"),
                        )));
                    }
                }
            },
        }
    }

    /// The number of the request that an answer is for. An agent that echoes the id as text (`"2"` where `2` was sent) is read as if it had sent the number, for a request that
    /// was given a number is the one that the answer is for; and only a text that is a number as it is written, and one that this program sent (`next_id`): `"02"`, `"+2"`, `"x"` and
    /// a number that was never sent are no id of ours, and an answer under one is left as it always was.
    fn answered_id(&self, id: &Value) -> Option<u64> {
        if let Some(number) = id.as_u64() {
            return Some(number);
        }
        let text = id.as_str()?;
        let number: u64 = text.parse().ok()?;
        (number.to_string() == text && (1..=self.ids).contains(&number)).then_some(number)
    }

    fn answered(&mut self, id: &Value, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        let Some(id) = self.answered_id(id) else {
            if id.is_null()
                && let Err(failure) = result
            {
                self.answered_to_nobody(failure, out);
            }
            return;
        };
        if let Some(change) = self.changes.remove(&id) {
            // A change that was taken back for want of an answer (`take_back_unanswered`) is answered late, once, and only said if it was done.
            if change.taken_back {
                self.changed_late(&change, result, out);
            } else {
                let edit = self.task_edit_wait.as_ref().is_some_and(|(call, _)| *call == id);
                if edit {
                    let same = self.task_edit_wait.as_ref().is_some_and(|(_, session)| self.session.as_ref() == Some(session));
                    let confirmed = result.as_ref().is_ok_and(|answer| {
                        if self.older.iter().any(|(key, method)| key == &change.id && *method == "session/set_mode") && answer.get("configOptions").is_none() {
                            return true;
                        }
                        settings_of(answer.get("configOptions")).iter().any(|setting| setting.id == change.id && setting.current == change.value)
                    });
                    if !same || !confirmed {
                        return self.edit_mode_refused(out);
                    }
                }
                self.hold_if_stale(&change, &result);
                // What a refused change leaves to a newer one of the setting, and what a taken one leaves to an older one, is said in `session.rs`.
                let taken = result.is_ok();
                let chip = if taken { None } else { self.give_way_to_newer_changes(id, &change.id, &change.before, &change.value) };
                self.changed(&change.id, chip.as_deref().unwrap_or(&change.before), &change.value, result, out);
                if taken {
                    self.older_changes_follow(id, &change.id);
                }
                if edit {
                    self.task_edit_wait = None;
                    self.window(out, chat::Event::Hello { who: self.who.clone(), cwd: tidy_home(&self.opts.cwd), ready: true, session: self.session.clone() });
                    self.next(out);
                }
            }
            return;
        }
        // The answer to a request for an action on the agent's goal (`air_updates.rs`).
        if let Some(pos) = self.air_goal_calls.iter().position(|(call, _)| *call == id) {
            let (_, action) = self.air_goal_calls.remove(pos);
            self.air_goal_answered(&action, result, out);
            return;
        }
        // The answer to a request to stop a background task (`air_updates.rs`).
        if let Some(pos) = self.air_stop_calls.iter().position(|(call, _)| *call == id) {
            let (_, task) = self.air_stop_calls.remove(pos);
            self.air_task_stop_answered(&task, result, out);
            return;
        }
        if let Some(pos) = self.pending_steers.iter().position(|s| s.id == id) {
            let steer = self.pending_steers.remove(pos);
            match result {
                Ok(result) => self.steer_answered(steer, &result, out),
                Err(failure) if failure.code == crate::codex_bridge::STEER_UNCONFIRMED => self.unanswered_steer(steer, &failure.said(), out),
                Err(failure) => {
                    // An agent that has no such method is not asked for it again in this run, and the window is told (`said.rs`). An answer that is another failure may pass, and is not that.
                    if failure.code == crate::acp::wire::NO_SUCH_METHOD {
                        self.tell_refused(crate::vendors::session_actions::Action::Steer, out);
                    }
                    self.fail_pending_steer(steer, &failure.said(), out)
                }
            }
            return;
        }
        // The rejected request still names the phase until the retry timer
        // issues a new id. It no longer owns a reply, including a null-id error.
        if self.stays || self.retry_at.is_some() {
            return;
        }
        match (self.phase, result) {
            (Phase::Init(mine), Ok(result)) if mine == id => self.initialized(result, out),
            (Phase::Init(mine), Err(failure)) if mine == id => {
                self.fatal(format!("the agent did not start: {}", failure.said()), out);
            }
            (Phase::Auth(_), result) => self.authentication_reply(id, result, out),
            (Phase::Session(mine), Ok(result)) if mine == id => {
                self.session_ready(result, out);
                self.swap_done(out);
            }
            (Phase::Session(mine), Err(failure)) if mine == id && self.swap.is_some() => self.swap_not_opened(failure, out),
            (Phase::Session(mine), Err(failure)) if mine == id => self.session_failed(failure, out),
            (Phase::Turn(mine), result) if mine == id => self.turn_over(result, out),
            // Only a tracked steer (above) or a session update can identify
            // the active turn. Late load and prompt replies belong to neither.
            _ => {}
        }
    }

    /// An error that is answered with `"id": null`. JSON-RPC 2.0 has an agent that could not read which request it was given (a line it could not parse, a request it found
    /// invalid) answer so, and the answer names none of the Thread's requests, so the one it was about is never answered and waits for its timer to end it (`start_given_up`,
    /// `session_within`, `SIGN_IN_WITHIN`) with none of the agent's words said. When the one request that is open is a start, a sign-in or the opening of the session, the
    /// error can only be about it, and it ends as if the agent had named it. A turn has no timer and a Stop of its own, and an agent that answers a notice of ours that it does not know
    /// (`session/cancel`) with the same words must not end the turn that goes on, and with more than one request open which of them it was is not known: both are left as they were.
    fn answered_to_nobody(&mut self, failure: Failure, out: &mut Vec<Out>) {
        let (Phase::Init(id) | Phase::Auth(id) | Phase::Session(id)) = self.phase else {
            return;
        };
        let others = self.changes.len() + self.air_goal_calls.len() + self.air_stop_calls.len() + self.pending_steers.len();
        if others == 0 {
            self.answered(&Value::from(id), Err(failure), out);
        }
    }

    /// What the engine said to the agent was not written, for the agent does not read (`Ev::NotRead`). A request that it was is
    /// answered as if the agent had failed it, which is shown as any failure is, and nothing waits for what it would have said;
    /// an answer to a request of the agent's, or a notice, has nobody who waits for an answer, and is left out. The pane says it
    /// once, whatever number of lines are left out after.
    pub(super) fn not_read(&mut self, line: &str, out: &mut Vec<Out>) {
        let words = "the agent does not read what is said to it";
        if !self.not_read_said {
            self.not_read_said = true;
            let shown = format!("{} {words}", self.look.red("\u{2717}"));
            self.note(out, &shown);
            self.window(out, chat::Event::Note { text: words.to_string(), bad: true });
        }
        let Ok(said) = serde_json::from_str::<Value>(line) else {
            return;
        };
        if said.get("method").is_none() {
            return;
        }
        if let Some(id) = said.get("id").filter(|id| !id.is_null()) {
            self.answered(id, Err(Failure { code: INTERNAL_ERROR, message: words.to_string(), data: None }), out);
        }
    }

    /// A message of omp that was longer than its bound (`omp_rpc::MAX_RPC_LINE_BYTES`) was left out: it reached the engine as talk, for it is no
    /// frame (`Ev::Noise`). The Thread says so in one line for a turn, whatever number of them come, as it does for the tool calls that a turn
    /// left out (`MOST_TOOLS`). The row of the tool whose end it was is not changed by this.
    pub(super) fn frame_left_out(&mut self, out: &mut Vec<Out>) {
        self.transcript.left_out_frames += 1;
        if self.transcript.left_out_frames == 1 {
            self.window(out, chat::Event::Note { text: omp_rpc::left_out_words(), bad: false });
        }
    }

    /// A note that the agent's own words make (a notice, a compaction that ended, a link it opens, what an extension says before a turn): a row of
    /// the Thread up to `MOST_NOTES` in a turn, then one line that says the rest are left out, then nothing (`Transcript::count_note`). A note that
    /// the engine makes of what happened (a failed change, an end, a sign-in) is its own and is not counted: it is never a flood.
    pub(super) fn agent_note(&mut self, text: String, bad: bool, out: &mut Vec<Out>) {
        match self.transcript.count_note(bad) {
            Counted::Row => self.window(out, chat::Event::Note { text, bad }),
            Counted::LeftOutLine => self.window(out, chat::Event::Note { text: notes_left_out_words(), bad: false }),
            Counted::Nothing => {}
        }
    }

    pub(super) fn updated(&mut self, params: &Value, out: &mut Vec<Out>) {
        let Some(update) = params.get("update") else {
            return;
        };
        // A kind of update that nothing here has a name for is dropped below with no sign of it: it is counted by name and told to the window's log (`unheard.rs`).
        self.kind_heard(update);
        if matches!(text(update, "sessionUpdate"), Some("agent_message_chunk" | "agent_thought_chunk"))
            && !text(params, "sessionId").is_some_and(|id| self.session.as_deref().is_some_and(|mine| mine != id))
            && !self.accepts_chunk(params, update)
        {
            return;
        }
        // The conversation that a woken agent tells again is not told again: the window has every row (`asleep.rs`).
        if self.swallows(update) {
            return;
        }
        // What the agent says of the effect of a command that it answered with nothing ends the wait for it (`late_state.rs`).
        self.late_heard(params, update);
        if self.is_replaying()
            && let Some(total) = params
                .get("total")
                .or_else(|| update.get("total"))
                .or_else(|| update.get("_meta").and_then(|meta| meta.get("total")))
                .and_then(Value::as_u64)
            && total > 0
            && self.chat.loading != Some(chat::Event::Loading { total })
        {
            self.window(out, chat::Event::Loading { total });
        }
        let mut child_session: Option<&str> = None;
        // The session of a call that the Thread holds because its ask was put to the person, where nothing of that session is a helper that the Thread knows (`holds_asked_call`).
        let mut unknown_session = false;
        if let (Some(mine), Some(theirs)) = (self.session.as_deref(), text(params, "sessionId"))
            && mine != theirs
        {
            let standard = theirs.starts_with(&format!("{mine}:subagent:"));
            let known_child = self.knows_session(mine, theirs);
            // What an unknown session says is left out, except of a call whose ask the Thread showed (Grok's goal helper asks in a session of its own and says nothing else of itself): that call has its row,
            // and what the agent says of it is what ends the row.
            if !known_child && !self.holds_asked_call(update) {
                return;
            }
            unknown_session = !known_child;
            // A child's options are its own: its model is the label of its card, and the rest of them is not the Thread's (`child_model`).
            if text(update, "sessionUpdate") == Some("config_option_update") {
                self.child_model(theirs, update, out);
                return;
            }
            // What a Codex helper says on the session of its own is held as rows of its card (`child_words`); a call of its own ends what it said before it.
            if standard {
                match text(update, "sessionUpdate") {
                    Some("agent_message_chunk" | "agent_thought_chunk") => {
                        self.child_words(theirs, update, out);
                        return;
                    }
                    Some("tool_call") => self.child_words_said(theirs, out),
                    _ => {}
                }
            }
            // What a helper of a session of its own says and thinks is rows of its card (`helper_chunks.rs`); the brief that it was sent with is the card's own words already, and says which call that is.
            match text(update, "sessionUpdate") {
                Some("agent_message_chunk" | "agent_thought_chunk") => {
                    self.helper_chunk(theirs, update, out);
                    return;
                }
                Some("user_message_chunk") => {
                    self.helper_brief(theirs, update);
                    return;
                }
                _ => {}
            }
            if !matches!(
                text(update, "sessionUpdate"),
                Some("tool_call" | "tool_call_update" | "subagent_spawned" | "subagent_state_update" | "subagent_update")
            ) {
                return;
            }
            // The words that stood before a call of the helper are told before it.
            if text(update, "sessionUpdate") == Some("tool_call") {
                self.helper_said(theirs, out);
            }
            child_session = Some(theirs);
        }
        // A Codex helper that is idle says no more: what it had open is its words now, and goes before the end of its card, with the last words of a flood that the card had no room for.
        if text(update, "sessionUpdate") == Some("subagent_update")
            && update.get("state").and_then(|state| text(state, "state")) == Some("idle")
            && let Some(child) = text(update, "sessionId")
        {
            self.child_words_closed(child, out);
            // What a helper that tells its words as whole messages had open (dsh's) is said with its end: nothing else ends the last of them once the Thread's own turn is over.
            self.helper_said(child, out);
        }
        let current_reply = self.current_reply_source(params, update);
        // The turn that a message is steered into is the one of THIS session: another session's update, and a sub-agent's, tell the id of a turn of their own.
        if child_session.is_none()
            && matches!(self.phase, Phase::Turn(_))
            && let Some(turn_id) = text(params, "turnId")
                .or_else(|| text(update, "turnId"))
                .or_else(|| update.get("_meta").and_then(|meta| text(meta, "turnId")))
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            self.agent_turn_id = Some(turn_id.to_string());
        }
        let mut routed_update: Option<Value> = None;
        if let Some(parent_id) = child_session
            && !unknown_session
            && matches!(text(update, "sessionUpdate"), Some("tool_call" | "tool_call_update"))
            && child::parent_of(update).is_none()
            && let Some(mut obj) = update.as_object().cloned()
        {
            // The card of a helper that was named one (Cursor Agent's, by what it is for) is the call that began it, and a helper that has none is the session's own name.
            let card = self.transcript.helper_call(parent_id).unwrap_or(parent_id);
            obj.insert("parentToolCallId".to_string(), json!(card));
            routed_update = Some(Value::Object(obj));
        }
        let update = routed_update.as_ref().unwrap_or(update);
        // OpenCode 2 tells what a helper does on the session of the turn that began it, each update marked with the helper's session: the helper's own words are not the agent's and are no words of
        // the Thread, they are rows of the helper's card (`helper_chunks.rs`), its calls sit under the call that began it, and the last word of that call has the input that its first words said
        // (`Transcript::filled_in`).
        if let Some(helper) = child::helper_session_of(update) {
            match text(update, "sessionUpdate") {
                Some("agent_message_chunk" | "agent_thought_chunk") => {
                    self.helper_chunk(helper, update, out);
                    return;
                }
                // The words that stood before a call of the helper are told before it.
                Some("tool_call") => self.helper_said(helper, out),
                _ => {}
            }
        }
        let filled = self.transcript.filled_in(update);
        let update = filled.as_ref().unwrap_or(update);
        // The answer of Claude Code's `/list-agents` lists the person's other sessions with the folders they work in: the Thread tells the rest (`list_agents.rs`).
        let folderless = self.without_folders_of(update);
        let update = folderless.as_ref().unwrap_or(update);
        // What a card's program writes into the words of a result for the model's sake is not for the card of the call: the unified Cursor Agent's helper blocks (`result_without_marks`).
        let unmarked = self.vendor().and_then(|card| card.acp_quirks.result_without_marks(update));
        let update = unmarked.as_ref().unwrap_or(update);
        // The end of a write that a session which is loaded tells with words only, given the change that the agent's own record of the session keeps for it (`VendorAcpQuirks::replayed_change`).
        let recorded = if self.replaying && text(update, "sessionUpdate") == Some("tool_call_update") {
            self.session.as_deref().and_then(|session| self.vendor().and_then(|card| card.acp_quirks.replayed_change(session, update)))
        } else {
            None
        };
        // An end that stays as the agent told it because that record cannot be read here: the first of them gives the words that the Thread says once when the session is up (`record_missing`, told with the `Hello`).
        if self.replaying && recorded.is_none() && self.transcript.record_missing.is_none() && text(update, "sessionUpdate") == Some("tool_call_update") {
            let missing = self.vendor().and_then(|card| card.acp_quirks.replayed_record_missing(update));
            self.transcript.record_missing = missing;
        }
        let update = recorded.as_ref().unwrap_or(update);
        // The call that a session which is loaded tells by the name of its tool alone, given what the agent's own record of the session keeps of it (`VendorAcpQuirks::replayed_call`).
        let recalled = if self.replaying && text(update, "sessionUpdate") == Some("tool_call") {
            self.session.as_deref().and_then(|session| self.vendor().and_then(|card| card.acp_quirks.replayed_call(session, &self.opts.cwd, update)))
        } else {
            None
        };
        let update = recalled.as_ref().unwrap_or(update);
        // A call that hands work to a helper, and the words of a helper's life that are no call, as the card of an agent that words them in a way of its own says them (`helper_frame`).
        let (worded, fact) = match self.helper_frame_taken(update, out) {
            Taken::Spent => return,
            Taken::Told(worded, fact) => (worded, fact),
        };
        let update = worded.as_ref().unwrap_or(update);
        // A helper's context is not the context of the Thread that started it.
        if child_session.is_none() {
            self.learn_context_parts(update, out);
        }
        // The answer of `/mcp` to a login that a Thread cannot do says where it is done, at the turn's end (`mcp_sign_in.rs`).
        self.learn_mcp_sign_in(update);
        // A word or a call of an agent that begins turns by itself, with none open, begins one; what it says of one that is open keeps it open (`own_turn.rs`).
        if child_session.is_none() {
            self.own_turn_work(update, out);
        }
        // An agent that says no `usage_update` and says the count of tokens beside each update, with the window of its models (Grok), has its ring from them (`total_tokens.rs`). The count that a helper's
        // update says is the helper's own and is left out.
        if child_session.is_none() {
            self.learn_total_tokens(params, update, out);
        }
        // The line with which an agent's loop ends each wakeup (`VendorAcpQuirks::loop_end_word`) is no part of what it says (`own_turn.rs`).
        let carved = match self.without_loop_word(update) {
            own_turn::Carved::Whole => None,
            own_turn::Carved::Gone => return,
            own_turn::Carved::Words(words) => Some(words),
        };
        let update = carved.as_ref().unwrap_or(update);
        match text(update, "sessionUpdate") {
            Some("config_option_update") => {
                // Nothing in the list, over chips that stand, is not read until it is said twice in a row (`list_holds`).
                if self.holds_back_empty_options(update) {
                    return;
                }
                self.learn_settings(update, out);
                // omp has listed its models: a model that was asked for at the start is chosen now (`model_wait`).
                self.models_came(out);
                return;
            }
            Some("current_mode_update") => {
                if let Some(mode) = text(update, "currentModeId") {
                    self.mode_is(mode, out);
                }
                return;
            }
            Some("available_commands_update") => {
                self.learn_commands(update, out);
                return;
            }
            Some("usage_update" | "task_done") => {
                self.own_turn_usage();
                self.learn_usage(update, out);
                return;
            }
            Some("session_info_update") => {
                self.learn_title(update, out);
                self.learn_provider_retry(update, out);
                if update.get("usage").is_some() || update.get("_meta").and_then(|meta| meta.get("usage")).is_some() {
                    self.learn_usage(update, out);
                }
                // What an agent with the AIR extensions says besides: the goal of the session, what the person writes next, a record of a failure.
                self.air_updated(update, out);
                return;
            }
            // omp's `todo` tool says its list whole with its result, where the `plan` update has only the tasks, and its `task` tool says
            // the subagents it runs with the updates of its card: a window is told that besides what is drawn of them below. A plan that
            // has nothing in it is a list that was cleared.
            Some("tool_call" | "tool_call_update" | "todo_reminder" | "todo_state" | "subagent_progress" | "plan_update") => {
                self.learn_plan_of(update, out);
                // A wakeup or a cron that the agent made is something to come, and a Thread that has one is not let go of (`wakeups.rs`).
                self.learn_wakeups(update, out);
                // A call that ended while its permission still stands: the card goes (`overtaken.rs`).
                self.permission_overtaken(update, out);
            }
            // The removal of a plan that the Thread drew as a document takes no list of tasks away: the document is not one (`transcript::plan_document`).
            Some("plan_removed") if self.transcript.holds_document(text(update, "planId")) => {}
            // Nor does the removal of a helper's checklist take the agent's own list away: the Thread never drew it as the list (`transcript::is_helpers_plan`).
            Some("plan_removed") if super::super::transcript::is_helpers_plan(text(update, "planId")) => {}
            // Nor does the removal of a plan that the Thread has no checklist of: a removal for an unknown id is ignored (ACP, `transcript::is_unknown_plan`).
            Some("plan_removed") if self.transcript.is_unknown_plan(text(update, "planId")) => {}
            Some("todo_auto_clear" | "plan_removed") => {
                self.tell_todos(Vec::new(), out);
                self.plan_hold.begin();
                self.window(out, chat::Event::Plan { steps: Vec::new() });
            }
            Some("plan") if update.get("entries").and_then(Value::as_array).is_some_and(Vec::is_empty) => self.tell_todos(Vec::new(), out),
            // A helper in the standard form of subagent sessions: its card, its place in the roster and in the rail (`subagent_update.rs`).
            Some("subagent_update") => {
                self.subagent_update(update, child_session, out);
                return;
            }
            Some(kind @ ("subagent_spawned" | "async_task_spawned")) => {
                // An async task (a background shell, a workflow, a monitor, a turn that the agent runs by itself: `asyncTasks`, named in the card of the agent) is a
                // row of the roster and no row of the Thread: the call that began it has its card there already (`toolCallId`, and the one of a command that keeps
                // running is the very card that holds its output, with the task's id the same), and a second row of the kind of a child would take its place (b2482).
                let task = kind == "async_task_spawned";
                let told_id = text(update, "subagentId")
                    .or_else(|| text(update, "subagentSessionId"))
                    .or_else(|| text(update, "asyncTaskId"))
                    .or_else(|| text(update, "taskId"))
                    .or_else(|| text(update, "toolCallId"))
                    .or_else(|| text(update, "id"));
                let id = told_id.unwrap_or("subagent").to_string();
                // A helper that the agent did not name is `Subagent`; a background task that it did not name is left with no name at all, and the tray says that it has none, since the agent never
                // called it a subagent.
                let title = text(update, "title")
                    .or_else(|| text(update, "description"))
                    .or_else(|| text(update, "task"))
                    .or_else(|| text(update, "prompt"))
                    .or_else(|| text(update, "name"))
                    .unwrap_or(if task { "" } else { "Subagent" })
                    .to_string();
                let agent = text(update, "subagentType")
                    .or_else(|| text(update, "agentType"))
                    .or_else(|| text(update, "agent"))
                    .or_else(|| text(update, "name"))
                    .or_else(|| text(update, "taskType"))
                    .or_else(|| text(update, "type"))
                    .map(|name| cut(name, 200));
                // A helper of a helper is announced on the session of its parent and names no call (Codex's adapter does it so): the card it nests in is the one of that session, as the
                // standard form of a helper takes it (`subagent_update`), where it would have stood at the top of the Thread.
                let parent = text(update, "parentToolCallId")
                    .or_else(|| text(update, "toolCallId").filter(|tc| *tc != id))
                    .or(child_session.filter(|session| *session != id))
                    .map(str::to_string);
                // The roster is one event with every helper in it, and a window drops one of more than `osc::REPORT_LIMIT` bytes whole: what a helper
                // is called (above) and what it was sent to do are cut as the readers of a record of one cut them (`plan::snapshot_of`: 200 letters, 2,000).
                let sub = plan::Subagent {
                    id: id.clone(),
                    agent: agent.clone().unwrap_or_else(|| "subagent".to_string()),
                    description: cut(&title, MOST_STEP),
                    task: cut(&title, MOST_STEP),
                    status: plan::AgentStatus::Running,
                    parent_call: parent.clone(),
                    // It runs apart from the turn that began it and goes on when the turn is over: the window stops a helper that is not told to be one of those
                    // (`ChatLog::stop_subagents`), and this one would read as stopped while it works.
                    detached: task,
                    // What the frame says it can do: the tray draws the agent's own Stop only for a task whose frame said `canStop: true`, and says what kind it is as the agent calls it
                    // (`task` where it said none). A row with a kind is a background task of the agent's; a helper that runs apart (omp's) has none.
                    // A task that came with no id of the agent's own has none to be stopped by: the press would name a task that the agent never heard of.
                    can_stop: task && told_id.is_some() && update.get("canStop").and_then(Value::as_bool) == Some(true),
                    task_type: task.then(|| text(update, "taskType").map_or_else(|| "task".to_string(), |kind| cut(kind, 40))),
                    output_file: task.then(|| text(update, "outputFilePath").filter(|path| !path.trim().is_empty()).map(|path| cut(path, 500))).flatten(),
                    ..plan::Subagent::default()
                };
                if self.chat.roster.told_by_task(&id, vec![sub]) {
                    let items = self.chat.roster.agents().to_vec();
                    self.window(out, chat::Event::Subagents { items });
                }
                if !task {
                    self.show(
                        Draw::Began {
                            id: id.clone(),
                            title: title.clone(),
                            kind: "subagent".to_string(),
                            parent,
                            agent: agent.clone(),
                            args: None,
                        },
                        out,
                    );
                }
                let note = crate::wire::SubagentNote {
                    id,
                    name: agent,
                    task: Some(title).filter(|title| !title.is_empty()),
                    activity: None,
                    done: false,
                };
                self.tell(Told { subagent: Some(note), ..Told::default() }, out);
                return;
            }
            Some(kind @ ("subagent_state_update" | "async_task_state_update" | "async_task_progress")) => {
                let task = kind != "subagent_state_update";
                let progress = kind == "async_task_progress";
                let id = text(update, "subagentId")
                    .or_else(|| text(update, "subagentSessionId"))
                    .or_else(|| text(update, "asyncTaskId"))
                    .or_else(|| text(update, "taskId"))
                    .or_else(|| text(update, "toolCallId"))
                    .or_else(|| text(update, "id"))
                    .unwrap_or("subagent")
                    .to_string();
                let known = self.chat.roster.agents().iter().find(|a| a.id == id);
                let known_title = known.map(|a| a.description.clone()).filter(|s| !s.is_empty());
                let known_agent = known.map(|a| a.agent.clone()).filter(|s| !s.is_empty());
                let was = known.map(|a| a.status);
                // What an async task says is of one that its spawn told: the bridge holds the updates of a task until the spawn is out, and a word of a task that the
                // window was never told of would be a row that nothing ends, which keeps the agent awake for good. A word of progress carries only what changed (a
                // description, a summary, the tool it is at), never a state, and one that comes after the end does not bring the task back (b2482).
                if task && (was.is_none() || (progress && was.is_some_and(plan::AgentStatus::is_over))) {
                    return;
                }
                let status = if progress { "running" } else { text(update, "status").or_else(|| text(update, "state")).unwrap_or("running") };
                let summary = text(update, "summary").or_else(|| text(update, "error")).or_else(|| text(update, "output"));
                let title = text(update, "title")
                    .or_else(|| text(update, "description"))
                    .or_else(|| text(update, "task"))
                    .map(str::to_string)
                    .or(known_title)
                    .or_else(|| summary.map(str::to_string))
                    .or_else(|| text(update, "activity").map(str::to_string))
                    .unwrap_or_else(|| if task { String::new() } else { "Subagent".to_string() });
                let activity = summary
                    .or_else(|| text(update, "activity"))
                    .or_else(|| text(update, "description"))
                    .map(str::to_string)
                    .unwrap_or_else(|| title.clone());
                let agent = text(update, "subagentType")
                    .or_else(|| text(update, "agentType"))
                    .or_else(|| text(update, "agent"))
                    .or_else(|| text(update, "name"))
                    .map(|name| cut(name, 200))
                    .or(known_agent);
                let done = matches!(status, "completed" | "done" | "failed" | "cancelled" | "canceled" | "stopped" | "error");
                let agent_status = match status {
                    "completed" | "done" => plan::AgentStatus::Completed,
                    "failed" | "error" => plan::AgentStatus::Failed,
                    "cancelled" | "canceled" | "stopped" => plan::AgentStatus::Aborted,
                    _ => plan::AgentStatus::Running,
                };
                // What is over does not begin again for a late word that says it runs; a word of progress leaves the state as it is.
                if task && was.is_some_and(plan::AgentStatus::is_over) && !agent_status.is_over() {
                    return;
                }
                let agent_status = if progress { was.unwrap_or(agent_status) } else { agent_status };
                let sub = plan::Subagent {
                    id: id.clone(),
                    agent: agent.clone().unwrap_or_else(|| "subagent".to_string()),
                    description: cut(&title, MOST_STEP),
                    task: cut(&title, MOST_STEP),
                    status: agent_status,
                    detached: task,
                    ..plan::Subagent::default()
                };
                if self.chat.roster.told_by_task(&id, vec![sub]) {
                    let items = self.chat.roster.agents().to_vec();
                    self.window(out, chat::Event::Subagents { items });
                }
                if done && !task {
                    let ok = !matches!(status, "failed" | "error");
                    // What a card shows of what a tool printed is its first lines and its last, and how many are between (`transcript::cap`): all of a
                    // summary was an event of any size, and a window drops one of more than `osc::REPORT_LIMIT` bytes whole, so the row never ended.
                    let details = super::super::transcript::cap(
                        summary
                            .into_iter()
                            .flat_map(str::lines)
                            .filter(|line| !line.trim().is_empty())
                            .map(|line| Detail::Output(cut(line, MOST_LINE)))
                            .collect(),
                    );
                    self.show(Draw::Ended { id: id.clone(), title: title.clone(), ok, details, printed: None }, out);
                }
                // The end of a job that its call never ends (a command that a helper put in the background, for the agents whose card says so) is the end of the call's row: the roster is the only word that says
                // the command is over, and the row would turn for good.
                if done
                    && task
                    && matches!(agent_status, plan::AgentStatus::Completed | plan::AgentStatus::Failed)
                    && let Some(call) = text(update, "toolCallId")
                    && self.vendor().is_some_and(|card| card.acp_quirks.task_end_ends_its_call())
                {
                    for draw in self.transcript.end_call(call, agent_status == plan::AgentStatus::Completed) {
                        self.show(draw, out);
                    }
                }
                let note = crate::wire::SubagentNote {
                    id,
                    name: agent,
                    task: Some(title).filter(|title| !title.is_empty()),
                    activity: (!done && !activity.is_empty()).then_some(activity),
                    done,
                };
                self.tell(Told { subagent: Some(note), ..Told::default() }, out);
                return;
            }
            Some("compaction_update") => {
                let status = text(update, "status").or_else(|| text(update, "phase")).unwrap_or_default();
                if child_session.is_some() { return }
                let stage = compaction::Stage::of(status);
                if stage == compaction::Stage::Succeeded {
                    let before = update.get("tokensBefore").and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)));
                    let after = update.get("tokensAfter").and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.round() as u64)));
                    let note = match (before, after) {
                        (Some(b), Some(a)) => format!("compacted: {} -> {}", omp_rpc::compact_tokens(b), omp_rpc::compact_tokens(a)),
                        (Some(b), None) => format!("compacted: {}", omp_rpc::compact_tokens(b)),
                        // The numbers that an agent with the AIR extensions says (`contextCompaction`); none, and the row is what it always was.
                        _ => match air::compaction_of(update) {
                            Some(numbers) => numbers.words(),
                            None => text(update, "summary").filter(|s| !s.is_empty()).unwrap_or("Context compacted").to_string(),
                        },
                    };
                    self.agent_note(note, false, out);
                } else if stage == compaction::Stage::Failed {
                    // A compaction that failed left the context as full as it was, and the agent may refuse the next message for it: say so, in the red of
                    // a thing that failed, with the agent's reason when it gives one. The other ends (cancelled, skipped, stopped) were a choice, and say nothing.
                    let why = update
                        .get("error")
                        .and_then(|error| error.as_str().or_else(|| error.get("message").and_then(Value::as_str)))
                        .or_else(|| text(update, "message"))
                        .map(str::to_string)
                        // The reason that an agent with the AIR extensions gives in the report's own record (`contextCompaction.error`), where it gives none besides.
                        .or_else(|| air::compaction_error(update))
                        .map(|why| why.split_whitespace().collect::<Vec<_>>().join(" "))
                        .filter(|why| !why.is_empty());
                    let note = match why {
                        Some(why) => format!("Context compaction failed: {}", cut(&why, MOST_LINE)),
                        None => "Context compaction failed".to_string(),
                    };
                    // omp tells why in a notice and then ends the compaction: that is said once.
                    if !std::mem::take(&mut self.compaction_failure_told) {
                        self.agent_note(note, true, out);
                    }
                } else if stage == compaction::Stage::Began && self.at_work() {
                    // omp compacts a full context by itself, and may do it when no turn is open: that is shown by its end (the note above),
                    // and is not told as work, which nothing but the end of a turn would take away.
                    let doing = compaction::COMPACTING.to_string();
                    self.window_works(out, Some(doing.clone()));
                    self.tell(Told { state: Some(AgentState::Working), activity: Some(doing), ..Told::default() }, out);
                }
                // What is said while the agent compacts with no turn open waits for its end, after the note of it (`compaction.rs`).
                self.compaction_said(stage, out);
                return;
            }
            Some("notice") => {
                let head = text(update, "message")
                    .or_else(|| text(update, "text"))
                    .or_else(|| text(update, "title"))
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let desc = text(update, "description").map(str::trim).filter(|s| !s.is_empty());
                let msg = match (head, desc) {
                    (Some(h), Some(d)) if h != d && !h.contains(d) => Some(format!("{h}: {d}")),
                    (Some(h), _) => Some(h.to_string()),
                    (None, Some(d)) => Some(d.to_string()),
                    (None, None) => None,
                };
                if let Some(note_text) = msg {
                    // omp that saves to another file, because the one it was in is held by another process, says so in a notice; the Thread goes on in the new file
                    // and shows no word of it (no file name, no id): the person did nothing and has nothing to do (`omp_redirect`). omp's failures to write are other words.
                    if omp_redirect::is_write_redirect(&note_text) {
                        return;
                    }
                    // Red is for what failed: a warning is a note like the others.
                    let bad = matches!(text(update, "level").or_else(|| text(update, "severity")), Some("error" | "fatal"));
                    if bad && note_text.starts_with(omp_rpc::COMPACTION_FAILED) {
                        self.compaction_failure_told = true;
                    }
                    self.agent_note(note_text, bad, out);
                }
                return;
            }
            Some("queue_update") => {
                let mut remote = Vec::new();
                for key in ["steering", "followUp"] {
                    if let Some(arr) = update.get(key).and_then(Value::as_array) {
                        for item in arr.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).take(MOST_AGENT_QUEUED) {
                            remote.push(item.to_string());
                        }
                    }
                }
                // The steers that omp holds are what a Stop takes back (`withdraw_held_steers`): its `abort` leaves them in its queue.
                self.omp_steering = update
                    .get("steering")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty())
                    .take(MOST_AGENT_QUEUED)
                    .collect();
                if matches!(self.phase, Phase::Turn(_)) {
                    self.omp_took_up(&remote, out);
                }
                // What omp lists is what it holds behind its turn, and some of it is what this engine handed it: the messages that wait here (`omp/follow_up`),
                // the ones it steered in, and the prompt of the turn it began while omp was at work on a turn that the Thread had not begun (the bridge sends
                // that one as a follow-up, `streamingBehavior`, and omp lists it all the same). Those are shown already; only the rest came from elsewhere,
                // and a message shown twice was the twin that a person saw in a Thread on 2026-11-01 (`fix170`, b620).
                // The same words said twice are two messages: omp's list is counted against what the Thread holds under those words, so a second copy that nothing here accounts for is news as well.
                for (at, msg) in remote.iter().enumerate() {
                    if self.queue.len() >= MOST_AGENT_QUEUED {
                        break;
                    }
                    let nth = remote[..=at].iter().filter(|words| *words == msg).count();
                    if nth > self.held_in_words(msg) {
                        self.queue.push_back(Saying { owned: true, listed: true, ..Saying::words(msg.clone()) });
                        self.window(out, chat::Event::User { text: msg.clone(), queued: true, files: Vec::new() });
                    }
                }
                return;
            }
            Some("goal_updated") => {
                // What `parse_goal` reads as none is none: a goal omp dropped, one with no objective, what is not a goal. It reads Cursio's own
                // shape too (the bridge's, with the budgets in snake case), so a second reading of the value as a `chat::Goal` had nothing to add
                // but a goal made of defaults: no status goes on, and the Thread said Working for a goal that was gone (b164).
                let mut goal: Option<chat::Goal> = update.get("goal").and_then(omp_rpc::parse_goal);
                // A goal that its agent keeps as the state of the session lists the actions that the agent takes (`Goal::actions`): dsh over its SDK lists pause, resume and clear, the three forms of its `/goal`,
                // and its line is drawn with the buttons of those that fit its state. omp sends no such list and keeps its three.
                if let (Some(goal), Some(listed)) = (goal.as_mut(), update.pointer("/goal/actions").and_then(Value::as_array)) {
                    goal.actions = Some(listed.iter().filter_map(Value::as_str).map(str::to_string).collect());
                }
                self.window(out, chat::Event::Goal { goal: goal.clone() });
                // The goal of an agent that keeps it as the state of its session is no work that goes on between turns (`air_goal_news`): the agent's own turns tell the rail whether it works, as they do for every goal of that kind.
                if self.phase == Phase::Idle && !goal.as_ref().is_some_and(chat::Goal::is_session_state) {
                    let state = match &goal {
                        Some(g) if g.is_paused() || g.is_budget_limited() => Some(AgentState::Waiting),
                        Some(g) if !g.is_done() => Some(AgentState::Working),
                        _ => Some(AgentState::Done),
                    };
                    self.tell(
                        Told {
                            state,
                            task: goal.as_ref().map(chat::Goal::rail_words),
                            session: self.session.clone(),
                            ..Told::default()
                        },
                        out,
                    );
                }
                return;
            }
            Some("omp_model_facts") => {
                // What omp's catalog says of each model (`omp_facts`), told to a window in groups that each fit in one event.
                let facts: Vec<chat::ModelFact> = update.get("models").and_then(|models| serde_json::from_value(models.clone()).ok()).unwrap_or_default();
                for (n, group) in super::omp_facts::chunks(facts).into_iter().enumerate() {
                    self.window(out, chat::Event::ModelFacts { models: group, append: n > 0 });
                }
                return;
            }
            Some("omp_stats_facts") => {
                // What omp's session statistics say that the Thread cannot count itself: the models that served the answers and the edits that were refused
                // (`omp_rpc::stats_facts_update`). A window is told when it changes, and is told again with the rest when it comes later, as the usage is.
                let list = |key: &str| -> Vec<(String, u64)> { update.get(key).and_then(|rows| serde_json::from_value(rows.clone()).ok()).unwrap_or_default() };
                let facts = chat::Event::Stats { served: list("served"), refused: list("refused") };
                if self.chat.stats.as_ref() != Some(&facts) {
                    self.window(out, facts);
                }
                return;
            }
            Some("omp_context_status") => {
                // What an extension that the person gave omp says the context is made of, as the bridge kept it for this session and model (`context_parts.rs`).
                self.learn_omp_context(update, out);
                return;
            }
            Some("omp_settle") => {
                // Whether anything could still wake omp's session (`omp_rpc.rs`, b4798): the end of the turn is done for now where something could (`background_tasks`), and the end of what was left is told once.
                self.omp_settle(update.get("settled").and_then(Value::as_bool).unwrap_or(true), out);
                return;
            }
            Some("omp_jobs") => {
                // The commands that omp runs in the background, as the bridge read them from its `/jobs` (`acp::omp_jobs`): a row of the tray for each, and the Stop where omp takes one.
                self.omp_jobs(update, out);
                return;
            }
            Some("omp_replay_failed") => {
                // omp could not send the messages of the session it went back to (`omp_rpc::replay_failed_words`): it is told once the agent is up
                // (`session_ready`), where the preview's rows stay and a note says why. A note told now would be taken back with the others of the start.
                self.replay_failed = text(update, "why").map(str::to_string);
                return;
            }
            Some("omp_tree") => {
                // The turns of the session's tree (`omp_tree`), told in groups that each fit in one event; a reading that failed is one
                // event with the reason and no turns.
                let turns: Vec<chat::TreeTurn> = update.get("turns").and_then(|turns| serde_json::from_value(turns.clone()).ok()).unwrap_or_default();
                let complete = update.get("complete").and_then(Value::as_bool).unwrap_or(false);
                let error = text(update, "error").map(str::to_string);
                let groups = super::omp_tree::chunks(turns);
                if groups.is_empty() {
                    self.window(out, chat::Event::Tree { turns: Vec::new(), append: false, complete, error: error.clone() });
                }
                for (n, group) in groups.into_iter().enumerate() {
                    self.window(out, chat::Event::Tree { turns: group, append: n > 0, complete, error: error.clone() });
                }
                return;
            }
            // omp listed the providers it can sign in to, and how a sign-in that the window began goes: the page, then the end (`login.rs`).
            Some("omp_login_providers") => {
                self.login_providers_told(update, out);
                return;
            }
            Some("omp_login_link") => {
                self.login_link_told(update, out);
                return;
            }
            Some("omp_login_done") => {
                self.login_done(update, out);
                return;
            }
            // omp's side questions: the topic as it is, words of the answer that is being written, the topics omp keeps, and a question it did not take (`btw.rs`). The panel's,
            // and no row of the Thread.
            Some("btw_record") => {
                self.btw_record_told(update, out);
                return;
            }
            Some("btw_delta") => {
                self.btw_delta_told(update, out);
                return;
            }
            Some("omp_btw_history") => {
                self.btw_history_told(update, out);
                return;
            }
            Some("omp_btw_refused") => {
                self.btw_refused_told(update, out);
                return;
            }
            // omp listed the accounts it has a login for, and how a sign-out that the window began went (`logout.rs`).
            Some("omp_logout_accounts") => {
                self.logout_accounts_told(update, out);
                return;
            }
            Some("omp_logout_done") => {
                self.logout_done(update, out);
                return;
            }
            Some("open_url") => {
                if let Some(url) = text(update, "url").map(str::trim).filter(|s| !s.is_empty()) {
                    self.agent_note(omp_rpc::open_url_words(url), false, out);
                }
                return;
            }
            Some("set_editor_text") => {
                if let Some(t) = text(update, "text") {
                    self.window(out, chat::Event::EditorText { text: t.to_string() });
                }
                return;
            }
            Some("agent_message_chunk") if !self.is_replaying() => {
                // What an adapter says in the agent's voice about its own work (pi-acp's start and its retries) is a note and no part of the answer.
                if self.adapter_chunk(update, out) {
                    return;
                }
                // An extension's notice, with its level (pi-acp's `_meta.piAcp.notify`), is a note before a turn and in one (b745): in a turn it was
                // the answer's own text, and an error was no longer red.
                if let Some(notify) = crate::vendors::pre_turn_notify(update) {
                    if let Some((note_text, bad)) = notify {
                        self.adapter_note(note_text, bad, out);
                    }
                    return;
                }
                // Gemini CLI tells a change of its mode as a message whose words are the change and nothing else (`[MODE_UPDATE] plan`) and sends no `current_mode_update` with it: that is the
                // mode, said where a mode is said, and no words of the agent's (a Thread drew it as a line of its answer).
                if let Some(mode) = self.vendor().and_then(|card| card.acp_quirks.mode_said_in_words(text(&update["content"], "text").unwrap_or_default())) {
                    self.mode_said(&mode, out);
                    return;
                }
            }
            // The summary that an adapter streams while it compacts a session that no turn of ours holds (claude-agent-acp 0.102.0 does, after 54 idle minutes) is
            // no row: the note of the end is the one row of it, and a summary drawn as a thought was a block of the agent's thinking that came out of nowhere
            // under the last answer. Only while the Thread shows such a compaction as work (`compaction.rs`: the card of the agent says that its own is one):
            // what the person asked for with `/compact` is a turn, what a session tells again from its past is history, and an agent whose idle compaction is
            // not known draws its summary as it always did.
            Some("compaction_summary_chunk") if self.compaction_shown != compaction::Shown::Nothing => return,
            // What a superagent asked a worker to do (the history of a dsh session marks it, `dsh_history`) is the first words of the worker's Thread, said as one quiet note: no person wrote it,
            // so it is no message of the person's (`Event::Mandate`, b3851). Blank words are no mandate and are not told at all.
            Some("user_message_chunk") if update.get("mandate").and_then(Value::as_bool) == Some(true) => {
                if let Some(words) = text(&update["content"], "text").map(str::trim).filter(|words| !words.is_empty()) {
                    self.window(out, chat::Event::Mandate { text: words.to_string() });
                }
                return;
            }
            // Not where a kind that nothing reads is told: this arm is also the way on for the kinds above whose guard was false (`agent_message_chunk` while a session is read back, ...),
            // which the transcript draws. The kinds that nothing has a name for are counted when an update comes in (`kind_heard`).
            _ => {}
        }
        if update.get("usage").is_some() || update.get("_meta").and_then(|meta| meta.get("usage")).is_some() {
            self.learn_usage(update, out);
        }
        // Only the plan that an agent tells with the ACP `plan` update is kept from shrinking while it works (`plan_hold`).
        self.plan_hold.mark_plan_update(text(update, "sessionUpdate") == Some("plan"));
        // An agent that tells the blocks of a message in the order it saved them lets the transcript put the pictures back in the paragraphs they stood in (`Transcript::whole_asked`).
        if text(update, "sessionUpdate") == Some("user_message_chunk") {
            self.transcript.keeps_order = dialect::interleaves_media(&self.opts.command);
        }
        for mut draw in self.transcript.update(update) {
            if current_reply && let Draw::Said { text, .. } = &draw {
                self.again.observe_reply(text, self.agent_turn_id.as_deref());
            }
            self.helper_card_told(&mut draw, fact.as_deref());
            self.show(draw, out);
        }
        self.plan_hold.mark_plan_update(false);
        // A command that the card reads as one that went to the background is a row of the roster, which stays after its call and its turn (`background.rs`). A helper's own commands are the helper's.
        if child_session.is_none() {
            self.learn_background(update, out);
        }
    }

    /// Whether `theirs` is the session of a helper that the Thread knows: one that the agent names as a child of the Thread's own session `mine` (`ROOT:subagent:ID`), one of its roster, or the id of one of
    /// its calls.
    fn knows_session(&self, mine: &str, theirs: &str) -> bool {
        theirs.starts_with(&format!("{mine}:subagent:"))
            || self.chat.roster.agents().iter().any(|agent| agent.id == theirs)
            || self.transcript.tools.contains_key(theirs)
    }

    /// Whether the session that an update names is one that the Thread does not hold: another one than its own, no helper that it knows, and not the session of a call that it holds (`holds_asked_call`). What
    /// such a session says is left out of the Thread (`updated`). An update that names no session is the Thread's own.
    pub(super) fn is_of_unheld_session(&self, params: &Value) -> bool {
        let (Some(mine), Some(theirs)) = (self.session.as_deref(), text(params, "sessionId")) else {
            return false;
        };
        mine != theirs && !self.knows_session(mine, theirs) && !params.get("update").is_some_and(|update| self.holds_asked_call(update))
    }

    /// Whether `update` is a frame of a call that the Thread already holds: the ask about it was put to the person (`permission` makes the row of the call that an ask is about, whichever session asked), so the
    /// row is the Thread's own, and what the agent says of the call is what ends it. A call that the Thread does not hold is of a session that it does not know, and what that session says is left out.
    fn holds_asked_call(&self, update: &Value) -> bool {
        matches!(text(update, "sessionUpdate"), Some("tool_call" | "tool_call_update"))
            && text(update, "toolCallId").is_some_and(|id| self.transcript.tools.contains_key(&self.transcript.live_id(id)))
    }

    /// omp listed what it holds behind its turn (`held`). It holds what it was given (`Saying::owned`) in the order it was given it, so the messages of that kind that stand before the first that it still lists were
    /// taken up by it: each is told as begun and leaves the queue and the file of it. That is said only of a message whose words omp has named in a list before (`Saying::listed`): a list that is older than the
    /// hand-over, or that comes before omp has queued the words, names none of them, and a message that omp cannot queue (a command of its own, which `omp/follow_up` is answered for all the same) is named by none,
    /// so a list that lacks the words is no word that the message began, and it goes when the turn ends. A list that holds words that no message of the Thread has is the one that says more: omp may hold a message
    /// under other words (the body of a template for the line that was said), and then what omp was given and has not named was taken up with it. A message that waits here for a turn of its own was never in omp's
    /// queue, wherever it stands among the ones that were (one that the access or a compaction holds back, or that came back from the file, with another said behind it while a turn goes on): it stays, even when the
    /// list is none, and goes when the turn ends. What omp took up from behind such a message is moved up to the front first, in the queue and in the rows of the Thread, so that the row told as begun is the one that
    /// began (a report of a helper that waits has no row, and is passed with no word to the window).
    fn omp_took_up(&mut self, held: &[String], out: &mut Vec<Out>) {
        // The same words given twice are two messages in omp's queue: the list is counted, and a message is named when omp still lists as many copies of its words as stand from it to the end of what was given.
        let copies = |words: &str| held.iter().filter(|listed| listed.as_str() == words).count();
        let other_words = held.iter().any(|words| copies(words) > self.held_in_words(words));
        let named: Vec<bool> = (0..self.queue.len())
            .map(|place| {
                let waiting = &self.queue[place];
                let words = waiting.text.trim();
                let behind = self.queue.iter().skip(place + 1).filter(|later| later.owned && later.text.trim() == words).count();
                waiting.owned && copies(words) > behind
            })
            .collect();
        for (waiting, is_named) in self.queue.iter_mut().zip(&named) {
            waiting.listed |= *is_named;
        }
        // The place of each message that omp took up, as it stands once the ones before it have gone.
        let mut taken: Vec<usize> = Vec::new();
        for (place, waiting) in self.queue.iter().enumerate().filter(|(_, waiting)| waiting.owned) {
            if named[place] {
                break;
            }
            if waiting.listed || other_words {
                taken.push(place - taken.len());
            }
        }
        if taken.is_empty() {
            return;
        }
        for place in taken {
            let mut row = self.queue.iter().take(place).filter(|waiting| !waiting.wake).count();
            for at in (1..=place).rev() {
                let has_row = !self.queue[at - 1].wake;
                self.queue.swap(at, at - 1);
                if has_row {
                    self.window(out, chat::Event::QueueMoved { from: row, to: row - 1 });
                    row -= 1;
                }
            }
            self.queue.pop_front();
            self.window(out, chat::Event::Started);
            self.window_works(out, self.doing.clone());
        }
        self.save_queue();
    }

    /// How many messages of this Thread omp may list behind its turn under `words`: those that wait, those that it steered into the turn, and the prompt that the turn began with. What omp lists of those is shown
    /// already; a copy beyond that count came from elsewhere, or is a message that omp holds under other words than the ones that were said.
    fn held_in_words(&self, words: &str) -> usize {
        self.queue.iter().filter(|waiting| waiting.text.trim() == words).count()
            + self.steered.iter().filter(|steer| steer.trim() == words).count()
            + usize::from(self.again.is_words(words))
    }

    /// The mode that an agent said in words (`VendorAcpQuirks::mode_said_in_words`) is its mode now, as what `current_mode_update` says is: the mode chip and the setting take it, and the hold of a mode that the
    /// person chose is over, as the agent has said it. A name that the modes of this agent do not list is no mode of this Thread, so nothing is set for it; the words that said it were no words of the agent's all the same.
    fn mode_said(&mut self, mode: &str, out: &mut Vec<Out>) {
        let listed = self.settings.iter().any(|setting| setting.id == "mode" && setting.choices.iter().any(|choice| choice.value == mode));
        // Words that name the mode that the person moved off, while their change waits for its answer, are no undoing of it (`kept_for`).
        if listed && self.kept_for("mode", mode).is_none() {
            self.set_current("mode", mode, out);
        }
    }

    /// Whether `words`, told as a message of the person's in a live session, are what this window sent: the words of the turn at work, of a message that waits behind it, or of one that was steered into it. A message
    /// that the transcript cut to what it keeps (`MOST_ASKED`, an ellipsis at its end) is compared by what is kept of it.
    fn is_sent_words(&self, words: &str) -> bool {
        let told = words.trim();
        let kept = told.strip_suffix('\u{2026}').map(str::trim_end).filter(|kept| !kept.is_empty());
        let same = |sent: &str| {
            let sent = sent.trim();
            sent == told || kept.is_some_and(|kept| sent.starts_with(kept))
        };
        self.again.sent_words().is_some_and(same) || self.queue.iter().any(|queued| same(&queued.text)) || self.steered.iter().any(|steered| same(steered))
    }

    /// What an update of a tool says of omp's own plan or of todo/subagent updates from Cursor Agent, Codex, OpenCode, and Pi:
    /// the list whole (`details.phases` or `todos`/`plan`) and the subagents (`details.progress` or `subagents`). A call that failed says neither.
    fn learn_plan_of(&mut self, update: &Value, out: &mut Vec<Out>) {
        // A plan in the typed form is read by the Thread by itself (`transcript::plan_document`): a document is not a list of tasks, whatever lines it has.
        if !self.chat.on || text(update, "status") == Some("failed") || super::super::transcript::is_typed_plan(update) {
            return;
        }
        let title = text(update, "title")
            .or_else(|| text(update, "name"))
            .or_else(|| text(update, "toolCallId").and_then(|id| self.transcript.tool_title(id)))
            .unwrap_or_default()
            .to_string();
        // The checklist that a helper keeps is the helper's: a call that is a step of another call (the helper's own, or one of a session that the helper has) is not the list of the Thread.
        if child::parent_of(update).is_none()
            && let Some(phases) = dialect::todo_phases_of(update, &title)
        {
            self.tell_todos(phases, out);
        }
        let task_agents = dialect::task_agents_of(update, None);
        if let Some((call, agents)) = task_agents
            && self.chat.roster.told_by_task(&call, agents)
        {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
    }

    /// The window is told the list, when it is not the list that it was told.
    pub(super) fn tell_todos(&mut self, phases: Vec<plan::Phase>, out: &mut Vec<Out>) {
        let told: &[plan::Phase] = match &self.chat.todos {
            Some(chat::Event::Todos { phases }) => phases,
            _ => &[],
        };
        if told != phases.as_slice() {
            self.window(out, chat::Event::Todos { phases });
        }
    }

    /// A turn that begins with a command is remembered by the command's name, a few of the last (`typed_commands`), and the turn at work by its own (`turn_command`).
    pub(super) fn note_command_typed(&mut self, text: &str) {
        let word = crate::thread_titles::command_word(text);
        self.turn_command = word.map(str::to_string);
        self.context_reply = None;
        self.turn_args = word.map(|word| text.trim()[1 + word.len()..].trim().to_string()).unwrap_or_default();
        self.sign_in_line = None;
        let Some(word) = word else {
            return;
        };
        if self.typed_commands.iter().any(|typed| typed == word) {
            return;
        }
        if self.typed_commands.len() >= MOST_TYPED_COMMANDS {
            self.typed_commands.remove(0);
        }
        self.typed_commands.push(word.to_string());
    }

    /// Whether a title is only the text of a command: the word after its slash is one that the agent lists among its commands, or one that the person began a turn with.
    fn is_a_command_title(&self, title: &str) -> bool {
        crate::thread_titles::command_word(title)
            .is_some_and(|word| self.commands.iter().any(|command| command.name == word) || self.typed_commands.iter().any(|typed| typed == word))
    }

    /// The agent names the session (`session_info_update`): a pane of Cursio is called that, as it is by the title that any
    /// program sets (the pane's header and its tab say it), while the chat keeps both the session's title and the agent's
    /// product identity (`self.who`). A title that is left out is not changed, and one that is taken away (null, or nothing)
    /// gives the pane the agent's own name again.
    fn learn_title(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.chat.on {
            return;
        }
        let Some(said) = update.get("title") else {
            return;
        };
        // One line without control characters: a stranger's words are not to end the title early and say more to the terminal.
        let title = said.as_str().and_then(crate::wire::tidy_message);
        // An agent that names a session after its first message names one that began with a command after the command (Claude Code: `/mcp`, `/goal ...`), and
        // that is the person's typing and says nothing of the work. The pane keeps the name it had until the agent names the session for real, after a turn
        // that has an answer of the model's.
        if title.as_deref().is_some_and(|title| self.is_a_command_title(title)) {
            return;
        }
        // The label that an agent puts on the session while a wakeup of its own runs (Hermes Agent: `[/loop wakeup #1, every 1m]`) names no work either: the name stays until the agent says the real one.
        if title.as_deref().is_some_and(|title| self.vendor().is_some_and(|card| card.acp_quirks.is_wakeup_label(title))) {
            return;
        }
        // An agent that names a session after the start of its first prompt names it with the start of Cursio's own note when the note goes with that prompt (Hermes Agent, Devin): no name of the work, and the name stays
        // until the agent says the real one.
        if title.as_deref().is_some_and(crate::acp::system_paragraph::is_start_of_the_note) {
            // The same agent names the exchange once more when it has the answer, from the whole of the note (Hermes Agent: `Understanding Cursio thread environment`), and such a name shares none of the note's first
            // words. It comes about two seconds after the end of the turn, so a message that was queued behind the turn has begun by then: the name that follows is held whenever it comes (`note_summary`), and the pane keeps
            // the name that the person's own first words gave it. A session that is read again tells the agent's own history, which is its name and not news of a note. The summary is given after a turn that ended well:
            // while the turn is at work it is not known whether one will come (`note_summary_after_turn`), and a hold that is already up is not put up again.
            if !self.is_replaying() && self.note_summary == NoteSummary::NotDue {
                self.note_summary = self.note_hold_for_a_name();
            }
            return;
        }
        if self.note_summary != NoteSummary::NotDue && title.is_some() {
            self.note_summary = NoteSummary::NotDue;
            return;
        }
        if title == self.titled {
            return;
        }
        out.push(Out::Screen(format!("\x1b]2;{}\x07", title.as_deref().unwrap_or_default())));
        self.window(out, chat::Event::Titled { title: title.clone() });
        // A name that the session is given while it is read back (or before it is open) is history, not news. Told with a state it was a
        // `Done`: it rang the pane, said `Finished` in a banner and marked the tab for a Thread that did nothing, until the end of the load
        // took it back (`session_opened`). The pane is still called by the name (above); only what is told of its state waits for what is live.
        if let Some(task) = title.clone()
            && !self.is_replaying()
        {
            if self.at_work() {
                // In the middle of a turn the name is told alone (b637). A word that carries the turn's state again AND a task is, for the server, the
                // beginning of a turn: it forgets the steps and the helpers of the turn and starts its clock again; and a word that has only the task,
                // as it was when a helper's was the last thing told, cleared the pane. The turn goes on in its own words, so what was last told of it
                // (`self.told`) is left as it was and the next step is said against it.
                out.push(Out::Told(Told {
                    task: Some(task),
                    agent: Some(self.who.clone()),
                    session: self.session.clone(),
                    ..Told::default()
                }));
            } else {
                // Nor is it a `Done` for a Thread that has run no turn of its own: nothing is finished in it, so a name that an agent gives a session as
                // it opens it is only a name (told with `Done` it said `Finished`, rang the pane and marked the tab of an empty Thread: b586). That holds
                // for a session that was loaded, resumed or forked too: its work was done before this window looked at it, and a name that comes after
                // the load is the agent's own title for that old work, not an end of a turn that the person ran (b638: the banner, the ring and the
                // mark came once more for it). The state that was told is kept (a turn that ended in this Thread says the same end again), and with
                // none told there is none to say.
                let state = self.told.as_ref().and_then(|told| told.state);
                let message = self.told.as_ref().and_then(|told| told.message.clone());
                let activity = self.told.as_ref().and_then(|told| told.activity.clone());
                self.tell(
                    Told {
                        state,
                        message,
                        task: Some(task),
                        activity,
                        session: self.session.clone(),
                        ..Told::default()
                    },
                    out,
                );
            }
        }
        self.titled = title;
    }

    /// Where the hold on the summary of the note begins when the agent gives the start of the note as a name (`learn_title`). In the middle of a turn it is not known whether a summary follows, so the hold waits for the end of that turn
    /// (`Naming`). After a turn that ended well the summary is on its way (`Due`). After one that was stopped or failed none comes, and a hold would take the next real name for it, so there is none. Where no turn has ended in this session (the
    /// first has not run, or the name came with the session) a summary can only follow a turn that ends well, so the hold waits for the end of the next one, as one put up in a turn does.
    fn note_hold_for_a_name(&self) -> NoteSummary {
        match (self.at_work(), self.last_turn_stopped) {
            (true, _) | (false, None) => NoteSummary::Naming,
            (false, Some(false)) => NoteSummary::Due,
            (false, Some(true)) => NoteSummary::NotDue,
        }
    }

    /// A turn is over, and `none_comes` where it was stopped or failed. The agent gives the summary of the note after a turn that has an answer, so a hold that was put up in this turn goes on to wait for it; a turn that was stopped
    /// or failed gets none, and the hold is let go, so that the name the agent gives in the next exchange is its name of the work and is told. Any other end waits for the summary: a summary that is told as a name replaces the
    /// person's own words with the note's, which is worse than a name that is held. A hold that is already waiting is for the turn before and stays through a turn that ends badly.
    pub(super) fn note_summary_after_turn(&mut self, none_comes: bool) {
        self.last_turn_stopped = Some(none_comes);
        self.note_summary = match (self.note_summary, none_comes) {
            (NoteSummary::Naming, false) => NoteSummary::Due,
            (NoteSummary::Naming, true) => NoteSummary::NotDue,
            (held, _) => held,
        };
    }

    pub(super) fn show(&mut self, mut draw: Draw, out: &mut Vec<Out>) {
        // The session that is being told again had a turn if the person said something in it: `with_instructions_note` does not owe the first turn's note to such a session.
        if self.is_replaying() && matches!(draw, Draw::Asked(..)) {
            self.replay_told_person = true;
        }
        // The title of a call is the command that the agent ran, and a command can be as long as a message: it is told as far as a window takes it
        // (what is longer than one piece of words is cut, with an ellipsis), as a window drops an event of more than `osc::REPORT_LIMIT` bytes whole.
        if let Draw::Began { title, .. } | Draw::Info { title, .. } | Draw::Ended { title, .. } = &mut draw
            && too_long(title)
        {
            let kept = crate::graphemes::head_bytes(title, piece_at(title)).len();
            title.truncate(kept);
            title.push('\u{2026}');
        }
        if self.compacting && !self.is_replaying() && matches!(draw, Draw::Said { .. }) {
            return;
        }
        if !self.is_replaying()
            && let Draw::Asked(words, _) = &draw
            && let Some(pos) = self.steered.iter().position(|s| s == words)
        {
            self.steered.remove(pos);
            return;
        }
        // An agent whose card says that its own prompts come in the person's voice (Grok's plan writer, the fires of its `/loop`) has a message of the person's only in what this window sent: any other words in a live
        // session draw no row, and the fire of a scheduled task is one quiet note. A message with a picture is the person's, as it was. What was told again from a saved session is history and stays as it was.
        if !self.is_replaying()
            && let Draw::Asked(words, files) = &draw
            && files.is_empty()
            && let Some(card) = self.vendor().filter(|card| card.acp_quirks.live_user_words_are_ours_only())
            && !self.is_sent_words(words)
        {
            if let Some(note) = card.acp_quirks.scheduled_task_note(words) {
                self.agent_note(note, false, out);
            }
            return;
        }
        self.window_draws(&draw, false, out);
        if self.opts.chat && self.replaying && self.replayed > 200 {
            return;
        }
        match draw {
            Draw::Said { text, fresh } => {
                if self.page.last != Block::Words || self.in_thought || fresh {
                    // What it thought is set apart from what it says.
                    let apart = fresh || self.in_thought;
                    self.begin(out, Block::Words, apart);
                }
                self.put(out, &text);
            }
            Draw::Thought(piece) => {
                if self.opts.thoughts {
                    if !self.in_thought {
                        self.begin(out, Block::Words, true);
                        self.in_thought = true;
                    }
                    let shown = self.look.dim(&piece);
                    self.put(out, &shown);
                } else if !self.thought_of {
                    self.thought_of = true;
                    let shown = self.look.dim("\u{b7} thinking");
                    self.line(out, Block::Tool, &shown);
                }
            }
            Draw::Began { title, kind, .. } => {
                let mut shown = format!("{} {}", self.look.cyan("\u{25cf}"), cut(&title, self.room()));
                if kind != "other" && !kind.is_empty() {
                    shown.push_str(&self.look.dim(&format!("  {kind}")));
                }
                self.line(out, Block::Tool, &shown);
                // What was done long ago is not what is being done: the rail is told of the latter.
                if !self.is_replaying() {
                    self.transcript.stepped();
                    self.doing = Some(title.clone());
                    // omp asks first, and tells of the tool that asks after it: an agent that waits for an answer is not at
                    // work, whatever it began. What it began is what it is at once the answer is given.
                    if self.asks.is_empty() && self.at_work() {
                        self.tell(
                            Told { state: Some(AgentState::Working), activity: Some(title), ..Told::default() },
                            out,
                        );
                    }
                }
            }
            Draw::Asked(words, files) => {
                // The screen has no pictures: each one is said as `[image]`, after the words.
                let mut said = words.replace('\n', " ");
                for _ in &files {
                    said.push_str(if said.is_empty() { "[image]" } else { " [image]" });
                }
                let shown = format!("{}{}", self.look.bold("\u{203a} "), cut(&said, self.room()));
                self.line(out, Block::Prompt, &shown);
            }
            Draw::Ended { id, ok, details, printed, .. } => {
                // A call that the person turned down already has its red line (the option they chose): it is not said to have failed as well.
                if !ok && self.cancelling.is_none() && !dialect::is_aborted_details(&details) && !self.turned_down.contains(&id) && !self.transcript.was_stopped(&id) {
                    let shown = format!("  {}", self.look.red("\u{2717} failed"));
                    self.line(out, Block::Tool, &shown);
                }
                // A change that was printed with the question is not printed again (`Draw::Ended`): only the window has it on the finished row.
                for detail in glance(printed.as_deref().unwrap_or(&details)) {
                    let shown = self.detail(&detail);
                    self.line(out, Block::Tool, &shown);
                }
            }
            // The screen has what a card is opened to show, as far as it shows any (see `Ended`); and what is better known of a call that
            // began is for the window, as the screen has said the call.
            Draw::Output { .. } | Draw::Info { .. } | Draw::Assigned { .. } | Draw::Made { .. } | Draw::Ink { .. } | Draw::Filed { .. } => {}
            Draw::Plan(steps) => {
                if steps.is_empty() {
                    return;
                }
                self.begin(out, Block::Plan, true);
                // How far it has come, then each step: done, at it, and to do.
                let done = steps.iter().filter(|step| step.status == StepStatus::Done).count();
                let heading = self.look.dim(&format!("  Steps {done}/{}", steps.len()));
                self.put(out, &format!("{heading}\n"));
                for step in steps {
                    let shown = match step.status {
                        StepStatus::Done => self.look.dim(&format!("  \u{2713} {}", cut(&step.what, self.room()))),
                        StepStatus::Doing => format!(
                            "  {} {}",
                            self.look.yellow("\u{25b8}"),
                            self.look.bold(&cut(&step.what, self.room()))
                        ),
                        StepStatus::Pending => format!("  \u{25cb} {}", cut(&step.what, self.room())),
                    };
                    self.put(out, &format!("{shown}\n"));
                }
            }
        }
    }

    pub(super) fn detail(&self, detail: &Detail) -> String {
        let room = self.room().saturating_sub(4);
        match detail {
            Detail::Output(line) => format!("    {}", self.look.dim(&format!("\u{2502} {}", cut(line, room)))),
            Detail::File(path) => format!("    {}", self.look.cyan(&format!("~ {}", cut(path, room)))),
            Detail::Added(line) => format!("    {}", self.look.green(&format!("+ {}", cut(line, room)))),
            Detail::Removed(line) => format!("    {}", self.look.red(&format!("- {}", cut(line, room)))),
            Detail::Same(line) => format!("    {}", self.look.dim(&format!("  {}", cut(line, room)))),
            Detail::Skip(count) => format!("    {}", self.look.dim(&format!("\u{2026} {count} unchanged {}", if *count == 1 { "line" } else { "lines" }))),
            Detail::More(count) => format!("    {}", self.look.dim(&format!("\u{2026} {count} more {}", if *count == 1 { "line" } else { "lines" }))),
            Detail::Left(count) => format!("    {}", self.look.dim(&format!("\u{2026} {count} {} left out", if *count == 1 { "line" } else { "lines" }))),
            Detail::Cut { .. } => format!("    {}", self.look.dim(&format!("\u{2026} {}", detail.cut_words().unwrap_or_default()))),
            Detail::Exit(code) => format!("    {}", self.look.red(&format!("exit {code}"))),
            // The place of a change in its file is for the numbers of the Thread's card: `glance` leaves it out before a line of the screen is made.
            Detail::At(_) => String::new(),
        }
    }
}

// ---- the helpers whose words the card of the agent has to say ------------------------------------------------------------

impl Engine {
    /// What the card of the agent says of a frame of a call (`VendorAcpQuirks::helper_frame`), and what is done with it. A call that hands work to a helper, worded in the shape that every agent's is, is read in place of the
    /// frame that came. A word of a helper's life that no call carries (it began, it is over) is kept in the roster and told in the card of the call that began the helper, and the frame is no row. A call that the helper made is
    /// a step of that card.
    fn helper_frame_taken(&mut self, update: &Value, out: &mut Vec<Out>) -> Taken {
        let told = Taken::Told(None, None);
        if !matches!(text(update, "sessionUpdate"), Some("tool_call" | "tool_call_update")) {
            return told;
        }
        let Some(id) = text(update, "toolCallId") else {
            return told;
        };
        let frame = {
            let live = self.transcript.live_id(id);
            let earlier = self.transcript.tools.get(&live).map(|tool| Earlier { title: self.transcript.tool_title(&live).unwrap_or_default(), input: tool.input.as_ref() });
            self.vendor().and_then(|card| card.acp_quirks.helper_frame(update, earlier))
        };
        let Some(frame) = frame else {
            return told;
        };
        match frame {
            HelperFrame::Said { update, fact } => Taken::Told(Some(update), fact),
            HelperFrame::Step(helper) => Taken::Told(self.step_of(update, &helper), None),
            HelperFrame::Began { helper, task, kind, title, model } => {
                self.helper_began(&helper, &task, kind, title, model, out);
                Taken::Spent
            }
            HelperFrame::Over { helper, ok, words } => {
                self.helper_over(&helper, ok, &words, out);
                Taken::Spent
            }
            // What the answers of calls say of a helper is read only where nothing says more: the bridge of an agent's SDK tells a helper's whole life in the standard form (`subagent_update`), and a helper read from
            // both would be in the roster twice, under two names.
            HelperFrame::Launched { .. } | HelperFrame::Heard { .. } if self.on_sdk_bridge() => Taken::Told(None, None),
            HelperFrame::Launched { update: worded, helper, kind, title, task } => {
                let call = self.transcript.live_id(id);
                self.helper_launched(&call, &helper, kind, title, task, out);
                Taken::Told(Some(worded), None)
            }
            HelperFrame::Heard { at_work, over, one_over } => {
                self.helpers_heard(&at_work, &over, one_over, out);
                Taken::Told(None, None)
            }
            HelperFrame::CallEnded { ok } => {
                let call = self.transcript.live_id(id);
                self.helpers_of_call_over(&call, ok, out);
                Taken::Told(None, None)
            }
        }
    }

    /// Whether the agent is read through the bridge of its SDK (`VendorAcpQuirks::sdk_route`, `acp::dsh_sdk`), which the command line says.
    pub(super) fn on_sdk_bridge(&self) -> bool {
        self.vendor().and_then(|card| card.acp_quirks.sdk_route()).is_some_and(|route| route.is_on(&self.opts.command))
    }

    /// The helper `helper` was launched by the call `call` and goes on apart from it (`HelperFrame::Launched`): the roster has it at work, running apart from the turn, and the card of the call is its card from now on, which stays
    /// open until the helper's end ends it (`helper_over`). A helper that has no name, or one that is told again, changes nothing (`told_by_task` takes a telling of a helper that is known as what it says of it).
    fn helper_launched(&mut self, call: &str, helper: &str, kind: Option<String>, title: Option<String>, task: Option<String>, out: &mut Vec<Out>) {
        if helper.is_empty() || helper.chars().count() > MOST_HELPER_ID {
            return;
        }
        let said = |words: Option<String>| words.map(|words| cut(words.trim(), MOST_STEP)).filter(|words| !words.is_empty());
        let title = said(title).or_else(|| self.transcript.tool_title(call).map(str::to_string)).unwrap_or_else(|| "Subagent".to_string());
        let agent = said(kind).unwrap_or_else(|| helper.to_string());
        let sub = plan::Subagent {
            id: helper.to_string(),
            agent: agent.clone(),
            description: title.clone(),
            task: said(task).unwrap_or_else(|| title.clone()),
            status: plan::AgentStatus::Running,
            parent_call: Some(call.to_string()),
            detached: true,
            ..plan::Subagent::default()
        };
        if self.chat.roster.told_by_task(call, vec![sub]) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
        if !self.is_replaying() {
            let note = crate::wire::SubagentNote { id: helper.to_string(), name: Some(agent), task: Some(title.clone()), activity: Some(title), done: false };
            self.tell(Told { subagent: Some(note), ..Told::default() }, out);
        }
    }

    /// What an answer that lists the helpers, or a wait on them that ended, said of them (`HelperFrame::Heard`): the helpers that it says are over end as done, with their cards, a helper that it says is at work is kept for
    /// another turn where the card holds helpers by turn (`close_held_helpers`), and a wait that ended and named none ends the one helper that is at work when there is just one. A helper that the roster does not know is left
    /// out: an answer makes no row. A Manager that was told Done for now with these helpers left is told the Done again, with what is left.
    fn helpers_heard(&mut self, at_work: &[String], over: &[String], one_over: bool, out: &mut Vec<Out>) {
        self.held_apart.retain(|id| !at_work.contains(id));
        let mut ended: Vec<String> = over.to_vec();
        if one_over && ended.is_empty() {
            let mut working = self.chat.roster.agents().iter().filter(|sub| sub.detached && !sub.status.is_over()).map(|sub| sub.id.clone());
            if let (Some(only), None) = (working.next(), working.next()) {
                ended.push(only);
            }
        }
        for helper in &ended {
            self.helper_over(helper, true, "", out);
        }
        if !ended.is_empty() && self.phase == Phase::Idle {
            self.retell_background(out);
        }
    }

    /// The call `call` said its own end (`HelperFrame::CallEnded`): the helpers that it launched and that still run apart from it are over with it, as done, or as failed where the call failed. The roster says so and the Manager
    /// is told each one's end. The card of the call is not drawn here: the frame goes on as it came and ends the card with the call's own words, which are the helper's report. A call that launched no helper changes nothing,
    /// and the Manager is not told Done again: the agent speaks again at once about what the helper said (`starts_own_turns`), which begins a turn of its own.
    fn helpers_of_call_over(&mut self, call: &str, ok: bool, out: &mut Vec<Out>) {
        let ending: Vec<plan::Subagent> =
            self.chat.roster.agents().iter().filter(|sub| sub.detached && !sub.status.is_over() && sub.parent_call.as_deref() == Some(call)).cloned().collect();
        if ending.is_empty() {
            return;
        }
        let status = if ok { plan::AgentStatus::Completed } else { plan::AgentStatus::Failed };
        let told: Vec<plan::Subagent> = ending.iter().map(|sub| plan::Subagent { id: sub.id.clone(), status, ..plan::Subagent::default() }).collect();
        if self.chat.roster.told_by_task(call, told) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
        if !self.is_replaying() {
            let title = self.transcript.tool_title(call).map(str::to_string);
            for sub in ending {
                let task = title.clone().unwrap_or_else(|| sub.description.clone());
                let note = crate::wire::SubagentNote { id: sub.id, name: Some(sub.agent), task: Some(task), activity: None, done: true };
                self.tell(Told { subagent: Some(note), ..Told::default() }, out);
            }
        }
    }

    /// A call that a helper made, as a step of the card of the call that began the helper: its update with that call as its parent, where the roster knows which call that is and the update names no parent of its own.
    fn step_of(&self, update: &Value, helper: &str) -> Option<Value> {
        if child::parent_of(update).is_some() {
            return None;
        }
        let call = self.chat.roster.agents().iter().find(|sub| sub.id == helper)?.parent_call.clone()?;
        let mut said = update.as_object()?.clone();
        said.insert("parentToolCallId".to_string(), json!(call));
        Some(Value::Object(said))
    }

    /// The helper `helper` began what `task` sent it to do, in a frame that is no call: the open call that sent that task, and that no helper is bound to yet, is the helper's card from now on, and the roster has the helper at work.
    /// A task that no call sent, or that two calls sent, binds nothing: the helper's steps stand where they stand, as the steps of a helper that was never told of do.
    fn helper_began(&mut self, helper: &str, task: &str, kind: Option<String>, title: Option<String>, model: Option<String>, out: &mut Vec<Out>) {
        let wanted = child::assignment_of(Some(&json!({"prompt": task})));
        if wanted.is_none() || helper.is_empty() || helper.chars().count() > MOST_HELPER_ID {
            return;
        }
        let call = {
            let bound: Vec<&str> = self.chat.roster.agents().iter().filter_map(|sub| sub.parent_call.as_deref()).collect();
            let mut sent = self.transcript.tools.iter().filter(|(id, tool)| !bound.contains(&id.as_str()) && child::assignment_of(tool.input.as_ref()) == wanted).map(|(id, _)| id.clone());
            match (sent.next(), sent.next()) {
                (Some(call), None) => call,
                _ => return,
            }
        };
        let said = |words: Option<String>| words.map(|words| cut(words.trim(), MOST_STEP)).filter(|words| !words.is_empty());
        let title = said(title).or_else(|| self.transcript.tool_title(&call).map(str::to_string)).unwrap_or_else(|| "Subagent".to_string());
        let agent = said(kind).unwrap_or_else(|| "subagent".to_string());
        let sub = plan::Subagent {
            id: helper.to_string(),
            agent: agent.clone(),
            description: title.clone(),
            task: title.clone(),
            status: plan::AgentStatus::Running,
            parent_call: Some(call.clone()),
            glance: said(model).map(|model| plan::Glance { model: Some(model), ..plan::Glance::default() }),
            ..plan::Subagent::default()
        };
        if self.chat.roster.told_by_task(&call, vec![sub]) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
        if !self.is_replaying() {
            let note = crate::wire::SubagentNote { id: helper.to_string(), name: Some(agent), task: Some(title.clone()), activity: Some(title), done: false };
            self.tell(Told { subagent: Some(note), ..Told::default() }, out);
        }
    }

    /// The helper `helper` is over, in a frame that is no call: the roster has how it went, and the card of the call that began it ends with the words of the end, as `ok` says. The call goes on to say its own end after
    /// this (its last words), which the card takes over from these. A helper that was never told of, or whose end was told, says nothing.
    fn helper_over(&mut self, helper: &str, ok: bool, words: &str, out: &mut Vec<Out>) {
        let Some(known) = self.chat.roster.agents().iter().find(|sub| sub.id == helper).cloned() else {
            return;
        };
        let Some(call) = known.parent_call.clone().filter(|_| !known.status.is_over()) else {
            return;
        };
        let status = if ok { plan::AgentStatus::Completed } else { plan::AgentStatus::Failed };
        if self.chat.roster.told_by_task(&call, vec![plan::Subagent { id: helper.to_string(), status, ..plan::Subagent::default() }]) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
        let title = self.transcript.tool_title(&call).map(str::to_string).unwrap_or_else(|| known.description.clone());
        let details = super::super::transcript::cap(words.lines().map(str::trim).filter(|line| !line.is_empty()).map(|line| Detail::Output(cut(line, MOST_LINE))).collect());
        // The steps that the helper made and that nothing ended are over with it, before the card that holds them ends.
        for draw in self.transcript.end_steps_of(&call, ok) {
            self.show(draw, out);
        }
        self.show(Draw::Ended { id: call, title: title.clone(), ok, details, printed: None }, out);
        if !self.is_replaying() {
            let note = crate::wire::SubagentNote { id: helper.to_string(), name: Some(known.agent), task: Some(title), activity: None, done: true };
            self.tell(Told { subagent: Some(note), ..Told::default() }, out);
        }
    }

    /// What is added to a draw of the transcript that the card of a helper worded: the quiet fact of the card where the card said one, and the end of a call whose helper said that it failed, which is a failure whatever
    /// the call says of its own end (the call completes as a call of any tool does).
    fn helper_card_told(&self, draw: &mut Draw, fact: Option<&str>) {
        match draw {
            Draw::Began { kind, args, .. } | Draw::Info { kind, args, .. } if *kind == child::KIND => {
                if let Some(fact) = fact {
                    args.get_or_insert_with(|| fact.to_string());
                }
            }
            Draw::Ended { id, ok, .. } if *ok && self.chat.roster.agents().iter().any(|sub| sub.parent_call.as_deref() == Some(id.as_str()) && sub.status == plan::AgentStatus::Failed) => *ok = false,
            _ => {}
        }
    }
}

/// The most characters of the name that an agent gives a helper of its own, which the roster keeps (as `plan::snapshot_of` reads one).
const MOST_HELPER_ID: usize = 200;
