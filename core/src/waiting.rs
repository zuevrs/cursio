//! The one queue of everything that an agent waits on the user for: a permission, a question, a plan to approve, a sign-in.
//!
//! The places that know of an ask are many (a chat's own list, what an agent said of itself through its hooks, omp's dialog
//! over TSP, a computer that is not open) and each has told it in its own way. The queue is fed from all of them and keeps
//! ONE entry for each ask, however many of them see it, in the order the user is to meet them in. What shows an ask (the
//! chat, the rail's card, a notification, a count) reads the queue and not the sources, so none of them can disagree
//! with another; and an answer goes through it, which says which road must carry it and refuses a second answer to
//! the same ask.
//!
//! It holds no window and no clock of its own (the caller says what time it is), so it is in the headless build too.

use crate::chat::AskKind;
use std::collections::HashMap;
use std::fmt;
use std::time::{Duration, Instant};

/// How long an answer is remembered while a source still says what was answered: the agent takes a moment to leave the
/// state it was in, and what is still said of that moment is not a new ask. Past it, an ask that is still said is asked
/// again (the answer did not take), and it is a new entry.
const ANSWER_HOLD: Duration = Duration::from_secs(15);

/// Which pane an ask is in, as the rail names one: the computer (`None` for this one) and the pane's number.
pub type Key = (Option<String>, u32);

/// What an agent waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// It wants to do something, and asks to be let.
    Permission,
    /// It asks the user to choose, or to write.
    Question,
    /// It shows a plan, and asks if that is what is to be done.
    Plan,
    /// It cannot go on until the user has signed in.
    SignIn,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Permission => tr!("Permission"),
            Kind::Question => tr!("Question"),
            Kind::Plan => tr!("Plan"),
            Kind::SignIn => tr!("Sign-in"),
        }
    }

    /// Where the kind stands in the queue: what is a few seconds' work for the user (a permission, a question) comes before
    /// what is a decision (a plan), and that before what is a chore (a sign-in).
    fn tier(self) -> u8 {
        match self {
            Kind::Permission | Kind::Question => 0,
            Kind::Plan => 1,
            Kind::SignIn => 2,
        }
    }

    /// What an ask of a chat is. The kind that the chat's wire has no word for, a sign-in, is a question that is about it.
    pub fn of_chat(what: AskKind, title: &str) -> Kind {
        match what {
            AskKind::Permission => Kind::Permission,
            AskKind::Plan => Kind::Plan,
            AskKind::Question if says_sign_in(&title.trim().to_lowercase()) => Kind::SignIn,
            AskKind::Question => Kind::Question,
        }
    }

    /// What an agent that said only that it waits, and in which words, asks. The words that Cursio's own chat engine
    /// says begin with the kind; the words of the agents' hooks are read for what they ask about; and what says nothing
    /// is a question, which is the one that is not to be left.
    pub fn of_words(words: &str) -> Kind {
        let lower = words.trim().to_lowercase();
        if is_sign_in(&lower) {
            Kind::SignIn
        } else if lower.starts_with("plan:") || lower.starts_with("plan ") || lower.contains("approve the plan") {
            Kind::Plan
        } else if lower.starts_with("question") {
            Kind::Question
        } else if ["permission", "allow", "approve", "wants to ", "to use "].iter().any(|word| lower.contains(word)) {
            Kind::Permission
        } else {
            Kind::Question
        }
    }
}

fn is_sign_in(lower: &str) -> bool {
    ["sign in", "sign-in", "signing in", "log in", "login"].iter().any(|word| lower.starts_with(word))
}

/// The title of a chat's question that asks to sign in: the verb first, as the engine put it until `build240`, or the plain fact that its card
/// now begins with (`pi is not signed in`).
fn says_sign_in(lower: &str) -> bool {
    is_sign_in(lower) || lower.ends_with(" is not signed in")
}

/// How much an offer of a list costs to say yes to: what it is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    /// It says nothing about what it does.
    Neutral,
    /// It lets the agent do it, this once.
    Allow,
    /// It lets the agent do it, and the next time too.
    Always,
    /// It refuses.
    Deny,
}

impl Risk {
    /// What the words of an offer say. The words that refuse are the chat's (`ask_row` in `chat_ui.rs`) and a few more.
    pub fn of(label: &str) -> Risk {
        let lower = label.trim().to_lowercase();
        let begins = |words: &[&str]| words.iter().any(|word| lower == *word || lower.starts_with(&format!("{word} ")));
        if begins(&["reject", "deny", "no", "not", "don't", "do not", "cancel", "skip", "decline", "stop"]) {
            Risk::Deny
        } else if lower.contains("always") || lower.contains("don't ask again") || lower.contains("for this session") {
            Risk::Always
        } else if begins(&["allow", "yes", "accept", "approve", "proceed", "ok", "continue", "trust", "run"]) {
            Risk::Allow
        } else {
            Risk::Neutral
        }
    }
}

/// One of the things that an ask offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// What an answer names it by: its place in the list of the source, as a number.
    pub id: String,
    pub label: String,
    pub risk: Risk,
}

/// The offers of an ask, from the words that the source has for them, in its order.
pub fn choices<S: AsRef<str>>(labels: &[S]) -> Vec<Choice> {
    labels
        .iter()
        .enumerate()
        .map(|(at, label)| Choice { id: at.to_string(), label: label.as_ref().to_string(), risk: Risk::of(label.as_ref()) })
        .collect()
}

/// The first word of an offer in lower case, without the marks that the agents hang on it: `Yes, proceed (y)` is `yes`, `(Y)es` is `y`,
/// `Don’t ask again` is `don't`. `Risk::of` reads a word only when a space follows it, so Claude Code's and Codex's comma forms
/// (`Yes, proceed`, `No, and tell Claude what to do`) read Neutral there; the guard of `cursio answer` must not be fooled by them.
fn first_word(label: &str) -> String {
    label
        .trim()
        .trim_start_matches(|ch: char| !ch.is_alphanumeric())
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || matches!(ch, '\'' | '\u{2019}'))
        .map(|ch| if ch == '\u{2019}' { '\'' } else { ch })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether an offer refuses what the agent asked: the words of `Risk::Deny`, and as the comma forms and the bare letters say them.
/// What a person is to choose among is not read here; this is what an AGENT may press at a helper's ask (it may refuse for the user).
pub fn offer_refuses(label: &str) -> bool {
    const REFUSING: [&str; 11] = ["reject", "deny", "no", "n", "not", "don't", "cancel", "skip", "decline", "stop", "abort"];
    Risk::of(label) == Risk::Deny || REFUSING.contains(&first_word(label).as_str())
}

/// Whether an offer lets the agent do what it asked: not a refusal, and either `Risk` says so or the first word does (the comma
/// forms), and whatever says always or do-not-ask-again. An offer that says nothing of the kind (`Keep planning`) is neither.
pub fn offer_allows(label: &str) -> bool {
    const ALLOWING: [&str; 13] =
        ["allow", "yes", "y", "accept", "approve", "proceed", "ok", "okay", "continue", "trust", "run", "grant", "always"];
    !offer_refuses(label)
        && (matches!(Risk::of(label), Risk::Allow | Risk::Always) || ALLOWING.contains(&first_word(label).as_str()))
}

/// Whether an ask is a permission to give, as far as what can be seen of it says: one of its offers lets the agent do it, or the words
/// the agent said of its waiting are a permission's or a plan's (approving a plan lets it write). What neither shows is a question,
/// which an agent may answer for the user.
pub fn asks_permission<S: AsRef<str>>(offers: &[S], words: Option<&str>) -> bool {
    offers.iter().any(|offer| offer_allows(offer.as_ref()))
        || words.is_some_and(|words| matches!(Kind::of_words(words), Kind::Permission | Kind::Plan))
}

/// Who says that an agent waits, richest first: where two say it of the same pane, the first has the words and the road for the
/// answer. Declared in this order for `Ord`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    /// The chat of the pane (`cursio acp`): the question as the agent asked it, with its numbered offers and its ask's number.
    Acp,
    /// omp's own dialog, over TSP.
    Tsp,
    /// What the agent said of itself (its hooks, `cursio status`) with what is read from the pane's screen.
    Status,
    /// A computer that is watched and not open: what it says of its panes.
    Remote,
}

/// Which road an answer is to go by. What it carries is `Carry`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    /// To the program that tells the chat of the pane, which says it to the agent's request: the ask is the chat's number
    /// for it (`chat::Input::Answer`), and one that is no longer asked is not answered by it.
    Acp { pane: Key, ask: u64 },
    /// As keys typed into the pane, after the list on its screen was read again (a terminal agent's dialog).
    Keys { pane: Key },
    /// The keys that omp's dialog takes, which its own description gives (`tsp::Ask::pick`).
    Tsp { pane: Key },
    /// Over the connection to a computer that is not open.
    Remote { machine: String, pane: u32 },
}

