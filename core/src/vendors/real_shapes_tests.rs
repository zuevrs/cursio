//! A table that ties each card of the table of vendors to a REAL answer of its agent to `session/new` (fix130, g6).
//!
//! On 2026-10-29 the canary ran the five adapters with no turn and no prompt, and found cards that spoke for an older adapter: Claude's `auto` had
//! no row, and Codex and dsh kept ids that today's adapter no longer offers. A card is a table of FACTS about an agent, and a fact has a day. The
//! day lives where the card can be tried against it: the five files of `fixtures/`, one for each agent, IDS AND NAMES ONLY (no path, no
//! description, no router's model name: the models are `model-a` and `model-b`, so a file holds nothing that is a person's or an account's).
//!
//! The facts of two files are from 2026-10-29: `omp 18.13.3` and `dsh 0.1.5-rc.2` (its adapter is `deepseek-harness-acp 0.0.1`). The third of that day was pi's: pi was
//! not signed in, so its adapter REFUSED `session/new` and said no mode and no option, its file was that refusal and nothing more, and the tests said so in words
//! instead of passing for pi by comparing nothing (pi's file was read again on 2026-12-08, below). The two files of the adapters that the cards were MOVED to were from 2026-11-10:
//! `claude-agent-acp 0.102.0` (Claude Code 2.1.295) and `codex-acp 2.6.0` (codex-cli 0.166.0); the frames that 2026-10-29 read from their older versions
//! (`claude-agent-acp 0.99.0`, `codex-acp 2.3.0`) are kept where they were recorded (`acp/tests/wires/`). The new frames differed from the old ones in one
//! thing: Claude's session now starts in `auto`.
//!
//! The cards moved again and the two files were read again on 2026-11-25: `claude-agent-acp 0.112.0` (Claude Code 2.1.330) and `codex-acp 2.12.0`
//! (codex-cli 0.166.0). Their modes, models and levels are the same; what moved is the ORDER of `configOptions` (model, effort, the extra switch, mode; Codex:
//! model, reasoning effort, Fast mode, mode, collaboration mode) and the category of Codex's Fast mode (`speed`, it was `model_config`), so nothing of the Thread
//! may read an option by its place (`chat_options/place_tests.rs` makes both frames into a footer in their own order and in the reverse of it).
//!
//! The cards moved a third time and the two files were read again on 2026-11-29: `claude-agent-acp 0.113.0` (Claude Code 2.1.332) and `codex-acp 2.12.1`
//! (codex-cli 0.172.0). Each frame is the one of 2026-11-25 key by key: only the `_facts` of the two files changed. What Claude's adapter does differently is
//! outside the frame: its list of commands has `plugin` as well, which it now answers itself.
//!
//! Claude's card moved a fourth time and its file was read again on 2026-12-08: `claude-agent-acp 0.115.1` (Claude Code 2.1.337). The frame is the one of 2026-11-29 key by key
//! (the same five modes and four options), so only the `_facts` of the file changed. What the adapter does differently is outside the frame: its list of commands is ten names
//! shorter (`__remote-workflow`, `agents`, `auto-mode-setup`, `color`, `doctor`, `fast`, `focus`, `heapdump`, `reload-plugins` and `workflow-launch-exec`: it leaves out the
//! commands that Claude Code's own menu hides, and Fast mode is the session's `fast` option, which a model that has Fast mode shows).
//!
//! Codex's card moved a fourth time the same day: `codex-acp 2.13.0` (codex-cli 0.174.0). Its frame is the one of 2026-11-29 key by key (the same four modes and five options), so only
//! the `_facts` of the file changed. What the adapter does differently is outside the frame: it carries the protocol's SDK 2.12, which refuses a tool server with a tag that does not
//! fit it and a `true` or `false` of an option that is not one, it words the call of an MCP tool as `server: tool` (it was `mcp.server.tool`), and it answers one more request, `_session/read`.
//!
//! pi's card moved the same day and its file was read with pi signed in, for the first time: `pi-acp 0.0.35`. It is an answer and no refusal: the options `model` and `thought_level`, and a `modes`
//! that says the same thinking levels again (pi has no approval step, so its levels are no mode of power). The levels are those of the model that was current, `off` alone for a model that does not
//! think: the card's own list, `off` to `xhigh`, is pi's `--help`. What the adapter does differently is outside the frame: it names a NEW session from the first 80 characters of its first prompt.
//!
//! What is tied: (1) the files hold ids and names only; (2) every mode that an agent offers has a row in its card, and an option that only looks
//! like a mode is named in `NOT_POWER_MODES` with the reason it is none (pi's `modes`, which are its thinking levels said twice, are named in
//! `MODES_THAT_ARE_THINKING_LEVELS`); (3) every row that a card has and its agent does not offer is named in
//! `KEPT_FOR_OLDER_ADAPTERS`, so a row that nobody offers any more is seen and a new row goes in with its reason; (4) every option of an answer is
//! shown by the Thread, or its kind is named in `DROPPED_KINDS`. The effort words are tied in the folder of the window's own code, where the
//! stops are (`chat_ui/effort_card/tests/real_shapes.rs`: `stops` is private to it). A NEW capture (an agent's next version) goes into its file
//! with its date, and what these tests then say in red is what the card must learn. The same list of kept ids is the canary's
//! (`known_legacy_modes.json`), which says `NOTE: kept for an older adapter` for each.

