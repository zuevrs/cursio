//! The key `client_prompt` (b1544): what an empty file says, what the file's two words give, that a wrong word costs the key and not the file, the line of
//! the template where a person finds it, the row of `docs/REFERENCE.md` that tells it, and what the settings write for it. What the key does to a session is
//! in `acp/tests/system_paragraph.rs`.
use super::*;
use crate::atomic_file::kit;
use crate::config_edit::{Change, Pick, Setting, apply};

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

/// `text` as the config file of a folder of its own, read the way the window reads it.
fn load(name: &str, text: &str) -> (Config, Option<String>) {
    let dir = kit::folder(name);
    let path = dir.join("config.toml");
    std::fs::write(&path, text).unwrap();
    let read = Config::load_from(&path);
    let _ = std::fs::remove_dir_all(&dir);
    read
}

/// The template's own line for the key with its `# ` taken off, as a person uncomments it: it must be one line and parse.
fn template_line(key: &str) -> String {
    let lines: Vec<String> =
        TEMPLATE.lines().filter(|line| line.starts_with(&format!("# {key} = "))).map(|line| format!("{}\n", &line[2..])).collect();
    assert_eq!(lines.len(), 1, "the template has one line for {key}");
    lines.concat()
}

#[test]
fn the_field_is_on_until_the_person_says_off_and_the_two_words_are_read() {
    use ClientPrompt::*;
    assert_eq!(Config::default().client_prompt, On);
    assert_eq!(Config::parse("").unwrap().client_prompt, On, "an old file that says nothing has the field, as every new one does");
    for (word, want) in [("on", On), ("off", Off)] {
        assert_eq!(Config::parse(&format!("client_prompt = \"{word}\"")).unwrap().client_prompt, want, "{word}");
        assert_eq!(want.word(), word, "the word that is written is the word that is read");
        assert_eq!(want.is_on(), want == On);
        assert_eq!(ClientPrompt::of(want.is_on()), want, "a switch's two ends are the two words");
    }
    assert!(Config::parse("client_prompt = \"sometimes\"").is_err(), "a word that is neither is refused by the strict reader");
    assert!(Config::parse("client_prompt = false").is_err(), "a switch of the file's own kind is not one of the two words");
    assert_eq!(Config::parse(&template_line("client_prompt")).unwrap().client_prompt, On, "the template's line is the default");
    // It stands in the template beside `chat_tools`, which is the setting it belongs with: the next key after that one, with only its comment between.
    let lines: Vec<&str> = TEMPLATE.lines().collect();
    let beside = lines.iter().position(|line| line.starts_with("# chat_tools = ")).unwrap();
    let at = lines.iter().position(|line| line.starts_with("# client_prompt = ")).unwrap();
    assert!(at > beside, "the key stands after `chat_tools` in the template");
    assert!(
        lines[beside + 1..at].iter().all(|line| line.starts_with("# ") && !line.contains(" = ")),
        "only the comment of `client_prompt` stands between the two keys: {:?}",
        &lines[beside + 1..at]
    );
}

#[test]
fn a_wrong_word_for_client_prompt_costs_that_key_and_not_the_file() {
    let (config, problem) = load("client-prompt-bad-word", "tabs = \"vertical\"\nclient_prompt = \"sometimes\"\nglass = true\n");
    let problem = problem.expect("the mistake is told");
    assert!(problem.contains("client_prompt") && problem.contains("line 2"), "the line says which key and where: {problem}");
    assert_eq!(config.client_prompt, ClientPrompt::On, "the key that is wrong has its default");
    assert_eq!((config.tabs, config.glass), (TabsLayout::Vertical, true), "the rest of the file is used: {problem}");
}

#[test]
fn the_pick_of_client_prompt_writes_one_key_at_the_top_whatever_the_file_has() {
    let own_agents = "[font]\nsize = 14\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n";
    for on in [true, false] {
        let setting = ClientPrompt::of(on);
        let pick = Pick::ClientPrompt(on);
        assert_eq!(pick.changes(), [Change::Set { table: "", key: "client_prompt", value: Setting::Text(setting.word().to_string()) }]);
        for start in [TEMPLATE, own_agents, ""] {
            let written = apply(start, &pick.changes()).unwrap();
            let config = Config::parse(&written).unwrap();
            assert_eq!(config.client_prompt, setting, "{written}");
            let line = format!("client_prompt = \"{}\"", setting.word());
            assert!(written.lines().take_while(|line| !line.starts_with('[')).any(|found| found == line), "{written}");
            assert_eq!(written.lines().filter(|found| found.starts_with("client_prompt")).count(), 1, "{written}");
            assert_eq!(config.agents.len(), Config::parse(start).unwrap().agents.len(), "the agents are as they were:\n{written}");
        }
    }
    // Written in a file that has the other word, it is replaced and not added again.
    let off = apply("client_prompt = \"off\"\n", &Pick::ClientPrompt(true).changes()).unwrap();
    assert_eq!(off.lines().filter(|found| found.starts_with("client_prompt")).count(), 1, "{off}");
    assert_eq!(Config::parse(&off).unwrap().client_prompt, ClientPrompt::On);
}

#[test]
fn the_reference_tells_client_prompt() {
    let start = "| `client_prompt` |";
    let row = REFERENCE.lines().find(|line| line.starts_with(start)).expect("REFERENCE.md has a row for client_prompt");
    // MENDED to the new fact (the one briefing, `pack_agents_one_briefing`): the row said "no other agent is sent anything", and every other agent is now told the same words as a note before the first message.
    for word in ["`\"on\"`", "`off`", "system prompt", "Claude Code and Codex", "`chat_tools`", "replaces nothing", "every other agent is given the same words", "gone back to", "Tell the agent where it runs"] {
        assert!(row.contains(word), "the row of client_prompt does not say {word}: {row}");
    }
}
