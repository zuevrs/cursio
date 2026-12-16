use super::*;
use crate::chat::parts::{Kind, Measure, Scope, Source};

/// The answer of Claude Code to `/context` as it writes it: the line of tokens, the table of categories with the free space and the buffer for compaction in it, and the tables of what is in some of them.
const CLAUDE: &str = "## Context Usage\n\n**Model:** claude-sonnet-4-5  \n**Tokens:** 40.2k / 200.0k (20%)\n\n### Estimated usage by category\n\n\
| Category | Tokens | Percentage |\n|----------|--------|------------|\n\
| System prompt | 2.7k | 1.3% |\n| System tools | 16.8k | 8.4% |\n| MCP tools | 5.1k | 2.5% |\n| Custom agents | 1.2k | 0.6% |\n| Memory files | 3.0k | 1.5% |\n| Skills | 0.4k | 0.2% |\n| Messages | 11.0k | 5.5% |\n\
| Free space | 126.8k | 63.4% |\n| Autocompact buffer | 33.0k | 16.5% |\n\n\
### MCP Tools\n\n| Tool | Server | Tokens |\n|------|--------|--------|\n| mcp__scratch__list | scratch | 120 |\n| mcp__scratch__get | scratch | 95 |\n\n\
### Custom Agents\n\n| Agent Type | Source | Tokens |\n|------------|--------|--------|\n| reviewer | Project | 310 |\n\n\
### Memory Files\n\n| Type | Path | Tokens |\n|------|------|--------|\n| Project | /work/app/CLAUDE.md | 2.1k |\n| User | /home/me/.claude/CLAUDE.md | 0.9k |\n\n\
### Skills\n\n| Skill | Source | Tokens |\n|-------|--------|--------|\n| pdf | User | 150 |\n";

#[test]
fn the_answer_of_claude_code_is_read_into_its_categories_with_the_room_and_the_reserve_apart_from_them() {
    let snapshot = claude::read(CLAUDE).expect("the answer is read");
    assert_eq!((snapshot.source, snapshot.scope), (Source::ClaudeContext, Scope::Window));
    assert_eq!((snapshot.window, snapshot.total, snapshot.free, snapshot.buffer), (Some(200_000), Some(40_200), Some(126_800), Some(33_000)));
    let said: Vec<(&str, &str, Option<u64>)> = snapshot.categories.iter().map(|category| (category.id.as_str(), category.name.as_str(), category.tokens)).collect();
    assert_eq!(
        said,
        [
            ("system_prompt", "System prompt", Some(2_700)),
            ("tools", "System tools", Some(16_800)),
            ("mcp", "MCP tools", Some(5_100)),
            ("subagents", "Custom agents", Some(1_200)),
            ("rules", "Memory files", Some(3_000)),
            ("skills", "Skills", Some(400)),
            ("conversation", "Messages", Some(11_000)),
        ],
        "the free space and the buffer are no categories, and each name is the one that Claude Code said"
    );
    assert!(snapshot.categories.iter().all(|category| category.measure == Measure::Estimated), "Claude Code says that these are estimates");
}

#[test]
fn the_tables_of_what_is_in_a_category_are_its_items_with_where_each_is_from() {
    let snapshot = claude::read(CLAUDE).expect("the answer is read");
    let items = |id: &str| -> Vec<(String, String, Kind, Option<u64>, Option<String>)> {
        snapshot.category(id).expect("a category").items.iter().map(|item| (item.id.clone(), item.name.clone(), item.kind, item.tokens, item.detail.clone())).collect()
    };
    assert_eq!(
        items("mcp"),
        [
            ("mcp/1".to_string(), "mcp__scratch__list".to_string(), Kind::Tool, Some(120), Some("scratch".to_string())),
            ("mcp/2".to_string(), "mcp__scratch__get".to_string(), Kind::Tool, Some(95), Some("scratch".to_string())),
        ]
    );
    assert_eq!(items("subagents"), [("subagents/1".to_string(), "reviewer".to_string(), Kind::Helper, Some(310), Some("Project".to_string()))]);
    assert_eq!(
        items("rules"),
        [
            ("rules/1".to_string(), "CLAUDE.md".to_string(), Kind::Rule, Some(2_100), Some("/work/app/CLAUDE.md".to_string())),
            ("rules/2".to_string(), "CLAUDE.md".to_string(), Kind::Rule, Some(900), Some("/home/me/.claude/CLAUDE.md".to_string())),
        ],
        "a file is its own name, and the path says whose"
    );
    assert_eq!(items("skills"), [("skills/1".to_string(), "pdf".to_string(), Kind::Skill, Some(150), Some("User".to_string()))]);
    assert!(snapshot.category("tools").is_some_and(|category| category.items.is_empty()), "a category with no table has no items made up for it");
}