use super::VendorId;
use super::power::mode_row;
use crate::chat_options::{self, Footer};
use serde_json::{Value, json};

/// One file of `fixtures/`: whose it is, what the Thread calls the agent (the name that `chat_options::footer` finds the card by), the text, and what
/// its `_facts` must say of the adapter, of the program and of the day it was read (each file has its own day: a file is read again when its card
/// moves to another adapter).
struct Real {
    vendor: VendorId,
    who: &'static str,
    file: &'static str,
    text: &'static str,
    version: &'static str,
    program_has: &'static str,
    read_on: &'static str,
}

const REAL: [Real; 5] = [
    Real { vendor: VendorId::Claude, who: "Claude", file: "claude.json", text: include_str!("fixtures/claude.json"), version: "0.115.1", program_has: "2.1.337", read_on: "2026-12-08" },
    Real { vendor: VendorId::Codex, who: "Codex", file: "codex.json", text: include_str!("fixtures/codex.json"), version: "2.13.0", program_has: "0.174.0", read_on: "2026-12-08" },
    Real { vendor: VendorId::Omp, who: "omp", file: "omp.json", text: include_str!("fixtures/omp.json"), version: "18.13.3", program_has: "18.13.3", read_on: "2026-10-29" },
    Real { vendor: VendorId::Dsh, who: "dsh", file: "dsh.json", text: include_str!("fixtures/dsh.json"), version: "0.0.1", program_has: "0.1.5-rc.2", read_on: "2026-10-29" },
    Real { vendor: VendorId::Pi, who: "pi", file: "pi.json", text: include_str!("fixtures/pi.json"), version: "0.0.35", program_has: "pi", read_on: "2026-12-08" },
];

/// The rows of each card that its agent of 2026-10-29 does NOT offer, each kept on purpose: a person may still run an older adapter, and a row is
/// never deleted on one reading of one day. Each line says where the row came from. Claude has `dontAsk` and `auto` in `claude.rs` both, Codex has
/// the two ids of its older Approval Preset beside the two of today, and dsh has the two modes that its older package sent.
const KEPT_FOR_OLDER_ADAPTERS: [(&str, &[&str], &str); 3] = [
    ("claude", &["dontAsk"], "an older claude-agent-acp (fixture `claude_code` of `chat_options.rs`); 0.99.0 offers `auto` and no `dontAsk`, and so does 0.102.0"),
    ("codex", &["auto", "full-access"], "an older codex-acp (its Approval Preset, fixture `codex`); 2.3.0 says `agent` and `agent-full-access` in their place, and so does 2.6.0"),
    ("dsh", &["agent", "plan"], "the older @deepseek-ai/dsh-acp (fixture `dsh`); deepseek-harness-acp 0.0.1 (`dsh --profile acp`) offers no modes"),
];

