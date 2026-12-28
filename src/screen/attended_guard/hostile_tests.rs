//! What an agent could write to make the guard fail where it should refuse: numbers where a type ends, texts of every
//! kind and length, a value nested far deeper than any text can be, and requests that were right until some part of them
//! was changed. The guard answers each one, and whatever it lets through is what the boundary says and nothing more.

use super::rig::*;
use super::*;
use serde_json::json;

/// The fields of a request, with some that the boundary does not have.
const FIELDS: [&str; 14] = [
    "v", "op", "thread", "lease", "window", "generation", "frame", "selector", "action", "scope", "consent", "x", "",
    "caller",
];

/// What the parts of an action are called, and what they are not.
const ACTION_PARTS: [&str; 7] = ["kind", "text", "keys", "lines", "x", "", "selector"];

/// Numbers where a type ends or a rule begins.
fn edge_numbers() -> Vec<Value> {
    vec![
        json!(0), json!(1), json!(-1), json!(200), json!(201), json!(-200), json!(-201), json!(i64::MIN),
        json!(i64::MAX), json!(u64::MAX), json!(i64::from(i32::MIN)), json!(i64::from(i32::MAX) + 1),
        json!(i64::from(i32::MIN) - 1), json!(u64::from(u32::MAX) + 1), json!(1.5), json!(-0.0), json!(1e308),
        json!(5e-324), json!(2_f64.powi(63)),
    ]
}

/// Texts of every kind: empty, plain, with a control character, in another alphabet, spelling a key or a word of the
/// boundary, and as long as a bound is and one more.
fn edge_texts() -> Vec<String> {
    let mut texts: Vec<String> = [
        "", " ", "a", "A", "Z", "0", "-", "+", "--", "cmd-", "-cmd", "enter", "Enter", "ENTER ", " enter", "enter\n",
        "return-", "cmd--return", "ctrl+M", "Ctrl-J", "ctrl-m-", "kp_enter", "numpadenter", "\u{ff45}nter", "f1", "f20",
        "cmd-s", "shift-tab", "alt-up", "tab", "pagedown", "ctrl-a", "F5", "space", "esc", "cmd-shift-z", "ctrl+alt-x",
        "f21", "delete", "DEL", "cmd-Delete", "bs", "alt-BS", "shift-backspace", "\n", "\r", "\r\n", "a\nb", "a\tb",
        "\0", "a\0", "\u{1b}[31m", "\u{7f}", "\u{85}", "\u{2028}", "\u{202e}", "\u{200b}", "\u{ff53}", "\u{e9}",
        "\u{1f4a5}", "x y", "../..", "<script>", "press", "click", "type", "key", "scroll", "drag", "act", "replay",
        "window", "display", THREAD, OTHER, LEASE, WINDOW, GENERATION, FRAME,
    ]
    .into_iter()
    .map(String::from)
    .collect();
    for length in [
        MOST_ID_BYTES - 1, MOST_ID_BYTES, MOST_ID_BYTES + 1, MOST_KEY_BYTES, MOST_KEY_BYTES + 1, MOST_SELECTOR_BYTES,
        MOST_SELECTOR_BYTES + 1, MOST_TYPED_CHARS, MOST_TYPED_CHARS + 1,
    ] {
        texts.push("x".repeat(length));
    }
    texts
}

/// What a field could be made to hold.
struct Pool {
    numbers: Vec<Value>,
    texts: Vec<String>,
}

impl Pool {
    fn new() -> Pool {
        Pool { numbers: edge_numbers(), texts: edge_texts() }
    }

    fn number(&self, dice: &mut Dice) -> Value {
        self.numbers[dice.below(self.numbers.len() as u64) as usize].clone()
    }

    fn text(&self, dice: &mut Dice) -> Value {
        json!(self.texts[dice.below(self.texts.len() as u64) as usize])
    }

