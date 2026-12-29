//! A turn that the agent begins by itself.
//!
//! OpenCode 2 hands the report of a helper that ended in the background to the main agent as a message of its own, and the agent answers it as a turn: its words and
//! calls come with no prompt open, nothing says that the turn began, and nothing says that it ended (seen with 2.4.4: a command that was declined while a helper ran in the background, and the helper's report). The
//! Thread showed them as rows with no Working and no Stop, the rail never heard that the agent was at work, and a message said meanwhile was refused by the agent
//! (`-32603 Session already has an active ACP prompt`), which came out as a red card. Claude Code's adapter does the same once the client names `backgroundSubagents`: it answers the prompt at the
//! turn's result while a helper goes on in the background, and the words that the model says when the helper has ended come with no prompt open (an autonomous cycle).
//!
//! For an agent whose card says that it does this (`VendorAcpQuirks::starts_own_turns`) the first word, thought, plan or call that comes when no turn is open is taken for the
//! beginning of one. The turn is the Thread's own in every other way: Working with its Stop, the footer, the rail, and a message said meanwhile waits in the queue (or is taken
//! into the turn by the agent's own steering, which is what Send now does). Its end has to be guessed where nothing says it (Grok's program and Cursor Agent's do, with the notice `turn_completed`, and that
//! ends the turn at once: `own_turn_over`): the agent has said nothing for `QUIET`
//! with no call of it open and nothing asked of the person, or for `AFTER_USAGE` after the `usage_update` that it says when it has finished, or `AFTER_STOP` after a
//! Stop at the most. A message that the agent refuses in the moment before its first word is sent again until the turn is over (`retry::ACTIVE_PROMPT_TRIES`). Claude Code's adapter does say that its
//! turn is open, with a task of the kind `turn` that it ends with the cycle's result: while that task runs, a quiet of the model's thinking is no end (`says_its_turn_is_open`).
//!
//! omp over rpc does it when a helper of its has ended: omp hands the helper's words back as a run of its own, some seconds or a minute after the turn that started the helper was told Done
//! (`acp/tests/omp_own_turns.rs`). The bridge tells the words as an ordinary session's, so the Thread took them for text with no turn at all: no Working, no Stop, and no second Done.
//!
//! The wakeups of a loop that the agent keeps itself are such turns too (Hermes Agent's `/loop`, Grok's: `acp/tests/own_turns_loops.rs`). The line that Hermes' model is told to end a wakeup with
//! (`VendorAcpQuirks::loop_end_word`) is left out of the words of such a turn, in whatever pieces the model streams it (`Engine::without_loop_word`).

use super::*;

/// How long the agent must say nothing, with no call of its open and nothing asked of the person, for the turn to be over. A model may think for some seconds between
/// two of its steps (the recorded turns have gaps of up to 5 s), so it is longer than that.
pub(super) const QUIET: Duration = Duration::from_secs(12);

/// The same after a `usage_update`, which the agent says when it has finished what it was doing.
pub(super) const AFTER_USAGE: Duration = Duration::from_millis(1500);

/// How long the agent must say nothing, after a Stop, for the turn to be called stopped: what it still says as it winds up is not cut off.
pub(super) const AFTER_STOP_QUIET: Duration = Duration::from_millis(1500);

/// The longest a Stop waits for the agent to be quiet.
pub(super) const AFTER_STOP: Duration = Duration::from_secs(6);

/// A turn that has a call that never ends, or a question that nobody answers, is not waited for for ever.
pub(super) const LONGEST_SILENCE: Duration = Duration::from_secs(600);

/// The most letters of the program's own word for how a turn ended that are kept to be shown (`graphemes::head`).
const MOST_REASON: usize = 60;

/// What is known of a turn that the agent began by itself.
#[derive(Clone, Debug)]
pub(super) struct Own {
    /// When the agent last said or did anything of it.
    last: Duration,
    /// When the agent said `usage_update`, if it has not said anything since.
    usage: Option<Duration>,
    /// The end of the line that the agent is saying, held back while it may still become the word that ends its loop (`carve`); empty when nothing is held.
    held: String,
    /// Whether the line that the agent is saying has other words on it already, so that the next piece is not a line of its own.
    inked: bool,
}

/// What the words of a turn of the agent's own show of one piece of them, and what is held back for the next (`carve`).
struct Carve {
    shown: String,
    held: String,
    inked: bool,
}

/// What a piece of the agent's words comes to once the line that ends its loop is left out (`Engine::without_loop_word`).
pub(super) enum Carved {
    /// Nothing of it is left out: the update goes on as it came.
    Whole,
    /// None of it is shown now: it was the word that ends the loop, or the beginning of it that may become that.
    Gone,
    /// The update, with the words that stay.
    Words(Value),
}