/// The options that have the word `mode` in their id, category or name and are NOT the mode that the server hears a Thread's power by
/// (`server_power::hear_mode` takes the first setting whose id or category is `mode`, and no other): agent, option, why it is no power mode.
const NOT_POWER_MODES: [(&str, &str, &str); 2] = [
    (
        "codex",
        "collaboration_mode",
        "an option of its own id and category: the server never hears it as the mode, so its values (`default`, `plan`) never reach the table. Whether `plan` there \
         narrows what Codex may do is not said by the adapter (a file keeps no description) and is not claimed",
    ),
    ("codex", "fast-mode", "a boolean switch that the Thread gives its own row in the model's menu (`is_fast_mode`): a speed, never read as a mode"),
];

/// The agents whose `modes` are their thinking levels said a second time and nothing of what the agent may do: agent, why. The Thread drops such a
/// block (`modes_repeat_thinking`) and the card has no row for any of its ids.
const MODES_THAT_ARE_THINKING_LEVELS: [(&str, &str); 1] = [(
    "pi",
    "pi-acp makes its `modes` and its option `thought_level` from one list of levels (`getThinkingState`, `Thinking: off`), and pi has no approval step that a mode could narrow",
)];

/// The kinds of option that the Thread shows: a select is a list of rows, a boolean is one switch (`engine::settings_of`).
const SHOWN_KINDS: [&str; 2] = ["select", "boolean"];

/// The kinds of option that the Thread drops on purpose, each with the reason. None of the five answers of 2026-10-29 has one. A kind that a new
/// capture brings goes here with its reason, or the Thread learns to show it.
const DROPPED_KINDS: [(&str, &str); 0] = [];

fn parsed(real: &Real) -> Value {
    serde_json::from_str(real.text).unwrap_or_else(|error| panic!("{} is not JSON: {error}", real.file))
}

/// The options of an answer, as the agent said them.
fn options(file: &Value) -> Vec<Value> {
    file["configOptions"].as_array().cloned().unwrap_or_default()
}

/// The ids that `modes.availableModes` says, the older way of saying the modes, in the agent's order.
fn block_modes(file: &Value) -> Vec<String> {
    file["modes"]["availableModes"].as_array().into_iter().flatten().filter_map(|mode| mode["id"].as_str()).map(str::to_string).collect()
}

/// The values that an option offers, in the agent's order, with the options of a group in place.
fn values_of(option: &Value) -> Vec<String> {
    fn walk(list: &Value, out: &mut Vec<String>) {
        for item in list.as_array().into_iter().flatten() {
            match item["value"].as_str() {
                Some(value) => out.push(value.to_string()),
                None => walk(&item["options"], out),
            }
        }
    }
    let mut out = Vec::new();
    walk(&option["options"], &mut out);
    out
}

/// Whether an option is THE mode: the one that the server hears a Thread's mode by, through its id or its category.
fn is_the_mode(option: &Value) -> bool {
    option["id"] == "mode" || option["category"] == "mode"
}

/// The words of a text, lower case, cut at everything that is not a letter or a digit: `fast-mode` is `fast` and `mode`, and `model_config` is `model`
/// and `config`, which has no `mode` in it.
fn words_of(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

/// Whether an option has the word `mode` in its id, its category or its name.
fn says_mode(option: &Value) -> bool {
    ["id", "category", "name"].iter().filter_map(|key| option[*key].as_str()).any(|text| words_of(text).iter().any(|word| word == "mode"))
}

/// Whether the Thread has a place for the option: the mode, the model, how much it thinks, the size of the window, or one of the others.
fn placed(footer: &Footer, id: &str) -> bool {
    let in_model = footer.model.as_ref().is_some_and(|model| {
        model.id == id || model.levels_id.as_deref() == Some(id) || model.context.as_ref().is_some_and(|context| context.id == id)
    });
    footer.mode.as_ref().is_some_and(|mode| mode.id == id) || in_model || footer.others.iter().any(|other| other.id == id)
}

/// The keys that one place of a file may have. A key that DESCRIBES an option (`description`), that LOCATES (`cwd`) or that belongs to an account
/// is not among them, so a new capture that brings one is red at once.
fn only_keys(value: &Value, allowed: &[&str], place: &str) {
    let object = value.as_object().unwrap_or_else(|| panic!("{place}: an object was expected"));
    for key in object.keys() {
        assert!(allowed.contains(&key.as_str()), "{place}: the key `{key}` is not one of {allowed:?}: a file here keeps ids and names only");
    }
}

fn every_string_of(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| every_string_of(item, out)),
        Value::Object(map) => map.values().for_each(|item| every_string_of(item, out)),
        _ => {}
    }
}