/// What a source says of an ask, as the queue takes it. A source says all that it has every time it is asked (`Queue::sync`):
/// what it no longer says is no longer asked.
#[derive(Clone, Debug)]
pub struct Item {
    pub key: Key,
    pub source: Source,
    /// What tells this ask from the next of the same pane, as far as the source can: a chat's number for it. Empty where the
    /// source says only that the agent waits; the next ask is then a new one once the agent has worked in between.
    pub ident: String,
    pub kind: Kind,
    /// The agent, as the rail calls it ("Claude").
    pub agent: String,
    /// Where it is, as the user would say it: the pane's tab.
    pub place: Option<String>,
    pub title: String,
    pub body: Vec<String>,
    pub options: Vec<Choice>,
    /// The answer may be written instead of chosen.
    pub free_text: bool,
    /// How long it had waited when the source first said it; zero when that is not known.
    pub waited: Duration,
    pub route: Route,
}

impl Item {
    pub fn new(key: Key, source: Source, kind: Kind, title: impl Into<String>, route: Route) -> Item {
        Item {
            key,
            source,
            ident: String::new(),
            kind,
            agent: String::new(),
            place: None,
            title: title.into(),
            body: Vec::new(),
            options: Vec::new(),
            free_text: false,
            waited: Duration::ZERO,
            route,
        }
    }
}

/// An ask, as it is shown wherever it is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Id(String);

impl Id {
    fn new(key: &Key, serial: u64) -> Id {
        Id(format!("{}:{}#{serial}", key.0.as_deref().unwrap_or(""), key.1))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// One ask of an agent to the user, once, whatever number of sources see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    /// What it is called by in every place, until it is answered or withdrawn: it stays the same while the ask is redrawn,
    /// told again, or seen by one more source, and a notification for it is named after it.
    pub id: Id,
    pub key: Key,
    pub kind: Kind,
    pub agent: String,
    pub place: Option<String>,
    pub title: String,
    pub body: Vec<String>,
    pub options: Vec<Choice>,
    pub free_text: bool,
    /// When it began to be waited for (before the window saw it, where the source knew).
    pub since: Instant,
    /// The richest source that says it: its words are these and its road is `route`.
    pub source: Source,
    /// Every source that says it, richest first.
    pub seen_by: Vec<Source>,
    pub route: Route,
}

impl Waiting {
    /// The computer it is on: `None` for this one.
    pub fn machine(&self) -> Option<&str> {
        self.key.0.as_deref()
    }

    pub fn pane(&self) -> u32 {
        self.key.1
    }

    /// What of it is told to whoever looks at it: not the time it has waited, which is always changing.
    fn shows_as(&self, other: &Waiting) -> bool {
        self.kind == other.kind
            && self.agent == other.agent
            && self.place == other.place
            && self.title == other.title
            && self.body == other.body
            && self.options == other.options
            && self.free_text == other.free_text
    }
}

/// Where an answer was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The chat of the pane. What is answered there does not pass through the queue (the chat tells its own engine); the queue learns of it
    /// from the sources, which stop saying the ask.
    #[cfg(test)]
    Chat,
    Rail,
}

impl Place {
    /// The place as the line of the Thread that tells where an ask was answered names it (`(from the rail)`): a phrase of its own, asked of the language.
    pub fn words(self) -> &'static str {
        match self {
            #[cfg(test)]
            Place::Chat => tr!("the thread"),
            Place::Rail => tr!("the rail"),
        }
    }
}

/// Why an ask is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// No source says it any more: the turn was cancelled, the agent went on or went away, it was answered in the pane.
    Withdrawn,
    /// Answered through the queue, from here.
    Answered(Place),
    /// The next ask of the same pane has taken its place.
    Replaced,
}

/// What a sync did to the queue, for what shows it to follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// A new ask: the one kind of change that may make a sound.
    Raised(Id),
    /// The same ask, told in other words or seen by one more source: to be updated where it is shown, quietly.
    Changed(Id),
    /// It is gone, and the places that show it take it away.
    Removed { id: Id, key: Key, why: Why },
}

/// What an answer is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// One of the offers, by its place in the list.
    Option(usize),
    /// Words that the user wrote.
    Text(String),
    /// Not an answer: the ask is given up (Escape).
    #[cfg(test)]
    Skip,
}

/// What an answer is to say, and where it is to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    pub route: Route,
    pub pick: Pick,
    /// What the user chose, or wrote, in words: what a place that shows the ask answered says.
    pub label: String,
}

/// An answer that the queue took: what to carry, and the change to show.
#[derive(Debug, PartialEq, Eq)]
pub struct Taken {
    pub carry: Carry,
    pub change: Change,
}

/// Why an answer was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Somebody did, a moment ago: nothing is sent.
    Already { by: Place, label: String },
    /// It is not asked any more, or it is another ask by now.
    Gone,
    /// It is not one of what the ask offers, or the ask takes no words.
    NoSuchOffer,
    /// Nothing was written.
    NoWords,
}

impl Refused {
    pub fn words(&self) -> String {
        match self {
            // One whole sentence for each place that an answer can come from.
            Refused::Already { by, label } => match by {
                #[cfg(test)]
                Place::Chat => tr_f!("Already answered from the thread: {label}", label = label),
                Place::Rail => tr_f!("Already answered from the rail: {label}", label = label),
            },
            Refused::Gone => tr!("That is not asked any more").to_string(),
            Refused::NoSuchOffer => tr!("That is not one of the choices").to_string(),
            Refused::NoWords => tr!("Nothing to say").to_string(),
        }
    }
}

/// How the queue stands with the agent of a pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// It has an ask in the queue, in these words: it needs the person.
    Asks(String),
    /// Its ask was answered through the queue a moment ago: what the agent still says of that ask is old, and is not news.
    Answered,
}

impl Standing {
    /// Whether it needs the person: what a tab's dot, a row's look and the Dock count all follow.
    pub fn needs_you(&self) -> bool {
        matches!(self, Standing::Asks(_))
    }
}

/// An answer that was taken and did not get there, because nothing reached the computer the ask is on. It stays with the ask, which is still
/// asked, so that the person does not give it twice: it is sent when the computer answers again, if the ask is then what it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub pick: Pick,
    /// What was chosen, in the words of the card.
    pub label: String,
    /// What the ask said when it was answered: the answer goes again to that ask and to none other, for "yes" to a question that has
    /// changed since is worse than none.
    pub asked: String,
    /// The ask it was given to: a send that goes out again for it ends as that ask's (`Queue::delivered`, `Queue::unsent`).
    pub ask: Id,
    /// How many times the agent had spoken when the answer was picked, where its computer says it (`farwatch::Row::said`): the words of an ask cannot tell it from the same ask
    /// made again, for a permission for one command is worded as the permission for the next, and the count can. None for a computer that does not say it (`Queue::bind_kept`).
    pub said: Option<u64>,
    /// The intent that the press was sent with (`cursio answer --intent`), which it is sent again with: Cursio there carries a press out once for its intent, so a press that did get there the first time is
    /// not made again by the second send. Only a press that has one is kept, for a computer that cannot do it would make the press twice (`Queue::bind_kept`).
    pub intent: Option<u64>,
    /// Why it did not get there, in a line.
    pub why: String,
}

struct Entry {
    waiting: Waiting,
    /// The last ident that each source said, kept when the source goes quiet: a source that comes back with another is
    /// telling the next ask.
    idents: HashMap<Source, String>,
    /// When it was raised, among all that were: what orders two that began at the same time.
    serial: u64,
    /// The answer that did not get there (`Queue::unsent`).
    kept: Option<Kept>,
}

/// What was answered through the queue: it stays for a while, so that what the sources still say of it is not taken for a new ask.
struct Answered {
    /// The ask as it stood when it was answered, which is what an answer that did not get there gives back.
    entry: Entry,
    by: Place,
    label: String,
    pick: Pick,
    at: Instant,
    /// The answer is on its way over a connection that may not be there (`Route::Remote`), and whether it got there is not known: the ask
    /// is not asked again as a new one however long that takes (`Queue::delivered`, `Queue::unsent`).
    awaiting: bool,
}

/// Everything that waits for the user, once each.
#[derive(Default)]
pub struct Queue {
    entries: HashMap<Key, Entry>,
    answered: HashMap<Key, Answered>,
    serial: u64,
}

impl Queue {
    /// A queue whose asks are numbered from `serial` on: the first it raises is `serial + 1` (`Id`), where `Queue::default()` begins from nought. The caller says where, as it
    /// says the time: what an ask is called by names the notification that tells of it (`notify::Notifier::ask`), and a notification can outlast the run that told it and be
    /// pressed in the next, so a run that tells the system begins its numbers where no run before it got to (`notify::Notifier::first_ask_number`).
    pub fn starting_at(serial: u64) -> Queue {
        Queue { serial, ..Queue::default() }
    }

