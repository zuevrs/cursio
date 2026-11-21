use super::*;

fn build_10k_log() -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Started);
    for turn in 1..=2000 {
        log.items.push(Item::User {
            text: format!("Turn {turn}: inspect performance of module {turn} (needle_match_token_{turn})"),
            queued: false,
            files: Vec::new(),
        });
        log.items.push(Item::Thought(format!("Checking call graph and allocations in module {turn} before patching.")));
        log.items.push(Item::Tool(chat::Tool {
            id: format!("t-{turn}-cmd"),
            title: format!("cargo test --lib mod_{turn}"),
            kind: "execute".into(),
            state: chat::ToolState::Done,
            details: vec![Detail::Output(format!("running 4 tests\ntest mod_{turn}::smoke ... ok\n"))],
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        }));
        log.items.push(Item::Tool(chat::Tool {
            id: format!("t-{turn}-edit"),
            title: format!("Edit src/mod_{turn}.rs"),
            kind: "edit".into(),
            state: chat::ToolState::Done,
            details: vec![Detail::Added("pub fn render_row() {}".into())],
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        }));
        let body = if turn % 2 == 1 {
            "### Analysis of `src/chat_ui.rs`\n\nHere is what the layout pass does on each frame:\n\n- Checks `log.told != self.told`\n- Slices the visible tail\n\n```rust\nfn ensure_said() {}\n```\n"
        } else {
            "### Verification & Benchmarks\n\n| Metric | Target | Measured |\n| :--- | :--- | :--- |\n| Scroll p95 | < 8 ms | 1.8 ms |\n\nInline code like `ListState::splice` and **bold text**. Needle token for search: `needle_match_token`."
        };
        log.items.push(Item::Said(body.into()));
    }
    assert_eq!(log.items.len(), 10_000);
    log
}

#[test]
fn command_f_at_10k_items_only_builds_rows_reached_and_does_not_parse_unsplit_said_blocks() {
    let log = build_10k_log();
    let initial_from = chat_msgs::first_from(&log.items);
    assert!(initial_from >= 9_700, "initial tail starts near the end: {initial_from}");

    let cache = RefCell::new(HashMap::new());
    let tree = chat_tools::Tree::of(&log.items);
    let slots = slots_with_tree(&log.items, &[], &tree);
    let tail_sigs = signatures_from_with_tree(&log, &slots, initial_from, &tree);
    let tail_rows = build_rows_range(&log, &slots, &tail_sigs, initial_from, initial_from..log.items.len(), None, &cache);
    assert_eq!(tail_rows.len(), log.items.len() - initial_from);
    assert_eq!(
        cache.borrow().len(),
        0,
        "building rows for unsplit Said items must not populate said_blocks before a row is drawn"
    );

    // Searching for a match at turn 1201 (item 6000) widens only to 6000 - STEP (5700), not to 0.
    let mut find = find::Find::default();
    find.open(&log.items);
    find.ask(&log.items, "needle_match_token_1201");
    assert_eq!(find.item(), Some(6_000));
    let widen_from = 6_000usize.saturating_sub(chat_msgs::STEP);
    assert_eq!(widen_from, 5_700);
    let added_sigs = signatures_from_with_tree(&log, &slots, widen_from, &tree);
    let added_rows = build_rows_range(&log, &slots, &added_sigs, widen_from, widen_from..initial_from, None, &cache);
    assert_eq!(added_rows.len(), initial_from - widen_from);
    assert_eq!(
        cache.borrow().len(),
        0,
        "widening to a match must not parse offscreen unsplit Said items into said_blocks"
    );
}