#[test]
fn the_five_files_hold_ids_and_names_and_no_path_no_description_and_no_model_of_a_router() {
    for real in &REAL {
        let file = parsed(real);
        let at = real.file;
        only_keys(&file, &["_facts", "sessionId", "modes", "configOptions"], at);
        only_keys(&file["_facts"], &["agent", "version", "program", "read", "keeps"], &format!("{at} `_facts`"));
        if file.get("modes").is_some() {
            only_keys(&file["modes"], &["currentModeId", "availableModes"], &format!("{at} `modes`"));
            for mode in file["modes"]["availableModes"].as_array().unwrap_or_else(|| panic!("{at}: `availableModes` is a list")) {
                only_keys(mode, &["id", "name"], &format!("{at} a mode"));
            }
        }
        for option in options(&file) {
            let id = option["id"].as_str().unwrap_or_else(|| panic!("{at}: an option has an id"));
            only_keys(&option, &["id", "name", "category", "type", "currentValue", "options"], &format!("{at} option `{id}`"));
            for entry in option["options"].as_array().into_iter().flatten() {
                let keys: &[&str] = if entry.get("group").is_some() { &["group", "name", "options"] } else { &["value", "name"] };
                only_keys(entry, keys, &format!("{at} a value of `{id}`"));
                for inner in entry["options"].as_array().into_iter().flatten() {
                    only_keys(inner, &["value", "name"], &format!("{at} a value of a group of `{id}`"));
                }
            }
            // The models of a router are a person's account and a thing of the day: only the stand-ins `model-a` and `model-b`.
            if option["category"] == "model" {
                let mut said = Vec::new();
                every_string_of(&option["options"], &mut said);
                for text in said.iter().filter(|text| text.contains("model")) {
                    assert!(text.contains("model-a") || text.contains("model-b"), "{at}: `{text}` is a model's own name and not a stand-in");
                }
            }
        }
        // Nothing but short words: a path, a sentence or a description is longer or has a slash in it. The `_facts` are the file's own notes.
        let mut body = file.clone();
        body.as_object_mut().expect("an object").remove("_facts");
        let mut strings = Vec::new();
        every_string_of(&body, &mut strings);
        for text in &strings {
            assert!(
                !text.contains('/') && !text.contains('\\') && !text.starts_with('~') && text.chars().count() <= 40,
                "{at}: `{text}` looks like a path or a sentence, and a file here keeps ids and names only"
            );
        }
    }
}

#[test]
fn each_file_says_which_adapter_it_came_from_and_on_which_day_it_was_read() {
    for real in &REAL {
        let file = parsed(real);
        let text = |key: &str| file["_facts"][key].as_str().unwrap_or_else(|| panic!("{}: `_facts.{key}` is no text", real.file)).to_string();
        assert_eq!(text("version"), real.version, "{}: the version of the adapter", real.file);
        assert!(text("program").contains(real.program_has), "{}: the program is `{}`, and {} was expected in it", real.file, text("program"), real.program_has);
        assert!(text("read").starts_with(real.read_on), "{}: read on {}, and {} was expected", real.file, text("read"), real.read_on);
        assert!(text("keeps").contains("ids and names only"), "{}: it says what it keeps", real.file);
        assert!(file["sessionId"].is_string(), "{}: the answer of `session/new` has its session", real.file);
    }
}

