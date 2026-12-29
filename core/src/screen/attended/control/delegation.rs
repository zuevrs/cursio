//! A delegated turn may spend explicit button names or a single reviewed step at a time.
//! Keep a closed entry until a fresh host request. Late calls from the tool have
//! no turn id, so removing an exhausted plan would give them ordinary authority.
mod mentions;
use mentions::Mentions;
use std::collections::VecDeque;
use std::sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering}};

struct Entry {
    approval: String,
    reference: String,
    role: String,
    action: super::Action,
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Entry(..)") }
}

#[derive(Debug)]
pub struct Delegation {
    epoch: u64,
    cancelled: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
    remaining: VecDeque<String>,
    mentions: Option<Mentions>,
    sent: usize,
    observed: usize,
    refused: bool,
    advising: bool,
    entry: Option<Entry>,
    goal: Option<(String, String, Option<u8>)>,
    reviewed: Option<(String, std::thread::ThreadId)>,
    receipt: Arc<AtomicUsize>,
    covered: Arc<std::sync::OnceLock<usize>>,
}

pub struct DelegatedTurn {
    closed: Arc<AtomicBool>,
    receipt: Arc<AtomicUsize>,
    covered: Arc<std::sync::OnceLock<usize>>,
    russian: bool,
}

impl DelegatedTurn {
    pub(super) fn owns(&self, id: &Arc<AtomicBool>) -> bool {
        Arc::ptr_eq(&self.closed, id)
    }

    pub(super) fn covered_after(&self) -> Option<usize> {
        self.covered.get().copied()
    }

    /// Report presses only. A changed control cannot prove a broader business outcome.
    pub fn report(&self) -> Option<String> {
        if let Some(n) = self.covered_after() {
            return Some(crate::screen::attended_host::station::covered_reply(n, self.russian));
        }
        let n = self.receipt.load(Ordering::Acquire);
        match (n, self.russian) {
            (0, _) => None,
            (1, true) => Some("Кнопка нажата.".into()),
            (1, false) => Some("Button pressed.".into()),
            (_, true) => Some(format!("Нажато кнопок: {n}.")),
            (_, false) => Some(format!("Pressed {n} buttons.")),
        }
    }
}

impl Drop for DelegatedTurn {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
    }
}

