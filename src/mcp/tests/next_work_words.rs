//! What a Manager reads of where the NEXT work for a helper that is already there goes (his A984d, 2026-11-18). An OpenCode Manager started a helper, the
//! person said «пусть погоду скажет» of it, and the Manager called `agent_start` again instead of `agent_prompt` to the pane of the first. The model's choice
//! and the words both leaned that way: every place called the `prompt` of a start "the fastest way to give work, no second call", and none said that a helper
//! keeps its context and takes its next work in its own pane. So every place says it now, in the same few words, and what a start gives back names the pane
//! and the call for more work. No model is asked (a real OpenCode Thread is another row): these pin the words, read the way `several_helpers_words.rs` reads them.

use super::*;
use crate::control::SKILL_MARKDOWN;
use crate::library::builtin_cursio_skill_md_with;

/// A place's words with the backticks taken out and the lines run together, so that a place that quotes a name and one that does not are read the same.
fn plain(text: &str) -> String {
    text.replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The places where a Manager reads the rule: the two forms of the built-in skill, `cursio --skill` and the instructions that every client is given.
fn places() -> Vec<(&'static str, String)> {
    let fake = Fake::saying("");
    vec![
        ("the built-in skill", plain(&builtin_cursio_skill_md_with(false))),
        ("the built-in skill that asks for a name", plain(&builtin_cursio_skill_md_with(true))),
        ("cursio --skill", plain(SKILL_MARKDOWN)),
        ("the instructions of the server", plain(&server_of(&fake).instructions())),
    ]
}

/// What a start that made pane 12 says after its own words, and what a call that started several helpers says after its rows.
const NOTE_FOR_ONE: &str = "More work for it: agent_prompt {pane: 12, prompt}; a new agent_start only for separate work that has to run beside it.";
const NOTE_FOR_SEVERAL: &str = "More work for a helper: agent_prompt {pane: N, prompt}, N from its row; a new agent_start only for separate work that has to run beside it.";

fn start(fake: &Arc<Fake>, given: Value) -> Value {
    call_tool(&server(&Options::default(), fake), "agent_start", given)
}

fn is_error(answer: &Value) -> bool {
    answer["result"]["isError"].as_bool().expect("a result says whether it is an error")
}

#[test]
fn every_place_says_that_a_helper_keeps_its_context_and_that_its_next_work_goes_to_its_own_pane() {
    for (place, said) in places() {
        for words in ["keeps its context", "agent_prompt", "ITS pane", "what the person says of it", "separate work that has to run beside it", "first turn"] {
            assert!(said.contains(words), "{place} does not say {words:?}: {said}");
        }
        // The praise that a Manager read as the reason to start a helper again for the next task is gone: `prompt` is the FIRST turn, and no more is said of it.
        for words in ["no second call", "fastest way to give work"] {
            assert!(!said.contains(words), "{place} still says {words:?}: {said}");
        }
    }
}

#[test]
fn the_instructions_send_what_the_person_says_of_a_helper_to_its_pane_that_pane_list_finds_and_not_to_a_new_start() {
    let said = plain(&server_of(&Fake::saying("")).instructions());
    let sentence = "A helper that you started keeps its context: its next work, and what the person says of it (\"let it ...\", \"ask it ...\"), goes to ITS pane \
                    with agent_prompt {pane, prompt, wait?, timeout?} (pane_list finds it), not to a new agent_start, which is for separate work that has to run beside it.";
    assert!(said.contains(sentence), "{said}");
    // It stands in the paragraph that tells how to hand work over, after the start and before the several helpers.
    let at = |words: &str| said.find(words).unwrap_or_else(|| panic!("the instructions do not say {words:?}: {said}"));
    let (start, rule, several) = (at("To hand work to an agent:"), at(sentence), at("With several helpers prompt each WITHOUT wait"));
    assert!(start < rule && rule < several, "{start} {rule} {several}");
    assert!(said.is_ascii());
}

#[test]
fn agent_start_and_its_prompt_say_that_the_next_work_goes_to_agent_prompt_and_stay_inside_their_bytes() {
    let tools = all_tools(&Options::default());
    let tool = tools.iter().find(|tool| tool.name == "agent_start").expect("agent_start is a tool");
    let said = "`prompt` is its first turn; its next work goes to its pane with `agent_prompt`, a new start only for separate work.";
    assert!(tool.about.contains(said), "{}", tool.about);
    for words in ["no second call", "fastest way"] {
        assert!(!tool.about.contains(words), "agent_start still says {words:?}: {}", tool.about);
    }
    assert!(tool.about.len() <= MOST_ABOUT && tool.about.is_ascii(), "{} bytes: {}", tool.about.len(), tool.about);
    let listed = tool.listed();
    let prompt = listed["inputSchema"]["properties"]["prompt"]["description"].as_str().expect("`prompt` is described");
    assert!(prompt.contains("`agent_prompt`") && !prompt.contains("no second call"), "{prompt}");
    assert!(prompt.contains("first"), "{prompt}");
}

#[test]
fn a_start_that_made_a_pane_names_it_and_says_where_more_work_for_it_goes() {
    let answer = start(&Fake::giving(|_| outcome(0, "12\n", "")), json!({ "command": "claude", "name": "weather", "prompt": "say the weather" }));
    assert!(!is_error(&answer));
    assert_eq!(text_of(&answer), format!("12\n{NOTE_FOR_ONE}"));

    // On another computer the next work needs the computer too, or it goes to a pane of that number here.
    let answer = start(&Fake::giving(|_| outcome(0, "12\n", "")), json!({ "command": "claude", "machine": "devbox" }));
    assert_eq!(
        text_of(&answer),
        "12\nMore work for it: agent_prompt {pane: 12, machine: devbox, prompt}; a new agent_start only for separate work that has to run beside it."
    );

    // A start that waited has the helper's own words between the pane and the note: the note is the last thing that the Manager reads.
    let answer = start(&Fake::giving(|_| outcome(0, "12\ndone: All green\n", "")), json!({ "command": "claude", "prompt": "go", "wait": true }));
    assert_eq!(text_of(&answer), format!("12\ndone: All green\n{NOTE_FOR_ONE}"));
}

#[test]
fn a_start_that_made_no_pane_or_failed_says_nothing_of_more_work_and_no_other_tool_does() {
    // Refused, failed, or a pane that did not come up: it is an error, and the Manager is not told to give work to a helper that is not there.
    for (code, out, err) in [
        (5, "", "cursio: refused: pane 1 already started 4 agents\n"),
        (2, "12\n", "cursio: the program did not come up (is it installed?)\n"),
    ] {
        let answer = start(&Fake::giving(move |_| outcome(code, out, err)), json!({ "command": "claude" }));
        assert!(is_error(&answer), "exit {code}: {answer}");
        assert!(!text_of(&answer).contains("agent_prompt"), "exit {code}: {}", text_of(&answer));
    }
    // What does not begin with a pane's number gives no pane to name.
    let answer = start(&Fake::giving(|_| outcome(0, "done: All green\n", "")), json!({ "command": "claude", "prompt": "go", "wait": true }));
    assert_eq!(text_of(&answer), "done: All green");
    // The other tools that print a pane's number say what they said.
    let answer = call_tool(&server(&Options::default(), &Fake::giving(|_| outcome(0, "12\n", ""))), "agent_prompt", json!({ "pane": 12, "prompt": "go" }));
    assert_eq!(text_of(&answer), "12");
}

#[test]
fn a_call_that_started_several_helpers_says_once_after_its_rows_where_more_work_goes() {
    let fake = Fake::giving(|call| if call.argv.iter().any(|word| word == "second") { outcome(0, "12\n", "") } else { outcome(0, "11\n", "") });
    let answer = start(&fake, json!({ "helpers": [{ "command": "claude", "name": "first" }, { "command": "claude", "name": "second" }] }));
    assert_eq!(text_of(&answer), format!("Started 2 helpers:\n1. first: pane 11\n2. second: pane 12\n{NOTE_FOR_SEVERAL}"));

    let answer = start(&fake, json!({ "helpers": [{ "command": "claude", "name": "first" }], "machine": "devbox" }));
    assert_eq!(
        text_of(&answer),
        "Started 1 helper:\n1. first: pane 11\nMore work for a helper: agent_prompt {pane: N, machine: devbox, prompt}, N from its row; a new agent_start only for separate work that has to run beside it."
    );

    // Not one started: an error with the reason of each, and no helper to give work to.
    let refused = Fake::giving(|_| outcome(5, "", "cursio: refused: pane 3 already started 6 agents that are still at work\n"));
    let answer = start(&refused, json!({ "helpers": [{ "command": "claude", "name": "a" }, { "command": "codex", "name": "b" }] }));
    assert!(is_error(&answer));
    assert!(!text_of(&answer).contains("agent_prompt"), "{}", text_of(&answer));
}

#[test]
fn cursio_skill_has_a_sixth_rule_for_the_helper_that_is_there_and_the_fifth_calls_the_prompt_of_a_start_its_first_turn() {
    let skill = plain(SKILL_MARKDOWN);
    assert!(skill.contains("6. **A helper that is there gets the next task.**"), "{skill}");
    assert!(skill.contains("(with prompt it is the helper's first turn)"), "{skill}");
    // The rules are numbered one after the other: the seventh is the Manager's notes (`manager_notes`), and it is the last.
    assert!(skill.contains("7. **A Manager reads its notes first, and keeps them.**"), "{skill}");
    assert!(!skill.contains("8. **"), "{skill}");
}
