//! What an extension of omp says the context is made of, read from the status line that it writes for this window.
//!
//! omp has the breakdown by category for the extensions that run inside it (`getContextBreakdown` of the context that an extension is given, in omp 19.7.1's `runtime-init.ts`), and in its RPC mode an
//! extension can hand its client a line of text under a key (`ctx.ui.setStatus`, which reaches the client as an `extension_ui_request` with the method `setStatus`, in `rpc-mode.ts`). That is the one way
//! omp has to say the categories with no `/context` typed by a person, and it takes an extension that the person already has and trusts. This module reads the line under the key `cursio.context.v1`, and
//! only that line: nothing is installed, no setting of omp is written, no command is sent and no flag is added for it, and a start of omp with `--no-extensions` that names no extension by hand
//! (`-e`, `--extension`, `--hook`, `--trusted-extension`) does not read the key at all (`armed`).
//! Where omp has no `getContextBreakdown` in its `runtime-init.ts` (18.6.1 has none; 19.7.1 has), or no such extension runs, the Thread has the totals of the ring and nothing more, and the person's
//! `/context` in the tray stays the one way to ask (`omp`). Nothing here makes up a category for it.
//!
//! The text of the line is a JSON object that the extension makes from what omp's own breakdown says (the names are omp's), with the session and the model that it is of and a generation:
//!
//! ```text
//! {"v":1,"session":"S","model":"anthropic/claude-sonnet-4-5","generation":3,"contextWindow":200000,
//!  "usedTokens":31200,"freeTokens":148800,"autoCompactBufferTokens":20000,
//!  "categories":[{"id":"systemPrompt","tokens":3000},{"id":"systemTools","tokens":9000},{"id":"messages","tokens":16700}]}
//! ```
//!
//! Every count is a whole number written as a number: a count that is a word, a fraction or a negative makes the whole line no reading, and so does a window or a total that the categories do not fit.
//! `session` is the id that omp's own `get_state` gives, `model` is `provider/id` as that gives it, and `generation` is a number that the extension keeps and raises by one or more at every compaction and
//! every change of session. The counts are omp's own estimates and are said so (`Measure::Estimated`). A category that this reader does not know is left out and its tokens are `Other` in the shape.
//!
//! The bridge, which knows the session and the model that omp is in, drops a line that is for another one, and one whose generation is lower than one it took for the same session and model: it is a
//! reply that came late (`OmpRpcBridge::context_status`). What it keeps it tells the engine as a typed fact (`Reading`), which is told to the Thread as the snapshot of that session and model.

use super::id_of;
use crate::chat::parts::{Category, Measure, Scope, Snapshot, Source};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The key under which the extension writes its line. The `v1` is the form of the text: a form that this reader cannot read takes a new key.
pub(crate) const KEY: &str = "cursio.context.v1";

/// The kind of the update that tells the engine a line that the bridge kept.
pub(crate) const KIND: &str = "omp_context_status";

/// The longest text that is read: a line of this form is a few hundred bytes, and what is far longer is another text.
const MOST_BYTES: usize = 16 * 1024;
/// The most entries that a line lists: omp has six categories.
const MOST_CATEGORIES: usize = 16;
/// The longest session id or model name that a line may say.
const MOST_NAME: usize = 256;
/// The most that a count or a window may be, as in the report of `/context`.
const MOST_TOKENS: u64 = 100_000_000;

/// omp's ids of the categories of a breakdown (`CategoryId` in its `context-usage.ts`) with the label that omp's own report gives each, so that this reader and the one of `/context` say the same
/// category for the same thing.
const CATEGORIES: [(&str, &str); 6] = [
    ("systemPrompt", "System prompt"),
    ("systemTools", "System tools"),
    ("systemContext", "System context"),
    ("instructionFiles", "Instruction files"),
    ("skills", "Skills"),
    ("messages", "Messages"),
];

/// The text of the line as the extension writes it.
#[derive(Deserialize)]
struct Wire {
    v: u32,
    session: String,
    model: String,
    generation: u64,
    #[serde(rename = "contextWindow")]
    window: u64,
    #[serde(rename = "usedTokens", default)]
    used: Option<u64>,
    #[serde(rename = "freeTokens", default)]
    free: Option<u64>,
    #[serde(rename = "autoCompactBufferTokens", default)]
    buffer: Option<u64>,
    categories: Vec<Entry>,
}

