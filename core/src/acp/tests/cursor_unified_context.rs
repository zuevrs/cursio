//! How full the context is, for the unified `cursor-agent` (2.0.9). The program says no `usage_update` at all (recorded on 2026-12-04, a whole turn with a helper in it): what it does say is `_meta.totalTokens`
//! in the answer that ends each turn, and, in the answer to `session/new`, the window of each model it lists (`_meta.totalContextTokens`). The card reads the two together (`context_reading`), and the Thread
//! tells the ring what they make: `used` of `size`, and no cost. The numbers are those of the recorded run (20,912 tokens, the model `grok-4.7`, a window of 256,000); the catalogue is trimmed to four of
//! its 56 models. That `totalTokens` is the context in use is a reading that was made from that one turn, not a figure that the program's own screen was held against.

use super::dialect_helpers::{say, thread_of};
use super::*;
use crate::vendors::{VendorAcpQuirks, VendorId};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What `session/new` says of the models, the window of each, and the one that is chosen.
fn session(current: &str) -> Value {
    let listed = [("default", "Auto", 256_000), ("grok-4.7", "Grok 4.7", 256_000), ("composer-2.5", "Composer 2.5", 200_000), ("gemini-3.8-flash", "Gemini 3.8 Flash", 1_000_000)];
    let available: Vec<Value> = listed.iter().map(|(id, name, window)| json!({"modelId": id, "name": name, "_meta": {"totalContextTokens": window}})).collect();
    let options: Vec<Value> = listed.iter().map(|(id, name, _)| json!({"value": id, "name": name})).collect();
    json!({
        "models": {"currentModelId": current, "availableModels": available},
        "configOptions": [{"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": current, "options": options}],
    })
}

/// The answer that ended the recorded turn: the one number of how full the context is, the model that ran it, and the sums of the turn's four calls beside them.
fn answer(total: u64, model: &str) -> Value {
    json!({"stopReason": "end_turn", "_meta": {
        "totalTokens": total, "modelId": model, "inputTokens": 60739, "outputTokens": 290, "cachedReadTokens": 42368, "reasoningTokens": 167,
        "usage": {"inputTokens": 73948, "outputTokens": 342, "totalTokens": 74290, "cachedReadTokens": 45568, "cacheCreationTokens": 0, "reasoningTokens": 218, "modelCalls": 4, "numTurns": 3},
    }})
}

/// A Thread of `vendor`'s agent in `root`, up with what `session` says, and a window that is told what it says.
fn up_with(vendor: VendorId, root: &Path, session: Value) -> (Talk, chat::ChatLog) {
    let mut talk = Talk::new(Options { cwd: root.to_path_buf(), ..thread_of(vendor) });
    talk.up_saying(session);
    let mut window = chat::ChatLog::default();
    feed(&mut talk, &mut window);
    (talk, window)
}

fn up(current: &str) -> (Talk, chat::ChatLog) {
    up_with(VendorId::Cursor, Path::new("/work/context-ring"), session(current))
}

/// What the window is told since it was told last, which it takes in, and the events themselves.
fn feed(talk: &mut Talk, window: &mut chat::ChatLog) -> Vec<chat::Event> {
    let told = talk.heard();
    for event in told.clone() {
        window.apply(event);
    }
    told
}

/// One turn, from the person's words to the agent's answer, as the window is told it.
fn turn(talk: &mut Talk, window: &mut chat::ChatLog, answer: Value) -> Vec<chat::Event> {
    say(talk, "go on");
    let id = last_prompt(talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "result": answer}));
    feed(talk, window)
}

/// The last `used` and `size` that the window was told in `told`.
fn told_usage(told: &[chat::Event]) -> Option<(u64, u64)> {
    told.iter().rev().find_map(|event| if let chat::Event::Usage { used, size, .. } = event { Some((*used, *size)) } else { None })
}

/// What the ring has now: the tokens, the window and the whole percent.
fn ring(window: &chat::ChatLog) -> Option<(u64, u64, Option<u64>)> {
    window.usage.as_ref().map(|usage| (usage.used, usage.size, usage.percent()))
}

