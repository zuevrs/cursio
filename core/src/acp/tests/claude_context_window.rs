//! The window that the usage ring of a Claude Code Thread says. The ring reads the adapter's `usage_update`, whose `size` Claude Code works out from the name of the model (`[1m]` is
//! 1,000,000), and on a route that is not Anthropic's a real run of 2026-12-05 had the ring say `29,149 of 1,000,000` one turn after Claude Code's own `/context` said `Tokens: 21.6k /
//! 270k (8%)`. A person who asks `/context` has the window from the agent itself, so the ring says that size from then on, for the model that answered; a Thread that never asked, another
//! agent's Thread and another model keep what the adapter says. The shapes are those of the recording; no agent runs here.

use super::*;

const CLAUDE: &str = "npx -y @agentclientprotocol/claude-agent-acp";

/// The head of the answer of `/context` in the real run (the tables after it do not matter here): the free space and the buffer for compaction add up to the window it says.
const ANSWER: &str = "## Context Usage\n\n**Model:** deepseek-official  \n**Tokens:** 21.6k / 270k (8%)\n\n### Estimated usage by category\n\n| Category | Tokens | Percentage |\n|----------|--------|------------|\n| Messages | 1.3k | 0.5% |\n| Free space | 215.4k | 79.8% |\n| Autocompact buffer | 33k | 12.2% |";

fn usage(used: u64, size: u64) -> Value {
    json!({"sessionUpdate": "usage_update", "used": used, "size": size})
}

fn model(current: &str) -> Value {
    let options: Vec<Value> = ["deepseek-flash[1m]", "sonnet"].iter().map(|value| json!({"value": value, "name": value})).collect();
    json!({"sessionUpdate": "config_option_update", "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current, "options": options}]})
}

/// What the ring was told since the Thread last looked: the tokens and the window.
fn rings(talk: &mut Talk) -> Vec<(u64, u64)> {
    talk.heard()
        .into_iter()
        .filter_map(|event| match event {
            chat::Event::Usage { used, size, .. } => Some((used, size)),
            _ => None,
        })
        .collect()
}

/// A Thread whose first turn began with `first`.
fn begun_with(program: &str, first: &str) -> Talk {
    let command = program.split_whitespace().map(str::to_string).collect();
    let mut talk = Talk::new(Options { command, prompt: Some(first.into()), ..chatty() });
    talk.up();
    talk.heard();
    talk
}

#[test]
fn a_ring_that_said_a_million_says_the_window_of_context_once_it_was_asked_and_goes_on_saying_it() {
    let mut talk = begun_with(CLAUDE, "/context");
    talk.update(usage(29_149, 1_000_000));
    assert_eq!(rings(&mut talk), [(29_149, 1_000_000)]);
    talk.update(said(ANSWER));
    assert_eq!(rings(&mut talk), [(29_149, 270_000)], "the ring is told again with the window that the agent said");
    talk.update(usage(31_000, 1_000_000));
    assert_eq!(rings(&mut talk), [(31_000, 270_000)], "and the adapter's size no longer takes it back");
}

/// What the Thread was told of where Claude Code compacts: for each `AutoCompact`, the point and the window it was said for, or none.
fn points(events: &[chat::Event]) -> Vec<Option<(u64, u64)>> {
    events
        .iter()
        .filter_map(|event| match event {
            chat::Event::AutoCompact { limit } => Some(limit.map(|limit| match limit {
                chat::Limit::Tokens { at, window } => (at, window),
                chat::Limit::Share { .. } => panic!("Claude Code says a count and not a share: {limit:?}"),
            })),
            _ => None,
        })
        .collect()
}

/// A Thread that the window told these events, as it hears them.
fn log_of(events: &[chat::Event]) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    for event in events {
        log.apply(event.clone());
    }
    log
}

#[test]
fn the_buffer_that_claude_code_keeps_for_its_own_compaction_is_the_point_that_the_thread_is_told() {
    // Mended to the new fact: the answer of the run says `Autocompact buffer | 33k` beside the 270k window, and 237k is where Claude Code works up to before it compacts by itself. The window
    // was all that was told of it, and no event carried the buffer or the point; the Thread is told the point now, for the window it was said for.
    let mut talk = begun_with(CLAUDE, "/context");
    talk.update(usage(29_149, 1_000_000));
    let first = talk.heard();
    assert!(points(&first).is_empty(), "nothing is told of a point before the agent has said one: {first:?}");
    talk.update(said(ANSWER));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Usage { size: 270_000, .. })), "the window of the answer is told, as before: {told:?}");
    assert_eq!(points(&told), [Some((237_000, 270_000))], "and the point, which is the window less the buffer that the table keeps for it");
    let log = log_of(&[first, told].concat());
    assert_eq!(log.compacts_at(), Some(237_000), "the Thread reads it against the window that it has");
}