/// One category of the line.
#[derive(Deserialize)]
struct Entry {
    id: String,
    tokens: u64,
}

/// What a line says once it is read: whom it is of, which of the extension's readings it is, and the snapshot it makes. The Thread, the agent and the moment are the engine's to put in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Reading {
    pub session: String,
    pub model: String,
    pub generation: u64,
    pub parts: Snapshot,
}

/// Whether a start of omp with this line lets an extension run: it does unless the line says `--no-extensions`, and then only where it names an extension by hand, which omp loads all the same.
pub(crate) fn armed(command: &[String]) -> bool {
    let by_hand = |word: &str| {
        matches!(word, "-e" | "--extension" | "--hook" | "--trusted-extension") || ["--extension=", "--hook=", "--trusted-extension="].iter().any(|flag| word.starts_with(flag))
    };
    !command.iter().any(|word| word == "--no-extensions") || command.iter().any(|word| by_hand(word))
}

/// The reading that a line makes, or none where the text is not that line, a count is not a count, or the numbers do not add up to a window. A reading is no more than the line says.
pub(crate) fn read(text: &str) -> Option<Reading> {
    if text.len() > MOST_BYTES {
        return None;
    }
    let wire: Wire = serde_json::from_str(text).ok()?;
    let named = |name: &str| !name.is_empty() && name.len() <= MOST_NAME && name.trim() == name;
    if wire.v != 1 || wire.categories.len() > MOST_CATEGORIES || !named(&wire.session) || !named(&wire.model) {
        return None;
    }
    if !(1_000..=MOST_TOKENS).contains(&wire.window) {
        return None;
    }
    if [wire.used, wire.free, wire.buffer].into_iter().flatten().chain(wire.categories.iter().map(|entry| entry.tokens)).any(|count| count > MOST_TOKENS) {
        return None;
    }
    let mut categories = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for entry in &wire.categories {
        // A category that omp adds later is no category here: its tokens are in the total and are `Other` in the shape.
        let Some((id, label)) = CATEGORIES.iter().find(|(id, _)| *id == entry.id) else { continue };
        if seen.contains(id) {
            return None;
        }
        seen.push(id);
        if entry.tokens > 0 {
            categories.push(Category { id: id_of(label), name: (*label).to_string(), tokens: Some(entry.tokens), measure: Measure::Estimated, items: Vec::new() });
        }
    }
    let sum: u64 = categories.iter().filter_map(|category| category.tokens).sum();
    if sum == 0 {
        return None;
    }
    // The categories are parts of the total, so they cannot be far over it; and what the total, the reserve and the free room make has to come near the window, as in the report of `/context`.
    // omp counts its messages as what is left of the total after its other categories, and never as less than nothing (`getContextBreakdown` of its `session-stats.ts`): where the total is the
    // provider's count of the last prompt and omp estimates the rest as more than that, the messages are none and the other categories add up to a little over the total. That is no other text, so the
    // measure is the one that the report of `/context` has for its share, five hundredths of the window: past it the counts are not one reading, and under it they are kept and the shape says they disagree.
    if wire.used.is_some_and(|used| sum > used.saturating_add(wire.window / 20)) {
        return None;
    }
    let made = wire.used.map_or(sum, |used| used.max(sum)) + wire.buffer.unwrap_or(0) + wire.free.unwrap_or(0);
    let near = if wire.free.is_some() { made.abs_diff(wire.window) <= wire.window / 10 } else { made <= wire.window + wire.window / 10 };
    if !near {
        return None;
    }
    let parts = Snapshot {
        source: Source::Agent,
        scope: Scope::Window,
        window: Some(wire.window),
        total: wire.used,
        free: wire.free,
        buffer: wire.buffer,
        categories,
        ..Snapshot::default()
    };
    Some(Reading { session: wire.session, model: wire.model, generation: wire.generation, parts })
}

/// The update with which the bridge tells the engine a reading that it kept.
pub(crate) fn update_of(reading: &Reading) -> Value {
    let mut update = serde_json::to_value(reading).unwrap_or_else(|_| json!({}));
    update["sessionUpdate"] = json!(KIND);
    update
}