    /// Takes what every source says now (all of it: what is not said is no longer asked), and says what that changed.
    pub fn sync(&mut self, items: Vec<Item>, now: Instant) -> Vec<Change> {
        // By pane, in the order the panes first appear, and one word per source for each.
        let mut order: Vec<Key> = Vec::new();
        let mut groups: HashMap<Key, Vec<Item>> = HashMap::new();
        for item in items {
            let group = groups.entry(item.key.clone()).or_insert_with(|| {
                order.push(item.key.clone());
                Vec::new()
            });
            match group.iter().position(|have| have.source == item.source) {
                Some(at) => group[at] = item,
                None => group.push(item),
            }
        }
        let mut changes = Vec::new();
        // What was answered is forgotten when the agents have had time to take it up, or when nothing says it any more.
        self.answered.retain(|key, done| {
            (done.awaiting || now.saturating_duration_since(done.at) < ANSWER_HOLD) && groups.contains_key(key)
        });
        // What no source says is over.
        let mut over: Vec<Key> = self.entries.keys().filter(|key| !groups.contains_key(*key)).cloned().collect();
        over.sort();
        for key in over {
            if let Some(entry) = self.entries.remove(&key) {
                changes.push(Change::Removed { id: entry.waiting.id, key, why: Why::Withdrawn });
            }
        }
        for key in order {
            let Some(mut group) = groups.remove(&key) else {
                continue;
            };
            group.sort_by_key(|item| item.source);
            // What was answered stays hidden for as long as the sources say only what they said then.
            if let Some(done) = self.answered.get(&key) {
                if group.iter().all(|item| done.entry.idents.get(&item.source) == Some(&item.ident)) {
                    continue;
                }
                self.answered.remove(&key);
            }
            let Some(entry) = self.entries.get_mut(&key) else {
                self.raise(key, &group, now, &mut changes);
                continue;
            };
            // The richest source decides whether this is the same ask: one it has not said before joins it.
            let lead = &group[0];
            if entry.idents.get(&lead.source).is_some_and(|ident| *ident != lead.ident) {
                if let Some(old) = self.entries.remove(&key) {
                    changes.push(Change::Removed { id: old.waiting.id, key: key.clone(), why: Why::Replaced });
                }
                self.raise(key, &group, now, &mut changes);
                continue;
            }
            for item in &group {
                entry.idents.insert(item.source, item.ident.clone());
            }
            let now_is = merged(entry.waiting.id.clone(), &key, &group, entry.waiting.since);
            if !now_is.shows_as(&entry.waiting) {
                changes.push(Change::Changed(now_is.id.clone()));
            }
            entry.waiting = now_is;
            if entry.kept.as_ref().is_some_and(|kept| kept.asked != entry.waiting.title) {
                entry.kept = None;
            }
        }
        changes
    }

    fn raise(&mut self, key: Key, group: &[Item], now: Instant, changes: &mut Vec<Change>) {
        self.serial += 1;
        let id = Id::new(&key, self.serial);
        let waited = group.iter().map(|item| item.waited).max().unwrap_or_default();
        let since = now.checked_sub(waited).unwrap_or(now);
        let idents = group.iter().map(|item| (item.source, item.ident.clone())).collect();
        let waiting = merged(id.clone(), &key, group, since);
        self.entries.insert(key, Entry { waiting, idents, serial: self.serial, kept: None });
        changes.push(Change::Raised(id));
    }

    /// Takes an answer from `by`, if the ask is still asked, and says where it is to go. The ask is gone from the queue at once, so
    /// that a second answer (the chat and the rail at the same moment, a key pressed twice) is refused and sends nothing.
    pub fn answer(&mut self, id: &Id, by: Place, pick: Pick, now: Instant) -> Result<Taken, Refused> {
        let Some(key) = self.entries.iter().find(|(_, entry)| entry.waiting.id == *id).map(|(key, _)| key.clone()) else {
            return Err(match self.answered.values().find(|done| done.entry.waiting.id == *id) {
                Some(done) => Refused::Already { by: done.by, label: done.label.clone() },
                None => Refused::Gone,
            });
        };
        let waiting = &self.entries[&key].waiting;
        let label = match &pick {
            Pick::Option(at) => match waiting.options.get(*at) {
                Some(choice) => choice.label.clone(),
                // A source that does not know its offers (the list is read from the pane's screen as the answer is typed).
                None if waiting.options.is_empty() => tr_f!("option {}", at + 1),
                None => return Err(Refused::NoSuchOffer),
            },
            Pick::Text(text) if text.trim().is_empty() => return Err(Refused::NoWords),
            Pick::Text(text) if waiting.free_text || waiting.options.is_empty() => text.trim().to_string(),
            Pick::Text(_) => return Err(Refused::NoSuchOffer),
            #[cfg(test)]
            Pick::Skip => "Skipped".to_string(),
        };
        let carry = Carry { route: waiting.route.clone(), pick: pick.clone(), label: label.clone() };
        let awaiting = matches!(carry.route, Route::Remote { .. });
        let entry = self.entries.remove(&key).expect("it was just found");
        let change = Change::Removed { id: id.clone(), key: key.clone(), why: Why::Answered(by) };
        self.answered.insert(key, Answered { entry, by, label, pick, at: now, awaiting });
        Ok(Taken { carry, change })
    }

    /// The answer to the ask `id` went over the connection to a computer and got there: from now on it is held as any answer is, counting
    /// from now. It says it of that ask alone: a send can end long after the pane has another question and another answer on its way, and
    /// what it learned is not about them.
    pub fn delivered(&mut self, key: &Key, id: &Id, now: Instant) {
        if let Some(done) = self.answered.get_mut(key).filter(|done| done.awaiting && done.entry.waiting.id == *id) {
            done.awaiting = false;
            done.at = now;
        }
    }

    /// The answer to the ask `id` went over the connection to a computer and did not get there. The ask is still asked, and is the same
    /// one: it is back as it was, under its own name, and nothing of it is raised again. With `keep` (nothing reached the computer) the
    /// answer stays with it, to be sent when the computer answers again (`retry`); without (the computer was reached and refused it) the
    /// person sees why and answers again. False when there is nothing to give back: the ask is gone, another has taken its place, or the
    /// answer that is on its way now is not the one of `id` (the news of an older send never undoes a newer answer).
    pub fn unsent(&mut self, key: &Key, id: &Id, why: &str, keep: bool) -> bool {
        if self.entries.contains_key(key) || !self.answered.get(key).is_some_and(|done| done.awaiting && done.entry.waiting.id == *id) {
            return false;
        }
        let Some(done) = self.answered.remove(key) else {
            return false;
        };
        let mut entry = done.entry;
        entry.kept = keep.then(|| Kept {
            pick: done.pick,
            label: done.label,
            asked: entry.waiting.title.clone(),
            ask: entry.waiting.id.clone(),
            said: None,
            intent: None,
            why: why.to_string(),
        });
        self.entries.insert(key.clone(), entry);
        true
    }

    /// The answer that `unsent` kept for the ask of a pane was picked while the agent had spoken `said` times: it is sent again only while that is still so (`Kept::said`), and with the `intent` that it
    /// was sent with (`Kept::intent`).
    pub fn bind_kept(&mut self, key: &Key, said: Option<u64>, intent: Option<u64>) {
        if let Some(kept) = self.entries.get_mut(key).and_then(|entry| entry.kept.as_mut()) {
            kept.said = said;
            kept.intent = intent;
        }
    }

    /// What a second answer to a pane meets while the first is still on its way over the connection to a computer: the ask is gone from
    /// the queue then (it was taken), what the pane asks next is not listed until the first has ended, and nothing names an ask for the
    /// second to be refused by. Refused as an answer to the same ask is (`answer`), so that two presses send one answer. None where
    /// no answer to the pane is on its way.
    pub fn on_its_way(&self, key: &Key) -> Option<Refused> {
        let done = self.answered.get(key).filter(|done| done.awaiting)?;
        Some(Refused::Already { by: done.by, label: done.label.clone() })
    }

    /// The answer that was kept for the ask of a pane, taken to be sent again now that the computer answers: through the queue, as an answer
    /// is, so that the ask is gone from every place and a second answer is refused. None when nothing is kept, or when the ask is not what
    /// it was meant for any more (its words changed, or it no longer offers what was chosen).
    pub fn retry(&mut self, key: &Key, now: Instant) -> Option<Kept> {
        let entry = self.entries.get_mut(key)?;
        let kept = entry.kept.take()?;
        if kept.asked != entry.waiting.title {
            return None;
        }
        let id = entry.waiting.id.clone();
        self.answer(&id, Place::Rail, kept.pick.clone(), now).ok().map(|_| kept)
    }