#[test]
fn an_answer_whose_table_does_not_add_up_or_has_no_buffer_tells_that_there_is_no_point() {
    let ends = |answer: &str| {
        let mut talk = begun_with(CLAUDE, "/context");
        talk.update(usage(29_149, 1_000_000));
        talk.heard();
        talk.update(said(answer));
        points(&talk.heard())
    };
    assert_eq!(ends(ANSWER), [Some((237_000, 270_000))]);
    // The free space says another sum than the window: the buffer is not the one that was kept for compaction.
    assert_eq!(ends(&ANSWER.replace("215.4k", "100k")), [None::<(u64, u64)>], "rows that do not add up to the window");
    // No row of the buffer: Claude Code said none, and no share of the window is made up for it.
    assert_eq!(ends(&ANSWER.replace("| Autocompact buffer | 33k | 12.2% |", "")), [None::<(u64, u64)>], "no buffer row");
    // A buffer that is nothing, or all of the window, is no point inside it.
    assert_eq!(ends(&ANSWER.replace("33k", "0").replace("215.4k", "248.4k")), [None::<(u64, u64)>], "a buffer of nothing");
    assert_eq!(ends(&ANSWER.replace("Free space | 215.4k", "Free space | 0")), [None::<(u64, u64)>], "a table that does not add up is not read for a sum that it does not make");
}

#[test]
fn the_point_is_told_only_for_claude_codes_own_answer_to_the_command_and_goes_with_the_model() {
    let mut other_words = begun_with(CLAUDE, "what is in the context window?");
    other_words.update(said(ANSWER));
    let heard = other_words.heard();
    assert!(points(&heard).is_empty(), "a model that quotes the table is not the command's answer: {heard:?}");

    let mut another_agent = begun_with("/opt/fake/agent --acp", "/context");
    another_agent.update(said(ANSWER));
    let heard = another_agent.heard();
    assert!(points(&heard).is_empty(), "the table is Claude Code's own: {heard:?}");

    let mut changed = begun_with(CLAUDE, "/context");
    changed.update(model("deepseek-flash[1m]"));
    changed.update(usage(29_149, 1_000_000));
    changed.update(said(ANSWER));
    let mut events = changed.heard();
    assert_eq!(log_of(&events).compacts_at(), Some(237_000), "for the model that answered");
    changed.update(model("sonnet"));
    events.extend(changed.heard());
    assert_eq!(log_of(&events).compacts_at(), None, "and not for the model that the person chose after it");
}

#[test]
fn a_thread_that_did_not_ask_another_agent_and_another_model_keep_the_size_that_the_adapter_says() {
    let mut other_words = begun_with(CLAUDE, "what is in the context window?");
    other_words.update(said(ANSWER));
    other_words.update(usage(5_000, 1_000_000));
    assert_eq!(rings(&mut other_words), [(5_000, 1_000_000)], "a model that quotes the line is not the command's answer");

    let mut another_agent = begun_with("/opt/fake/agent --acp", "/context");
    another_agent.update(said(ANSWER));
    another_agent.update(usage(5_000, 1_000_000));
    assert_eq!(rings(&mut another_agent), [(5_000, 1_000_000)], "the command is Claude Code's own");

    let mut changed = begun_with(CLAUDE, "/context");
    changed.update(model("deepseek-flash[1m]"));
    changed.update(said(ANSWER));
    changed.heard();
    changed.update(usage(7_000, 1_000_000));
    assert_eq!(rings(&mut changed), [(7_000, 270_000)], "for the model that answered");
    changed.update(model("sonnet"));
    changed.update(usage(8_000, 200_000));
    assert_eq!(rings(&mut changed), [(8_000, 200_000)], "and not for the model that the person chose after it");
}
