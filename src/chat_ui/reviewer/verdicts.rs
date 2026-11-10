//! The cards of the reviews by other agents that a Thread holds (item 4 of `build235_review_with_another_agent`). A card is under ONE turn of the Thread and says what a reviewer
//! found of it. It is the window's own and the agent's session never holds it, so it is no row of the Thread (`Item`: the rows are the agent's account of the session and `ChatLog::put`
//! only appends at their end): it is kept here, apart from the rows, by the turn it is under, and drawn under the last answer of that turn (`card`). A window that is opened again
//! reads the cards from a file of the session (`kept`).
//!
//! A turn is told by its place among the messages of the person and by its request's words (`TurnKey`): the place alone would put a card under another turn when the Thread was
//! gone back to an earlier message and went on, and the words alone would not tell two turns that were asked the same thing. A card whose key no turn has is not drawn.
//!
//! Nothing here touches a window or a disk.

use crate::chat::Item;
use serde::{Deserialize, Serialize};

/// The most cards a Thread keeps: the oldest that has ended goes first. A person who asks more reviews than this of one Thread has stopped reading them.
pub const MOST_CARDS: usize = 40;
/// The most characters of an answer that a card keeps and shows (a reviewer's answer is words; what is over is cut at a whole letter and the card says so).
pub const MOST_ANSWER_CHARS: usize = 24_000;
/// What a card says of an answer that was cut.
pub const CUT_WORDS: &str = "\n\n(The rest of the answer was not kept.)";
/// How many characters of the request count in a turn's key.
const KEY_CHARS: usize = 120;

/// Which turn of a Thread a card is under: how many messages of the person stood up to the request of the turn, and the request's own words, folded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TurnKey {
    pub n: u32,
    pub fp: u64,
}

impl TurnKey {
    /// The turn that the row at `at` is in: the messages of the person up to it (a message that waits in the queue is no turn yet) and the last of them, the request.
    /// None where nothing was asked before it.
    pub fn of(items: &[Item], at: usize) -> Option<TurnKey> {
        let to = at.saturating_add(1).min(items.len());
        let (mut n, mut request) = (0u32, None);
        for item in &items[..to] {
            if let Item::User { text, queued: false, .. } = item {
                n += 1;
                request = Some(text.as_str());
            }
        }
        Some(TurnKey { n, fp: fingerprint(request?) })
    }
}

/// The words of a request as one number that does not change with the way they were spaced or cased, nor with what was added after the first of them: FNV-1a over the first
/// `KEY_CHARS` letters of its words, folded to lower case and joined by one space. It is written in a file, so it must not be a hash that the next toolchain changes.
fn fingerprint(request: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let letters = request.split_whitespace().flat_map(|word| word.chars().chain(std::iter::once(' '))).flat_map(char::to_lowercase).take(KEY_CHARS);
    for letter in letters {
        let mut bytes = [0u8; 4];
        for byte in letter.encode_utf8(&mut bytes).bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// The row that ends the turn `key` names: the last answer the agent said in it, which is where the card stands. None where no turn of the rows has that key.
pub fn end_row(items: &[Item], key: TurnKey) -> Option<usize> {
    let mut n = 0u32;
    let start = items.iter().position(|item| {
        if matches!(item, Item::User { queued: false, .. }) {
            n += 1;
        }
        n == key.n && matches!(item, Item::User { queued: false, .. })
    })?;
    if TurnKey::of(items, start) != Some(key) {
        return None;
    }
    let end = items[start + 1..].iter().position(|item| matches!(item, Item::User { queued: false, .. })).map_or(items.len(), |at| start + 1 + at);
    items[start..end].iter().rposition(|item| matches!(item, Item::Said(_))).map(|at| start + at)
}

/// Where a review is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    /// The reviewer is reading. This is never kept in a file: a review that was not done when the window was closed is not one that comes back.
    Reading,
    /// The reviewer's whole answer.
    Said(String),
    /// It could not review: why, in words for a person (lower case, no full stop).
    Failed(String),
}

/// One card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    /// Which card this is in this window; it is not kept, and the next window gives its own.
    #[serde(skip)]
    pub id: u64,
    pub turn: TurnKey,
    /// What the catalogue and the config know the reviewer by (`catalogue::Entry::id`).
    pub agent: String,
    /// What a person calls it.
    pub who: String,
    pub state: State,
}

impl Verdict {
    /// The whole answer, when the reviewer gave one.
    pub fn answer(&self) -> Option<&str> {
        match &self.state {
            State::Said(answer) => Some(answer),
            _ => None,
        }
    }
}

/// The first paragraph of an answer: what the card shows of it. A paragraph ends at a blank line that no fenced block holds open, and a paragraph that is only a heading is not the one
/// that is meant (the answer's first words are the finding, not its title); where every paragraph is a heading, the first of them is.
pub fn first_paragraph(answer: &str) -> &str {
    let answer = answer.trim();
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let (mut fenced, mut start, mut offset) = (false, None::<usize>, 0usize);
    for line in answer.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
        }
        if trimmed.is_empty() && !fenced {
            if let Some(begin) = start.take() {
                spans.push((begin, offset));
            }
        } else if start.is_none() {
            start = Some(offset);
        }
        offset += line.len();
    }
    if let Some(begin) = start {
        spans.push((begin, answer.len()));
    }
    let is_title = |text: &str| text.lines().all(|line| line.trim_start().starts_with('#'));
    let pick = spans.iter().find(|(begin, end)| !is_title(&answer[*begin..*end])).or_else(|| spans.first());
    pick.map_or("", |(begin, end)| answer[*begin..*end].trim_end())
}

