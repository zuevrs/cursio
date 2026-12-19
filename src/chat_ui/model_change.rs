//! A change of the model, or of how hard the agent thinks, that the AGENT made by itself, said once in the Thread (b2076): a provider's fallback to another model is one
//! line in the warm ink, `Model fallback · Model One → Model Two`, between the turns that it concerns, with a `Dismiss` that makes it quiet; an effort that the agent moved
//! is the same words in the quiet ink between two hairlines, `Thinking: Medium → High`, and nothing else. The chip over the field says what it is now; the line says what
//! changed and where.
//!
//! What the PERSON changes is not said here: a pick in a menu, the slider or a typed command already leaves its own quiet line (`Model set to Claude Opus 4.1.`, one line for a
//! run of changes, `chat/setting_notes.rs`), and a second line for the same pick would be two lines for one decision. The window marks what a person sets (`set_by_hand`,
//! before the agent is asked) and the agent's telling it back is that pick and no fallback.
//!
//! The line is a plain note of the window's own (`Terminal::note_plainly`), so the copy, the dump and a session that is told again keep it as they keep any note, and a window
//! that does not know the look of it shows the same words as a note. What the agent's settings say when it first comes up, and what it says in the seconds after (the
//! options that a switch of agent carries over are set again), is the start and no change; so is everything before the first message. A bridge that tells a fallback by a
//! key of its own can fill the same line with the agent's own words.

use super::*;
use crate::chat::{ChatLog, Setting};
use crate::chat_ui::context_switch::{ARROW, DOT};

/// How long after the agent is first seen up a setting that moves by itself is the agent's settling at the start (the model it ends up with once the session is read,
/// the options that the window carries over from the agent before) and not a change.
const SETTLE: Duration = Duration::from_secs(5);

/// The most lines of this kind that a Thread keeps the look of; an older row stays the plain note that it is.
const MOST_LINES: usize = 64;

/// The most things that the person set by hand and that the agent has not yet told back: a set that was never heard of is not kept for ever.
const MOST_BY_HAND: usize = 8;

/// What a setting is, of those that are told about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Model,
    Effort,
}

/// One of the settings that are told about, as the agent has it now: the id, the name of the setting, the value chosen and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Value {
    id: String,
    kind: Kind,
    name: String,
    value: String,
    words: String,
}

/// What a Thread's model and effort are, and whose they are: a change in the agent or in its session is a start, not a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Seen {
    who: String,
    session: Option<String>,
    values: Vec<Value>,
}

impl Seen {
    /// What the log says of its model and its effort: none where the agent has neither to choose.
    pub(super) fn of(log: &ChatLog) -> Option<Seen> {
        let values: Vec<Value> = log.settings.iter().filter_map(value_of).collect();
        (!values.is_empty()).then(|| Seen { who: log.who.clone(), session: log.session.clone(), values })
    }
}

/// The model or the effort that a setting is, when it is one.
fn value_of(setting: &Setting) -> Option<Value> {
    let kind = if setting.category == "model" || setting.id == "model" {
        Kind::Model
    } else if setting.category == "thought_level" {
        Kind::Effort
    } else {
        return None;
    };
    let words = setting.current_name().trim();
    (!setting.current.is_empty() && !words.is_empty())
        .then(|| Value { id: setting.id.clone(), kind, name: setting.name.trim().to_string(), value: setting.current.clone(), words: words.to_string() })
}

/// One thing that changed: what it is, and the words and values it was and is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Change {
    id: String,
    kind: Kind,
    name: String,
    from: String,
    from_value: String,
    to: String,
    to_value: String,
}

impl Change {
    /// The same change with each model that shares its name with another model of the agent said with where it comes from (`GPT-5 · OpenAI → GPT-5 · Azure OpenAI`), as the chip says it: without it
    /// a fallback from one to the other would read `GPT-5 → GPT-5`. `control` is the agent's models as the window lists them; a model with no twin, an effort and a list that has changed since are as they were.
    pub(super) fn routed(mut self, control: Option<&chat_options::ModelControl>) -> Change {
        let Some(control) = control.filter(|control| self.kind == Kind::Model && control.id == self.id) else { return self };
        if let Some(route) = model_menu::chip_route_for(&control.rows, &self.from_value) {
            self.from = format!("{}{DOT}{}", self.from, route.short);
        }
        if let Some(route) = model_menu::chip_route_for(&control.rows, &self.to_value) {
            self.to = format!("{}{DOT}{}", self.to, route.short);
        }
        self
    }

