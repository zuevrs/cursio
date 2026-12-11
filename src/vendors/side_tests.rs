//! The side slice of the cards (`side.rs`, `build48_side_thread`): one table test over every card, and the proof that what a card says of an agent's
//! read-only mode is what that agent says of itself in the session start that our fixtures hold (`chat_options.rs`, `fixtures`), word for word.

use super::side::*;
use super::*;
use crate::chat_options::fixtures;

/// The session starts that a card's way is read from: one for most agents, two for omp (a model that thinks and one that does not).
fn fixtures_of(vendor: VendorId) -> Vec<serde_json::Value> {
    match vendor {
        VendorId::Claude => vec![fixtures::claude_code()],
        VendorId::Codex => vec![fixtures::codex(), fixtures::codex_new()],
        VendorId::Cursor => vec![fixtures::cursor_select()],
        VendorId::OpenCode => vec![fixtures::opencode()],
        VendorId::Omp => vec![fixtures::omp_non_reasoning(), fixtures::omp_reasoning()],
        VendorId::Gemini => vec![fixtures::gemini()],
        // Mended to the new fact: dsh has no way (a real `dsh --profile acp` lists no mode and no fork; `fixtures::dsh` is the older package's start), so no session start holds one.
        // Mended to the new fact: Devin's recorded session start is a fixture now (`fixtures::devin`), and its mode `ask` is the way of its card.
        VendorId::Devin => vec![fixtures::devin()],
        // Mended to the new fact: Droid's real session start of 2026-12-08 is a fixture now (`fixtures::droid`), and its mode `spec` is the way of its card.
        VendorId::Droid => vec![fixtures::droid()],
        // Hermes Agent has none: the session start that was looked at (its `modes` are `default`, `accept_edits`, `dont_ask`) names no mode that only reads, and a shell command ran in `default` with no ask.
        // Mended to the new fact, over the line: pi has a way now, held by the tools its start is given, which its bridge tells as the one mode there is (`fixtures::pi_reading`); pi's own start lists no mode.
        VendorId::Pi => vec![fixtures::pi_reading()],
        VendorId::Grok | VendorId::Dsh | VendorId::Hermes | VendorId::Antigravity => Vec::new(),
        VendorId::Tenth => unreachable!("the card of a test build is not one of ALL"),
    }
}

#[test]
fn every_card_names_the_mode_in_which_its_agent_only_reads_or_says_that_it_has_none() {
    let (mut with, mut without) = (Vec::new(), Vec::new());
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        if card.side.is_some() { with.push(card.key) } else { without.push(card.key) }
    }
    // The pin of the table as it is: a fact about one more agent is a row in its card, and this list is mended to it, over the line.
    // Grok has no mode and no fork (its `session/new` of 1.0.106 lists the model alone); Antigravity has no fork and no mode worded as one that only reads.
    // Mended to the new fact: Hermes Agent is the eleventh card and names no mode that only reads (all three speak of edits, and a shell command ran in `default` with no ask), so it is among the cards with no way.
    // Mended to the new fact, over the line: Devin's recorded session start (`fixtures::devin`) names the mode `ask` ("Answer questions without code changes") and its docs say the profile has read-only tools, so
    // its card has a way, the last one in the order of the cards.
    // Mended to the new fact, over the line: Droid's real session start (`fixtures::droid`, 1.25.0) names the mode `spec` ("Build feature specs (read-only)"), a real turn in it ran nothing and made no file, and
    // `session/fork` answered, so its card has a way: after Gemini CLI's in the order of the cards.
    // Mended to the new fact, over the line: a real dsh (`--profile acp`, deepseek-harness-acp 0.0.1) lists no mode in `session/new` and no `fork` in its handshake, so a side of it has nothing to be held by
    // and nothing to copy; its card says it has no way, between Grok's and Hermes Agent's in the order of the cards.
    // Mended to the new fact, over the line: pi has no mode of its own that only reads (its `modes` are thinking levels and it has no approval step), but its own protocol started with the allowlist
    // `--tools read,grep,find,ls` has no tool that changes anything, and its bridge tells the engine that start as the mode `plan` (`PiRpcBridge::config_options`); so its card has a way, held by flags, after omp's.
    assert_eq!(with, ["claude", "codex", "omp", "pi", "cursor", "opencode", "gemini", "droid", "devin"]);
    assert_eq!(without, ["grok", "dsh", "hermes", "antigravity"]);
    for vendor in VendorId::ALL {
        if vendor.spec().side.is_none() {
            assert_eq!(vendor.spec().side, NO_SIDE, "{}: an agent with no way has the card that says so", vendor.spec().key);
        }
    }
}