impl Delegation {
    pub fn new(epoch: u64, cancelled: Arc<AtomicBool>, words: &str) -> (Self, DelegatedTurn) {
        let closed = Arc::new(AtomicBool::new(false));
        let receipt = Arc::new(AtomicUsize::new(0));
        let russian = words.contains(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'Ё' | 'ё'));
        let covered = Arc::new(std::sync::OnceLock::new());
        let turn = DelegatedTurn { closed: closed.clone(), receipt: receipt.clone(), covered: covered.clone(), russian };
        let remaining = orders(words).unwrap_or_default();
        let mentions = if remaining.is_empty() { Mentions::from_request(words) } else { None };
        (Self { epoch, cancelled, closed, remaining, mentions, sent: 0, observed: 0, refused: false, advising: false, entry: None, goal: None, reviewed: None, receipt, covered }, turn)
    }

    fn live(&self, epoch: u64) -> bool {
        self.epoch == epoch && !self.cancelled.load(Ordering::Acquire) && !self.closed.load(Ordering::Acquire)
    }

    pub(super) fn pending(&self, epoch: u64) -> bool {
        !self.refused && self.live(epoch) && (self.advising || !self.remaining.is_empty() || self.mentions.is_some())
    }

    pub(super) fn begin_advice(&mut self, epoch: u64) -> bool {
        if self.refused || self.pending(epoch) || !self.live(epoch) || self.sent != 0 { return false }
        self.advising = true;
        true
    }

    pub(super) fn reviewing(&self, epoch: u64, index: usize) -> bool {
        self.advising && self.remaining.is_empty() && self.ready_for(epoch, index)
    }

    // A built-in press still goes through the normal permission policy. It
    // has no approval ticket and is usable only by this worker on this frame.
    pub(super) fn bind_goal(&mut self, label: String, frame: String, key: String, role: String, state: Option<bool>) {
        self.goal = Some((key, role, state.map(u8::from)));
        self.reviewed = Some((frame, std::thread::current().id()));
        self.remaining.push_back(label);
    }

    pub(super) fn goal_control(&self) -> Option<(&str, &str, Option<u8>)> {
        self.goal.as_ref().map(|(key, role, state)| (key.as_str(), role.as_str(), *state))
    }

    pub(super) fn reviewed_action(&mut self, label: String, frame: String, approval: String, entry: Option<(String, String, super::Action)>) {
        self.entry = entry.map(|(reference, role, action)| Entry { approval, reference, role, action });
        self.reviewed = Some((frame, std::thread::current().id()));
        self.remaining.push_back(label);
    }

    pub(super) fn matches_entry(&self, reference: &str, role: &str, action: &super::Action) -> bool {
        self.advising && self.entry.as_ref().is_some_and(|entry|
            entry.reference == reference && entry.role == role && &entry.action == action)
    }

    pub(super) fn entry_approval(&self) -> Option<&str> { self.entry.as_ref().map(|entry| entry.approval.as_str()) }

    pub(super) fn permitted_here(&self, frame: Option<&str>) -> bool {
        !self.advising || self.reviewed.as_ref().is_some_and(|(seen, worker)| {
            frame == Some(seen.as_str()) && *worker == std::thread::current().id()
        })
    }

    /// One plan from the agent must describe the entire, untouched order.
    /// This dry run cannot replace a live lookup. A title in the proposal
    /// says nothing about whether the corresponding control is available.
    pub(super) fn accepts_list(&self, epoch: u64, labels: &[String]) -> bool {
        if self.refused || self.sent != 0 || !self.live(epoch) || !(2..=8).contains(&labels.len()) { return false }
        let mut distinct = std::collections::HashSet::new();
        if labels.iter().any(|label| label.is_empty() || label.trim() != label
            || label.chars().any(char::is_control) || !distinct.insert(label.to_lowercase())) { return false }
        if let Some(mut pending) = self.mentions.clone() {
            for name in labels {
                if pending.first_visible(labels.iter().map(String::as_str)).as_deref() != Some(&name.to_lowercase())
                    || !pending.spend(name) {
                    return false;
                }
            }
            pending.exhausted()
        } else {
            self.remaining.iter().cloned().eq(labels.iter().map(|name| name.to_lowercase()))
        }
    }

    pub(super) fn expected<'a>(&self, epoch: u64, labels: impl Iterator<Item = &'a str>) -> Option<String> {
        if !self.live(epoch) { return None }
        self.next(epoch).map(str::to_owned).or_else(|| self.mentions.as_ref()?.first_visible(labels))
    }

    pub fn next(&self, epoch: u64) -> Option<&str> {
        if !self.live(epoch) { return None }
        self.remaining.front().map(String::as_str)
    }

    pub fn consume(&mut self, epoch: u64, expected: &str) -> bool {
        if !self.live(epoch) { return false }
        if let Some(mentions) = self.mentions.as_mut() {
            if !mentions.spend(expected) { return false }
            self.sent += 1;
            return true;
        }
        if self.next(epoch) != Some(expected) {
            return false;
        }
        self.remaining.pop_front();
        self.sent += 1;
        true
    }

    /// The agent adapter compares both accessibility trees. Pair its verified
    /// receipt with exactly one dispatch from this turn, even if calls overlap.
    pub(super) fn observed(&mut self, epoch: u64, before: usize) -> bool {
        if self.refused || !self.live(epoch) || self.observed != before || self.sent != before + 1 { return false }
        self.observed += 1;
        if self.advising {
            self.reviewed = None;
            self.goal = None;
            self.entry = None;
            return false;
        }
        if !self.remaining.is_empty() || self.mentions.as_ref().is_some_and(|m| !m.exhausted()) { return false }
        self.receipt.store(self.observed, Ordering::Release);
        true
    }

    // A successful tool envelope alone must never move a voice order forward.
    pub(super) fn ready_for(&self, epoch: u64, index: usize) -> bool {
        !self.refused && self.pending(epoch) && self.sent == index && self.observed == index
    }

    pub(super) fn dispatched(&self) -> usize { self.sent }

    // Only the controller can attest that this exact dispatch was blocked.
    pub(super) fn covered(&mut self, epoch: u64) {
        if self.live(epoch) && !self.refused && self.sent == self.observed + 1 {
            self.refuse();
            let _ = self.covered.set(self.observed);
        }
    }

    pub fn refuse(&mut self) {
        // A refusal is never an exhausted list, even if a late result arrives.
        self.refused = true;
        self.goal = None;
        self.reviewed = None;
        self.entry = None;
        self.remaining.clear();
        self.mentions = None;
    }

    pub fn identity(&self) -> &Arc<AtomicBool> {
        &self.closed
    }
}

