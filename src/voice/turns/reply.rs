//! The reply of the agent to a message of a conversation, told from what the Thread is told.
//!
//! One tap serves omp, Codex and Claude Code: their adapters end a turn the same way for the Thread (`Event::Done`, once, at the end of the run),
//! and what each says on the way (thoughts, calls of tools, plans, questions) has an event of its own. The reply is what the agent said since it last
//! did something and before the turn was over: the same word as the engine's own `answer`. Nothing else is ever read:
//!
//! - a thought, a tool, a plan, a note, a log and a question of the agent are other events and never part of the reply, and what the agent said before
//!   a tool, a question or a try again was not the end of it;
//! - a plan, the words of a helper in the card of its call and an update of the agent's own to-do list are told beside its words and are no step of
//!   it: the engine tells a plan that it held back while the turn was at work at the very end, after the last words, and the words before such a row
//!   are still the reply when the agent says nothing after it (`Said::aside`), and so is the message before a message with no words in it;
//! - a message that an adapter tells again (Codex's `/review` does, a streamed message that is told whole at its end does) is read once;
//! - words that come with no message of ours before them (a turn that the agent begins by itself, a replay of the history) are no reply to us;
//! - a turn that was stopped or failed has no reply to read.
//!
//! Outside live calls, where the words come as a stream that has gone far enough, the first whole phrase of them is told before the turn is over (`Seen::Early`) and taken back
//! (`Seen::Withdrawn`) if what follows shows that it was a step of the agent's work and no answer: a thought, a tool that is open, a message that begins, a question. It is never told for
//! words that came whole in one piece (Codex tells a message so, and again as the end of the turn): there nothing says that the message is the last, and the reply is read when the turn is over.
//!
//! The tap is armed with the words that were handed to the Thread and tells the turn that follows them, by position and not by text (the Thread may
//! word what it echoes: a note of instructions goes before the first message of a session), with the words only as a check.

use super::clean;
use super::ids::TurnId;
use super::state::How;
use crate::chat::{Event, How as Ended};
use std::collections::BTreeSet;

/// What the tap tells the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The Thread has the message. It shows as a turn at work, or (`queued`) waits behind another.
    Took { turn: TurnId, queued: bool },
    /// The agent asks the person something on the screen (`open`), or no longer does.
    Asks { turn: TurnId, open: bool },
    /// The turn is over, and this is the reply that it ended with.
    Replied { turn: TurnId, text: String },
    /// The turn is over and there is nothing to read.
    Ended { turn: TurnId, how: How },
    /// What was waited for can no longer be told.
    Lost { turn: TurnId, why: Lost },
    /// The stable spoken prefix. Live calls extend it at each sentence boundary.
    Early { turn: TurnId, text: String },
    /// What was told as `Early` is no longer the beginning of the reply: the agent went on to a thought, a tool, a question or a message of another kind.
    Withdrawn { turn: TurnId },
}

/// Why the reply to a message can no longer be told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// The Thread was cleared, told again from the history, cut, or its session begun again.
    Told,
    /// The agent is over.
    Over,
    /// The message was taken out of the queue, or the queue was changed under it.
    Unqueued,
    /// Another message of the person began a turn in the middle of this one.
    Interleaved,
}

/// The most of a reply that is kept: what is read aloud is far less, and a reply that long is only on the screen.
const MOST_KEPT: usize = 64 * 1024;

pub struct ReplyTap {
    state: State,
}

enum State {
    Off,
    /// The message is with the Thread, and what it echoes is waited for. `behind`: a turn that is not ours is at work.
    Armed { turn: TurnId, text: String, behind: bool },
    /// The Thread has it, behind a turn that is at work. Ours begins at the next start.
    Queued { turn: TurnId },
    /// Our turn is at work.
    Ours { turn: TurnId, said: Said, asks: BTreeSet<u64> },
}

/// What the agent has said since it last did something.
#[derive(Default)]
struct Said {
    text: String,
    /// What it said before something was told beside its words (`aside`): its reply still, until it says something after that.
    before: String,
    /// In how many pieces the message that is being told has come: one that comes whole, in one, is no stream, and nothing of it is told before the turn is over.
    pieces: u32,
    /// The agent thought after it began this message: what it says may be a step of its thinking and no answer.
    thought: bool,
    /// The calls that are open (told as begun, not yet as ended), those of helpers and of the agent's to-do list too.
    tools: BTreeSet<String>,
    tool_finished: bool,
    /// The first phrase of the message, as it was told to be said before the turn is over, until it is taken back.
    offered: Option<String>,
}

