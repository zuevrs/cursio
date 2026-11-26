//! One review that goes on: the reviewer's pane, what it has been told, and what it does next. The reviewer is a SIDE of the
//! Thread (`chat_ui::side`) with a session of its own: the Thread's own way to start a side's pane (`Maker`), the line that holds its agent to the way its card says it only
//! reads (`line`), the phase a side goes through (`side::step`) and the answer no to every question its agent asks (`side::refusal`, which is what holds an agent whose read-only mode
//! still asks). Nothing of it is a row of the Thread, and nothing is said to the Thread's own agent.
//!
//! What a run does is decided by data (`next`: wait, send the brief, it answered, it failed) and done here: the brief goes ONCE, when the side is up and the brief is made (a
//! turn that was kept is read from git off the window's thread, `gather::read_kept`); the pane is closed as soon as the review has ended either way, and with the Thread.

use super::offer::Candidate;
#[cfg(all(test, feature = "offscreen"))]
use super::verdicts::State;
use super::verdicts::{Asked, TurnKey};
use super::{brief, gather, line};
use super::*;
use crate::chat::{ChatLog, How, Input, Item};
use crate::chat_ui::side::{Made, Phase, STARTS_WITHIN, Seen, Start, refusal, step};
use gpui_kit::Task;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How a review ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The reviewer said what it found: its whole answer.
    Answered(String),
    /// It could not review: why, in words for a person (lower case, no full stop).
    Failed(String),
}

/// One review that is going on in this window.
pub(super) struct Run {
    /// Which review this is: the number of its card (`verdicts`), among the ones this window gave for this Thread.
    pub id: u64,
    /// The turn it is of, and so where its card stands.
    pub turn: TurnKey,
    /// The reviewer's program, held here and never in a tab.
    terminal: Entity<Terminal>,
    /// Puts the side's name on the pane at the server, once the pane is known to be there.
    mark: Rc<dyn Fn()>,
    marked: bool,
    began: Instant,
    /// The moment of the press on the window's motion clock (`widgets::now`), which the card's seconds go from: the window tells them to the card, and a test that moves the clock moves
    /// them. `began` is the wall's own and only measures how long the pane has been coming up.
    pub(super) since: Instant,
    pub phase: Phase,
    /// The one text that goes to the reviewer, once it is made.
    brief: Option<String>,
    sent: bool,
    /// The questions of the reviewer's agent that were answered with no, by their number.
    refused: HashSet<u64>,
    _watch: Subscription,
    _wake: Task<()>,
    /// Draws the window again each second for as long as the review reads, so that the seconds of its card go on where nothing else asks for a frame (motion that is not wanted).
    _tick: Task<()>,
}

impl Run {
    /// The reviewer's pane is closed on the server, and the run is over.
    pub(super) fn close(self, cx: &App) {
        self.terminal.read(cx).close();
    }
}

/// What a run does next.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Move {
    Wait,
    /// The side is up and the brief is made, and it has not been sent.
    SendBrief,
    /// The reviewer's turn is over and it said something.
    Answered,
    /// The review cannot go on: why.
    Failed(String),
}

/// How the reviewer's own turn ended, as its log says it: the footer that comes after the brief, which is the last message of the person that is no more queued.
pub(super) fn ended_with(log: &ChatLog) -> Option<(How, String)> {
    let brief = log.items.iter().rposition(|item| matches!(item, Item::User { queued: false, .. }))?;
    log.items[brief + 1..].iter().find_map(|item| match item {
        Item::Footer { how, words, .. } => Some((*how, words.trim().to_string())),
        _ => None,
    })
}

/// What the reviewer said in its turn: its messages, with a blank line between them.
pub(super) fn answer_of(log: &ChatLog) -> String {
    crate::chat_ui::rows::turn_answer(&log.items, log.items.len()).map(|(_, said)| said).unwrap_or_default()
}

/// What a run does next, from where it is: the phase of its side, whether the brief is made and sent, how the reviewer's turn ended and what it said. A side that failed ends the
/// review with its reason; the brief goes once, when the side takes questions; an answer ends it, and so does a turn that did not end well.
pub(super) fn next(phase: &Phase, brief_made: bool, sent: bool, ended: Option<&(How, String)>, answer: &str) -> Move {
    if let Phase::Failed(why) = phase {
        return Move::Failed(why.trim().trim_end_matches('.').to_string());
    }
    if !sent {
        return if phase.takes_questions() && brief_made { Move::SendBrief } else { Move::Wait };
    }
    match ended {
        None => Move::Wait,
        Some((How::Fine, _)) if answer.trim().is_empty() => Move::Failed(tr!("it said nothing").to_string()),
        Some((How::Fine, _)) => Move::Answered,
        Some((How::Stopped, words)) => Move::Failed(if words.is_empty() { tr!("it stopped before it was done").to_string() } else { words.trim_end_matches('.').to_string() }),
        Some((How::Failed, words)) => Move::Failed(failed_words(words)),
    }
}