// Parse the whole utterance before offering even its first step. A space in a
// title is ambiguous with free speech unless the person delimited the title.
pub(super) fn orders(words: &str) -> Option<VecDeque<String>> {
    if words.len() > 512 || words.contains(char::is_control) { return None }
    let text = words.trim().to_lowercase();
    let text = text.strip_suffix(['.', '!']).unwrap_or(&text).trim_end();
    let text = ["agent, ", "agent: ", "агент, ", "агент: ", "ask the agent in this thread to ",
        "ask the agent in the thread to ", "попроси агента в треде "]
        .into_iter().find_map(|prefix| text.strip_prefix(prefix)).unwrap_or(text);
    let mut labels = VecDeque::new();
    let mut rest = text;
    let mut list = false;
    loop {
        let clause = ["press ", "click ", "нажми "].into_iter().find_map(|verb| rest.strip_prefix(verb));
        let body = if let Some(clause) = clause {
            let clause = clause.strip_prefix("the ").or_else(|| clause.strip_prefix("на ")).unwrap_or(clause);
            let plural = ["buttons ", "кнопки "].into_iter().find_map(|noun| clause.strip_prefix(noun));
            list = plural.is_some();
            plural.or_else(|| ["button ", "кнопку "].into_iter().find_map(|noun| clause.strip_prefix(noun)))?
        } else if list {
            rest
        } else {
            return None;
        };
        let (title, tail) = if let Some(end) = match body.chars().next()? {
            '"' => Some('"'), '«' => Some('»'), '“' => Some('”'), _ => None,
        } {
            let (title, tail) = body[body.chars().next()?.len_utf8()..].split_once(end)?;
            (title, tail)
        } else {
            let at = body.find([' ', ',']).unwrap_or(body.len());
            (&body[..at], &body[at..])
        };
        if title.is_empty() || title.trim() != title || !title.chars().any(char::is_alphanumeric)
            || !title.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '+'))
            || title.split_whitespace().any(|w| matches!(w, "press" | "click" | "нажми" | "and" | "и" | "not" | "never" | "no" | "dont" | "if" | "unless" | "or" | "then" | "when" | "until" | "maybe" | "perhaps" | "twice" | "again" | "without" |
                "instead" | "except" | "не" | "нет" | "ни" | "никогда" | "если" | "или" | "затем" | "вместо" | "когда" | "пока" | "дважды" | "снова" | "без"))
            || labels.iter().any(|prior| prior == title) {
            return None;
        }
        labels.push_back(title.to_owned());
        if tail.is_empty() {
            if list && labels.len() == 1 { return None }
            return Some(labels);
        }
        let comma = tail.strip_prefix(',');
        let tail = comma.unwrap_or(tail);
        rest = [" and then ", " then ", " and ", " и затем ", " затем ", " потом ", " и "]
            .into_iter().find_map(|join| tail.strip_prefix(join))
            .or_else(|| comma?.strip_prefix(' '))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_unambiguous_sequence_gives_any_authority() {
        for line in ["", "don't press button Az", "press button Az unless ready", "press button Az and confirm",
            "press button Az then press button AZ", "press button Az then press button not B",
            "press button Az or press button B", "press button Az?", "нажми кнопку X если можно",
            "press button Az then type 7", "tell me how to press button Az", "press button «X» if safe"] {
            assert!(orders(line).is_none(), "{line}");
        }
        for line in ["Press buttons Élan and ÉLAN", "Нажми кнопки Море и не Парус", "press buttons A, twice",
            "press button A after approval", "press button A, then maybe click button Q", "press button A then press button A",
            "press button A then press button «B» if the dialog opens", "press buttons A, B and not C",
            "press button Z\nclick button Y", "press button Z then click button", "try clicking button Snow"] {
            assert!(orders(line).is_none(), "{line}");
        }
        for count in 1..16 {
            let labels: Vec<_> = (0..count).map(|i| format!("nebula {i}")).collect();
            let text = labels.iter().map(|name| format!("click the button “{name}”")).collect::<Vec<_>>().join(", then ");
            if text.len() > 512 {
                assert!(orders(&text).is_none());
            } else {
                assert_eq!(orders(&text).unwrap(), VecDeque::from(labels));
            }
        }
    }

    #[test]
    fn only_a_verified_transition_for_every_dispatch_can_end_the_spoken_turn() {
        let cancelled = Arc::new(AtomicBool::new(false));
        for command in ["Press buttons Autumn and Winter", "Please choose Autumn then Winter. Tell me the result."] {
            let (mut plan, turn) = Delegation::new(55, cancelled.clone(), command);
            assert!(!plan.observed(55, 0));
            assert!(plan.consume(55, "autumn"));
            assert!(!plan.observed(55, 0));
            assert!(turn.report().is_none());
            assert!(plan.consume(55, "winter"));
            assert!(turn.report().is_none());
            assert!(!plan.observed(55, 0));
            assert!(plan.observed(55, 1));
            assert!(turn.report().is_some());
            assert!(!plan.observed(55, 1));
            assert!(!plan.consume(55, "next"));
        }
        let (mut late, turn) = Delegation::new(56, cancelled.clone(), "Press button Forest");
        assert!(late.consume(56, "forest"));
        assert!(!late.observed(57, 0));
        late.refuse();
        assert!(!late.observed(56, 0));
        assert!(turn.report().is_none());
        let (mut missed, turn) = Delegation::new(58, cancelled.clone(), "Select Tea then Milk");
        assert!(missed.consume(58, "tea"));
        assert!(missed.consume(58, "milk"));
        assert!(!missed.observed(58, 1));
        assert!(turn.report().is_none());
    }

    #[test]
    fn cancellation_and_retirement_are_visible_to_the_executor() {
        let cancel = Arc::new(AtomicBool::new(false));
        let (mut plan, turn) = Delegation::new(17, cancel.clone(), "Агент, нажми кнопку Янтарь, затем нажми кнопку Шёлк");
        assert!(!plan.consume(18, "янтарь"));
        assert!(!plan.consume(17, "шёлк"));
        assert!(plan.consume(17, "янтарь"));
        assert!(!plan.consume(17, "янтарь"));
        assert_eq!(plan.next(17), Some("шёлк"));
        drop(turn);
        assert!(plan.next(17).is_none());
        let (mut retry, _turn) = Delegation::new(19, cancel.clone(), "Press button Ångström");
        std::thread::spawn(move || cancel.store(true, Ordering::Release)).join().unwrap();
        assert!(!retry.consume(19, "ångström"));
    }
}