    /// A value of any kind, nested `depth` levels at most.
    fn value(&self, dice: &mut Dice, depth: u32) -> Value {
        match dice.below(if depth == 0 { 6 } else { 9 }) {
            0 => Value::Null,
            1 => json!(dice.below(2) == 0),
            2 | 3 => self.number(dice),
            4 | 5 => self.text(dice),
            6 => Value::Array((0..dice.below(4)).map(|_| self.value(dice, depth - 1)).collect()),
            _ => {
                let mut object = serde_json::Map::new();
                for _ in 0..dice.below(4) {
                    let key = ACTION_PARTS[dice.below(ACTION_PARTS.len() as u64) as usize];
                    object.insert(key.to_string(), self.value(dice, depth - 1));
                }
                Value::Object(object)
            }
        }
    }

    /// An action as an agent might write it: of a kind that is on the list or not, carrying what the kind reads or
    /// anything at all, and sometimes a part that the kind does not read.
    fn action(&self, dice: &mut Dice) -> Value {
        if dice.below(8) == 0 {
            return self.value(dice, 2);
        }
        let kinds = ["press", "click", "type", "key", "scroll", "drag", "Press", ""];
        let kind = kinds[dice.below(kinds.len() as u64) as usize];
        let mut action = serde_json::Map::new();
        action.insert("kind".into(), json!(kind));
        let anything = dice.below(3) == 0;
        match kind {
            "type" => {
                let text = if anything { self.value(dice, 1) } else { self.text(dice) };
                action.insert("text".into(), text);
            }
            "key" => {
                let keys = (0..1 + dice.below(3)).map(|_| if anything { self.value(dice, 0) } else { self.text(dice) });
                action.insert("keys".into(), Value::Array(keys.collect()));
            }
            "scroll" => {
                action.insert("lines".into(), self.number(dice));
            }
            _ => {}
        }
        if dice.below(8) == 0 {
            let part = ACTION_PARTS[dice.below(ACTION_PARTS.len() as u64) as usize];
            action.insert(part.into(), self.value(dice, 1));
        }
        Value::Object(action)
    }

    /// A request that was right until some of it was changed: a field set to any value, taken out, or one added.
    fn spoiled(&self, dice: &mut Dice) -> Value {
        let op = if dice.below(2) == 0 { Op::Act } else { Op::ALL[dice.below(Op::ALL.len() as u64) as usize] };
        let mut request = if matches!(op, Op::Act | Op::Replay) { doing(op, self.action(dice)) } else { minimal(op) };
        for _ in 0..dice.below(4) {
            let key = FIELDS[dice.below(FIELDS.len() as u64) as usize];
            request = match dice.below(4) {
                0 => without(request, key),
                1 => with(request, key, self.action(dice)),
                _ => with(request, key, self.value(dice, 2)),
            };
        }
        request
    }
}

/// Whether a key can not send or delete by any reading that a host could give its spelling, judged by the plainest
/// rules and not by the guard's: only letters, digits, `-` and `+`, and the last word is not one that sends or deletes.
fn plain_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    let last = lower.rsplit(['-', '+']).next().unwrap_or("");
    let held = lower.contains(['-', '+']);
    let control = lower.split(['-', '+']).any(|word| word == "ctrl" || word == "control");
    lower.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'+')
        && !last.is_empty()
        && !matches!(last, "enter" | "return" | "delete" | "del" | "forwarddelete" | "kpenter" | "kp_enter")
        && !(held && matches!(last, "backspace" | "bs"))
        && !(control && matches!(last, "m" | "j"))
}