#[test]
fn every_mode_that_an_agent_offers_has_a_row_in_its_card_and_an_option_that_only_looks_like_a_mode_is_named_as_none() {
    let mut named_and_seen: Vec<(&str, String)> = Vec::new();
    let mut thinking_seen: Vec<&str> = Vec::new();
    for real in &REAL {
        let file = parsed(real);
        let card = real.vendor.spec();
        let by_block = block_modes(&file);
        if MODES_THAT_ARE_THINKING_LEVELS.iter().any(|(agent, _)| *agent == card.key) {
            // Its block of `modes` is the values of its level option said again, so it is no mode of power: no row of the card is for any of them.
            let levels: Vec<String> = options(&file).iter().filter(|option| option["category"] == "thought_level").flat_map(values_of).collect();
            assert!(!by_block.is_empty() && by_block == levels, "{}: the `modes` of {} are no longer the values of its option `thought_level`: {by_block:?} and {levels:?}", real.file, card.key);
            assert!(options(&file).iter().all(|option| !is_the_mode(option)), "{}: {} has an option `mode` now, so what it says as modes may be a power and the card has to read it", real.file, card.key);
            for id in &by_block {
                assert!(mode_row(card, id).is_none(), "{}: the card of {} has a row for {id:?}, which is a thinking level and no mode of power", real.file, card.key);
            }
            thinking_seen.push(card.key);
        } else {
            let by_option: Vec<String> = options(&file).iter().filter(|option| is_the_mode(option)).flat_map(values_of).collect();
            assert_eq!(by_block, by_option, "{}: the `modes` of the answer and its option `mode` say the same ones", real.file);
            if real.vendor == VendorId::Dsh {
                assert!(by_block.is_empty(), "dsh {} offers no mode: if it does now, its two rows are no longer for an older package only (fix130, g2)", real.version);
            } else {
                assert!(!by_block.is_empty(), "{}: the agent offers modes", real.file);
            }
            for id in &by_block {
                assert!(mode_row(card, id).is_some(), "{}: {} offers the mode {id:?} and the card of {} has no row for it (it would be read by the start words only)", real.file, real.version, card.key);
            }
        }
        for option in options(&file).iter().filter(|option| says_mode(option) && !is_the_mode(option)) {
            let id = option["id"].as_str().expect("an id");
            assert!(
                NOT_POWER_MODES.iter().any(|(agent, named, _)| *agent == card.key && *named == id),
                "{}: the option `{id}` has the word `mode` in it, is not the mode the server reads, and no line of NOT_POWER_MODES says why it is none",
                real.file
            );
            named_and_seen.push((card.key, id.to_string()));
        }
    }
    // A line of the list is an option that a file has: a line that outlives its option is a claim about nothing.
    for (agent, id, _) in NOT_POWER_MODES {
        assert!(named_and_seen.iter().any(|(seen_agent, seen_id)| *seen_agent == agent && seen_id == id), "NOT_POWER_MODES names `{id}` of {agent}, and no file has it");
    }
    for (agent, why) in MODES_THAT_ARE_THINKING_LEVELS {
        assert!(why.len() > 30 && thinking_seen.contains(&agent), "MODES_THAT_ARE_THINKING_LEVELS names {agent}, and no file of it has its levels as `modes`");
    }
}

#[test]
fn the_rows_of_a_card_that_its_agent_does_not_offer_are_exactly_the_ones_kept_for_an_older_adapter() {
    for real in &REAL {
        let file = parsed(real);
        let card = real.vendor.spec();
        let offered = block_modes(&file);
        let mut not_offered: Vec<&str> = card.power.mode_power.iter().map(|row| row.id).filter(|id| !offered.iter().any(|said| said.as_str() == *id)).collect();
        not_offered.sort_unstable();
        let mut kept: Vec<&str> = KEPT_FOR_OLDER_ADAPTERS.iter().filter(|(agent, ..)| *agent == card.key).flat_map(|(_, ids, _)| ids.iter().copied()).collect();
        kept.sort_unstable();
        assert_eq!(
            not_offered, kept,
            "{}: the rows of the card of {} that {} does not offer are not the ones named in KEPT_FOR_OLDER_ADAPTERS (a row that nobody offers any more goes there with its reason, or out)",
            real.file, card.key, real.version
        );
    }
    for (agent, ids, why) in KEPT_FOR_OLDER_ADAPTERS {
        assert!(!ids.is_empty() && why.len() > 30, "{agent}: a kept row says where it came from");
        assert!(REAL.iter().any(|real| real.vendor.spec().key == agent), "{agent} has no file");
    }
}