    /// The person takes the kept answer back: nothing is sent when the computer answers, and the ask waits as it did.
    pub fn forget_kept(&mut self, key: &Key) -> bool {
        self.entries.get_mut(key).and_then(|entry| entry.kept.take()).is_some()
    }

    /// The answer kept for the ask of a pane, for the card to say so.
    pub fn kept_of(&self, key: &Key) -> Option<&Kept> {
        self.entries.get(key)?.kept.as_ref()
    }

    /// The panes of a computer that an answer is kept for, in a fixed order.
    pub fn kept_on(&self, machine: &str) -> Vec<Key> {
        let mut keys: Vec<Key> =
            self.entries.iter().filter(|(key, entry)| key.0.as_deref() == Some(machine) && entry.kept.is_some()).map(|(key, _)| key.clone()).collect();
        keys.sort();
        keys
    }

    /// What the queue says of each pane it knows of, for whatever draws that pane's agent (the dot of its tab): the one place that says
    /// whether a pane needs the person, so that the tabs, the rail's order and the Dock count do not each have a rule of their own.
    pub fn standings(&self) -> HashMap<Key, Standing> {
        let mut all: HashMap<Key, Standing> = self.answered.keys().map(|key| (key.clone(), Standing::Answered)).collect();
        all.extend(self.entries.iter().map(|(key, entry)| (key.clone(), Standing::Asks(entry.waiting.title.clone()))));
        all
    }

    /// Everything that waits, in the order it is to be met in: permissions and questions, then plans, then sign-ins, and the
    /// one that has waited longest first inside each.
    pub fn ordered(&self) -> Vec<&Waiting> {
        let mut all: Vec<&Entry> = self.entries.values().collect();
        all.sort_by_key(|entry| (entry.waiting.kind.tier(), entry.waiting.since, entry.serial));
        all.into_iter().map(|entry| &entry.waiting).collect()
    }

    /// The ask that comes after this one, going round: what the jump key goes to. The first, for none or for one that is gone. (The jump
    /// key still goes by `rail::Jumped`, which also takes in what finished and what failed; this is for what is only asks.)
    #[cfg(test)]
    pub fn next(&self, after: Option<&Id>) -> Option<&Waiting> {
        let all = self.ordered();
        match after.and_then(|id| all.iter().position(|waiting| waiting.id == *id)) {
            Some(at) => all.get((at + 1) % all.len()).copied(),
            None => all.first().copied(),
        }
    }

    /// How many ask. A pane asks one thing at a time, so this is also how many panes wait for the user.
    pub fn count(&self) -> usize {
        self.entries.len()
    }

    /// What each pane that waits asks.
    #[cfg(test)]
    pub fn by_pane(&self) -> HashMap<&Key, &Waiting> {
        self.entries.iter().map(|(key, entry)| (key, &entry.waiting)).collect()
    }

    pub fn of_pane(&self, key: &Key) -> Option<&Waiting> {
        self.entries.get(key).map(|entry| &entry.waiting)
    }

    pub fn get(&self, id: &Id) -> Option<&Waiting> {
        self.entries.values().map(|entry| &entry.waiting).find(|waiting| waiting.id == *id)
    }

    /// Where an ask stands among all, and how many there are: "2 of 3".
    #[cfg(test)]
    pub fn place_of(&self, id: &Id) -> Option<(usize, usize)> {
        let all = self.ordered();
        all.iter().position(|waiting| waiting.id == *id).map(|at| (at + 1, all.len()))
    }

    /// What is in the queue, one line each, in order: for a script to read.
    pub fn lines(&self) -> Vec<String> {
        let all = self.ordered();
        let total = all.len();
        all.iter()
            .enumerate()
            .map(|(at, waiting)| {
                let machine = waiting.machine().map(|name| format!("{name}:")).unwrap_or_default();
                let sources: Vec<String> = waiting.seen_by.iter().map(|source| format!("{source:?}").to_lowercase()).collect();
                let offers: Vec<&str> = waiting.options.iter().map(|choice| choice.label.as_str()).collect();
                let kept = match self.kept_of(&waiting.key) {
                    Some(kept) => format!(" | unsent: {} ({})", kept.label, kept.why),
                    None => String::new(),
                };
                format!(
                    "{} of {total}: {} | pane {machine}{} | {} | {} | {} | {}{kept}",
                    at + 1,
                    waiting.kind.word().to_lowercase(),
                    waiting.pane(),
                    waiting.agent,
                    waiting.title,
                    sources.join("+"),
                    offers.join(" / ")
                )
            })
            .collect()
    }
}