#[test]
fn a_table_of_tools_that_are_not_loaded_is_no_part_of_what_is_used() {
    let answer = CLAUDE.replace("| Skills | 0.4k | 0.2% |", "| Skills | 0.4k | 0.2% |\n| System tools (deferred) | 9.9k | 4.9% |") + "\n### MCP Tools (deferred)\n\n| Tool | Server | Tokens |\n|---|---|---|\n| mcp__late__one | late | 700 |\n";
    let snapshot = claude::read(&answer).expect("the answer is read");
    assert_eq!(snapshot.categories.len(), 7, "the deferred row is no category");
    assert_eq!(snapshot.category("mcp").map(|category| category.items.len()), Some(2), "and the deferred table is no list of what is in MCP tools");
    assert!(snapshot.categories.iter().all(|category| category.id != "x-system-tools-deferred"));
}

#[test]
fn the_head_of_a_real_answer_is_read_as_far_as_it_goes_and_nothing_is_made_up_for_the_rest() {
    let head = "## Context Usage\n\n**Model:** deepseek-official  \n**Tokens:** 21.6k / 270k (8%)\n\n### Estimated usage by category\n\n| Category | Tokens | Percentage |\n|----------|--------|------------|\n| Messages | 1.3k | 0.5% |\n| Free space | 215.4k | 79.8% |\n| Autocompact buffer | 33k | 12.2% |";
    let snapshot = claude::read(head).expect("read");
    assert_eq!((snapshot.window, snapshot.total, snapshot.buffer), (Some(270_000), Some(21_600), Some(33_000)));
    assert_eq!(snapshot.categories.len(), 1);
    let shape = crate::chat::parts::figures::Shape::of(&snapshot, None);
    assert_eq!(shape.slices.last().map(|slice| (slice.id.as_str(), slice.tokens, slice.residual)), Some(("other", 20_300, true)), "what the table did not list is Other, and says it was made here");
}

#[test]
fn words_that_are_not_the_answer_are_not_read_for_counts() {
    for words in [
        "The context window holds your messages. Tokens: 21.6k / 270k. Messages | 1.3k",
        "| Category | Tokens |\n|---|---|\n| Messages | 1.3k |",
        "### Estimated usage by category\n\n| Category | Tokens |\n|---|---|\n| Messages | lots |",
        "### Estimated usage by category\n\n| Name | Count |\n|---|---|\n| Messages | 1.3k |",
        "",
    ] {
        assert!(claude::read(words).is_none(), "not an answer: {words:?}");
    }
    // A category named with no count is named, and not counted: and a table of nothing counted is no snapshot.
    let named = "### Estimated usage by category\n\n| Category | Tokens |\n|---|---|\n| Messages | n/a |\n| Skills | 400 |";
    let snapshot = claude::read(named).expect("one category has a count");
    assert_eq!(snapshot.category("conversation").map(|category| category.tokens), Some(None), "named and not counted is not zero");
}

/// The report of omp as its bridge tells it: the header, a line for each category that has tokens, the reserve and the free room.
const OMP: &str = concat!(
    "Context window: 200000 tokens (23% used)\n",
    "  System prompt    ████░░░░░░░░░░░░░░░░  4500 tokens\n",
    "  System tools     ██████████░░░░░░░░░░  9800 tokens\n",
    "  System context   ░░░░░░░░░░░░░░░░░░░░  1200 tokens\n",
    "  Instruction files ██░░░░░░░░░░░░░░░░░░  3100 tokens\n",
    "  Skills           ░░░░░░░░░░░░░░░░░░░░  900 tokens\n",
    "  Messages         ████████████████░░░░  27300 tokens\n",
    "  Auto-compact buf ░░░░░░░░░░░░░░░░░░░░  30000 tokens\n",
    "  Free             ████████████████████  123200 tokens"
);

