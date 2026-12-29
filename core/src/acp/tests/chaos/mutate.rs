//! The damage: a seeded generator and the mutations that it draws from.
//!
//! A seed and a trace give the same damage on every computer: the generator is a few lines of xorshift (no crate), started from the seed and the
//! trace's name. Every mutation says in words what it did, so a failure can be read without the wire; the words count the agent's lines from 1.

use super::corpus::Item;
use serde_json::{Value, json};

/// A tiny seeded generator (xorshift64*).
pub(super) struct Rng(u64);

impl Rng {
    /// The generator of one seed on one trace.
    pub(super) fn new(seed: u64, trace: &str) -> Rng {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in trace.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        let mut rng = Rng((hash ^ seed.wrapping_mul(0x9e37_79b9_7f4a_7c15)) | 1);
        for _ in 0..4 {
            rng.next();
        }
        rng
    }

    pub(super) fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number below `n` (0 for none).
    pub(super) fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next() % n as u64) as usize }
    }

    /// One of a list of places, or none where the list is empty.
    fn pick(&mut self, from: &[usize]) -> Option<usize> {
        if from.is_empty() { None } else { Some(from[self.below(from.len())]) }
    }
}

/// What can be done to a wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mutation {
    /// A line is left out.
    DropLine,
    /// A line is said twice, the second a few lines later.
    RepeatLine,
    /// Two lines that follow one another change places.
    SwapNeighbours,
    /// A line comes after the end of the next turn (or the next message of the person).
    HoldBack,
    /// A line is cut short, where it may be in the middle of a character.
    CutShort,
    /// A line is read in two parts, the first of which ends in the middle of a character where the line has one.
    SplitRead,
    /// A text of the line is a megabyte long.
    BigText,
    /// A request or an answer is given the id of another line.
    ReuseId,
    /// A line is of another session.
    OtherSession,
    /// An update is of a kind that nobody knows.
    UnknownUpdate,
    /// A word of a line is null.
    NullForString,
    /// A status word is in another case.
    StatusCase,
    /// The agent's output ends here and its program is gone.
    EndOfStream,
}

pub(super) const ALL: [Mutation; 13] = [
    Mutation::DropLine,
    Mutation::RepeatLine,
    Mutation::SwapNeighbours,
    Mutation::HoldBack,
    Mutation::CutShort,
    Mutation::SplitRead,
    Mutation::BigText,
    Mutation::ReuseId,
    Mutation::OtherSession,
    Mutation::UnknownUpdate,
    Mutation::NullForString,
    Mutation::StatusCase,
    Mutation::EndOfStream,
];

/// The places of the agent's lines.
fn lines_of(items: &[Item]) -> Vec<usize> {
    items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Line(_))).map(|(at, _)| at).collect()
}

/// The number of the line at `at` among the agent's lines, from 1.
fn number(items: &[Item], at: usize) -> usize {
    items[..at.min(items.len())].iter().filter(|item| matches!(item, Item::Line(_))).count() + 1
}

fn json_at(items: &[Item], at: usize) -> Option<Value> {
    match items.get(at)? {
        Item::Line(bytes) => serde_json::from_slice::<Value>(bytes).ok().filter(Value::is_object),
        _ => None,
    }
}

fn set_json(items: &mut [Item], at: usize, value: &Value) {
    items[at] = Item::Line(serde_json::to_vec(value).expect("a value is JSON"));
}

/// The places of the lines that are JSON objects of which `fits`.
fn lines_that(items: &[Item], fits: impl Fn(&Value) -> bool) -> Vec<usize> {
    lines_of(items).into_iter().filter(|&at| json_at(items, at).is_some_and(|value| fits(&value))).collect()
}

/// Where the words of a value are, as JSON pointers, with the key that each stands under.
fn words_of(value: &Value, here: String, out: &mut Vec<(String, String)>) {
    match value {
        Value::String(_) => {
            let key = here.rsplit('/').next().unwrap_or_default().to_string();
            out.push((here, key));
        }
        Value::Array(list) => {
            for (n, item) in list.iter().enumerate() {
                words_of(item, format!("{here}/{n}"), out);
            }
        }
        Value::Object(members) => {
            for (key, member) in members {
                words_of(member, format!("{here}/{}", key.replace('~', "~0").replace('/', "~1")), out);
            }
        }
        _ => {}
    }
}