/// What the ring says in percent, where it says any.
fn percent(window: &chat::ChatLog) -> Option<u64> {
    window.usage.as_ref().and_then(|usage| usage.percent())
}

#[test]
fn the_answer_that_ends_a_turn_gives_the_ring_its_tokens_of_the_window_of_the_model_that_ran_it() {
    let (mut talk, mut window) = up("grok-4.7");
    assert_eq!(ring(&window), None, "nothing is said before a turn ends");
    let told = turn(&mut talk, &mut window, answer(20_912, "grok-4.7"));
    assert_eq!(told_usage(&told), Some((20_912, 256_000)), "{told:?}");
    assert_eq!(ring(&window), Some((20_912, 256_000, Some(8))), "8% of the window");
    assert_eq!(window.usage.as_ref().and_then(|usage| usage.cost.clone()), None, "no cost is said");
}

#[test]
fn a_second_turn_with_other_numbers_moves_the_ring_and_a_turn_of_another_model_is_read_in_its_own_window() {
    let (mut talk, mut window) = up("grok-4.7");
    turn(&mut talk, &mut window, answer(20_912, "grok-4.7"));
    let told = turn(&mut talk, &mut window, answer(40_960, "grok-4.7"));
    assert_eq!(told_usage(&told), Some((40_960, 256_000)));
    assert_eq!(ring(&window), Some((40_960, 256_000, Some(16))));
    // The model that ran the turn is the answer's, and its window is 200,000. MENDED to the new fact (`readout::hold`): a window other than the one held waits for a second report in a row that says
    // the same, while the count moves at once, so the turn after is the one that puts the ring over the window of that model.
    turn(&mut talk, &mut window, answer(150_000, "composer-2.5"));
    // MENDED to the new fact (`figures::share`): a share is cut down and never rounded up, so 150,000 of 256,000 (58.6) is 58 and a window with room never reads as full.
    assert_eq!(ring(&window), Some((150_000, 256_000, Some(58))), "the count moves and the other window waits");
    let told = turn(&mut talk, &mut window, answer(150_000, "composer-2.5"));
    assert_eq!(told_usage(&told), Some((150_000, 200_000)), "{told:?}");
    assert_eq!(ring(&window), Some((150_000, 200_000, Some(75))));
    // The same reading again is no news.
    let told = turn(&mut talk, &mut window, answer(150_000, "composer-2.5"));
    assert_eq!(told_usage(&told), None, "{told:?}");
}

#[test]
fn an_answer_that_says_no_tokens_or_none_that_fit_a_window_leaves_the_ring_as_it_was() {
    let (mut talk, mut window) = up("grok-4.7");
    turn(&mut talk, &mut window, answer(20_912, "grok-4.7"));
    let was = ring(&window);
    assert_eq!(was, Some((20_912, 256_000, Some(8))));
    for (what, said) in [
        ("no `_meta` at all", json!({"stopReason": "end_turn"})),
        ("no `totalTokens`", json!({"stopReason": "end_turn", "_meta": {"modelId": "grok-4.7", "inputTokens": 100}})),
        ("a count that is no number", json!({"stopReason": "end_turn", "_meta": {"totalTokens": "many", "modelId": "grok-4.7"}})),
        ("a negative count", json!({"stopReason": "end_turn", "_meta": {"totalTokens": -5, "modelId": "grok-4.7"}})),
        ("a count of nothing", answer(0, "grok-4.7")),
        ("more than the window holds", answer(256_001, "grok-4.7")),
        ("a model that the program did not list", answer(1_000, "a-model-nobody-listed")),
    ] {
        let told = turn(&mut talk, &mut window, said);
        assert_eq!(told_usage(&told), None, "{what}: {told:?}");
        assert_eq!(ring(&window), was, "{what}");
    }
    // As much as the window holds is the most that is read.
    turn(&mut talk, &mut window, answer(256_000, "grok-4.7"));
    assert_eq!(ring(&window), Some((256_000, 256_000, Some(100))));
    // A turn that failed has no answer to read.
    say(&mut talk, "and again");
    let id = last_prompt(&talk);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "the model failed"}}));
    feed(&mut talk, &mut window);
    assert_eq!(ring(&window), Some((256_000, 256_000, Some(100))), "a failed turn");
}