impl Said {
    fn push(&mut self, piece: &str, fresh: bool) {
        if fresh {
            // A message that is told again whole, right after itself (Codex's `/review`), is the same message.
            if !piece.trim().is_empty() && self.text == piece {
                return;
            }
            // A new message sets the one before it aside: where it has no words (a blank one after the answer, which the Thread draws nothing for) the answer is still the reply.
            self.aside();
            self.text.clear();
            self.pieces = 0;
            self.thought = false;
        }
        // Words that come after something told beside them, or after a message that was set aside, are the reply, and what was set aside is not.
        if !piece.trim().is_empty() {
            self.before.clear();
            self.pieces += 1;
        }
        if self.text.len() < MOST_KEPT {
            self.text.push_str(piece);
        }
    }

    /// The agent did something (a tool, a question, a try again): what it said before was not the end of it.
    fn step(&mut self) {
        self.tool_finished = false;
        self.text.clear();
        self.before.clear();
        self.pieces = 0;
        self.thought = false;
    }

    /// Something was told that the agent did not do: the plan as it stands (the engine tells the one that it held back while the turn was at work only
    /// at the end of the turn, after the last words), a row of a helper in the card of its call, the call that updates the agent's own to-do list. The
    /// words before it are kept as the reply for as long as nothing is said after it, as the Thread shows them: the row is no message that follows them.
    fn aside(&mut self) {
        if !self.text.trim().is_empty() {
            self.before = std::mem::take(&mut self.text);
            self.pieces = 0;
            self.thought = false;
        }
    }

    /// The agent thought. Where it had begun to say something, that was no answer that it was sure of.
    fn thinks(&mut self) {
        if !self.text.trim().is_empty() {
            self.thought = true;
        }
    }

    /// The calls that are open, as the agent told them.
    fn keeps_track_of_calls(&mut self, event: &Event) {
        match event {
            Event::ToolBegan { id, .. } => {
                self.tools.insert(id.clone());
            }
            Event::ToolEnded { id, ok, stopped, .. } => {
                self.tool_finished = self.tools.remove(id) && *ok && !*stopped && self.tools.is_empty() && self.text.trim().is_empty();
            }
            _ => {}
        }
    }

    fn streaming(&mut self, turn: TurnId, event: &Event, most: usize, blocked: bool) -> Option<Seen> {
        if blocked || self.thought || !self.tools.is_empty() || self.reply().is_empty() {
            return self.offered.take().map(|_| Seen::Withdrawn { turn });
        }
        let Event::Said { text, fresh } = event else { return None };
        // Most token deltas cannot complete a sentence. Bound the work on
        // long messages independently of the size of the transcript buffer.
        if !fresh {
            let previous = self.text.strip_suffix(text).unwrap_or_default();
            if self.text.len() > most.saturating_mul(8).max(2048)
                || (!text.contains(['.', '!', '?', '\n']) && !previous.trim_end().ends_with(['.', '!', '?'])) {
                return None;
            }
        }
        let prefix = clean::completed(self.reply(), most);
        if let Some(old) = &self.offered {
            if prefix.as_ref() == Some(old) { return None }
            if !prefix.as_ref().is_some_and(|new| new.starts_with(old))
                && !clean::speakable(self.reply(), most).text.starts_with(old)
            {
                self.offered = None;
                return Some(Seen::Withdrawn { turn });
            }
        }
        let text = prefix?;
        if self.offered.as_ref().is_some_and(|old| text.len() <= old.len()) { return None }
        self.offered = Some(text.clone());
        Some(Seen::Early { turn, text })
    }