#[cfg(test)]
mod list_tests {
    use super::*;

    #[test]
    fn only_a_complete_unspent_order_matches_an_agent_proposal() {
        for request in ["Please select Coast, then North Bay and then Hills.", "Press buttons Coast, «North Bay» and Hills."] {
            let stop = Arc::new(AtomicBool::new(false));
            let (mut order, _turn) = Delegation::new(42, stop.clone(), request);
            let labels = ["Coast".to_string(), "North Bay".to_string(), "Hills".to_string()];
            assert!(order.accepts_list(42, &labels));
            assert!(!order.accepts_list(43, &labels));
            assert!(!order.accepts_list(42, &labels[1..]));
            assert!(!order.accepts_list(42, &labels[..2]));
            for wrong in [["Coast", "Hills", "North Bay"], ["Coast", "North", "Hills"], ["Coast", "coast", "Hills"],
                ["Coast", "North Bay", "Other"]] {
                assert!(!order.accepts_list(42, &wrong.map(str::to_string)));
            }
            assert!(order.consume(42, "coast"));
            assert!(!order.accepts_list(42, &labels[1..]));
            let (cancelled, _other) = Delegation::new(42, stop.clone(), request);
            stop.store(true, Ordering::Release);
            assert!(!cancelled.accepts_list(42, &labels));
        }
    }

    #[test]
    fn advice_and_alternatives_do_not_authorize_an_action_list() {
        for words in ["", "Which should I choose: Cotton or Silk?", "Do not select Cotton and Silk",
            "Choose Cotton then Silk if available", "Select Cotton or Silk", "Select Cotton twice then Silk"] {
            let (order, _turn) = Delegation::new(42, Arc::new(AtomicBool::new(false)), words);
            assert!(!order.accepts_list(42, &["Cotton".to_string(), "Silk".to_string()]), "{words}");
        }
    }
}
