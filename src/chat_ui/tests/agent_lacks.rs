//! What the list of agents knows an agent lacks (`fix186` t6, b766; research29 F5: the owner found `Ask on the side` by pressing it and being refused, and
//! `Send now` by seeing the turn he had running end). The words are facts of the agents' cards and stay as DATA; since `build162_agent_list_plain` (the owner's
//! A610) no row shows them, and the tip of the row says each as a sentence. An agent that lacks nothing its card knows of, or that no card knows, says nothing.
//! Pure: no window and no agent.

use crate::chat_ui::agent_list::{AgentRow, lacks_in, lacks_line, lacks_of};
use crate::vendors::VendorId;

/// What each of the thirteen cards says today, written out. A card that gains a way (a side question, a steer into the turn) loses its word and the line here
/// follows it; a card that is new has to be put here (`every_card_is_in_the_table`).
// Mended to the new fact (the card of Droid): a tenth row. Its card says nothing of a plan's usage; what else it lacks is told over its row below.
const TABLE: [(VendorId, &str); 13] = [
    (VendorId::Claude, ""),
    (VendorId::Codex, ""),
    // Mended to the new fact (the window reads the plan numbers of omp, Cursor Agent, Grok and Antigravity: `limits::reads_plan_usage`): their rows no longer say that they tell none.
    (VendorId::Omp, ""),
    // Mended to the new fact, over the line: pi's card has a side now (its own protocol started with the tools that only look), so it loses the word for side questions.
    (VendorId::Pi, "stops to send \u{b7} no usage numbers"),
    (VendorId::Cursor, "stops to send"),
    // Mended to the new fact: the card of OpenCode has the request for a message into the turn (as Claude Code's card has), so it no longer stops to send.
    (VendorId::OpenCode, "no usage numbers"),
    (VendorId::Gemini, "stops to send \u{b7} no usage numbers"),
    (VendorId::Grok, "no side questions \u{b7} stops to send"),
    // Mended to the new fact: a real dsh lists no mode and no fork, so its card says it has no side (`dsh.rs`), and the list says so.
    (VendorId::Dsh, "no side questions \u{b7} stops to send \u{b7} no usage numbers"),
    // Mended to the new fact: Droid says in `initialize` that it takes a second prompt into the turn that runs, so it no longer stops to send. Mended again, over the line (the commit `d848b8887`): its card has a
    // side now (the mode `spec` of its option `autonomy_level`, which reads only), so it loses the word for side questions as well.
    (VendorId::Droid, "no usage numbers"),
    // Hermes Agent, the eleventh card: no side question (its card has no way for one), no request for a message into the turn, and no plan usage that it tells.
    (VendorId::Hermes, "no side questions \u{b7} stops to send \u{b7} no usage numbers"),
    // Antigravity: no side question is known of it, it has no request for a message into the turn, and nothing of its usage is read.
    (VendorId::Antigravity, "no side questions \u{b7} stops to send"),
    // Devin CLI: no read of its plan. Mended to the new fact: it says in `initialize` that it takes a second prompt into the turn that runs, so it no longer stops to send. Mended again, over the line: its card
    // has a side now (its mode `ask`, with a brief, since it says no `fork`), so it loses the word for side questions.
    (VendorId::Devin, "no usage numbers"),
];

#[test]
fn each_card_says_what_its_agent_lacks_and_the_two_that_lack_nothing_say_nothing() {
    for (vendor, said) in TABLE {
        let spec = vendor.spec();
        assert_eq!(lacks_line(spec.display_name), said, "{}", spec.key);
    }
}

#[test]
fn every_card_is_in_the_table() {
    let in_table: Vec<VendorId> = TABLE.iter().map(|(vendor, _)| *vendor).collect();
    for vendor in crate::testkit::vendors::all() {
        assert!(in_table.contains(vendor), "{} has a card and no row in the table of what the list says it lacks: look at the line it gets", vendor.spec().key);
    }
}

#[test]
fn the_line_has_no_word_but_the_three_and_keeps_their_order() {
    let known = ["no side questions", "stops to send", "no usage numbers"];
    for vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        let said = lacks_in(spec, crate::limits::reads_plan_usage(spec.display_name));
        let places: Vec<usize> = said.iter().map(|word| known.iter().position(|one| one == word).unwrap_or_else(|| panic!("{} says {word:?}", spec.key))).collect();
        assert!(places.windows(2).all(|pair| pair[0] < pair[1]), "{}: the words stand in the order side questions, send, usage: {said:?}", spec.key);
    }
}