/// What shows of `piece`, said after `held`, once the lines of nothing but `word` are left out, and what is held back: the end of a line that may still become `word`. A model streams its words in pieces of
/// a few letters, so the word may come as `LOOP`, `_COMPLETE` and a line break, and a line is judged whole. `inked` is whether the line that `piece` goes on with has other words on it already: a line with
/// the word and any other word is the model's own and is shown as it was said, spaces and all.
fn carve(word: &str, held: &str, piece: &str, inked: bool) -> Carve {
    let all = format!("{held}{piece}");
    let (mut shown, mut held, mut inked) = (String::new(), String::new(), inked);
    for line in all.split_inclusive('\n') {
        let body = line.trim();
        if line.ends_with('\n') {
            if inked || body != word {
                shown.push_str(line);
            }
            inked = false;
        } else if !inked && !body.is_empty() && word.starts_with(body) {
            held = line.to_string();
        } else {
            shown.push_str(line);
            inked |= !body.is_empty();
        }
    }
    Carve { shown, held, inked }
}

/// Whether this is the agent saying or doing something of its own accord: a word, a thought, a plan, or a call that begins.
fn begins(update: &Value) -> bool {
    matches!(text(update, "sessionUpdate"), Some("agent_message_chunk" | "agent_thought_chunk" | "plan" | "tool_call"))
}

/// Whether this is the agent at work: what begins a turn, and the going on of a call.
fn works(update: &Value) -> bool {
    begins(update) || text(update, "sessionUpdate") == Some("tool_call_update")
}

impl Engine {
    /// What the agent says of the session itself came (a helper's own frames are left out, for the helper is at work and the main agent may not be: OpenCode marks them with the helper's
    /// session, Claude Code's adapter with the call that began the helper, and the rows of a helper's words, which are the engine's own and no word of the agent). With no turn open, a word or a call begins one; with one of the agent's own open, anything of it keeps it open.
    pub(super) fn own_turn_work(&mut self, update: &Value, out: &mut Vec<Out>) {
        if !self.starts_own_turns
            || !works(update)
            || child::helper_session_of(update).is_some()
            || child::is_claude_helper_step(update)
            || crate::chat::is_words(text(update, "kind").unwrap_or_default())
        {
            return;
        }
        if let (Phase::Turn(_), Some(own)) = (self.phase, self.own.as_mut()) {
            own.last = self.now;
            own.usage = None;
            return;
        }
        if self.phase == Phase::Idle && begins(update) && self.own_turn_may_begin() {
            self.own_turn_begins(out);
        }
    }

    /// The agent said `usage_update`: what it was doing is done, unless it says more.
    pub(super) fn own_turn_usage(&mut self) {
        if let Some(own) = self.own.as_mut() {
            own.usage = Some(self.now);
        }
    }

    /// Whether a turn that the agent begins now is one that the Thread takes for work: it is no history that is told again, no session that is being gone to, and no
    /// compaction or wait for room is on.
    fn own_turn_may_begin(&self) -> bool {
        self.session.is_some()
            && self.chat.on
            && !self.is_replaying()
            && self.swap.is_none()
            && self.compaction_shown == compaction::Shown::Nothing
            && self.self_compacting.is_none()
            && !self.waits_for_room()
    }

    /// The turn begins, as the Thread's own do, less what a message of the person's goes with: no row for it, no snapshot of the files, no prompt to be sent again.
    fn own_turn_begins(&mut self, out: &mut Vec<Out>) {
        // The place that a turn holds under the limit on how many Threads work at once (`room.rs`) is taken if there is one: this turn is at work already and is no turn to refuse.
        let _ = self.takes_a_place();
        let id = self.next_id();
        self.enter(Phase::Turn(id));
        self.own = Some(Own { last: self.now, usage: None, held: String::new(), inked: false });
        self.turn_began = self.now;
        self.again.finish();
        // What waits in the queue is told as waiting, and `Started` would take the first of it out: it is told as work only.
        if self.queue.is_empty() {
            self.window(out, chat::Event::Started);
        } else {
            self.window_works(out, None);
        }
        self.cancelling = None;
        self.stop_left_command = false;
        self.cancel_said = false;
        self.omp_unsettled = false;
        self.hurry = turns::Hurry::default();
        self.thought_of = false;
        self.doing = None;
        self.steered.clear();
        self.omp_steering.clear();
        self.agent_turn_id = None;
        self.pending_steers.clear();
        self.compacting = false;
        self.compacts_alone = false;
        // No command began this turn, and a command that the person typed belongs to the turn it began: what the agent
        // says here is no answer of it (`turn_command`).
        self.note_command_typed("");
        self.transcript.began_turn();
        self.plan_hold.begin();
        self.tell(Told { state: Some(AgentState::Working), ..Told::default() }, out);
    }