/// A line of the person's, or of the agent's that ends a prompt: the places that a turn begins or ends at.
fn is_boundary(item: &Item) -> bool {
    match item {
        Item::Person(value) => value["person"] == "say",
        Item::Line(bytes) => serde_json::from_slice::<Value>(bytes).ok().is_some_and(|value| value.pointer("/result/stopReason").is_some()),
        _ => false,
    }
}

/// A text of a megabyte, with letters of one to four bytes in it so that a piece cut at the wrong place is cut in a character.
fn big_text() -> String {
    let unit = "word \u{e9}t\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{1f642} ";
    let mut text = String::with_capacity(1 << 20);
    while text.len() + unit.len() <= 1 << 20 {
        text.push_str(unit);
    }
    text
}

impl Mutation {
    /// Does the damage to `items` and says what it did, or says nothing where no place of the wire fits it.
    pub(super) fn apply(&self, items: &mut Vec<Item>, rng: &mut Rng) -> Option<String> {
        let lines = lines_of(items);
        match self {
            Mutation::DropLine => {
                let at = rng.pick(&lines)?;
                let n = number(items, at);
                items.remove(at);
                Some(format!("drop line {n}"))
            }
            Mutation::RepeatLine => {
                let at = rng.pick(&lines)?;
                let item = items[at].clone();
                let to = (at + 1 + rng.below(5)).min(items.len());
                items.insert(to, item);
                Some(format!("say line {} again {} lines later", number(items, at), number(items, to) - number(items, at)))
            }
            Mutation::SwapNeighbours => {
                let pairs: Vec<usize> = lines.iter().copied().filter(|&at| matches!(items.get(at + 1), Some(Item::Line(_)))).collect();
                let at = rng.pick(&pairs)?;
                items.swap(at, at + 1);
                Some(format!("swap lines {} and {}", number(items, at), number(items, at) + 1))
            }
            Mutation::HoldBack => {
                let at = rng.pick(&lines)?;
                let boundary = (at + 1..items.len()).find(|&to| is_boundary(&items[to]))?;
                let n = number(items, at);
                let item = items.remove(at);
                items.insert(boundary, item);
                Some(format!("hold line {n} back until after line {}", number(items, boundary)))
            }
            Mutation::CutShort => {
                let long: Vec<usize> = lines.iter().copied().filter(|&at| matches!(&items[at], Item::Line(bytes) if bytes.len() >= 2)).collect();
                let at = rng.pick(&long)?;
                let n = number(items, at);
                let Item::Line(bytes) = &mut items[at] else { return None };
                let was = bytes.len();
                let to = 1 + rng.below(was - 1);
                bytes.truncate(to);
                Some(format!("cut line {n} short at byte {to} of {was}"))
            }
            Mutation::SplitRead => {
                let with_letters: Vec<usize> = lines.iter().copied().filter(|&at| matches!(&items[at], Item::Line(bytes) if bytes.iter().any(|b| b & 0xc0 == 0x80))).collect();
                let (at, inside) = match rng.pick(&with_letters) {
                    Some(at) => (at, true),
                    None => (rng.pick(&lines)?, false),
                };
                let Item::Line(bytes) = &items[at] else { return None };
                let to = if inside {
                    let marks: Vec<usize> = (0..bytes.len()).filter(|&i| bytes[i] & 0xc0 == 0x80).collect();
                    rng.pick(&marks)?
                } else {
                    1 + rng.below(bytes.len().max(2) - 1)
                };
                let n = number(items, at);
                items.insert(at, Item::Split(to));
                Some(format!("read line {n} in two, the first {to} bytes{}", if inside { " (ends inside a character)" } else { "" }))
            }
            Mutation::BigText => {
                let at = rng.pick(&lines_that(items, |value| {
                    let mut words = Vec::new();
                    words_of(value, String::new(), &mut words);
                    words.iter().any(|(_, key)| key == "text")
                }))?;
                let mut value = json_at(items, at)?;
                let mut words = Vec::new();
                words_of(&value, String::new(), &mut words);
                let texts: Vec<usize> = (0..words.len()).filter(|&i| words[i].1 == "text").collect();
                let pointer = words[rng.pick(&texts)?].0.clone();
                *value.pointer_mut(&pointer)? = Value::String(big_text());
                let n = number(items, at);
                set_json(items, at, &value);
                Some(format!("a text of 1 MB in line {n} ({pointer})"))
            }
            Mutation::ReuseId => {
                let with_id = lines_that(items, |value| value.get("id").is_some_and(|id| !id.is_null()));
                let requests: Vec<usize> = with_id.iter().copied().filter(|&at| json_at(items, at).is_some_and(|value| value.get("method").is_some())).collect();
                let target = rng.pick(if requests.is_empty() { &with_id } else { &requests })?;
                let others: Vec<usize> = with_id.iter().copied().filter(|&at| at != target).collect();
                let from = rng.pick(&others)?;
                let id = json_at(items, from)?["id"].clone();
                let mut value = json_at(items, target)?;
                if value["id"] == id {
                    return None;
                }
                value["id"] = id.clone();
                let (n, m) = (number(items, target), number(items, from));
                set_json(items, target, &value);
                Some(format!("line {n} is given the id {id} of line {m}"))
            }
            Mutation::OtherSession => {
                let at = rng.pick(&lines_that(items, |value| value.pointer("/params/sessionId").is_some_and(Value::is_string)))?;
                let mut value = json_at(items, at)?;
                value["params"]["sessionId"] = json!("another-session");
                let n = number(items, at);
                set_json(items, at, &value);
                Some(format!("line {n} is of another session"))
            }
            Mutation::UnknownUpdate => {
                let at = rng.pick(&lines_that(items, |value| value.pointer("/params/update/sessionUpdate").is_some_and(Value::is_string)))?;
                let mut value = json_at(items, at)?;
                value["params"]["update"]["sessionUpdate"] = json!("unheard_of_kind");
                let n = number(items, at);
                set_json(items, at, &value);
                Some(format!("line {n} is an update of a kind that nobody knows"))
            }
            Mutation::NullForString => {
                let at = rng.pick(&lines_that(items, |value| {
                    let mut words = Vec::new();
                    words_of(value, String::new(), &mut words);
                    words.iter().any(|(_, key)| key != "jsonrpc")
                }))?;
                let mut value = json_at(items, at)?;
                let mut words = Vec::new();
                words_of(&value, String::new(), &mut words);
                let fits: Vec<usize> = (0..words.len()).filter(|&i| words[i].1 != "jsonrpc").collect();
                let pointer = words[rng.pick(&fits)?].0.clone();
                *value.pointer_mut(&pointer)? = Value::Null;
                let n = number(items, at);
                set_json(items, at, &value);
                Some(format!("null in line {n} where {pointer} is a word"))
            }
            Mutation::StatusCase => {
                const KEYS: [&str; 4] = ["status", "stopReason", "kind", "state"];
                let at = rng.pick(&lines_that(items, |value| {
                    let mut words = Vec::new();
                    words_of(value, String::new(), &mut words);
                    words.iter().any(|(_, key)| KEYS.contains(&key.as_str()))
                }))?;
                let mut value = json_at(items, at)?;
                let mut words = Vec::new();
                words_of(&value, String::new(), &mut words);
                let fits: Vec<usize> = (0..words.len()).filter(|&i| KEYS.contains(&words[i].1.as_str())).collect();
                let pointer = words[rng.pick(&fits)?].0.clone();
                let word = value.pointer(&pointer)?.as_str()?.to_string();
                let changed = if rng.below(2) == 0 {
                    word.to_uppercase()
                } else {
                    let mut letters = word.chars();
                    letters.next().map(|first| first.to_uppercase().chain(letters.flat_map(char::to_lowercase)).collect()).unwrap_or_default()
                };
                if changed == word {
                    return None;
                }
                *value.pointer_mut(&pointer)? = Value::String(changed.clone());
                let n = number(items, at);
                set_json(items, at, &value);
                Some(format!("line {n} says {changed:?} for {word:?} at {pointer}"))
            }
            Mutation::EndOfStream => {
                let at = rng.pick(&lines)?;
                let n = number(items, at);
                let code = [None, Some(0), Some(1), Some(137)][rng.below(4)];
                items.truncate(at);
                items.push(Item::End(code));
                Some(format!("the stream ends before line {n} (exit {code:?})"))
            }
        }
    }
}

/// One to three mutations of a wire, drawn from the seed: the damaged items and what was done, in words.
pub(super) fn damage(items: &[Item], trace: &str, seed: u64) -> (Vec<Item>, Vec<String>) {
    let mut rng = Rng::new(seed, trace);
    let mut items = items.to_vec();
    let mut said = Vec::new();
    for _ in 0..1 + rng.below(3) {
        for _ in 0..12 {
            let kind = ALL[rng.below(ALL.len())];
            if let Some(what) = kind.apply(&mut items, &mut rng) {
                said.push(what);
                break;
            }
        }
    }
    (items, said)
}