#[test]
fn an_agent_that_no_card_knows_lacks_nothing_that_is_said() {
    for name in ["Alpha", "my-own-agent", "", "   ", "Gamma 2.0"] {
        assert!(lacks_of(name).is_empty(), "{name:?}: nothing is known of it, so nothing is said");
        assert_eq!(lacks_line(name), "");
    }
}

#[test]
fn a_name_the_agent_wrote_is_the_same_card_as_the_name_of_the_catalogue() {
    // What an agent says it is in `initialize` (`Claude Agent 0.99.0`, `omp 18.13.3`) is looked up as every other name is (`vendors::by_name`).
    assert_eq!(lacks_line("Claude Agent 0.99.0"), "");
    assert_eq!(lacks_line("Codex 0.43.0"), "");
    assert_eq!(lacks_line("omp 18.13.3"), "");
    assert_eq!(lacks_line("Cursor Agent"), "stops to send");
    assert_eq!(lacks_line("Gemini CLI"), "stops to send \u{b7} no usage numbers");
}

#[test]
fn only_claude_code_and_codex_tell_how_much_of_their_plan_is_used() {
    for name in ["Claude Code", "Claude Agent 0.99.0", "Codex", "Codex 0.43.0"] {
        assert!(crate::limits::tells_plan_usage(name), "{name}");
    }
    for name in ["omp", "Cursor Agent", "OpenCode", "Gemini CLI", "pi", "Grok", "dsh", "Alpha", ""] {
        assert!(!crate::limits::tells_plan_usage(name), "{name}");
    }
}

#[test]
fn the_list_says_an_agent_tells_no_numbers_only_where_the_window_reads_none() {
    // The window reads these six, so a row of one of them never says that it tells none; Claude Code and Codex are also the two whose accounts have bars (`tells_plan_usage`).
    for name in ["Claude Code", "Claude Agent 0.99.0", "Codex", "Codex 0.43.0", "omp", "omp 18.13.3", "Cursor Agent", "Grok", "Antigravity"] {
        assert!(crate::limits::reads_plan_usage(name), "{name}");
        assert!(!lacks_line(name).contains("no usage numbers"), "{name}: {}", lacks_line(name));
    }
    for name in ["OpenCode", "Gemini CLI", "pi", "dsh", "Droid", "Hermes Agent", "Devin", "Alpha", ""] {
        assert!(!crate::limits::reads_plan_usage(name), "{name}");
    }
    // What the list says is what the accounts and the offer to go on elsewhere know of at least: none of the two that they read is left out.
    for vendor in crate::testkit::vendors::all() {
        let name = vendor.spec().display_name;
        assert!(!crate::limits::tells_plan_usage(name) || crate::limits::reads_plan_usage(name), "{name}");
    }
}

#[test]
fn the_tip_of_a_row_says_each_thing_the_card_says_its_agent_lacks_as_a_sentence_that_names_it() {
    // The row has no line of these facts any more (`build162_agent_list_plain`); the tip of the row is where they are said, and none may be dropped or made up.
    for vendor in crate::testkit::vendors::all() {
        let spec = vendor.spec();
        let name = spec.display_name;
        let row = AgentRow { id: spec.key.into(), name: name.into(), word: String::new(), command: "the-command".into(), note: String::new(), lacks: lacks_line(name), in_use: false, open: 0 };
        let tip = row.tip_lines();
        assert_eq!(tip[0], "the-command", "{}: the command is the first line of the tip", spec.key);
        assert_eq!(tip.len(), 1 + lacks_of(name).len(), "{}: one sentence for each thing it lacks: {tip:?}", spec.key);
        assert!(tip[1..].iter().all(|line| line.contains(name)), "{}: each sentence names the agent: {tip:?}", spec.key);
    }
    // An agent in use that no entry of the catalogue is has no command, and its sentences are all its tip says.
    let alone = AgentRow { id: String::new(), name: "OpenCode".into(), word: String::new(), command: String::new(), note: String::new(), lacks: lacks_line("OpenCode"), in_use: true, open: 0 };
    assert_eq!(alone.tip_lines(), ["OpenCode does not tell how much of its plan is left"]);
}