#[test]
fn the_answer_that_ends_a_compaction_says_a_count_of_nothing_and_the_ring_keeps_its_last_true_reading() {
    // The real run of the unified program: the ring read 28292, `/compact` was sent as a prompt, and the answer that ended it said `totalTokens` 0 (the program knows no size for that turn).
    let (mut talk, mut window) = up("grok-4.7");
    turn(&mut talk, &mut window, answer(28_292, "grok-4.7"));
    assert_eq!(ring(&window), Some((28_292, 256_000, Some(11))));
    let told = turn(&mut talk, &mut window, answer(0, "grok-4.7"));
    assert_eq!(told_usage(&told), None, "a count of nothing is not told: {told:?}");
    assert_eq!(ring(&window), Some((28_292, 256_000, Some(11))), "the ring reads what it read last");
    // The first turn after that which says a count under the one held is told, and the ring waits for a second report in a row that says it too (MENDED to the new fact, `readout::hold`: a fall is
    // held unless the Thread knows that the context was cut, as a person's `/compact` tells it). Then the same count is told once.
    let told = turn(&mut talk, &mut window, answer(12_800, "grok-4.7"));
    assert_eq!(told_usage(&told), Some((12_800, 256_000)), "{told:?}");
    assert_eq!(ring(&window), Some((28_292, 256_000, Some(11))), "a fall waits for a second report");
    let told = turn(&mut talk, &mut window, answer(12_800, "grok-4.7"));
    assert_eq!(told_usage(&told), Some((12_800, 256_000)), "{told:?}");
    assert_eq!(ring(&window), Some((12_800, 256_000, Some(5))));
    let told = turn(&mut talk, &mut window, answer(12_800, "grok-4.7"));
    assert_eq!(told_usage(&told), None, "{told:?}");
}

#[test]
fn an_answer_that_names_no_model_is_read_in_the_window_of_the_model_that_the_thread_chose() {
    let (mut talk, mut window) = up("composer-2.5");
    turn(&mut talk, &mut window, json!({"stopReason": "end_turn", "_meta": {"totalTokens": 50_000}}));
    assert_eq!(ring(&window), Some((50_000, 200_000, Some(25))), "the chosen model is composer-2.5, with a window of 200,000");
}

#[test]
fn a_session_that_lists_no_window_has_no_percent_to_say() {
    // The models say none, or none that is a number above nothing.
    let none = json!({
        "models": {"currentModelId": "grok-4.7", "availableModels": [
            {"modelId": "grok-4.7", "name": "Grok 4.7"},
            {"modelId": "default", "name": "Auto", "_meta": {"totalContextTokens": 0}},
            {"modelId": "composer-2.5", "name": "Composer 2.5", "_meta": {"totalContextTokens": "big"}},
        ]},
    });
    let (mut talk, mut window) = up_with(VendorId::Cursor, Path::new("/work/context-ring"), none.clone());
    for model in ["grok-4.7", "default", "composer-2.5"] {
        turn(&mut talk, &mut window, answer(1_000, model));
        assert_eq!(percent(&window), None, "{model}: no window was listed for it");
    }
    let card = &crate::vendors::cursor::QUIRKS;
    assert_eq!(card.model_windows(&none), Vec::<(String, u64)>::new());
    assert_eq!(card.model_windows(&json!({"models": {"availableModels": []}})), Vec::<(String, u64)>::new());
    assert_eq!(card.model_windows(&json!({})), Vec::<(String, u64)>::new());
    assert_eq!(card.model_windows(&json!({"models": {"availableModels": "none"}})), Vec::<(String, u64)>::new());
    assert_eq!(
        card.model_windows(&session("grok-4.7")),
        [("default".to_string(), 256_000), ("grok-4.7".to_string(), 256_000), ("composer-2.5".to_string(), 200_000), ("gemini-3.8-flash".to_string(), 1_000_000)]
    );
}

