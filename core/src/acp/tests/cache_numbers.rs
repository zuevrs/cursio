//! The prompt cache that a turn of Claude Code used reaches the window at the turn's end (the hint over the field, `chat_ui::cache_hint`).
//!
//! The adapter (`claude-agent-acp` 0.102.0, `acp-agent.js` 9975) ends a turn with `usage`: `inputTokens`, `outputTokens`, `cachedReadTokens`, `cachedWriteTokens` and `totalTokens`, tallied over the
//! requests of the turn, and says nothing of how long a write is kept. The engine read the answer for the size of the context only, and only when no `usage_update` had told it, so the numbers of the
//! cache never left it. Now the card of Claude Code has them told to the window before the end of the turn (`Event::Cache`), each one only where the answer said it, with the lifetime of a write where
//! an answer names it (the SDK's own split of a write by how long it is kept), an empty one for a turn that said nothing, and none for an agent that is not Claude.

use super::*;

/// The program of Claude Code's adapter as a Thread starts it.
fn claude() -> Options {
    Options { command: vec!["npx".into(), "-y".into(), "@agentclientprotocol/claude-agent-acp".into()], ..chatty() }
}

/// A Thread of `options` that is up with a turn running, and what its window is told when the agent ends the turn with `result`, after `update` (a `usage_update` that came during the turn).
fn told_at_the_end(options: Options, update: Option<Value>, result: Value) -> Vec<chat::Event> {
    let mut talk = Talk::new(options);
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "go".into(), files: vec![] });
    talk.heard();
    if let Some(update) = update {
        talk.update(update);
    }
    let turn = last_id(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": turn, "result": result}));
    talk.heard()
}

/// Where the cache was told, and what it said.
fn cache_in(told: &[chat::Event]) -> Option<(usize, chat::CacheUsed)> {
    told.iter().enumerate().find_map(|(at, event)| match event {
        chat::Event::Cache { read, written, input, kept_secs } => Some((at, chat::CacheUsed { read: *read, written: *written, input: *input, kept_secs: *kept_secs })),
        _ => None,
    })
}

fn said_by(told: &[chat::Event]) -> chat::CacheUsed {
    cache_in(told).unwrap_or_else(|| panic!("the cache was not told: {told:?}")).1
}

#[test]
fn the_cache_that_a_turn_of_claude_used_is_told_before_the_end_of_the_turn_and_only_for_claude() {
    // The answer of the adapter to a prompt as it sends it (`turnOutcome`): the five counts of the turn, tallied over its requests, and the quota. No word of how long a write is kept.
    let recorded = json!({
        "stopReason": "end_turn",
        "usage": {"inputTokens": 12, "outputTokens": 640, "cachedReadTokens": 40_210, "cachedWriteTokens": 1_534, "totalTokens": 42_396},
        "_meta": {"quota": {"token_count": 42_396, "model_usage": [{"model": "claude-sonnet-4-5", "token_count": 42_396}]}},
    });
    let numbers = chat::CacheUsed { read: Some(40_210), written: Some(1_534), input: Some(12), kept_secs: None };

    // No `usage_update` came in the turn: the answer says the context (as it always did) and the cache, and the cache is told before the end.
    let told = told_at_the_end(claude(), None, recorded.clone());
    let (at, cache) = cache_in(&told).unwrap_or_else(|| panic!("{told:?}"));
    assert_eq!(cache, numbers, "the counts of the answer, and no lifetime: the adapter names none");
    let done = told.iter().position(|event| matches!(event, chat::Event::Done { .. })).unwrap_or_else(|| panic!("the turn ended: {told:?}"));
    assert!(at < done, "told before the end of the turn: {told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Usage { .. })), "the size of the context is read from the answer as it was: {told:?}");

    // A `usage_update` came first and told the context: the answer is not read for it again, and its cache is told all the same (this is what dropped the numbers before).
    let update = json!({"sessionUpdate": "usage_update", "used": 41_900, "size": 200_000});
    let told = told_at_the_end(claude(), Some(update), recorded.clone());
    assert!(told.iter().any(|event| matches!(event, chat::Event::Usage { used: 41_900, size: 200_000, .. })), "{told:?}");
    assert_eq!(said_by(&told), numbers, "{told:?}");

    // The window keeps what it was told in its log until another turn says it again, and a log that is told again from the beginning has none.
    let mut log = chat::ChatLog::default();
    for event in &told {
        log.apply(event.clone());
    }
    assert_eq!(log.cache, Some(numbers), "the Thread's data has the numbers of the turn");
    log.apply(chat::Event::Reset);
    assert_eq!(log.cache, None, "a replay from the beginning is the past of another process");

    // The names of the SDK's own record are read as well, from `usage` or from `_meta.usage`, with the split of a write by how long it is kept: an hour wins, as the adapter reads it.
    let sdk = |usage: Value| json!({"stopReason": "end_turn", "usage": usage});
    let told = told_at_the_end(claude(), None, sdk(json!({
        "input_tokens": 3, "cache_read_input_tokens": 1_000, "cache_creation_input_tokens": 500,
        "cache_creation": {"ephemeral_1h_input_tokens": 500, "ephemeral_5m_input_tokens": 0},
    })));
    assert_eq!(said_by(&told), chat::CacheUsed { read: Some(1_000), written: Some(500), input: Some(3), kept_secs: Some(3_600) });
    let told = told_at_the_end(claude(), None, sdk(json!({
        "cacheReadInputTokens": 7, "cacheCreationInputTokens": 500, "cacheCreation": {"ephemeral5mInputTokens": 500, "ephemeral1hInputTokens": 0},
    })));
    assert_eq!(said_by(&told), chat::CacheUsed { read: Some(7), written: Some(500), input: None, kept_secs: Some(300) }, "five minutes where only five were written");
    let told = told_at_the_end(claude(), None, json!({"stopReason": "end_turn", "_meta": {"usage": {"cachedReadTokens": 0, "cachedWriteTokens": 0}}}));
    assert_eq!(said_by(&told), chat::CacheUsed { read: Some(0), written: Some(0), input: None, kept_secs: None }, "a zero that was said is said, and a split that was not is not made up");

    // What is not a count is not said, and a turn that says nothing tells an empty cache, so that the numbers of the turn before are not read as its own.
    let hostile = [
        json!({"inputTokens": -5, "cachedReadTokens": "40", "cachedWriteTokens": null}),
        json!({"cachedReadTokens": [1], "cachedWriteTokens": {"a": 1}, "inputTokens": true}),
        json!(7),
        json!([1, 2]),
        json!("x"),
    ];
    for usage in hostile {
        let told = told_at_the_end(claude(), None, sdk(usage.clone()));
        assert_eq!(said_by(&told), chat::CacheUsed::default(), "{usage}: nothing that is no count is said");
    }
    let told = told_at_the_end(claude(), None, json!({"stopReason": "end_turn"}));
    assert_eq!(said_by(&told), chat::CacheUsed::default(), "an answer with no usage says an empty cache: the turn before has no say in this one");

    // An agent that is not Claude Code is told of no cache, whatever its answer says.
    let told = told_at_the_end(chatty(), None, recorded);
    assert!(cache_in(&told).is_none(), "{told:?}");
}