#[test]
fn the_report_of_omp_is_read_into_its_categories_with_its_own_slice_kept_under_its_own_name() {
    let snapshot = omp::read(OMP).expect("the report is read");
    assert_eq!((snapshot.source, snapshot.scope), (Source::OmpContext, Scope::Window));
    assert_eq!((snapshot.window, snapshot.total, snapshot.free, snapshot.buffer), (Some(200_000), None, Some(123_200), Some(30_000)));
    let said: Vec<(&str, &str, Option<u64>)> = snapshot.categories.iter().map(|category| (category.id.as_str(), category.name.as_str(), category.tokens)).collect();
    assert_eq!(
        said,
        [
            ("system_prompt", "System prompt", Some(4_500)),
            ("tools", "System tools", Some(9_800)),
            ("x-system-context", "System context", Some(1_200)),
            ("rules", "Instruction files", Some(3_100)),
            ("skills", "Skills", Some(900)),
            ("conversation", "Messages", Some(27_300)),
        ]
    );
    let shape = crate::chat::parts::figures::Shape::of(&snapshot, None);
    assert_eq!((shape.total, shape.percent(), shape.conflict), (46_800, Some(23), false), "the lines make the share that the header says");
}

#[test]
fn a_report_that_is_another_text_is_not_read_and_one_that_is_near_is_kept_and_marked() {
    for words in [
        "Context usage is unavailable: no model is selected for this session.",
        "Context\nWindow: 200000\nUsed: 46800",
        "Context window: lots tokens (23% used)\n  Messages         ████  27300 tokens",
        "Context window: 200000 tokens (23% used)",
        "Context window: 200000 tokens (23% used)\n  Messages talks of 5 tokens",
        "Context window: 200000 tokens (23% used)\n  System prompt: 4500 text tokens → 3 frames ≈ 900 tokens (saves ~3600)",
        // The share that the header says is far from what the lines use.
        "Context window: 200000 tokens (80% used)\n  Messages         ████  27300 tokens\n  Free             ████  172700 tokens",
        // The lines are far from the window.
        "Context window: 200000 tokens (23% used)\n  Messages         ████  27300 tokens\n  Free             ████  1000 tokens",
    ] {
        assert!(omp::read(words).is_none(), "not the report: {words:?}");
    }
    // Near the window and not exact to the count: kept, and the shape says that the counts disagree.
    let near = OMP.replace("123200 tokens", "119000 tokens");
    let snapshot = omp::read(&near).expect("near enough to be the report");
    assert!(crate::chat::parts::figures::Shape::of(&snapshot, None).conflict, "two counts that disagree are said to");
}

#[test]
fn the_snapcompact_lines_and_an_unknown_label_are_left_out_and_the_total_is_still_the_lines_that_were_read() {
    let more = format!("{OMP}\nSnapcompact (estimated wire savings):\n  System prompt: 4500 text tokens → 3 frames ≈ 900 tokens (saves ~3600)\n  Estimated next request: ~43200 tokens on the wire");
    assert_eq!(omp::read(&more), omp::read(OMP), "what is not a line of the report adds nothing");
    let newer = OMP.replace("  Skills           ░░░░░░░░░░░░░░░░░░░░  900 tokens", "  Plugin cache     ░░░░░░░░░░░░░░░░░░░░  900 tokens");
    let snapshot = omp::read(&newer).expect("read");
    assert!(snapshot.categories.iter().all(|category| category.id != "skills" && !category.name.contains("Plugin")), "a label that is not known is not made a category");
}

#[test]
fn counts_are_read_as_an_agent_writes_them() {
    for (words, count) in [("270k", Some(270_000)), ("1M", Some(1_000_000)), ("1,000k", Some(1_000_000)), ("200000", Some(200_000)), ("850", Some(850)), ("0.4k", Some(400)), (" 3.1k ", Some(3_100))] {
        assert_eq!(amount_of(words), count, "{words}");
    }
    for words in ["", "k", "-5", "NaN", "inf", "lots", "999999M", "1.2.3k"] {
        assert_eq!(amount_of(words), None, "{words}");
    }
}

#[test]
fn the_names_of_the_two_agents_fall_under_the_ids_that_every_agent_has_and_the_rest_keep_their_own() {
    for (name, id) in [
        ("System prompt", "system_prompt"),
        ("System tools", "tools"),
        ("MCP tools", "mcp"),
        ("Custom agents", "subagents"),
        ("Memory files", "rules"),
        ("Instruction files", "rules"),
        ("Skills", "skills"),
        ("Messages", "conversation"),
        ("System context", "x-system-context"),
        ("Plugins", "x-plugins"),
    ] {
        assert_eq!(id_of(name), id, "{name}");
        assert_eq!(id_of(&name.to_uppercase()), id, "a name is no matter of case: {name}");
    }
}