#[test]
fn what_the_context_holds_is_no_count_of_what_was_spent_and_adds_nothing_to_it() {
    let _store = crate::thread_usage::use_test_dir("cursor-context");
    let root = PathBuf::from("/work/context-ring");
    let spent = || -> u64 {
        crate::thread_usage::used_for(std::slice::from_ref(&root), &HashSet::new(), crate::sessions::wall_now()).iter().map(|row| row.usage.total()).sum()
    };
    let (mut talk, mut window) = up_with(VendorId::Cursor, &root, session("grok-4.7"));
    // A count that a program says in a `usage_update` of its own is kept as spent: the store is there and works.
    talk.update(json!({"sessionUpdate": "usage_update", "used": 5_000, "size": 256_000}));
    feed(&mut talk, &mut window);
    let kept = spent();
    assert_eq!(kept, 5_000, "the store holds what a `usage_update` said");
    // The reading moves the ring, and the store does not move.
    let plain = |total: u64| json!({"stopReason": "end_turn", "_meta": {"totalTokens": total, "modelId": "grok-4.7"}});
    turn(&mut talk, &mut window, plain(20_912));
    assert_eq!(ring(&window), Some((20_912, 256_000, Some(8))));
    turn(&mut talk, &mut window, plain(41_000));
    assert_eq!(ring(&window), Some((41_000, 256_000, Some(16))));
    assert_eq!(spent(), kept, "a rise of the context is no spending");
}

#[test]
fn no_other_card_reads_a_ring_from_an_answer_or_a_window_from_a_session() {
    let windows = [("grok-4.7".to_string(), 256_000)];
    let said = answer(20_912, "grok-4.7");
    for vendor in VendorId::ALL.into_iter().filter(|vendor| *vendor != VendorId::Cursor) {
        let card = vendor.spec();
        assert_eq!(card.acp_quirks.model_windows(&session("grok-4.7")), Vec::<(String, u64)>::new(), "{}", card.key);
        assert_eq!(card.acp_quirks.context_reading(&said, &windows, Some("grok-4.7")), None, "{}", card.key);
    }
    // The card that reads one reads nothing where a number or the window is not there.
    let card = &crate::vendors::cursor::QUIRKS;
    assert_eq!(card.context_reading(&said, &[], Some("grok-4.7")), None, "no window is known");
    assert_eq!(card.context_reading(&json!({"_meta": {"modelId": "grok-4.7"}}), &windows, None), None, "no tokens");
    assert_eq!(card.context_reading(&json!({"_meta": {"totalTokens": 0, "modelId": "grok-4.7"}}), &windows, None), None, "a count of nothing");
    assert_eq!(card.context_reading(&json!({"_meta": {"totalTokens": 5}}), &windows, None), None, "no model to place them against");
    assert_eq!(card.context_reading(&json!({"_meta": {"totalTokens": 5, "modelId": "  "}}), &windows, Some(" ")), None, "a model that is a blank");
    assert_eq!(
        card.context_reading(&json!({"_meta": {"totalTokens": 5, "modelId": " grok-4.7 "}}), &windows, None),
        Some(json!({"sessionUpdate": "usage_update", "used": 5, "size": 256_000})),
        "the model's id is taken as the program said it, trimmed"
    );
}

#[test]
fn a_claude_code_thread_whose_answer_carries_the_same_words_shows_no_window_from_them() {
    let (mut talk, mut window) = up_with(VendorId::Claude, Path::new("/work/context-ring"), session("grok-4.7"));
    turn(&mut talk, &mut window, answer(20_912, "grok-4.7"));
    assert_eq!(window.usage.as_ref().map(|usage| usage.size).filter(|size| *size == 256_000), None, "the ring has no window that a catalogue of Cursor's models gave");
    assert_eq!(percent(&window), None);
}