    /// The line that says it: `Model One → Model Two`, and `Thinking: Medium → High` for the effort, which is only a word of its own and has no `Model` to say.
    pub(super) fn text(&self) -> String {
        match self.kind {
            Kind::Model => format!("{} {ARROW} {}", self.from, self.to),
            Kind::Effort if self.name.is_empty() => format!("{} {ARROW} {}", self.from, self.to),
            Kind::Effort => format!("{}: {} {ARROW} {}", self.name, self.from, self.to),
        }
    }

    /// The line of a model that the agent changed by itself: the same words, with what it is before them.
    pub(super) fn fallback_text(&self) -> String {
        format!("{}{DOT}{}", tr!(FALLBACK), self.text())
    }

    /// What the Thread writes for it and whether it is a warning: a model that the agent moved is a fallback and is warm; an effort that it moved is said quietly.
    pub(super) fn line(&self) -> (String, bool) {
        match self.kind {
            Kind::Model => (self.fallback_text(), true),
            Kind::Effort => (self.text(), false),
        }
    }
}

/// What the warm line begins with.
const FALLBACK: &str = tr_const!("Model fallback");

/// What changed between two looks at the same agent and session: each of the model and the effort whose value is not the one it was.
pub(super) fn changes(before: &Seen, now: &Seen) -> Vec<Change> {
    now.values
        .iter()
        .filter_map(|value| {
            let was = before.values.iter().find(|was| was.id == value.id)?;
            (was.value != value.value).then(|| Change {
                id: value.id.clone(),
                kind: value.kind,
                name: value.name.clone(),
                from: was.words.clone(),
                from_value: was.value.clone(),
                to: value.words.clone(),
                to_value: value.value.clone(),
            })
        })
        .collect()
}

/// A line that this Thread wrote: its words, and whether the agent made the change.
#[derive(Clone, Debug)]
struct Line {
    text: String,
    fallback: bool,
}

/// What a Thread knows of its own model and effort: the last look, what the person set by hand and the lines that were written.
#[derive(Default)]
pub(super) struct Watch {
    seen: Option<Seen>,
    since: Option<Instant>,
    by_hand: Vec<(String, String)>,
    lines: HashMap<usize, Line>,
}

impl Watch {
    /// The person set `id` to `value` (it is asked of the agent now; the agent says so when it has done it).
    pub(super) fn set_by_hand(&mut self, id: &str, value: &str) {
        self.by_hand.retain(|(was, _)| was != id);
        self.by_hand.push((id.to_string(), value.to_string()));
        let over = self.by_hand.len().saturating_sub(MOST_BY_HAND);
        self.by_hand.drain(..over);
    }

    /// The Thread as it is now, at `when`: `seen` is what its settings say, `up` whether the agent is up and not over and `talked` whether anything was said in it. What the
    /// agent changed by itself since the last look is returned, to be said at once; what the person set is theirs and is said by its own note.
    pub(super) fn look(&mut self, seen: Option<Seen>, up: bool, talked: bool, when: Instant) -> Vec<Change> {
        let Some(now) = seen.filter(|_| up) else {
            // An agent that is not up (starting, restarting, loading a session) has no model that is a change: what it says when it is up is the start.
            self.seen = None;
            self.by_hand.clear();
            return Vec::new();
        };
        let before = match self.seen.take() {
            Some(before) if before.who == now.who && before.session == now.session => before,
            _ => {
                self.since = Some(when);
                self.by_hand.clear();
                self.seen = Some(now);
                return Vec::new();
            }
        };
        let settled = self.since.is_some_and(|since| when.saturating_duration_since(since) >= SETTLE);
        let mut said = Vec::new();
        for change in changes(&before, &now) {
            // What the person set is used up by the agent's telling it back, whatever else is true of the moment.
            let by_hand = self.by_hand.iter().position(|(id, value)| *id == change.id && *value == change.to_value).map(|at| self.by_hand.remove(at)).is_some();
            if by_hand || !talked || !settled {
                continue;
            }
            said.push(change);
        }
        self.seen = Some(now);
        said
    }

    /// Row `at` of the Thread was written as one of these lines, with these words.
    pub(super) fn wrote(&mut self, at: usize, text: String, fallback: bool) {
        if self.lines.len() >= MOST_LINES
            && let Some(oldest) = self.lines.keys().min().copied()
        {
            self.lines.remove(&oldest);
        }
        self.lines.insert(at, Line { text, fallback });
    }

