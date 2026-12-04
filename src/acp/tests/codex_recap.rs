//! `/recap` in a Codex Thread. Codex's screen has the command and its adapter neither lists nor answers it (its table: plan, mcp, skills, status, review, review-branch, review-commit,
//! compact, goal, rename, logout), so a typed `/recap` was a door to the screen. The Thread now offers it and asks the model for a recap in words, and shows the person what they typed.
//! An adapter that lists a `/recap` of its own keeps it, and so does every other agent. The lists are those of the recorded table; no agent runs here.

use super::*;

const CODEX: &str = "npx -y @agentclientprotocol/codex-acp@2.12.1";
const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

/// A Thread of `program` that is up with nothing asked yet.
fn thread(program: &str) -> Talk {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, ..chatty() });
    talk.up();
    talk.heard();
    talk
}

/// The adapter says the commands it has, each with a line of its own.
fn lists(talk: &mut Talk, names: &[&str]) {
    let commands: Vec<Value> = names.iter().map(|name| json!({"name": name, "description": format!("{name}, as the adapter says it")})).collect();
    talk.update(json!({"sessionUpdate": "available_commands_update", "availableCommands": commands}));
}

/// The names of the commands that the Thread was last told, with the words of each.
fn offered(talk: &mut Talk) -> Vec<(String, String)> {
    talk.heard()
        .into_iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Commands { items } => Some(items.into_iter().map(|command| (command.name, command.about)).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

/// The words of the last prompt that went to the agent, one text for each block.
fn went(talk: &Talk) -> Vec<String> {
    let prompt = talk.sent.iter().rev().find(|line| line["method"] == "session/prompt").expect("a prompt went");
    prompt["params"]["prompt"].as_array().expect("blocks").iter().map(|block| block["text"].as_str().unwrap_or_default().to_string()).collect()
}

/// What the Thread showed as the person's message, in the events since it last looked.
fn shown(talk: &mut Talk) -> Vec<String> {
    talk.heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::User { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

const ADAPTER: [&str; 6] = ["plan", "mcp", "skills", "status", "review", "compact"];

#[test]
fn a_codex_thread_offers_recap_after_the_commands_of_the_adapter_and_asks_the_model_for_it_in_words() {
    let mut talk = thread(CODEX);
    lists(&mut talk, &ADAPTER);
    let offered = offered(&mut talk);
    let names: Vec<&str> = offered.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["plan", "mcp", "skills", "status", "review", "compact", "recap"]);
    assert_eq!(offered.last().map(|(_, about)| about.as_str()), Some("Recap this session in a few lines"));

    talk.says(chat::Input::Say { text: "/recap".into(), files: vec![] });
    assert_eq!(shown(&mut talk), ["/recap"], "the person sees what they typed");
    let words = went(&talk);
    assert_eq!(words.len(), 1, "{words:?}");
    assert!(words[0].starts_with("Recap this session so far") && !words[0].contains("/recap"), "{words:?}");
}

#[test]
fn a_recap_with_words_after_it_and_a_thread_that_has_listed_nothing_go_as_they_were_typed() {
    let mut talk = thread(CODEX);
    assert!(offered(&mut talk).is_empty(), "no list, no entry of ours");
    talk.says(chat::Input::Say { text: "/recap".into(), files: vec![] });
    assert_eq!(went(&talk), ["/recap"], "the Thread has not been told the entry, so the line is the person's own words");

    let mut talk = thread(CODEX);
    lists(&mut talk, &ADAPTER);
    talk.heard();
    talk.says(chat::Input::Say { text: "/recap in one line".into(), files: vec![] });
    assert_eq!(went(&talk), ["/recap in one line"]);
}

#[test]
fn an_adapter_that_lists_a_recap_of_its_own_keeps_it_and_so_does_another_agents_thread() {
    let mut talk = thread(CODEX);
    lists(&mut talk, &["plan", "recap"]);
    let listed = offered(&mut talk);
    assert_eq!(listed.iter().filter(|(name, _)| name == "recap").count(), 1, "{listed:?}");
    assert_eq!(listed.iter().find(|(name, _)| name == "recap").map(|(_, about)| about.as_str()), Some("recap, as the adapter says it"));
    talk.says(chat::Input::Say { text: "/recap".into(), files: vec![] });
    assert_eq!(went(&talk), ["/recap"], "the adapter's own command goes as the person typed it");

    let mut talk = thread(CLAUDE);
    lists(&mut talk, &["context", "recap"]);
    let listed = offered(&mut talk);
    assert_eq!(listed.iter().filter(|(name, _)| name == "recap").count(), 1, "{listed:?}");
    talk.says(chat::Input::Say { text: "/recap".into(), files: vec![] });
    assert_eq!(went(&talk), ["/recap"]);
}