/// What the sources say of one ask, as one: the richest has the say, and one that has not a word for something is filled in
/// by the next (the status of a pane has the agent's name and the tab where the chat's words have only the question).
fn merged(id: Id, key: &Key, group: &[Item], since: Instant) -> Waiting {
    let mut by_richness: Vec<&Item> = group.iter().collect();
    by_richness.sort_by_key(|item| item.source);
    let lead = by_richness[0];
    let first = |has: fn(&Item) -> bool| by_richness.iter().copied().find(|item| has(item));
    Waiting {
        id,
        key: key.clone(),
        kind: lead.kind,
        agent: first(|item| !item.agent.is_empty()).map(|item| item.agent.clone()).unwrap_or_default(),
        place: by_richness.iter().find_map(|item| item.place.clone()),
        title: first(|item| !item.title.is_empty()).map(|item| item.title.clone()).unwrap_or_default(),
        body: first(|item| !item.body.is_empty()).map(|item| item.body.clone()).unwrap_or_default(),
        options: first(|item| !item.options.is_empty()).map(|item| item.options.clone()).unwrap_or_default(),
        free_text: lead.free_text,
        since,
        source: lead.source,
        seen_by: by_richness.iter().map(|item| item.source).collect(),
        route: lead.route.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(n: u32) -> Key {
        (None, n)
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    /// A time that has an hour behind it, so that what has waited a while can be told.
    fn t0() -> Instant {
        Instant::now() + secs(3600)
    }

    /// What the chat of a pane says of an ask.
    fn chat(n: u32, ask: u64, kind: Kind, title: &str) -> Item {
        let mut item = Item::new(pane(n), Source::Acp, kind, title, Route::Acp { pane: pane(n), ask });
        item.ident = ask.to_string();
        item.options = choices(&["Allow once", "Allow always", "Reject"]);
        item
    }

    /// What the pane's status says: that it waits, and in which words.
    fn said(n: u32, kind: Kind, title: &str) -> Item {
        Item::new(pane(n), Source::Status, kind, title, Route::Keys { pane: pane(n) })
    }

    fn titles(queue: &Queue) -> Vec<String> {
        queue.ordered().iter().map(|waiting| waiting.title.clone()).collect()
    }

    #[test]
    fn what_an_ask_is_comes_from_what_the_source_knows_or_from_its_words() {
        assert_eq!(Kind::of_chat(AskKind::Permission, "Run ls"), Kind::Permission);
        assert_eq!(Kind::of_chat(AskKind::Plan, "Tidy"), Kind::Plan);
        assert_eq!(Kind::of_chat(AskKind::Question, "Which mode?"), Kind::Question);
        assert_eq!(Kind::of_chat(AskKind::Question, "Sign in to Cursor"), Kind::SignIn);
        // build240: the question of the engine is the fact now (`ask_to_sign_in`), and it is still the kind of a sign-in.
        assert_eq!(Kind::of_chat(AskKind::Question, "pi is not signed in"), Kind::SignIn);
        assert_eq!(Kind::of_chat(AskKind::Question, "Which folder is not signed in the list?"), Kind::Question);
        assert_eq!(Kind::of_words("Permission: Run cargo test"), Kind::Permission);
        assert_eq!(Kind::of_words("Question: Which mode?"), Kind::Question);
        assert_eq!(Kind::of_words("Plan: Refactor tabs layout"), Kind::Plan);
        assert_eq!(Kind::of_words("Sign in: Cursor"), Kind::SignIn);
        assert_eq!(Kind::of_words("Claude needs your permission to use Bash"), Kind::Permission);
        assert_eq!(Kind::of_words("Codex wants to run `ls`"), Kind::Permission);
        // What says nothing is the one that is not to be left.
        assert_eq!(Kind::of_words("Waiting for you"), Kind::Question);
    }

    #[test]
    fn an_offer_is_drawn_by_what_its_words_cost() {
        assert_eq!(Risk::of("Allow once"), Risk::Allow);
        assert_eq!(Risk::of("Allow always"), Risk::Always);
        assert_eq!(Risk::of("Yes, and don't ask again"), Risk::Always);
        assert_eq!(Risk::of("Reject"), Risk::Deny);
        assert_eq!(Risk::of("No"), Risk::Deny);
        assert_eq!(Risk::of("Not this plan"), Risk::Deny);
        assert_eq!(Risk::of("Accept the plan"), Risk::Allow);
        assert_eq!(Risk::of("Agent"), Risk::Neutral);
        // `no` is a word and not the letters it begins with.
        assert_eq!(Risk::of("Notebook"), Risk::Neutral);
        let list = choices(&["Allow once", "Reject"]);
        assert_eq!((list[0].id.as_str(), list[1].id.as_str()), ("0", "1"));
        assert_eq!((list[0].risk, list[1].risk), (Risk::Allow, Risk::Deny));
    }

    #[test]
    fn permissions_and_questions_come_first_then_plans_then_sign_ins_and_the_oldest_first_in_each() {
        let mut login = said(4, Kind::SignIn, "login");
        login.waited = secs(900);
        let mut plan = said(3, Kind::Plan, "plan");
        plan.waited = secs(500);
        let mut late = said(1, Kind::Permission, "late");
        late.waited = secs(5);
        let mut early = said(2, Kind::Question, "early");
        early.waited = secs(50);
        let mut queue = Queue::default();
        queue.sync(vec![login, plan, late, early], t0());
        assert_eq!(titles(&queue), ["early", "late", "plan", "login"]);
        // Two that began together go by the order they came in.
        let mut queue = Queue::default();
        queue.sync(vec![said(9, Kind::Permission, "nine"), said(2, Kind::Permission, "two")], t0());
        assert_eq!(titles(&queue), ["nine", "two"]);
        // One that comes later goes behind, of its kind.
        queue.sync(vec![said(9, Kind::Permission, "nine"), said(2, Kind::Permission, "two"), said(5, Kind::Permission, "five")], t0() + secs(1));
        assert_eq!(titles(&queue), ["nine", "two", "five"]);
    }

    #[test]
    fn an_ask_that_two_sources_see_is_one_entry_and_stays_the_same_while_it_is_seen() {
        let now = t0();
        let mut queue = Queue::default();
        let both = || vec![said(1, Kind::Permission, "Permission: Run ls"), chat(1, 7, Kind::Permission, "Run ls")];
        let changes = queue.sync(both(), now);
        assert!(matches!(changes.as_slice(), [Change::Raised(_)]), "{changes:?}");
        assert_eq!(queue.count(), 1);
        let waiting = queue.of_pane(&pane(1)).unwrap();
        // The chat has the words and the road; the status has been merged in.
        assert_eq!((waiting.source, waiting.title.as_str()), (Source::Acp, "Run ls"));
        assert_eq!(waiting.seen_by, [Source::Acp, Source::Status]);
        assert_eq!(waiting.options.len(), 3);
        assert_eq!(waiting.route, Route::Acp { pane: pane(1), ask: 7 });
        let id = waiting.id.clone();
        // Seen again, and again: nothing happens, and it is the same.
        assert!(queue.sync(both(), now + secs(1)).is_empty());
        assert!(queue.sync(both(), now + secs(2)).is_empty());
        assert_eq!(queue.of_pane(&pane(1)).unwrap().id, id);
        assert_eq!(queue.get(&id).map(|waiting| waiting.pane()), Some(1));
    }

    #[test]
    fn a_source_that_comes_later_joins_the_ask_and_does_not_raise_another() {
        let now = t0();
        let mut queue = Queue::default();
        let first = queue.sync(vec![said(1, Kind::Permission, "Permission: Run ls")], now);
        let Some(Change::Raised(id)) = first.first().cloned() else {
            panic!("{first:?}");
        };
        assert!(queue.of_pane(&pane(1)).unwrap().options.is_empty());
        // The chat tells its ask a moment after the pane said it waits: richer words, the same ask, and no sound.
        let changes = queue.sync(vec![said(1, Kind::Permission, "Permission: Run ls"), chat(1, 7, Kind::Permission, "Run ls")], now + secs(1));
        assert_eq!(changes, [Change::Changed(id.clone())]);
        let waiting = queue.of_pane(&pane(1)).unwrap();
        assert_eq!((waiting.id.clone(), waiting.options.len()), (id, 3));
        assert_eq!(queue.count(), 1);
    }

    #[test]
    fn what_the_richest_source_has_not_a_word_for_is_filled_in_by_the_next() {
        let mut status = said(1, Kind::Permission, "Permission: Run ls");
        status.agent = "Claude".into();
        status.place = Some("api".into());
        let mut queue = Queue::default();
        queue.sync(vec![chat(1, 7, Kind::Permission, "Run ls"), status], t0());
        let waiting = queue.of_pane(&pane(1)).unwrap();
        assert_eq!((waiting.agent.as_str(), waiting.place.as_deref()), ("Claude", Some("api")));
        assert_eq!(waiting.title, "Run ls");
    }

    #[test]
    fn the_next_ask_of_a_pane_takes_the_place_of_the_one_before_as_a_new_one() {
        let now = t0();
        let mut queue = Queue::default();
        let Some(Change::Raised(old)) = queue.sync(vec![chat(1, 7, Kind::Permission, "Run ls")], now).first().cloned() else {
            panic!("raised");
        };
        let changes = queue.sync(vec![chat(1, 8, Kind::Permission, "Run cargo")], now + secs(3));
        let [Change::Removed { id, why: Why::Replaced, .. }, Change::Raised(new)] = changes.as_slice() else {
            panic!("{changes:?}");
        };
        assert_eq!(*id, old);
        assert_ne!(*new, old);
        assert_eq!(queue.count(), 1);
        // A late answer to the one that was shown is not an answer to the one that is.
        assert_eq!(queue.answer(&old, Place::Rail, Pick::Option(0), now + secs(4)), Err(Refused::Gone));
        assert_eq!(queue.count(), 1);
    }

    #[test]
    fn what_no_source_says_any_more_is_withdrawn_while_it_is_shown() {
        let now = t0();
        let mut queue = Queue::default();
        let Some(Change::Raised(id)) = queue.sync(vec![chat(1, 7, Kind::Permission, "Run ls"), said(2, Kind::Question, "Question: Which?")], now).first().cloned() else {
            panic!("raised");
        };
        // The turn of the first was cancelled: the chat says nothing and neither does the status.
        let changes = queue.sync(vec![said(2, Kind::Question, "Question: Which?")], now + secs(2));
        assert_eq!(changes, [Change::Removed { id, key: pane(1), why: Why::Withdrawn }]);
        assert_eq!(queue.count(), 1);
        assert!(queue.of_pane(&pane(1)).is_none());
        // And the one that is left is told apart: it was not touched.
        assert_eq!(titles(&queue), ["Question: Which?"]);
        assert!(queue.sync(vec![], now + secs(3)).len() == 1 && queue.count() == 0);
    }

    #[test]
    fn an_answer_made_in_one_place_takes_the_ask_away_from_every_other_and_a_late_word_does_not_bring_it_back() {
        let now = t0();
        let both = || vec![chat(1, 7, Kind::Permission, "Run ls"), said(1, Kind::Permission, "Permission: Run ls")];
        let mut queue = Queue::default();
        let Some(Change::Raised(id)) = queue.sync(both(), now).first().cloned() else {
            panic!("raised");
        };
        let taken = queue.answer(&id, Place::Rail, Pick::Option(1), now + secs(1)).unwrap();
        // It is the chat's ask that is answered, by its own number, and what was chosen is told in words.
        assert_eq!(
            taken.carry,
            Carry { route: Route::Acp { pane: pane(1), ask: 7 }, pick: Pick::Option(1), label: "Allow always".into() }
        );
        assert_eq!(taken.change, Change::Removed { id: id.clone(), key: pane(1), why: Why::Answered(Place::Rail) });
        assert_eq!(queue.count(), 0);
        assert!(queue.of_pane(&pane(1)).is_none());
        // The sources go on saying it for a moment, one by one: it does not come back.
        assert!(queue.sync(both(), now + secs(2)).is_empty());
        assert!(queue.sync(vec![said(1, Kind::Permission, "Permission: Run ls")], now + secs(3)).is_empty());
        assert_eq!(queue.count(), 0);
        // The agent works again, and says nothing: the pane is free for the next ask, which is a new one.
        assert!(queue.sync(vec![], now + secs(4)).is_empty());
        let changes = queue.sync(vec![chat(1, 8, Kind::Permission, "Run cargo")], now + secs(5));
        assert!(matches!(changes.as_slice(), [Change::Raised(next)] if *next != id), "{changes:?}");
    }

    #[test]
    fn the_next_ask_comes_through_while_the_one_that_was_answered_is_still_said() {
        let now = t0();
        let mut queue = Queue::default();
        let Some(Change::Raised(id)) = queue.sync(vec![chat(1, 7, Kind::Permission, "Run ls"), said(1, Kind::Permission, "Permission: Run ls")], now).first().cloned() else {
            panic!("raised");
        };
        queue.answer(&id, Place::Chat, Pick::Option(0), now).unwrap();
        // The chat tells the next at once, while the status still has the words of the one before.
        let changes = queue.sync(vec![chat(1, 8, Kind::Permission, "Run cargo"), said(1, Kind::Permission, "Permission: Run ls")], now + secs(1));
        assert!(matches!(changes.as_slice(), [Change::Raised(_)]), "{changes:?}");
        assert_eq!(queue.of_pane(&pane(1)).unwrap().title, "Run cargo");
    }

    #[test]
    fn what_is_still_said_after_the_hold_is_asked_again() {
        let now = t0();
        let items = || vec![said(1, Kind::Question, "Question: Which?")];
        let mut queue = Queue::default();
        let Some(Change::Raised(id)) = queue.sync(items(), now).first().cloned() else {
            panic!("raised");
        };
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        assert!(queue.sync(items(), now + secs(14)).is_empty());
        // The answer did not take: the agent still waits, and the user is told so, as of a new ask.
        let changes = queue.sync(items(), now + secs(16));
        assert!(matches!(changes.as_slice(), [Change::Raised(again)] if *again != id), "{changes:?}");
    }

    #[test]
    fn two_answers_that_race_the_second_says_it_was_answered_and_does_nothing() {
        let now = t0();
        let mut queue = Queue::default();
        let Some(Change::Raised(id)) = queue.sync(vec![chat(1, 7, Kind::Permission, "Run ls")], now).first().cloned() else {
            panic!("raised");
        };
        let first = queue.answer(&id, Place::Chat, Pick::Option(0), now).unwrap();
        assert_eq!(first.carry.pick, Pick::Option(0));
        let second = queue.answer(&id, Place::Rail, Pick::Option(2), now);
        assert_eq!(second, Err(Refused::Already { by: Place::Chat, label: "Allow once".into() }));
        assert_eq!(second.unwrap_err().words(), "Already answered from the thread: Allow once");
        // Nothing of it is left to carry, and nothing else was touched.
        assert_eq!(queue.count(), 0);
        // An ask that was never there is another thing to say.
        assert_eq!(queue.answer(&Id("x:9#99".into()), Place::Rail, Pick::Skip, now), Err(Refused::Gone));
    }

    #[test]
    fn an_answer_has_to_be_one_the_ask_takes() {
        let now = t0();
        let mut queue = Queue::default();
        let Some(Change::Raised(id)) = queue.sync(vec![chat(1, 7, Kind::Permission, "Run ls")], now).first().cloned() else {
            panic!("raised");
        };
        assert_eq!(queue.answer(&id, Place::Rail, Pick::Option(3), now), Err(Refused::NoSuchOffer));
        assert_eq!(queue.answer(&id, Place::Rail, Pick::Text("why".into()), now), Err(Refused::NoSuchOffer));
        assert_eq!(queue.count(), 1, "a refused answer leaves it waiting");
        // Words go to an ask that takes them, and not empty ones.
        let mut asking = chat(2, 3, Kind::Question, "Which?");
        asking.free_text = true;
        let Some(Change::Raised(open)) = queue.sync(vec![chat(1, 7, Kind::Permission, "Run ls"), asking], now).first().cloned() else {
            panic!("raised");
        };
        assert_eq!(queue.answer(&open, Place::Rail, Pick::Text("  ".into()), now), Err(Refused::NoWords));
        let taken = queue.answer(&open, Place::Rail, Pick::Text(" blue ".into()), now).unwrap();
        assert_eq!((taken.carry.pick, taken.carry.label.as_str()), (Pick::Text(" blue ".into()), "blue"));
        // Giving it up is always allowed.
        let skipped = queue.answer(&id, Place::Rail, Pick::Skip, now).unwrap();
        assert_eq!(skipped.carry.pick, Pick::Skip);
    }

    #[test]
    fn a_source_that_does_not_know_its_offers_takes_any_place_in_the_list() {
        let now = t0();
        let mut queue = Queue::default();
        let Some(Change::Raised(id)) = queue.sync(vec![said(1, Kind::Permission, "Permission: ls")], now).first().cloned() else {
            panic!("raised");
        };
        let taken = queue.answer(&id, Place::Rail, Pick::Option(2), now).unwrap();
        assert_eq!(taken.carry.route, Route::Keys { pane: pane(1) });
        assert_eq!(taken.carry.label, "option 3");
    }

    #[test]
    fn the_jump_key_goes_round_the_queue_in_its_order() {
        let now = t0();
        let mut queue = Queue::default();
        assert!(queue.next(None).is_none());
        let mut plan = said(1, Kind::Plan, "plan");
        plan.waited = secs(100);
        queue.sync(vec![plan, said(2, Kind::Permission, "permission"), said(3, Kind::SignIn, "login")], now);
        let first = queue.next(None).unwrap().clone();
        assert_eq!(first.title, "permission");
        let second = queue.next(Some(&first.id)).unwrap().clone();
        let third = queue.next(Some(&second.id)).unwrap().clone();
        assert_eq!((second.title.as_str(), third.title.as_str()), ("plan", "login"));
        // Round the end, and to the first from what is not there.
        assert_eq!(queue.next(Some(&third.id)).unwrap().id, first.id);
        assert_eq!(queue.next(Some(&Id("gone".into()))).unwrap().id, first.id);
        assert_eq!(queue.place_of(&second.id), Some((2, 3)));
        assert_eq!(queue.place_of(&Id("gone".into())), None);
    }

    #[test]
    fn a_pane_on_another_computer_is_another_pane() {
        let now = t0();
        let far: Key = (Some("box".into()), 1);
        let mut there = Item::new(far.clone(), Source::Remote, Kind::Permission, "Permission: ls", Route::Remote { machine: "box".into(), pane: 1 });
        there.agent = "Codex".into();
        let mut queue = Queue::default();
        queue.sync(vec![said(1, Kind::Permission, "here"), there], now);
        assert_eq!(queue.count(), 2);
        let by_pane = queue.by_pane();
        assert_eq!(by_pane.len(), 2);
        let there = by_pane[&far];
        assert_eq!((there.machine(), there.pane()), (Some("box"), 1));
        assert!(there.id.as_str().starts_with("box:1#"), "{}", there.id);
        assert_ne!(by_pane[&pane(1)].id, there.id);
        let lines = queue.lines();
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().any(|line| line.contains("pane box:1") && line.contains("Codex") && line.contains("remote")), "{lines:?}");
    }

    #[test]
    fn what_had_waited_before_it_was_seen_is_as_old_as_it_is() {
        let now = t0();
        let mut old = said(1, Kind::Permission, "old");
        old.waited = secs(600);
        let mut queue = Queue::default();
        queue.sync(vec![said(2, Kind::Permission, "new"), old], now);
        assert_eq!(titles(&queue), ["old", "new"]);
        let waiting = queue.of_pane(&pane(1)).unwrap();
        assert_eq!(now.duration_since(waiting.since), secs(600));
    }

    #[test]
    fn five_hundred_waiting_items_are_kept_in_order_and_answered_one_by_one() {
        let now = t0();
        let kinds = [Kind::Permission, Kind::Question, Kind::Plan, Kind::SignIn];
        let items: Vec<Item> = (0..500u32)
            .map(|n| {
                let mut item = said(n, kinds[n as usize % 4], &format!("ask {n}"));
                item.waited = secs(u64::from(n) * 7 % 300);
                item
            })
            .collect();
        let mut queue = Queue::default();
        let began = Instant::now();
        let changes = queue.sync(items.clone(), now);
        assert_eq!(changes.len(), 500);
        assert!(changes.iter().all(|change| matches!(change, Change::Raised(_))));
        assert_eq!(queue.count(), 500);
        assert_eq!(queue.by_pane().len(), 500);
        let ordered = queue.ordered();
        assert!(ordered.windows(2).all(|pair| (pair[0].kind.tier(), pair[0].since) <= (pair[1].kind.tier(), pair[1].since)));
        // Every id is its own.
        let mut ids: Vec<String> = ordered.iter().map(|waiting| waiting.id.to_string()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 500);
        // Said again as it was, it is all the same.
        assert!(queue.sync(items.clone(), now + secs(1)).is_empty());
        // Half of it is answered, from both places, and the rest is where it was.
        let first_half: Vec<Id> = queue.ordered().iter().take(250).map(|waiting| waiting.id.clone()).collect();
        let rest: Vec<Id> = queue.ordered().iter().skip(250).map(|waiting| waiting.id.clone()).collect();
        for (at, id) in first_half.iter().enumerate() {
            let place = if at % 2 == 0 { Place::Chat } else { Place::Rail };
            assert!(queue.answer(id, place, Pick::Option(0), now + secs(2)).is_ok());
        }
        assert_eq!(queue.count(), 250);
        let left: Vec<Id> = queue.ordered().iter().map(|waiting| waiting.id.clone()).collect();
        assert_eq!(left, rest);
        // The agents go on saying all of it for a while: what was answered stays answered.
        assert!(queue.sync(items, now + secs(3)).is_empty());
        assert_eq!(queue.count(), 250);
        assert!(began.elapsed() < crate::testkit::slack_for(secs(5)), "500 asks are not slow");
    }

    fn far_key(n: u32) -> Key {
        (Some("box".to_string()), n)
    }

    /// What a computer that is watched and not open says of a pane that waits.
    fn far(n: u32, words: &str) -> Item {
        let mut item = Item::new(far_key(n), Source::Remote, Kind::of_words(words), words, Route::Remote { machine: "box".into(), pane: n });
        item.agent = "Claude Code".into();
        item.options = choices(&["Yes", "No"]);
        item
    }

    fn raised(changes: &[Change]) -> Id {
        match changes {
            [Change::Raised(id)] => id.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_far_answer_that_did_not_get_there_is_the_same_ask_and_the_answer_is_kept_for_it() {
        let now = t0();
        let said = || vec![far(1, "Permission: Run ls")];
        let mut queue = Queue::default();
        let id = raised(&queue.sync(said(), now));
        let taken = queue.answer(&id, Place::Rail, Pick::Option(0), now + secs(1)).unwrap();
        assert_eq!(taken.carry.route, Route::Remote { machine: "box".into(), pane: 1 });
        assert_eq!(queue.count(), 0);
        // The computer could not be reached: it is the same ask, under the same name, with the answer kept.
        assert!(queue.unsent(&far_key(1), &id, "Connection refused", true));
        assert_eq!(queue.count(), 1);
        assert_eq!(queue.of_pane(&far_key(1)).unwrap().id, id);
        let kept = queue.kept_of(&far_key(1)).unwrap();
        assert_eq!((kept.pick.clone(), kept.label.as_str(), kept.why.as_str()), (Pick::Option(0), "Yes", "Connection refused"));
        assert_eq!(queue.kept_on("box"), [far_key(1)]);
        assert!(queue.kept_on("other").is_empty());
        assert!(queue.lines()[0].ends_with("| unsent: Yes (Connection refused)"), "{:?}", queue.lines());
        // It goes on being said, for longer than an answer is held for: nothing is raised again, so nobody is told of it twice.
        assert!(queue.sync(said(), now + secs(20)).is_empty());
        assert!(queue.sync(said(), now + secs(90)).is_empty());
        assert_eq!(queue.of_pane(&far_key(1)).unwrap().id, id);
        assert!(queue.kept_of(&far_key(1)).is_some());
    }

    #[test]
    fn the_hold_of_an_answer_that_is_on_its_way_does_not_run_out_while_the_computer_does_not_say() {
        let now = t0();
        let said = || vec![far(1, "Permission: Run ls")];
        let mut queue = Queue::default();
        let id = raised(&queue.sync(said(), now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        // ssh may take a minute to give up: what is said of the ask meanwhile is not a new ask.
        assert!(queue.sync(said(), now + secs(16)).is_empty());
        assert!(queue.sync(said(), now + secs(60)).is_empty());
        assert_eq!(queue.count(), 0);
        assert!(queue.unsent(&far_key(1), &id, "no answer in 50 s", true));
        assert_eq!(queue.of_pane(&far_key(1)).unwrap().id, id);
    }

    #[test]
    fn once_the_answer_got_there_it_is_held_as_any_answer_is_counting_from_then() {
        let now = t0();
        let said = || vec![far(1, "Permission: Run ls")];
        let mut queue = Queue::default();
        let id = raised(&queue.sync(said(), now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        queue.delivered(&far_key(1), &id, now + secs(40));
        // Held for fifteen seconds from when it got there, and not from when it was picked.
        assert!(queue.sync(said(), now + secs(50)).is_empty());
        assert_eq!(queue.count(), 0);
        let changes = queue.sync(said(), now + secs(56));
        assert!(matches!(changes.as_slice(), [Change::Raised(again)] if *again != id), "{changes:?}");
        // What got there cannot be given back.
        assert!(!queue.unsent(&far_key(1), &id, "late", true));
    }

    #[test]
    fn one_retry_sends_once_and_one_that_fails_again_is_kept_again() {
        let now = t0();
        let said = || vec![far(1, "Permission: Run ls")];
        let mut queue = Queue::default();
        let id = raised(&queue.sync(said(), now));
        queue.answer(&id, Place::Rail, Pick::Option(1), now).unwrap();
        assert!(queue.unsent(&far_key(1), &id, "Connection refused", true));
        // The computer is back: the answer is taken once, through the queue, so that the ask is gone from every place.
        let kept = queue.retry(&far_key(1), now + secs(30)).unwrap();
        assert_eq!((kept.pick, kept.label.as_str()), (Pick::Option(1), "No"));
        assert_eq!(queue.count(), 0);
        assert!(queue.retry(&far_key(1), now + secs(31)).is_none(), "it is not sent a second time");
        assert_eq!(queue.answer(&id, Place::Rail, Pick::Option(0), now + secs(31)), Err(Refused::Already { by: Place::Rail, label: "No".into() }));
        assert!(queue.sync(said(), now + secs(32)).is_empty());
        // The retry did not get there either: the ask is back, with the answer kept, for the next time.
        assert!(queue.unsent(&far_key(1), &id, "no answer in 50 s", true));
        assert_eq!(queue.of_pane(&far_key(1)).unwrap().id, id);
        assert!(queue.retry(&far_key(1), now + secs(90)).is_some());
    }

    #[test]
    fn an_ask_that_was_answered_at_the_agents_own_screen_meanwhile_takes_the_kept_answer_with_it() {
        let now = t0();
        let mut queue = Queue::default();
        let id = raised(&queue.sync(vec![far(1, "Permission: Run ls"), far(2, "Permission: Run cargo")], now).iter().take(1).cloned().collect::<Vec<_>>());
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        queue.unsent(&far_key(1), &id, "Connection refused", true);
        // The person answered it in the agent's screen: the computer says it no longer waits.
        let changes = queue.sync(vec![far(2, "Permission: Run cargo")], now + secs(30));
        assert_eq!(changes, [Change::Removed { id: id.clone(), key: far_key(1), why: Why::Withdrawn }]);
        assert!(queue.kept_of(&far_key(1)).is_none());
        assert!(queue.retry(&far_key(1), now + secs(31)).is_none(), "nothing is sent for an ask that is gone");
        assert_eq!(queue.count(), 1);
        // And one that asks something else by the time the computer is back is not answered by what was meant for the one before.
        let mut queue = Queue::default();
        let id = raised(&queue.sync(vec![far(1, "Permission: Run ls")], now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        queue.unsent(&far_key(1), &id, "Connection refused", true);
        let changes = queue.sync(vec![far(1, "Permission: Run rm -rf build")], now + secs(30));
        assert_eq!(changes, [Change::Changed(id)]);
        assert!(queue.kept_of(&far_key(1)).is_none(), "the words moved on, and so did what was kept");
        assert!(queue.retry(&far_key(1), now + secs(31)).is_none());
        assert_eq!(queue.count(), 1);
    }

    #[test]
    fn an_answer_that_the_computer_refused_gives_the_ask_back_with_nothing_kept_and_the_person_takes_a_kept_one_back() {
        let now = t0();
        let mut queue = Queue::default();
        let id = raised(&queue.sync(vec![far(1, "Permission: Run ls")], now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        // The computer was reached and said it asks something else now: the ask is back, and there is nothing to send again.
        assert!(queue.unsent(&far_key(1), &id, "it asks something else now", false));
        assert_eq!(queue.count(), 1);
        assert!(queue.kept_of(&far_key(1)).is_none());
        assert!(!queue.unsent(&far_key(1), &id, "twice", true), "there is nothing on its way to give back");
        // A kept answer the person takes back is not sent.
        queue.answer(&id, Place::Rail, Pick::Option(0), now + secs(1)).unwrap();
        queue.unsent(&far_key(1), &id, "Connection refused", true);
        assert!(queue.forget_kept(&far_key(1)));
        assert!(queue.retry(&far_key(1), now + secs(2)).is_none());
        assert_eq!(queue.count(), 1);
        // An answer that is not for a computer is never on its way: there is nothing to give back.
        let mut queue = Queue::default();
        let id = raised(&queue.sync(vec![said(1, Kind::Permission, "Permission: ls")], now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        assert!(!queue.unsent(&pane(1), &id, "no", true));
    }

    #[test]
    fn the_news_of_an_older_send_is_not_the_news_of_the_answer_that_is_on_its_way_now() {
        let now = t0();
        let mut queue = Queue::default();
        let first = raised(&queue.sync(vec![far(1, "Permission: Run ls")], now));
        queue.answer(&first, Place::Rail, Pick::Option(0), now).unwrap();
        // The agent moves on and asks the next question, which is answered while the first send has not ended.
        queue.sync(vec![], now + secs(20));
        let second = raised(&queue.sync(vec![far(1, "Permission: Run rm -rf build")], now + secs(21)));
        assert_ne!(first, second);
        queue.answer(&second, Place::Rail, Pick::Option(1), now + secs(22)).unwrap();
        // The first send ends now ("no answer in 50 s"): it gives nothing back, keeps nothing and does not say that anything got there.
        assert!(!queue.unsent(&far_key(1), &first, "no answer in 50 s", true));
        queue.delivered(&far_key(1), &first, now + secs(23));
        assert_eq!(queue.count(), 0);
        assert!(queue.kept_of(&far_key(1)).is_none());
        assert!(queue.on_its_way(&far_key(1)).is_some(), "the second is on its way still");
        // What becomes of the second is told to it, and to it alone.
        assert!(queue.unsent(&far_key(1), &second, "Connection refused", true));
        assert_eq!(queue.of_pane(&far_key(1)).unwrap().id, second);
        assert_eq!(queue.kept_of(&far_key(1)).unwrap().ask, second);
    }

    #[test]
    fn a_second_answer_while_the_first_is_on_its_way_meets_what_a_second_answer_to_the_same_ask_meets() {
        let now = t0();
        let mut queue = Queue::default();
        assert!(queue.on_its_way(&far_key(1)).is_none());
        let id = raised(&queue.sync(vec![far(1, "Permission: Run ls")], now));
        assert!(queue.on_its_way(&far_key(1)).is_none(), "nothing was answered yet");
        queue.answer(&id, Place::Rail, Pick::Option(1), now).unwrap();
        assert_eq!(queue.on_its_way(&far_key(1)), Some(Refused::Already { by: Place::Rail, label: "No".into() }));
        assert!(queue.on_its_way(&far_key(2)).is_none(), "another pane is not held back");
        // What the pane asks next is not listed while the answer is on its way, so no ask is there to refuse by: the pane says it.
        assert!(queue.sync(vec![far(1, "Permission: Run rm -rf build")], now + secs(30)).is_empty());
        assert_eq!(queue.on_its_way(&far_key(1)), Some(Refused::Already { by: Place::Rail, label: "No".into() }));
        // It ends, either way, and the pane is free again.
        queue.delivered(&far_key(1), &id, now + secs(31));
        assert!(queue.on_its_way(&far_key(1)).is_none());
        let mut queue = Queue::default();
        let id = raised(&queue.sync(vec![far(1, "Permission: Run ls")], now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        assert!(queue.unsent(&far_key(1), &id, "Connection refused", false));
        assert!(queue.on_its_way(&far_key(1)).is_none());
        // An answer that is not for a computer is never on its way.
        let mut queue = Queue::default();
        let id = raised(&queue.sync(vec![said(1, Kind::Permission, "Permission: ls")], now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        assert!(queue.on_its_way(&pane(1)).is_none());
    }

    #[test]
    fn a_kept_answer_goes_out_once_and_that_send_ends_as_the_asks_own() {
        let now = t0();
        let mut queue = Queue::default();
        let id = raised(&queue.sync(vec![far(1, "Permission: Run ls")], now));
        queue.answer(&id, Place::Rail, Pick::Option(0), now).unwrap();
        assert!(queue.unsent(&far_key(1), &id, "Connection refused", true));
        let kept = queue.retry(&far_key(1), now + secs(30)).unwrap();
        assert_eq!(kept.ask, id);
        assert!(queue.retry(&far_key(1), now + secs(30)).is_none(), "it goes out once");
        assert!(queue.on_its_way(&far_key(1)).is_some());
        queue.delivered(&far_key(1), &kept.ask, now + secs(31));
        assert!(queue.on_its_way(&far_key(1)).is_none());
        assert!(!queue.unsent(&far_key(1), &kept.ask, "late", true), "what got there cannot be given back");
    }

    #[test]
    fn the_queue_says_which_panes_need_the_person_and_an_answered_one_stops_needing_them() {
        let now = t0();
        let mut queue = Queue::default();
        assert!(queue.standings().is_empty());
        queue.sync(vec![said(1, Kind::Permission, "Permission: ls"), far(2, "Permission: Run cargo")], now);
        let standings = queue.standings();
        assert_eq!(standings.len(), 2);
        assert_eq!(standings[&pane(1)], Standing::Asks("Permission: ls".to_string()));
        assert!(standings[&pane(1)].needs_you() && standings[&far_key(2)].needs_you());
        assert!(!standings.contains_key(&pane(3)), "a pane that asks nothing is not in it");
        // Answered: it needs the person no more, and the queue says it was answered, so that what the agent goes on saying of that
        // ask is not shown as news. The other still asks.
        let id = queue.of_pane(&pane(1)).unwrap().id.clone();
        queue.answer(&id, Place::Rail, Pick::Option(0), now + secs(1)).unwrap();
        let standings = queue.standings();
        assert_eq!(standings[&pane(1)], Standing::Answered);
        assert!(!standings[&pane(1)].needs_you());
        assert!(standings[&far_key(2)].needs_you());
        // Once the agent says no more of it, the queue knows nothing of the pane.
        queue.sync(vec![far(2, "Permission: Run cargo")], now + secs(30));
        assert_eq!(queue.standings().keys().cloned().collect::<Vec<_>>(), [far_key(2)]);
    }

    // build29_helper_answer_guard: what the guard of `cursio answer` reads of an offer. It reads the first word, comma forms included
    // (Claude Code's `Yes, proceed (y)`, `No, and tell Claude what to do differently (esc)`), where `Risk::of` wants a word and a space.
    #[test]
    fn an_offer_that_lets_the_agent_do_it_is_read_by_its_first_word_comma_forms_too() {
        for label in [
            "Allow once",
            "Allow always",
            "Yes",
            "Yes, proceed (y)",
            "Yes, and don't ask again for this session (shift+tab)",
            "(Y)es",
            "y",
            "Approve",
            "Accept the plan",
            "Proceed",
            "OK",
            "Continue",
            "Trust this folder",
            "Run it",
            "Always allow",
            "Always allow for this project",
        ] {
            assert!(offer_allows(label), "{label}");
            assert!(!offer_refuses(label), "{label}");
        }
    }

    #[test]
    fn an_offer_that_refuses_is_read_by_its_first_word_comma_forms_too() {
        for label in [
            "Reject",
            "Deny",
            "No",
            "No, and tell Claude what to do differently (esc)",
            "No, and don't ask again",
            "(N)o",
            "n",
            "Not now",
            "Don\u{2019}t allow",
            "Cancel",
            "Skip",
            "Decline",
            "Stop",
            "Abort",
        ] {
            assert!(offer_refuses(label), "{label}");
            assert!(!offer_allows(label), "{label}");
        }
    }

    #[test]
    fn an_offer_that_says_neither_is_neither_and_odd_labels_are_read_without_a_panic() {
        for label in ["Keep planning", "Agent", "Notebook", "Option A", "Postgres", "Tell me more", "", "   ", "!!!", "\u{1f600} yes"] {
            assert!(!offer_allows(label) || label.contains("yes"), "{label:?}");
            assert!(!offer_refuses(label), "{label:?}");
        }
        assert!(!offer_allows("Notebook") && !offer_refuses("Notebook"), "`no` is a word and not the letters it begins with");
        // A label that is very long is cut at its first word and is as quick as a short one.
        let long = format!("Yes, {}", "proceed ".repeat(50_000));
        assert!(offer_allows(&long));
    }

    #[test]
    fn a_wait_is_a_permission_when_an_offer_lets_the_agent_or_its_words_say_so() {
        assert!(asks_permission(&["Allow once", "Reject"], None));
        assert!(asks_permission(&["Yes, proceed (y)", "No, and tell Claude what to do differently (esc)"], Some("Question: Which?")));
        assert!(asks_permission::<&str>(&[], Some("Claude needs your permission to use Bash")));
        assert!(asks_permission::<&str>(&[], Some("Codex wants to run `ls`")));
        assert!(asks_permission::<&str>(&[], Some("Plan: Refactor tabs")));
        assert!(!asks_permission(&["Postgres", "SQLite"], Some("Question: Which database?")));
        assert!(!asks_permission(&["Postgres", "SQLite"], None));
        assert!(!asks_permission::<&str>(&[], None));
        assert!(!asks_permission::<&str>(&[], Some("Waiting for you")));
    }
}

#[cfg(test)]
#[path = "waiting_trust_tests.rs"]
mod trust_tests;

#[cfg(test)]
#[path = "waiting_names_tests.rs"]
mod names_tests;