#[test]
fn what_a_card_says_of_the_read_only_mode_is_what_the_agent_says_of_itself() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side else { continue };
        let starts = fixtures_of(vendor);
        assert!(!starts.is_empty(), "{}: a way that no session start of the agent holds is a way read from memory", card.key);
        // The value is in every session start of the agent that the fixtures hold; the words are the agent's own in at least one of them (Codex's
        // adapter has been reworded: the card says the older words and `source` names the newer).
        let mut said = Vec::new();
        for start in starts {
            let settings = fixtures::learned(&start);
            let setting = settings
                .iter()
                .find(|setting| setting.id == way.setting)
                .unwrap_or_else(|| panic!("{}: the agent's session start has no setting `{}`", card.key, way.setting));
            let choice = setting
                .choices
                .iter()
                .find(|choice| choice.value == way.value)
                .unwrap_or_else(|| panic!("{}: `{}` is not among the values of `{}`: {:?}", card.key, way.value, way.setting, setting.choices));
            // Droid's option `autonomy_level` lists its values with no words of its own, and the engine gives each row the line that the older `modes` list of the same answer has for it (`acp::engine::mode_notes`), so the
            // agent's words for the value are the option's own note, as they are for every other agent.
            said.push(choice.note.clone());
        }
        assert!(said.iter().any(|note| note == way.words), "{}: the card says the agent's own words for `{}`; the agent says {said:?}", card.key, way.value);
    }
}

#[test]
fn a_way_says_where_it_was_read_and_how_it_is_held() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side else { continue };
        // Mended to the new fact, over the line: Droid's session start names its modes as the option `autonomy_level` (category `mode`), so its settings hold no setting `mode` and its way names that id; a side that
        // asked for `mode` of Droid would end saying that the agent has no such setting (`acp/tests/side_droid.rs`).
        let setting = if vendor == VendorId::Droid { "autonomy_level" } else { "mode" };
        assert_eq!(way.setting, setting, "{}: every agent that has a way keeps it under the setting that its own session start holds the mode in", card.key);
        assert!(way.source.starts_with("chat_options.rs, fixtures::"), "{}: the place the words were read is named: {}", card.key, way.source);
        let words = way.words.to_lowercase();
        match way.held {
            // Mended to the new fact, over the line: Devin words its `ask` as "Answer questions without code changes", another way than the four of the others.
            Held::Refuses => assert!(
                ["no actual", "no edits", "disabled", "read-only", "without code changes"].iter().any(|word| words.contains(word)),
                "{}: a mode that is said to refuse is worded as one that does: {}",
                card.key,
                way.words
            ),
            Held::AsksFirst => {
                assert!(["asks", "approval"].iter().any(|word| words.contains(word)), "{}: a mode that asks first is worded so: {}", card.key, way.words);
                assert!(way.caveat.is_some_and(|text| text.contains("ask")), "{}: a mode that asks first says that what holds it is the refusal of the asks", card.key);
            }
        }
    }
    // The one agent whose mode only asks, and the others, are the pins of what holds each side.
    let held: Vec<(&str, Held)> = VendorId::ALL.iter().filter_map(|vendor| vendor.spec().side.map(|way| (vendor.spec().key, way.held))).collect();
    assert_eq!(
        held,
        [
            ("claude", Held::Refuses),
            ("codex", Held::AsksFirst),
            ("omp", Held::Refuses),
            // Mended to the new fact, over the line: pi's side is held by the tools it is started with, which are the ones that only look (`SideWay::flags`).
            ("pi", Held::Refuses),
            ("cursor", Held::Refuses),
            ("opencode", Held::Refuses),
            ("gemini", Held::Refuses),
            // Droid's `spec` is held by the mode itself (its own words, `read-only`; the real turn in it ran nothing): the ask that it draws, `Approve Spec`, leaves the mode and the side declines it.
            ("droid", Held::Refuses),
            ("devin", Held::Refuses),
        ]
    );
}

#[test]
fn what_a_side_at_work_holds_is_said_for_each_agent_and_none_is_said_from_memory() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side else { continue };
        let said = way.at_work;
        assert!(said.starts_with("seen:") || said.starts_with("not seen:"), "{}: what is known of a side at work is said as seen or not seen: {said}", card.key);
        if said.starts_with("seen:") {
            // MENDED to the new fact (b2428), over the line: a `seen:` line names the file it was seen in, and omp's was read in its own source (TypeScript), not in a file of Cursio's.
            assert!(said.contains(".rs") || said.contains(".py") || said.contains(".ts"), "{}: a side that was seen names the file it was seen in: {said}", card.key);
        }
    }
    // MENDED to the new fact (b2428), over the line: omp answers a side question itself now (`btw`), and its card says what its own code does with a reply that is being written: the
    // snapshot of the side request includes it (`agent-session.ts`, omp 18.13.0), so the side SEES it. That was read in omp's source and was not run against a real omp. No other agent's
    // side of a turn that has not ended was read here; the day one is, its card says `seen:` and this pin is mended again.
    for vendor in VendorId::ALL {
        let Some(way) = vendor.spec().side else { continue };
        if vendor == VendorId::Omp {
            assert!(way.at_work.starts_with("seen:") && way.at_work.contains("agent-session.ts") && way.at_work.contains("being written"), "{}", way.at_work);
        } else {
            assert_eq!(way.at_work, AT_WORK_NOT_SEEN, "{}: no side of a turn at work was read for it", vendor.spec().key);
        }
    }
}

#[test]
fn only_omp_answers_a_side_question_itself() {
    let itself: Vec<&str> = VendorId::ALL.iter().filter(|vendor| vendor.spec().side.is_some_and(|way| way.answers_itself)).map(|vendor| vendor.spec().key).collect();
    assert_eq!(itself, ["omp"]);
}