/// The reading that such an update carries, or none where it carries none.
pub(crate) fn told(update: &Value) -> Option<Reading> {
    serde_json::from_value(update.clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::parts::Known;

    /// The line of an extension for omp's six categories, as `getContextBreakdown` of omp 19.7.1 lists them.
    fn line() -> Value {
        json!({
            "v": 1, "session": "S1", "model": "anthropic/claude-sonnet-4-5", "generation": 3, "contextWindow": 200000,
            "usedTokens": 31200, "freeTokens": 148800, "autoCompactBufferTokens": 20000,
            "categories": [
                {"id": "systemPrompt", "label": "System prompt", "tokens": 3000},
                {"id": "systemContext", "label": "System context", "tokens": 200},
                {"id": "systemTools", "label": "System tools", "tokens": 9000},
                {"id": "instructionFiles", "label": "Instruction files", "tokens": 1500},
                {"id": "skills", "label": "Skills", "tokens": 800},
                {"id": "messages", "label": "Messages", "tokens": 16700},
            ],
        })
    }

    fn read_of(line: &Value) -> Option<Reading> {
        read(&line.to_string())
    }

    #[test]
    fn a_line_of_the_form_is_a_snapshot_that_omp_estimated() {
        let reading = read_of(&line()).expect("a reading");
        assert_eq!((reading.session.as_str(), reading.model.as_str(), reading.generation), ("S1", "anthropic/claude-sonnet-4-5", 3));
        let parts = reading.parts;
        assert_eq!((parts.source, parts.scope, parts.window, parts.total, parts.free, parts.buffer), (Source::Agent, Scope::Window, Some(200000), Some(31200), Some(148800), Some(20000)));
        assert_eq!(parts.category(Known::SYSTEM_PROMPT).and_then(|category| category.tokens), Some(3000));
        assert_eq!(parts.category(Known::TOOLS).and_then(|category| category.tokens), Some(9000));
        assert_eq!(parts.category(Known::RULES).and_then(|category| category.tokens), Some(1500));
        assert_eq!(parts.category(Known::SKILLS).and_then(|category| category.tokens), Some(800));
        assert_eq!(parts.category(Known::CONVERSATION).and_then(|category| category.tokens), Some(16700));
        assert_eq!(parts.category("x-system-context").and_then(|category| category.tokens), Some(200));
        assert!(parts.categories.iter().all(|category| category.measure == Measure::Estimated && category.items.is_empty()), "estimates of omp, with no item that was not said");
    }

    #[test]
    fn the_two_ways_omp_says_its_categories_say_each_thing_the_same_way() {
        let report = "Context window: 200000 tokens (15% used)\n\
            System prompt     ████ 3000 tokens\n\
            System tools      ████ 9000 tokens\n\
            System context    ████ 200 tokens\n\
            Instruction files ████ 1500 tokens\n\
            Skills            ████ 800 tokens\n\
            Messages          ████ 16700 tokens\n\
            Auto-compact buf  ████ 20000 tokens\n\
            Free              ████ 148800 tokens\n";
        let asked = super::super::omp::read(report).expect("the report of /context");
        let said = read_of(&line()).expect("a reading").parts;
        let by_id = |snapshot: &Snapshot| {
            let mut made: Vec<_> = snapshot.categories.iter().map(|category| (category.id.clone(), category.name.clone(), category.tokens)).collect();
            made.sort();
            made
        };
        assert_eq!(by_id(&asked), by_id(&said));
    }

    #[test]
    fn a_count_that_is_not_a_whole_number_makes_the_line_no_reading() {
        for (path, bad) in [
            ("/categories/0/tokens", json!("3000")),
            ("/categories/0/tokens", json!(3000.5)),
            ("/categories/0/tokens", json!(-3)),
            ("/contextWindow", json!(200000.0)),
            ("/usedTokens", json!("31200")),
            ("/freeTokens", json!(-1)),
            ("/generation", json!("3")),
            ("/generation", json!(-1)),
        ] {
            let mut made = line();
            *made.pointer_mut(path).expect(path) = bad.clone();
            assert!(read_of(&made).is_none(), "{path} = {bad}");
        }
        assert!(read(r#"{"v":1,"session":"S1""#).is_none(), "a text that is cut is no line");
        assert!(read("Context window: 200000 tokens (15% used)").is_none(), "words are no line");
        assert!(read("").is_none());
    }

    #[test]
    fn a_line_that_is_not_the_form_or_does_not_add_up_is_no_reading() {
        let with = |edit: &dyn Fn(&mut Value)| {
            let mut made = line();
            edit(&mut made);
            read_of(&made)
        };
        assert!(with(&|made| made["v"] = json!(2)).is_none(), "another form of the text");
        assert!(with(&|made| made["session"] = json!("")).is_none(), "a reading is of a session");
        assert!(with(&|made| made["model"] = json!(" anthropic/claude-sonnet-4-5")).is_none(), "a reading is of a model, as it is named");
        assert!(with(&|made| made["contextWindow"] = json!(500)).is_none(), "a window of five hundred tokens is no window");
        assert!(with(&|made| made["contextWindow"] = json!(1_000_000)).is_none(), "the window that the rest does not make");
        assert!(with(&|made| made["usedTokens"] = json!(5000)).is_none(), "categories that are far over the total they are parts of");
        assert!(with(&|made| made["categories"][1]["id"] = json!("systemPrompt")).is_none(), "a category said twice");
        assert!(with(&|made| made["categories"] = json!([])).is_none(), "no category says nothing");
        assert!(with(&|made| made["categories"] = json!([{"id": "messages", "tokens": 0}])).is_none(), "categories of no tokens say nothing");
        let longer = |made: &mut Value| made["categories"].as_array_mut().expect("list").extend((0..11).map(|n| json!({"id": format!("extra{n}"), "tokens": 1})));
        assert!(with(&longer).is_none(), "a list that is far longer than omp has");
        let long = "x".repeat(MOST_BYTES);
        assert!(read(&format!(r#"{{"note":"{long}"}}"#)).is_none(), "a text that is far longer than the form");
    }

    #[test]
    fn what_the_line_leaves_out_is_not_made_up_and_a_category_omp_adds_later_stays_in_the_total() {
        let mut thin = line();
        for key in ["usedTokens", "freeTokens", "autoCompactBufferTokens"] {
            thin.as_object_mut().expect("object").remove(key);
        }
        let parts = read_of(&thin).expect("categories and a window are enough").parts;
        assert_eq!((parts.total, parts.free, parts.buffer), (None, None, None));
        let mut later = line();
        later["categories"].as_array_mut().expect("list").push(json!({"id": "images", "label": "Images", "tokens": 4000}));
        later["usedTokens"] = json!(35200);
        later["freeTokens"] = json!(144800);
        let parts = read_of(&later).expect("a new category is no fault").parts;
        assert_eq!(parts.categories.len(), 6, "the category that is not known is left out");
        assert_eq!(parts.total, Some(35200), "and its tokens are in the total, where the shape finds them as `Other`");
    }

    #[test]
    fn the_update_that_the_bridge_tells_is_the_reading_and_nothing_else() {
        let reading = read_of(&line()).expect("a reading");
        let update = update_of(&reading);
        assert_eq!(update["sessionUpdate"], KIND);
        assert_eq!(told(&update), Some(reading));
        assert_eq!(told(&json!({"sessionUpdate": KIND})), None);
    }

    #[test]
    fn a_start_of_omp_with_no_extensions_does_not_read_the_key_unless_it_names_one_by_hand() {
        let line = |words: &str| words.split(' ').map(str::to_string).collect::<Vec<_>>();
        assert!(armed(&line("omp --mode rpc")));
        assert!(armed(&[]), "a start that is not known has no flag that closes it");
        assert!(!armed(&line("omp --mode rpc --no-extensions")));
        assert!(!armed(&line("omp --no-tools --no-extensions --mode rpc")));
        assert!(armed(&line("omp --no-extensions -e ./context.ts --mode rpc")));
        assert!(armed(&line("omp --no-extensions --extension ./context.ts")));
        assert!(armed(&line("omp --no-extensions --extension=./context.ts")));
        assert!(armed(&line("omp --no-extensions --hook ./context.ts")));
        assert!(armed(&line("omp --no-extensions --trusted-extension=./context.ts")));
        assert!(!armed(&line("omp --no-extensions --extensions-note")), "a word that only looks like one is none");
    }
}