/// What has been asked of a turn, for the next ask (item 5): ONE review at a time for a turn, and one card for each agent. A card that says it could not review counts for
/// nothing here: the person may ask again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Nobody is reading it and no card of it has an answer: any agent may be asked.
    Not,
    /// A review of it is reading now, and these are the names of who reads: nobody else is asked until it ends or its card is dismissed.
    Reading(Vec<String>),
    /// It was reviewed: each agent that has a card with an answer under it, by the id the catalogue knows it by and by its name, in the order of the cards. Another agent may be
    /// asked, and its card stands under these; these are not asked again while their card stands.
    Done(Vec<(String, String)>),
}

/// What a Thread holds of its cards.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdicts {
    cards: Vec<Verdict>,
    /// The id the next card is given.
    next: u64,
    /// The sessions whose file was read into the cards, so that each is read once.
    read: Vec<String>,
}

impl Verdicts {
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Every card, in the order the reviews were asked for: the tests read what each one ended with.
    #[cfg(test)]
    pub fn all(&self) -> &[Verdict] {
        &self.cards
    }

    pub fn get(&self, id: u64) -> Option<&Verdict> {
        self.cards.iter().find(|card| card.id == id)
    }

    /// The cards under the turn `key`, in the order they were asked for.
    pub fn under(&self, key: TurnKey) -> impl Iterator<Item = &Verdict> {
        self.cards.iter().filter(move |card| card.turn == key)
    }

    /// A review begins: its card, reading, under the turn `turn`. Its id.
    pub fn begin(&mut self, turn: TurnKey, agent: String, who: String) -> u64 {
        self.next += 1;
        let id = self.next;
        self.cards.push(Verdict { id, turn, agent, who, state: State::Reading });
        self.cut_to_most();
        id
    }

    /// The reviewer answered: the card says what it found. An answer longer than `MOST_ANSWER_CHARS` is cut at a whole letter and says so. Whether there was a card.
    pub fn say(&mut self, id: u64, answer: &str) -> bool {
        let kept = crate::graphemes::head(answer, MOST_ANSWER_CHARS);
        let words = if kept.len() < answer.len() { format!("{kept}{CUT_WORDS}") } else { answer.to_string() };
        self.set(id, State::Said(words))
    }

    /// The review could not be done: the card says why.
    pub fn fail(&mut self, id: u64, why: &str) -> bool {
        self.set(id, State::Failed(why.trim().to_string()))
    }

    fn set(&mut self, id: u64, state: State) -> bool {
        let Some(card) = self.cards.iter_mut().find(|card| card.id == id) else { return false };
        card.state = state;
        true
    }

    /// The card is put away, whatever it says. Whether there was one.
    pub fn dismiss(&mut self, id: u64) -> bool {
        let before = self.cards.len();
        self.cards.retain(|card| card.id != id);
        self.cards.len() != before
    }

    /// What has been asked of the turn `key` (item 5): who is reading it, or who has reviewed it, or nobody.
    pub fn asked(&self, key: TurnKey) -> Asked {
        let reading: Vec<String> = self.under(key).filter(|card| card.state == State::Reading).map(|card| card.who.clone()).collect();
        if !reading.is_empty() {
            return Asked::Reading(reading);
        }
        let mut done: Vec<(String, String)> = Vec::new();
        for card in self.under(key).filter(|card| matches!(card.state, State::Said(_))) {
            if !done.iter().any(|(agent, _)| *agent == card.agent) {
                done.push((card.agent.clone(), card.who.clone()));
            }
        }
        if done.is_empty() { Asked::Not } else { Asked::Done(done) }
    }

    /// The cards of `agent` under the turn `key` that say it could not review are put away, so that asking it again does not leave a stack of them: the new card takes the place.
    /// How many went.
    pub fn clear_failed(&mut self, key: TurnKey, agent: &str) -> usize {
        let before = self.cards.len();
        self.cards.retain(|card| !(card.turn == key && card.agent == agent && matches!(card.state, State::Failed(_))));
        before - self.cards.len()
    }

    /// The cards that a file may keep: the ones that have ended.
    pub fn kept(&self) -> Vec<Verdict> {
        self.cards.iter().filter(|card| card.state != State::Reading).cloned().collect()
    }

    /// The cards of the file of `session`, given once: they come before the ones asked for in this window, and a card that stands already (the same turn, agent and words) is not put
    /// twice. Whether any was added.
    pub fn read_from(&mut self, session: &str, cards: Vec<Verdict>) -> bool {
        if self.was_read(session) {
            return false;
        }
        self.read.push(session.to_string());
        let mut earlier = Vec::new();
        for mut card in cards {
            let stands = self.cards.iter().any(|have| have.turn == card.turn && have.agent == card.agent && have.state == card.state);
            if stands || card.state == State::Reading {
                continue;
            }
            self.next += 1;
            card.id = self.next;
            earlier.push(card);
        }
        let added = !earlier.is_empty();
        if added {
            earlier.append(&mut self.cards);
            self.cards = earlier;
            self.cut_to_most();
        }
        added
    }

    /// Whether the file of `session` was read already.
    pub fn was_read(&self, session: &str) -> bool {
        self.read.iter().any(|read| read == session)
    }

    /// The turns that have a card, each once, in the order of their first card.
    pub fn turns(&self) -> Vec<TurnKey> {
        let mut turns: Vec<TurnKey> = Vec::new();
        for card in &self.cards {
            if !turns.contains(&card.turn) {
                turns.push(card.turn);
            }
        }
        turns
    }

    /// The oldest cards that have ended go when there are more than `MOST_CARDS`; one that is reading is never lost.
    fn cut_to_most(&mut self) {
        while self.cards.len() > MOST_CARDS {
            let Some(at) = self.cards.iter().position(|card| card.state != State::Reading) else { break };
            self.cards.remove(at);
        }
    }
}