    /// What one more event of the turn means for the first phrase of the reply. The phrase is told once the words have come as a stream that has gone far enough for it to stand (`clean::first_phrase`)
    /// and the agent has done nothing else since it began them, and is taken back at the first event after which the reply no longer begins with it. A piece that goes on from the words that were
    /// there changes nothing that was told, and is not looked at for that.
    fn early(&mut self, turn: TurnId, event: &Event, goes_on: bool) -> Option<Seen> {
        if let Some(offered) = &self.offered {
            if goes_on {
                return None;
            }
            let stands = !self.thought && self.tools.is_empty() && clean::speakable(self.reply(), MOST_KEPT).text.starts_with(offered.as_str());
            if stands {
                return None;
            }
            self.offered = None;
            return Some(Seen::Withdrawn { turn });
        }
        if !matches!(event, Event::Said { .. }) || self.pieces < 2 || self.thought || !self.tools.is_empty() {
            return None;
        }
        let phrase = clean::first_phrase(&self.text).or_else(|| {
            if self.tool_finished { clean::click_lead(&self.text) } else { None }
        })?;
        self.offered = Some(phrase.clone());
        Some(Seen::Early { turn, text: phrase })
    }

    /// What the turn ended with: the words after the last row beside them, or where there are none, the words before it.
    fn reply(&self) -> &str {
        let now = self.text.trim();
        if now.is_empty() { self.before.trim() } else { now }
    }
}

impl ReplyTap {
    pub fn new() -> ReplyTap {
        ReplyTap { state: State::Off }
    }

    /// Waits for the turn that follows `text` having been handed to the Thread. Whatever was waited for before is let go.
    pub fn arm(&mut self, turn: TurnId, text: &str) {
        self.state = State::Armed { turn, text: text.to_string(), behind: false };
    }

    pub fn disarm(&mut self) {
        self.state = State::Off;
    }

    pub fn armed(&self) -> bool {
        !matches!(self.state, State::Off)
    }

    /// What one more event of the Thread means for the turn that is waited for.
    pub fn observe(&mut self, event: &Event) -> Vec<Seen> {
        self.follow(event, false, None)
    }

    pub(super) fn observe_live(&mut self, event: &Event, most: usize) -> Vec<Seen> {
        self.follow(event, false, Some(most))
    }

    /// The native call must never attach to an unrelated queued message.
    pub(crate) fn observe_direct(&mut self, event: &Event) -> Vec<Seen> {
        self.follow(event, true, Some(180))
    }

    fn follow(&mut self, event: &Event, direct: bool, stream: Option<usize>) -> Vec<Seen> {
        // A Thread that is told again from the beginning, cut, begun again or over has no turn that can be followed through it.
        if let Some(why) = lost_by(event) {
            return self.lose(why);
        }
        let mut seen = Vec::new();
        match &mut self.state {
            State::Off => {}
            State::Armed { turn, text, behind } => match event {
                Event::User { text: echoed, queued: false, .. } if matches_request(echoed, text, direct) => {
                    let turn = *turn;
                    seen.push(Seen::Took { turn, queued: false });
                    self.state = State::Ours { turn, said: Said::default(), asks: BTreeSet::new() };
                }
                Event::User { .. } if direct => return self.lose(Lost::Interleaved),
                Event::User { text: echoed, queued: true, .. } if echoes(echoed, text) => {
                    let turn = *turn;
                    seen.push(Seen::Took { turn, queued: true });
                    self.state = State::Queued { turn };
                }
                // A turn of someone else's: the person's other message, or one that the agent began itself.
                Event::User { queued: false, .. } | Event::Started => *behind = true,
                Event::Done { .. } => *behind = false,
                _ => {}
            },
            State::Queued { turn } => match event {
                // The turn that was ahead is over or took the message in; ours is the one that begins.
                Event::Started => {
                    let turn = *turn;
                    self.state = State::Ours { turn, said: Said::default(), asks: BTreeSet::new() };
                }
                Event::Unqueued { .. } | Event::QueueDropped { .. } => {
                    let turn = *turn;
                    self.state = State::Off;
                    seen.push(Seen::Lost { turn, why: Lost::Unqueued });
                }
                _ => {}
            },
            State::Ours { turn, said, asks } => {
                let turn = *turn;
                let goes_on = matches!(event, Event::Said { fresh: false, .. }) && !said.text.trim().is_empty();
                said.keeps_track_of_calls(event);
                match event {
                    Event::Said { text, fresh } => said.push(text, *fresh),
                    // A change back to reasoning ends a progress message,
                    // even if the next answer arrives as continuation pieces.
                    Event::Thought { .. } if direct => said.step(),
                    Event::Thought { .. } => said.thinks(),
                    // Told beside the agent's words and no step of its own: the Thread draws the plan and the helper's card apart from its message, and no row for the to-do call.
                    Event::Plan { .. } | Event::ToolBegan { parent: Some(_), .. } => said.aside(),
                    Event::ToolBegan { title, kind, .. } if crate::activity::is_todo_update(title, kind) => said.aside(),
                    Event::ToolBegan { .. } | Event::Retrying { .. } => said.step(),
                    Event::Ask { id, .. } => {
                        said.step();
                        let first = asks.is_empty();
                        asks.insert(*id);
                        if first {
                            seen.push(Seen::Asks { turn, open: true });
                        }
                    }
                    Event::Answered { id, .. } => {
                        if asks.remove(id) && asks.is_empty() {
                            seen.push(Seen::Asks { turn, open: false });
                        }
                    }
                    // Another message begins a turn while ours is at work: what comes next answers both, or neither.
                    Event::User { queued: false, .. } => {
                        self.state = State::Off;
                        seen.push(Seen::Lost { turn, why: Lost::Interleaved });
                        return seen;
                    }
                    Event::Done { how, .. } => {
                        let end = match how {
                            Ended::Fine => {
                                let reply = said.reply();
                                if reply.is_empty() {
                                    Seen::Ended { turn, how: How::Empty }
                                } else {
                                    Seen::Replied { turn, text: reply.to_string() }
                                }
                            }
                            Ended::Stopped => Seen::Ended { turn, how: How::Stopped },
                            Ended::Failed => Seen::Ended { turn, how: How::Failed },
                        };
                        if !asks.is_empty() {
                            seen.push(Seen::Asks { turn, open: false });
                        }
                        self.state = State::Off;
                        seen.push(end);
                        return seen;
                    }
                    _ => {}
                }
                if let Some(most) = stream {
                    seen.extend(said.streaming(turn, event, most, !asks.is_empty()));
                } else {
                    seen.extend(said.early(turn, event, goes_on));
                }
            }
        }
        seen
    }