    /// Whether the note in row `at` that says `text` is one of these lines, and whether it is the agent's own change.
    pub(in crate::chat_ui) fn line_at(&self, at: usize, text: &str) -> Option<bool> {
        self.lines.get(&at).filter(|line| line.text == text).map(|line| line.fallback)
    }
}

/// Whether anything was said in the Thread: its first message is what the changes after it are changes to.
fn has_talked(log: &ChatLog) -> bool {
    log.items.has_talked()
}

impl ChatView {
    /// Looks at the model and the effort of this Thread, as the log is now (called from `sync`): what the agent changed by itself is put in the Thread at once, a model in
    /// the warm line and an effort in the quiet one.
    pub(super) fn watch_the_model(&mut self, cx: &mut Context<Self>) {
        let Some((seen, up, talked)) = self.terminal.read(cx).chat().map(|log| (Seen::of(log), log.ready && !log.over, has_talked(log))) else {
            return;
        };
        let changes = self.model_watch.look(seen, up, talked, widgets::now());
        // What a model is called says where it comes from only where another model has its name, which is read from the models that the window lists now.
        let control = if changes.is_empty() { None } else { self.setup(cx).footer.model };
        for change in changes {
            let (text, fallback) = change.routed(control.as_ref()).line();
            self.put_model_line(text, fallback, cx);
        }
    }

    /// What the window is about to tell the agent: a setting that the person sets is theirs, so that the agent's telling it back is no fallback.
    pub(super) fn mark_what_the_person_sets(&mut self, input: &chat::Input) {
        if let chat::Input::Set { id, value } = input {
            self.model_watch.set_by_hand(id, value);
        }
    }