    /// A piece of the words of a turn of the agent's own, with the line that ends its loop left out (`VendorAcpQuirks::loop_end_word`): a wakeup of a loop is such a turn, and its model is told to end it with a
    /// line of that word, which the person never asked to read. The piece of a line that may still become the word is held until the next piece says what it is (`carve`), and let go with the end of the turn
    /// if it never became the word. Everything else, and every agent whose card names no such word, goes on as it came.
    pub(super) fn without_loop_word(&mut self, update: &Value) -> Carved {
        if self.own.is_none() || text(update, "sessionUpdate") != Some("agent_message_chunk") {
            return Carved::Whole;
        }
        let Some(word) = self.vendor().and_then(|card| card.acp_quirks.loop_end_word()) else {
            return Carved::Whole;
        };
        let Some(piece) = update.get("content").and_then(|content| text(content, "text")).filter(|piece| !piece.is_empty()) else {
            return Carved::Whole;
        };
        let Some(own) = self.own.as_mut() else {
            return Carved::Whole;
        };
        let carved = carve(word, &own.held, piece, own.inked);
        own.held = carved.held;
        own.inked = carved.inked;
        if carved.shown == piece {
            return Carved::Whole;
        }
        if carved.shown.is_empty() {
            return Carved::Gone;
        }
        let mut words = update.clone();
        words["content"]["text"] = json!(carved.shown);
        Carved::Words(words)
    }

    /// The turn of the agent's own is over: the words that were held back as the beginning of the word that ends its loop are shown, unless they are that word whole.
    fn let_go_of_held_words(&mut self, out: &mut Vec<Out>) {
        let word = self.vendor().and_then(|card| card.acp_quirks.loop_end_word());
        let Some(own) = self.own.as_mut() else {
            return;
        };
        let held = std::mem::take(&mut own.held);
        if held.is_empty() || Some(held.trim()) == word {
            return;
        }
        let piece = json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": held}});
        for draw in self.transcript.update(&piece) {
            self.show(draw, out);
        }
    }

    /// Whether the agent itself says that the turn is still going: Claude Code's adapter opens a task of the kind `turn` ("Claude is working", `asyncTasks`) when its model begins a cycle with no
    /// prompt open, and ends it with the cycle's result (seen with 0.112.0: the task and its end, in every cycle), so a model that thinks for longer than `QUIET` between two of its steps has not
    /// finished, and the Thread does not say Done in the middle of its thought. The newest such row says it: one that nobody ended holds the turn for `LONGEST_SILENCE` at the most.
    fn says_its_turn_is_open(&self) -> bool {
        self.chat.roster.agents().iter().rev().find(|row| row.task_type.as_deref() == Some("turn")).is_some_and(|row| !row.status.is_over())
    }

    /// Time passes: a turn of the agent's own is over when it has been quiet, or a little after a Stop.
    pub(super) fn own_turn_tick(&mut self, out: &mut Vec<Out>) {
        let Some((last, usage)) = self.own.as_ref().map(|own| (own.last, own.usage)) else {
            return;
        };
        if !matches!(self.phase, Phase::Turn(_)) {
            self.own = None;
            return;
        }
        let silent = self.now.saturating_sub(last);
        let waits = !self.asks.is_empty() || self.transcript.calls_open() || self.says_its_turn_is_open();
        let over = if let Some(stopped) = self.cancelling {
            silent >= AFTER_STOP_QUIET || self.now.saturating_sub(stopped) >= AFTER_STOP
        } else if let Some(usage) = usage {
            self.now.saturating_sub(usage) >= AFTER_USAGE
        } else if waits {
            silent >= LONGEST_SILENCE
        } else {
            silent >= QUIET
        };
        if over {
            let reason = if self.cancelling.is_some() { "cancelled" } else { "end_turn" };
            self.end_own_turn(reason, out);
        }
    }

    /// The turn of the agent's own is over, for `reason`: the words held back are let go and the turn ends as a turn does with its answer.
    fn end_own_turn(&mut self, reason: &str, out: &mut Vec<Out>) {
        self.let_go_of_held_words(out);
        self.own = None;
        self.turn_ended(Ok(json!({"stopReason": reason})), out);
    }

    /// The program says that a turn of `session` is over (`VendorRpcAction::OwnTurnOver`). A turn that the agent began itself in this Thread's session ends now, with the reason that the program gave
    /// (a Stop of ours that is waiting for the end is `cancelled` whatever it says). Nothing happens for another session (a helper's turn is told the same way), for a turn that a prompt of ours opened,
    /// whose answer ends it, and when no turn is open.
    pub(super) fn own_turn_over(&mut self, session: &str, reason: &str, out: &mut Vec<Out>) {
        if self.own.is_none() || !matches!(self.phase, Phase::Turn(_)) || self.session.as_deref() != Some(session) {
            return;
        }
        // The turn ends as the answer to a prompt does: a reason that the Thread has no name for is a stop that says it, and not an end that went well. The program has reasons of its own besides the protocol's
        // (`hook_blocked`, `hook_stopped`: a hook ended the turn, read in the strings of the installed program), and calling them an end would mark a turn that a hook cut short as done. A blank word is the plain end.
        let reason = reason.trim();
        let reason = if self.cancelling.is_some() || reason == "cancelled" {
            "cancelled"
        } else if reason.is_empty() {
            "end_turn"
        } else {
            crate::graphemes::head(reason, MOST_REASON)
        };
        self.end_own_turn(reason, out);
    }

    /// Whether the Thread is in a turn that the agent began by itself, for the tests.
    #[cfg(any(test, test_support))]
    pub fn in_own_turn(&self) -> bool {
        self.own.is_some()
    }
}