#[test]
fn pi_answers_with_a_model_and_a_thinking_option_and_no_mode_and_its_card_names_no_mode() {
    let pi = REAL.iter().find(|real| real.vendor == VendorId::Pi).expect("the file of pi");
    let file = parsed(pi);
    let ids: Vec<String> = options(&file).iter().filter_map(|option| option["id"].as_str()).map(str::to_string).collect();
    assert_eq!(ids, ["model", "thought_level"], "pi-acp {} says the two options that its source builds (`buildConfigOptions`) and no option `mode`", pi.version);
    // pi has no approval step: the levels that its `modes` repeat are no mode of power, so its card has no row for a mode, and the day that a
    // file of pi has an option `mode` the test of the modes says so.
    assert!(VendorId::Pi.spec().power.mode_power.is_empty(), "pi's card names a mode, and the real answer of pi has none that is one");
    // The Thread draws its levels once, with the model, and never a second control for the `modes` that repeat them (`modes_repeat_thinking`).
    let mut learned: Vec<String> = chat_options::fixtures::learned(&file).into_iter().map(|setting| setting.id).collect();
    learned.sort_unstable();
    assert_eq!(learned, ["model", "thought_level"], "the Thread learns no `mode` from the levels that pi's `modes` repeat");
}

#[test]
fn every_option_of_a_real_answer_is_shown_by_the_thread_or_its_kind_is_named_as_dropped() {
    for real in &REAL {
        let file = parsed(real);
        let said = options(&file);
        assert!(!said.is_empty(), "{}: the agent offers options", real.file);
        for option in &said {
            let (id, kind) = (option["id"].as_str().expect("an id"), option["type"].as_str().expect("a kind"));
            assert!(
                SHOWN_KINDS.contains(&kind) || DROPPED_KINDS.iter().any(|(dropped, _)| *dropped == kind),
                "{}: the option `{id}` is of the kind `{kind}`, which the Thread does not show and no line of DROPPED_KINDS says why",
                real.file
            );
        }
        // Nothing of the shown kinds went missing on the way into the Thread: one setting for each, whatever the order...
        let mut shown: Vec<String> =
            said.iter().filter(|option| SHOWN_KINDS.contains(&option["type"].as_str().unwrap_or(""))).filter_map(|option| option["id"].as_str()).map(str::to_string).collect();
        shown.sort_unstable();
        let settings = chat_options::fixtures::learned(&file);
        let mut learned: Vec<String> = settings.iter().map(|setting| setting.id.clone()).collect();
        learned.sort_unstable();
        assert_eq!(learned, shown, "{}: the settings that the Thread learns are the options that the agent said", real.file);
        // ... and each has a place in the bar or in the menus.
        let footer = chat_options::footer(real.who, &settings);
        for id in &shown {
            assert!(placed(&footer, id), "{}: the Thread learns the option `{id}` and has no place for it (not the mode, the model, the levels, the window or one of the others)", real.file);
        }
    }
}

#[test]
fn a_kind_of_option_that_is_neither_a_select_nor_a_boolean_is_dropped_so_it_must_be_named_when_an_agent_has_one() {
    let said = json!({
        "sessionId": "s1",
        "configOptions": [
            {"id": "budget", "name": "Budget", "type": "number", "currentValue": 3},
            {"id": "style", "name": "Style", "category": "style", "type": "select", "currentValue": "a",
             "options": [{"value": "a", "name": "A"}, {"value": "b", "name": "B"}]}
        ]
    });
    let ids: Vec<String> = chat_options::fixtures::learned(&said).into_iter().map(|setting| setting.id).collect();
    assert_eq!(ids, ["style"], "a number is dropped by `settings_of`, a select is kept: the kinds of SHOWN_KINDS are the whole list");
}