    /// Puts one of these lines at the end of the Thread, as a quiet note of the window's own, and remembers which row it is.
    fn put_model_line(&mut self, text: String, fallback: bool, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, cx| terminal.note_plainly(&text, cx));
        let at = self.terminal.read(cx).chat().and_then(|log| match log.items.last() {
            Some(Item::Note { text: last, bad: false }) if *last == text => Some(log.items.len() - 1),
            _ => None,
        });
        if let Some(at) = at {
            self.model_watch.wrote(at, text, fallback);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setting(id: &str, category: &str, current: &str, choices: &[(&str, &str)]) -> Setting {
        Setting {
            id: id.into(),
            name: if category == "model" { "Model".into() } else { "Thinking".into() },
            category: category.into(),
            current: current.into(),
            choices: choices.iter().map(|(value, name)| crate::chat::Choose { value: (*value).into(), name: (*name).into(), note: String::new(), group: String::new() }).collect(),
            note: String::new(),
        }
    }

    const MODELS: [(&str, &str); 3] = [("one", "Model One"), ("two", "Model Two"), ("three", "Model Three")];
    const LEVELS: [(&str, &str); 2] = [("medium", "Medium"), ("high", "High")];

    fn seen(who: &str, session: Option<&str>, model: &str, effort: &str) -> Seen {
        let values = vec![value_of(&setting("model", "model", model, &MODELS)).unwrap(), value_of(&setting("effort", "thought_level", effort, &LEVELS)).unwrap()];
        Seen { who: who.into(), session: session.map(str::to_string), values }
    }

    /// The model and the effort that a log's settings say, whatever else it has, and nothing for a setting that is neither.
    #[test]
    fn the_model_and_the_effort_are_read_out_of_the_settings_and_nothing_else_is() {
        let mut log = ChatLog {
            who: "Claude".into(),
            session: Some("s1".into()),
            settings: vec![
                setting("mode", "mode", "default", &[("default", "Default")]),
                setting("model", "model", "two", &MODELS),
                setting("effort", "thought_level", "high", &LEVELS),
            ],
            ..ChatLog::default()
        };
        let seen = Seen::of(&log).expect("a model");
        assert_eq!(seen.values.len(), 2, "the mode is not told about: {seen:?}");
        assert_eq!((seen.values[0].words.as_str(), seen.values[1].words.as_str()), ("Model Two", "High"));
        log.settings = vec![setting("mode", "mode", "default", &[("default", "Default")])];
        assert_eq!(Seen::of(&log), None, "an agent that has neither has nothing to tell");
        // A setting that has no value yet is not one that changed to something.
        log.settings = vec![setting("model", "model", "", &MODELS)];
        assert_eq!(Seen::of(&log), None);
    }

    /// The words of a change: the model's two names between an arrow, the effort's with the setting's name before them, and the fallback's with its own words first; a model
    /// is a warning and an effort is not.
    #[test]
    fn the_words_of_a_change_are_what_it_was_and_what_it_is_and_a_model_is_a_warning_and_an_effort_is_not() {
        let found = changes(&seen("Claude", Some("s"), "one", "medium"), &seen("Claude", Some("s"), "two", "high"));
        let words: Vec<String> = found.iter().map(Change::text).collect();
        assert_eq!(words, ["Model One \u{2192} Model Two", "Thinking: Medium \u{2192} High"]);
        assert_eq!(found[0].fallback_text(), "Model fallback \u{b7} Model One \u{2192} Model Two");
        assert_eq!(found[0].line(), ("Model fallback \u{b7} Model One \u{2192} Model Two".to_string(), true));
        assert_eq!(found[1].line(), ("Thinking: Medium \u{2192} High".to_string(), false));
        assert!(changes(&seen("Claude", Some("s"), "one", "high"), &seen("Claude", Some("s"), "one", "high")).is_empty(), "nothing moved");
    }

    fn at(secs: u64) -> Instant {
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        *BASE.get_or_init(Instant::now) + Duration::from_secs(secs)
    }

    /// The start is no change: the first look only learns, an agent that is not up forgets, and a different agent or session is a start again; none of them says a line.
    #[test]
    fn the_start_the_restart_and_a_switch_of_agent_are_no_change() {
        let mut watch = Watch::default();
        assert!(watch.look(Some(seen("Claude", Some("s1"), "one", "medium")), true, true, at(0)).is_empty());
        // A new agent in the same pane: whatever it has is its own.
        assert!(watch.look(Some(seen("Codex", Some("s2"), "three", "high")), true, true, at(60)).is_empty());
        // A new session of the same agent.
        assert!(watch.look(Some(seen("Codex", Some("s3"), "one", "high")), true, true, at(120)).is_empty());
        // The agent goes away and comes back with another model: the start.
        assert!(watch.look(Some(seen("Codex", Some("s3"), "one", "high")), false, true, at(180)).is_empty());
        assert!(watch.look(Some(seen("Codex", Some("s3"), "two", "high")), true, true, at(190)).is_empty());
        // And a change after that start, once it has settled, is a change.
        assert_eq!(watch.look(Some(seen("Codex", Some("s3"), "three", "high")), true, true, at(250)).len(), 1);
        // The model of an agent that was not told about is nothing.
        assert!(watch.look(None, true, true, at(260)).is_empty());
    }

    /// What the person sets is theirs and says nothing here, whenever the agent tells it back; the agent's own settling in the first seconds, and what is changed before
    /// anything was said, say nothing either.
    #[test]
    fn a_change_by_hand_the_agents_own_settling_and_a_thread_with_no_message_say_nothing() {
        let mut watch = Watch::default();
        watch.look(Some(seen("Claude", Some("s"), "one", "medium")), true, true, at(0));
        // Two seconds after it came up the agent moves the model by itself: the start.
        assert!(watch.look(Some(seen("Claude", Some("s"), "two", "medium")), true, true, at(2)).is_empty());
        // The person picks one, a long while after: theirs, and its own note says it.
        watch.set_by_hand("model", "three");
        assert!(watch.look(Some(seen("Claude", Some("s"), "three", "medium")), true, true, at(30)).is_empty());
        // The mark is used up by the telling: the same model reached again by the agent is the agent's.
        assert!(watch.look(Some(seen("Claude", Some("s"), "one", "medium")), true, true, at(40)).len() == 1);
        assert_eq!(watch.look(Some(seen("Claude", Some("s"), "three", "medium")), true, true, at(50)).len(), 1);
        // The person picks one inside the settling: theirs too, and used up.
        let mut early = Watch::default();
        early.look(Some(seen("Claude", Some("s"), "one", "medium")), true, true, at(0));
        early.set_by_hand("model", "two");
        assert!(early.look(Some(seen("Claude", Some("s"), "two", "medium")), true, true, at(1)).is_empty());
        assert!(early.look(Some(seen("Claude", Some("s"), "three", "medium")), true, true, at(20)).len() == 1, "the mark was used: this one is the agent's");
        // Before the first message there is nothing that it is a change to.
        let mut empty = Watch::default();
        empty.look(Some(seen("Claude", Some("s"), "one", "medium")), true, false, at(0));
        assert!(empty.look(Some(seen("Claude", Some("s"), "two", "medium")), true, false, at(30)).is_empty());
    }

    /// A change that the agent makes and nobody set is said at once, a model as a fallback and an effort quietly, between two turns as well as while one runs; two changes at
    /// once are two lines, and a model that goes back is a change again.
    #[test]
    fn a_model_or_an_effort_that_the_agent_changes_is_said_at_once() {
        let mut watch = Watch::default();
        watch.look(Some(seen("Claude", Some("s"), "one", "medium")), true, true, at(0));
        let said = watch.look(Some(seen("Claude", Some("s"), "two", "medium")), true, true, at(30));
        assert_eq!(said.iter().map(Change::line).collect::<Vec<_>>(), [("Model fallback \u{b7} Model One \u{2192} Model Two".to_string(), true)]);
        let both = watch.look(Some(seen("Claude", Some("s"), "three", "high")), true, true, at(60));
        assert_eq!(
            both.iter().map(Change::line).collect::<Vec<_>>(),
            [("Model fallback \u{b7} Model Two \u{2192} Model Three".to_string(), true), ("Thinking: Medium \u{2192} High".to_string(), false)]
        );
        assert!(watch.look(Some(seen("Claude", Some("s"), "three", "high")), true, true, at(90)).is_empty(), "said once: the same look says nothing");
        let back = watch.look(Some(seen("Claude", Some("s"), "one", "high")), true, true, at(120));
        assert_eq!(back.iter().map(Change::text).collect::<Vec<_>>(), ["Model Three \u{2192} Model One"], "back to the first is a change as well");
    }

    /// A model that the agent moves to another of the same name leaves a line that says which route each is on, or it would read `GPT-5 → GPT-5`; a model whose name nobody else has
    /// says its name alone, as it did.
    #[test]
    fn a_fallback_between_two_models_of_one_name_says_the_route_of_each() {
        let choose = |value: &str, name: &str, group: &str| crate::chat::Choose { value: value.into(), name: name.into(), note: String::new(), group: group.into() };
        let log = |current: &str| ChatLog {
            who: "Claude".into(),
            session: Some("s".into()),
            settings: vec![Setting {
                id: "model".into(),
                name: "Model".into(),
                category: "model".into(),
                current: current.into(),
                choices: vec![
                    choose("openai/gpt-5", "GPT-5", "OpenAI"),
                    choose("azure-openai/gpt-5", "GPT-5", "Azure OpenAI"),
                    choose("anthropic/claude-sonnet-4", "Claude Sonnet 4", "Anthropic"),
                ],
                note: String::new(),
            }],
            ..ChatLog::default()
        };
        let control = chat_options::footer("Claude", &log("openai/gpt-5").settings).model.expect("the agent lists models");
        let looks = |from: &str, to: &str| {
            changes(&Seen::of(&log(from)).unwrap(), &Seen::of(&log(to)).unwrap()).into_iter().map(|change| change.routed(Some(&control)).text()).collect::<Vec<_>>()
        };
        let twins = looks("openai/gpt-5", "azure-openai/gpt-5");
        assert_eq!(twins.len(), 1);
        let (left, took) = twins[0].split_once(ARROW).expect("the line has an arrow");
        assert_ne!(left.trim(), took.trim(), "the two sides of the line are two models and say so: {twins:?}");
        assert!(left.contains("OpenAI") && !left.contains("Azure"), "the model that was left is the first: {twins:?}");
        assert!(took.contains("Azure OpenAI"), "the model that was taken is the second: {twins:?}");
        // The model that is taken and has no twin says its name and nothing else.
        let alone = looks("openai/gpt-5", "anthropic/claude-sonnet-4");
        assert_eq!(alone.len(), 1);
        assert_eq!(alone[0].split_once(ARROW).map(|(_, took)| took.trim()), Some("Claude Sonnet 4"), "{alone:?}");
    }

    /// A line is known by its row and its words together: a row that moved, or that says something else, is a plain note.
    #[test]
    fn a_line_is_known_by_its_row_and_its_words() {
        let mut watch = Watch::default();
        watch.wrote(4, "Model One \u{2192} Model Two".into(), false);
        watch.wrote(7, "Model fallback \u{b7} Model One \u{2192} Model Two".into(), true);
        assert_eq!(watch.line_at(4, "Model One \u{2192} Model Two"), Some(false));
        assert_eq!(watch.line_at(7, "Model fallback \u{b7} Model One \u{2192} Model Two"), Some(true));
        assert_eq!(watch.line_at(4, "Model One \u{2192} Model Three"), None);
        assert_eq!(watch.line_at(5, "Model One \u{2192} Model Two"), None);
        for ix in 100..100 + MOST_LINES + 10 {
            watch.wrote(ix, format!("line {ix}"), false);
        }
        assert!(watch.lines.len() <= MOST_LINES, "{}", watch.lines.len());
    }
}