    fn lose(&mut self, why: Lost) -> Vec<Seen> {
        let turn = match std::mem::replace(&mut self.state, State::Off) {
            State::Off => return Vec::new(),
            State::Armed { turn, .. } | State::Queued { turn } | State::Ours { turn, .. } => turn,
        };
        vec![Seen::Lost { turn, why }]
    }
}

impl Default for ReplyTap {
    fn default() -> Self {
        ReplyTap::new()
    }
}

/// What in an event ends any waiting for a turn.
fn lost_by(event: &Event) -> Option<Lost> {
    match event {
        Event::Reset | Event::Hello { .. } | Event::Resumed { .. } | Event::Truncated { .. } | Event::Loading { .. } => Some(Lost::Told),
        Event::Over => Some(Lost::Over),
        _ => None,
    }
}

/// Whether what the Thread echoed is the message that was handed to it: the words may have a note before them and spaces that differ.
fn matches_request(echoed: &str, ours: &str, direct: bool) -> bool {
    if !direct { return echoes(echoed, ours) }
    let ours = squeezed(ours);
    !ours.is_empty() && (squeezed(echoed) == ours || squeezed(crate::chat_restart::displayed_user_text(echoed)) == ours)
}

fn echoes(echoed: &str, ours: &str) -> bool {
    let ours = squeezed(ours);
    !ours.is_empty() && squeezed(echoed).contains(&ours)
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::turns::ids::{Call, TurnId};

    pub(super) fn turn(n: u32) -> TurnId {
        TurnId::new(Call(1), n)
    }

    #[test]
    fn what_the_thread_echoes_is_ours_when_it_holds_our_words() {
        assert!(echoes("run the tests", "run  the tests"));
        assert!(echoes("The person's own instructions.\n\nrun the tests", "run the tests"));
        assert!(!echoes("something else", "run the tests"));
        assert!(!echoes("anything", "  "));
    }

    #[test]
    fn a_message_that_says_the_same_again_is_told_once() {
        let mut said = Said::default();
        said.push("The finding.", true);
        said.push("The finding.", true);
        assert_eq!(said.text, "The finding.");
        said.push(" More.", false);
        assert_eq!(said.text, "The finding. More.");
        said.push("Another message.", true);
        assert_eq!(said.text, "Another message.");
    }
}