/// What a turn of the reviewer that failed says to a person: the sentence that the Thread's own failure card has for the same words where its table knows what happened (a
/// body of JSON, a status of HTTP, a limit, a word of a socket, nothing said), and the agent's own sentence as it said it, with no full stop, where the table does not. The card of
/// a review has no `more` to keep a provider's whole body behind, and a body is not a line.
fn failed_words(said: &str) -> String {
    crate::chat_states::known_failure_line(said).unwrap_or_else(|| said.trim().trim_end_matches('.').to_string())
}

/// What a review says where the window cannot start the reviewer's pane at all.
const NO_PANE: &str = tr_const!("this window cannot start a reviewer here");

impl ChatView {
    /// The reviews that are going on, for the tests: each one's number and the word of its phase.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn review_runs(&self) -> Vec<(u64, &'static str)> {
        self.reviewer.runs.iter().map(|run| (run.id, run.phase.word())).collect()
    }

    /// How the reviews that ended ended, as their cards say it, in the order the reviews were asked for.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn review_outcomes(&self) -> Vec<(u64, Outcome)> {
        self.reviewer
            .verdicts
            .all()
            .iter()
            .filter_map(|card| match &card.state {
                State::Reading => None,
                State::Said(answer) => Some((card.id, Outcome::Answered(answer.clone()))),
                State::Failed(why) => Some((card.id, Outcome::Failed(why.clone()))),
            })
            .collect()
    }

    /// The reviewer is told something, as `tell` tells the Thread's agent (and a test reads what was said): whether it was sent.
    fn tell_reviewer(&self, terminal: &Entity<Terminal>, input: &Input, cx: &App) -> bool {
        #[cfg(all(test, feature = "offscreen"))]
        crate::chat_ui::window_tests::told(input);
        terminal.read(cx).send_chat(input)
    }

    /// A review of the turn whose last answer is the row `ix` is begun with `candidate`: its card is put under the turn, reading, its pane is started as a side of this Thread, held to
    /// reading, and the brief is made. Where it cannot be begun the card says why, and nothing is started. The card is seen to come: a Thread that follows its end keeps it (the list's
    /// own), a reader who is a few points from the end is taken to it as a press on a row takes him (`near_end.rs`), and one who is further up is not moved.
    pub(super) fn begin_review(&mut self, ix: usize, candidate: Candidate, cx: &mut Context<Self>) {
        let Some(turn) = self.terminal.read(cx).chat().and_then(|log| TurnKey::of(&log.items, ix)) else { return };
        // ONE review at a time for a turn, and one card for each agent. The list says it and offers nobody it would refuse; this is what holds it where the list is not
        // what asked (a press that was already on its way when another review began).
        match self.reviewer.verdicts.asked(turn) {
            Asked::Reading(_) => return,
            Asked::Done(done) if done.iter().any(|(agent, _)| *agent == candidate.id) => return,
            Asked::Done(_) | Asked::Not => {}
        }
        // Where the reader is, is asked before the card is under the row: afterwards the row is taller and he is further from the end than he was.
        let near = self.near_the_end(cx);
        // A card of this agent that says it could not review is taken by the new one, so that asking again does not leave a stack of them.
        self.reviewer.verdicts.clear_failed(turn, &candidate.id);
        let id = self.reviewer.verdicts.begin(turn, candidate.id.clone(), candidate.name.clone());
        if let Err(why) = self.start_reviewer(id, turn, ix, &candidate, cx) {
            self.reviewer.verdicts.fail(id, &why);
        }
        self.cards_changed(turn, cx);
        self.keep_the_end(near, cx);
    }

    /// The pane of the reviewer, made as the Thread's side is, and the work of the brief.
    fn start_reviewer(&mut self, id: u64, key: TurnKey, ix: usize, candidate: &Candidate, cx: &mut Context<Self>) -> Result<(), String> {
        // Only the line that holds the agent to reading starts it: an agent that has none was refused where the list was made, and is never started by another.
        let line = candidate.line.clone().ok_or_else(|| candidate.refused.clone().unwrap_or_else(|| line::no_line_words(&candidate.name)))?;
        let maker = self.side_maker().ok_or_else(|| tr!(NO_PANE).to_string())?;
        let (folder, turn, kept) = {
            let log = self.terminal.read(cx).chat().ok_or_else(|| tr!("the Thread has nothing to review").to_string())?;
            // The reviewer runs in the Thread's own folder, as a path of the disk, so that it reads the files the turn changed.
            let folder = log.folder().filter(|folder| self.local && folder.is_dir()).ok_or_else(crate::chat_ui::side::folder_missing_words)?;
            let idle = !chat_msgs::Now::of(log).busy;
            let end = cards::turn_end(&log.items, log.history, idle, ix).ok_or_else(|| tr!("that turn is not over").to_string())?;
            let cwd = crate::chat_ui::govern::folder_of(&log.cwd);
            (folder, gather::turn_of_rows(&log.items, end, &cwd), gather::kept_turn(&log.items, end))
        };
        let Made { terminal, mark } = maker(cx, Start { line, cwd: Some(folder) }).ok_or_else(|| tr!(NO_PANE).to_string())?;
        let watching = terminal.clone();
        let watch = cx.observe(&watching, move |this, _, cx| this.review_poll(id, None, cx));
        let wake = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STARTS_WITHIN).await;
            this.update(cx, |this, cx| this.review_poll(id, None, cx)).ok();
        });
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let reads = this.update(cx, |this, cx| {
                    let reads = this.reviewer.runs.iter().any(|run| run.id == id);
                    if reads {
                        cx.notify();
                    }
                    reads
                });
                if !reads.unwrap_or(false) {
                    break;
                }
            }
        });
        self.reviewer.runs.push(Run {
            id,
            turn: key,
            terminal,
            mark,
            marked: false,
            began: Instant::now(),
            since: crate::widgets::now(),
            phase: Phase::Starting,
            brief: None,
            sent: false,
            refused: HashSet::new(),
            _watch: watch,
            _wake: wake,
            _tick: tick,
        });
        // However this Thread goes (its pane is closed, the window with it), the reviewers' panes do not stay on the server.
        if !std::mem::replace(&mut self.reviewer.hooked, true) {
            cx.on_release(|this, cx| {
                for run in std::mem::take(&mut this.reviewer.runs) {
                    run.terminal.read(cx).close();
                }
            })
            .detach();
        }
        // The brief: what the rows say of the turn at once, and where the turn was kept, what its checkpoints say, read by git where the window is not waiting.
        match kept {
            None => self.review_brief_ready(id, turn, None, cx),
            Some(kept) => {
                cx.spawn(async move |this, cx| {
                    let read = cx.background_executor().spawn(async move { gather::read_kept(&kept) }).await;
                    this.update(cx, |this, cx| this.review_brief_ready(id, turn, Some(read), cx)).ok();
                })
                .detach();
            }
        }
        Ok(())
    }

    /// The turn is read: the brief is made of it, and goes when the side is up. `read` is what the checkpoints of a kept turn said, where it was read: a turn whose
    /// checkpoint cannot be read keeps what its rows said.
    fn review_brief_ready(&mut self, id: u64, mut turn: brief::Turn, read: Option<Result<(Vec<String>, String), String>>, cx: &mut Context<Self>) {
        if let Some(Ok((files, diff))) = read
            && !files.is_empty()
        {
            turn.files = files;
            turn.diff = diff;
        }
        let Some(run) = self.reviewer.runs.iter_mut().find(|run| run.id == id) else { return };
        run.brief = Some(brief::review_brief(&turn));
        self.review_poll(id, None, cx);
    }

    /// What the reviewer's program told, or the minute that it may take to be up having gone by: the phase moves, every question of its agent is answered no, the brief goes
    /// once, and the review ends when the reviewer's turn does. `waited` is how long it has been starting where a test says it; the run reads its own clock otherwise.
    pub(super) fn review_poll(&mut self, id: u64, waited: Option<Duration>, cx: &mut Context<Self>) {
        let Some(at) = self.reviewer.runs.iter().position(|run| run.id == id) else { return };
        let terminal = self.reviewer.runs[at].terminal.clone();
        let seen = Seen::of(terminal.read(cx).chat(), waited.unwrap_or_else(|| self.reviewer.runs[at].began.elapsed()));
        // A question of the reviewer's agent is not the reviewer's to have answered: no, once for each.
        if let Some(input) = terminal.read(cx).chat().and_then(refusal)
            && let Input::Answer { ask, .. } = input
            && self.reviewer.runs[at].refused.insert(ask)
        {
            self.tell_reviewer(&terminal, &input, cx);
        }
        let run = &mut self.reviewer.runs[at];
        run.phase = step(&run.phase, &seen);
        if seen.heard && !run.marked {
            run.marked = true;
            (run.mark)();
        }
        let (phase, made, sent) = (run.phase.clone(), run.brief.is_some(), run.sent);
        let (ended, answer) = match terminal.read(cx).chat() {
            Some(log) => (ended_with(log), answer_of(log)),
            None => (None, String::new()),
        };
        match next(&phase, made, sent, ended.as_ref(), &answer) {
            Move::Wait => {}
            Move::SendBrief => {
                let text = self.reviewer.runs[at].brief.clone().unwrap_or_default();
                if self.tell_reviewer(&terminal, &Input::Say { text, files: Vec::new() }, cx) {
                    self.reviewer.runs[at].sent = true;
                } else {
                    self.end_run(at, Outcome::Failed(tr!("it could not be reached").to_string()), cx);
                }
            }
            Move::Answered => self.end_run(at, Outcome::Answered(answer), cx),
            Move::Failed(why) => self.end_run(at, Outcome::Failed(why), cx),
        }
        cx.notify();
    }

    /// A review has ended: its pane is closed on the server, once, and its card says how it ended.
    fn end_run(&mut self, at: usize, outcome: Outcome, cx: &mut Context<Self>) {
        let run = self.reviewer.runs.remove(at);
        let (id, turn) = (run.id, run.turn);
        run.close(cx);
        match outcome {
            Outcome::Answered(answer) => self.reviewer.verdicts.say(id, &answer),
            Outcome::Failed(why) => self.reviewer.verdicts.fail(id, &why),
        };
        self.cards_changed(turn, cx);
    }
}
