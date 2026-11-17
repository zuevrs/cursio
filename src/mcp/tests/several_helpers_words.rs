//! What a Manager reads of how to start and prompt SEVERAL helpers (fix209 item 1; the owner's A580 and A581: «а он только последовательно умеет
//! запускать агентов?»). A real omp Manager made its three calls with `wait` and the helpers started one after another, because omp runs the calls
//! of one message one after another and a call with `wait` holds the next back. So every place a Manager reads says the same three forms and ONE
//! rule: prompt each helper WITHOUT `wait` (the first turn of `agent_start` is its `prompt`; the NEXT work for a helper that is there goes to its pane,
//! `next_work_words.rs`), then ONE `pane_wait` for all of them.
//! The places are the built-in skill (with and without the line that asks for a name), `cursio --skill`, the instructions that every client is given
//! when it begins, and the descriptions of the five tools. Held as the pages are held to the code (`docs_tests/claims_tests.rs`): the forms are
//! read against the arguments the tools list, so a renamed argument fails here and the words are mended to it.

use super::*;
use crate::control::SKILL_MARKDOWN;
use crate::library::builtin_cursio_skill_md_with;

/// The three forms, as a Manager is told to call the tools: `?` is an argument that may be left out, and one without it is one that a start
/// should give (`name`, `cwd`, `idem`, `panes`) or that the tool needs (`command`, `pane`, `prompt`).
const FORMS: [&str; 3] = [
    "agent_start {command, name, cwd, prompt?, idem}",
    "agent_prompt {pane, prompt, wait?, timeout?}",
    "pane_wait {panes, any?}",
];

/// A place's words with the backticks taken out, so that a place that quotes a name and one that does not are read the same.
fn plain(text: &str) -> String {
    text.replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The places that give the forms and the rule, by name.
fn places() -> Vec<(&'static str, String)> {
    let fake = Fake::saying("");
    vec![
        ("the built-in skill", plain(&builtin_cursio_skill_md_with(false))),
        ("the built-in skill that asks for a name", plain(&builtin_cursio_skill_md_with(true))),
        ("cursio --skill", plain(SKILL_MARKDOWN)),
        ("the instructions of the server", plain(&server_of(&fake).instructions())),
    ]
}

#[test]
fn every_place_a_manager_reads_gives_the_three_forms_and_the_one_rule() {
    for (place, said) in places() {
        for form in FORMS {
            assert!(said.contains(form), "{place} does not give `{form}`: {said}");
        }
        // The one rule: no `wait` on the calls that give the work, one `pane_wait` for all, and why.
        for words in ["WITHOUT wait", "ONE pane_wait", "one after another", "holds the next call back", "omp"] {
            assert!(said.contains(words), "{place} does not say {words:?}: {said}");
        }
        // And that the `prompt` of `agent_start` is the helper's first turn. Mended to the new fact (his A984d): it was also "the fastest way to give work, no second
        // call", which a Manager read as a reason to start a helper AGAIN for the next task; no place says it now, and `next_work_words.rs` says where the next work goes.
        for words in ["first turn"] {
            assert!(said.contains(words), "{place} does not say {words:?}: {said}");
        }
    }
}

#[test]
fn the_forms_are_the_arguments_that_the_tools_list() {
    let tools = all_tools(&Options::default());
    for form in FORMS {
        let (name, rest) = form.split_once(' ').expect("a form is a tool and its arguments");
        let listed = tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool")).listed();
        let properties = listed["inputSchema"]["properties"].as_object().expect("properties");
        let required: Vec<&str> = listed["inputSchema"]["required"].as_array().map(|all| all.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let given: Vec<&str> = rest.trim_matches(['{', '}']).split(", ").collect();
        for word in &given {
            let argument = word.trim_end_matches('?');
            assert!(properties.contains_key(argument), "{form}: {argument} is no argument of {name}: {properties:?}");
            // A word with a question mark may be left out: the tool does not need it.
            assert!(!word.ends_with('?') || !required.contains(&argument), "{form}: {argument} is needed by {name}, so it has no `?`");
        }
        // And nothing that the tool needs is left out of its form.
        for need in &required {
            assert!(given.contains(need), "{form} does not give {need}, which {name} needs");
        }
    }
}

#[test]
fn the_five_tools_say_what_part_they_have_in_it_and_stay_within_their_bytes() {
    let tools = all_tools(&Options::default());
    let about = |name: &str| tools.iter().find(|tool| tool.name == name).unwrap_or_else(|| panic!("{name} is a tool")).about;
    // `agent_start` is the one that holds the fact that the `prompt` is the first turn, and where the bytes were short. Mended to the new fact (his A984d): "the fastest
    // way to give work, no second call" is out, and the next work for the helper goes to `agent_prompt`.
    let start = about("agent_start");
    for words in ["`prompt` is its first turn", "its next work goes to its pane with `agent_prompt`", "Several helpers: `prompt` each, no `wait`, then one `pane_wait`."] {
        assert!(start.contains(words), "agent_start does not say {words:?}: {start}");
    }
    let prompt = about("agent_prompt");
    for words in ["leave `wait` out of each call", "ONE `pane_wait`", "omp runs the calls of one message one after another", "holds the next call back"] {
        assert!(prompt.contains(words), "agent_prompt does not say {words:?}: {prompt}");
    }
    let wait = about("pane_wait");
    for words in ["ONCE with `panes`", "when ALL of them are ready", "when ANY is with `any: true`", "what became of each pane"] {
        assert!(wait.contains(words), "pane_wait does not say {words:?}: {wait}");
    }
    assert!(about("pane_list").contains("`pane_wait` once for all of them"), "{}", about("pane_list"));
    assert!(about("pane_read").contains("once `pane_wait` says it is done"), "{}", about("pane_read"));
    for name in ["agent_start", "agent_prompt", "pane_wait", "pane_list", "pane_read"] {
        assert!(about(name).len() <= MOST_ABOUT, "{name} is {} bytes: {}", about(name).len(), about(name));
        assert!(about(name).is_ascii(), "{name}: {}", about(name));
    }
}

#[test]
fn the_skill_stays_thin_with_the_two_new_lines_in_it() {
    // The skill is at most 25 lines with its front matter (the one with the line that asks for a name), and 24 without it (`action_list`): the forms
    // are in the line that heads the commands and the rule is one line of its own, so the skill did not grow by more than that.
    let (plain_lines, named_lines) = (builtin_cursio_skill_md_with(false).lines().count(), builtin_cursio_skill_md_with(true).lines().count());
    assert!(plain_lines <= 24 && named_lines <= 25, "{plain_lines} lines, and {named_lines} with the line that asks for a name");
    assert_eq!(named_lines, plain_lines + 1, "the line that asks for a name is the one line that the switch adds");
}