/// What a request that was let through must be, judged by rules that are not the guard's own. No yes of a person was
/// given, so nothing that sends or deletes may be among it.
fn what_got_through_is_what_the_boundary_says(request: &Value, permit: &Permit) {
    let object = request.as_object().expect("a request that is let through is an object");
    assert!(object.keys().all(|key| KEYS.contains(&key.as_str())), "{request}");
    for key in ["thread", "lease", "window", "generation", "frame"] {
        if let Some(id) = object.get(key) {
            let id = id.as_str().unwrap_or_else(|| panic!("{key} is not text in {request}"));
            assert!(!id.is_empty() && id.len() <= 256 && id.bytes().all(|b| b.is_ascii_graphic()), "{key} in {request}");
        }
    }
    if let Some(selector) = object.get("selector") {
        assert!(selector.to_string().len() <= 2048, "{request}");
    }
    match permit.request().action() {
        Some(Action::Scroll { lines }) => assert!((1..=200).contains(&lines.unsigned_abs()), "{request}"),
        Some(Action::Type { text }) => {
            let plain = |c: char| !c.is_control() || c == '\t';
            assert!(!text.is_empty() && text.chars().count() <= 20_000 && text.chars().all(plain), "{request}");
        }
        Some(Action::Key { keys }) => {
            assert!((1..=16).contains(&keys.len()), "{request}");
            for key in keys {
                assert!(plain_key(key), "{key:?} in {request}");
            }
        }
        Some(Action::Wait { ms }) => assert!((50..=3000).contains(ms), "{request}"),
        Some(Action::Press | Action::Click) | None => {}
    }
}

#[test]
fn whatever_an_agent_writes_the_guard_answers_and_lets_through_nothing_but_the_boundary() {
    let pool = Pool::new();
    let mut dice = Dice::new(2026);
    let (mut allowed, mut acts, mut keyed, mut typed, mut scrolled) = (0, 0, 0, 0, 0);
    for _ in 0..100_000 {
        let request = pool.spoiled(&mut dice);
        let answer = handle(&request);
        assert_eq!(answer["ok"], json!(false), "the door that nothing is wired to refuses {request}");
        assert!(answer["reason"].as_str().is_some_and(|word| !word.is_empty()), "{request}");
        let mut guard = held_long();
        let verdict = guard.decide(&request, &facts(), NOW + 1);
        let told = verdict.to_json();
        let object = told.as_object().expect("an answer is an object");
        assert!(object.len() == 2 && object["ok"].is_boolean() && object["reason"].is_string(), "{told} for {request}");
        assert_eq!(object["ok"], json!(verdict.is_allowed()), "{request}");
        let Verdict::Allow(permit) = verdict else { continue };
        allowed += 1;
        what_got_through_is_what_the_boundary_says(&request, &permit);
        acts += usize::from(permit.op() == Op::Act);
        match permit.request().action() {
            Some(Action::Key { .. }) => keyed += 1,
            Some(Action::Type { .. }) => typed += 1,
            Some(Action::Scroll { .. }) => scrolled += 1,
            _ => {}
        }
        // The same host at the doing: what was let through is done.
        guard.execute(permit, &facts(), NOW + 2).unwrap_or_else(|reason| panic!("{} for {request}", reason.code()));
    }
    let said = format!("allowed {allowed}, acts {acts}, keys {keyed}, typed {typed}, scrolled {scrolled}");
    // A run that let little through would prove little, so the mix must stay rich (about 14000, 4600, 120, 1150, 350).
    assert!(allowed > 5_000 && acts > 1_500 && keyed > 40 && typed > 400 && scrolled > 100, "{said}");
}

#[test]
fn a_selector_built_far_deeper_than_any_text_can_be_is_refused_without_following_it_down() {
    let mut selector = json!(1);
    for _ in 0..100_000 {
        let mut object = serde_json::Map::new();
        object.insert("a".into(), selector);
        selector = Value::Object(object);
    }
    let request = with(minimal(Op::Show), "selector", selector);
    assert_eq!(Request::parse(&request).err(), Some(Reason::Bad(Field::Selector)));
    // Letting go of a value as deep as this would follow it down as far, so it is not let go of.
    std::mem::forget(request);
}

#[test]
fn the_key_that_a_test_judges_by_is_the_plain_one() {
    for key in ["a", "f5", "cmd-s", "tab", "alt-up", "cmd-j", "backspace", "cmd-m", "pagedown"] {
        assert!(plain_key(key), "{key}");
    }
    for key in [
        "enter", "Return", "cmd-return", "delete", "DEL", "forwarddelete", "cmd-backspace", "alt-BS", "ctrl-m", "Ctrl+J",
        "return-", "cmd s", "\u{ff45}nter", "", "-",
    ] {
        assert!(!plain_key(key), "{key}");
    }
}
