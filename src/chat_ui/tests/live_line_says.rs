//! What the line says where it said `Thinking` with no title, the raw name of a tool, or `Working` (`build328`, his A949a: Cursor's line says what the agent does next, and not a bare
//! `Working`): the title of a thought beside `Thinking`, the kind of a helper that works, and the calls of each agent that had no verb of their own. All of it is data over the items
//! of a Thread, with no window. The window's drawing of the line is `window_tests::live_line`; what the rows of the Thread say of the same calls is `chat_tools` and is not touched.

use super::waits_for_person::thread_of;
use crate::chat::{Event, Item, Tool, ToolState};
use crate::chat_ui::live_line::{Facts, doing_of, words};

fn user() -> Item {
    Item::User { text: "go".into(), queued: false, files: Vec::new() }
}

/// A call that goes on, as an engine tells it: its kind, its title (the name of the tool where the agent says nothing more) and the kind of helper where it is one.
fn call(kind: &str, title: &str, agent: Option<&str>) -> Item {
    Item::Tool(Tool {
        id: "c1".into(),
        title: title.into(),
        kind: kind.into(),
        state: ToolState::Running,
        details: Vec::new(),
        whole: Vec::new(),
        parent: None,
        agent: agent.map(str::to_string),
        args: None,
        purpose: None,
    })
}

/// What the line says while `last` goes on in a turn that the person began.
fn says(last: Item) -> Option<String> {
    doing_of(&[user(), last]).map(|doing| doing.trim().to_string())
}

/// What the line says of a call of `kind` and `title`.
fn call_says(kind: &str, title: &str) -> String {
    says(call(kind, title, None)).unwrap_or_default()
}

fn thought(text: &str) -> Option<String> {
    doing_of(&[user(), Item::Thought(text.into())])
}

// ---- 1. the title of a thought ----------------------------------------------------------------------------------------------------

#[test]
fn a_thought_that_has_a_title_is_said_with_it_after_thinking() {
    // The title is the object after the verb, as `Reading src/main.rs` is, and it is the very words of the thought's own row while it grows (`rows::thought_words`).
    let titled = thought("**Mapping the loader**\n\nI should read the parser first.");
    assert_eq!(titled.as_deref(), Some("Thinking \u{b7} Mapping the loader"));
    assert_eq!(titled.as_deref(), Some(crate::chat_ui::rows::thought_words(true, None, Some("Mapping the loader")).as_str()), "the row and the line say it one way");
    let line = words(true, titled.as_deref(), 3).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Thinking", "\u{b7} Mapping the loader"));
    // The latest title is the one that stands while the thought grows, and a heading is a title too.
    assert_eq!(thought("**Mapping the loader**\n\nbody\n\n**Reading the parser**\n\nmore").as_deref(), Some("Thinking \u{b7} Reading the parser"));
    assert_eq!(thought("# Checking the cache\n\nbody\n").as_deref(), Some("Thinking \u{b7} Checking the cache"));
    // A title that is not closed yet is no title, and a thought that names nothing is `Thinking` alone, as it was.
    for plain in ["**Mapping the lo", "hm", "", "**  **", "a ** b"] {
        assert_eq!(thought(plain).as_deref(), Some("Thinking"), "{plain:?}");
    }
}

#[test]
fn a_long_title_is_cut_where_the_row_cuts_it_and_never_runs_the_line_over() {
    let said = thought(&format!("**{}**", "w".repeat(400))).unwrap();
    assert_eq!(said, format!("Thinking \u{b7} {}\u{2026}", "w".repeat(48)));
    let line = words(true, Some(&said), 3).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.chars().count()), ("Thinking", 2 + 48 + 1));
}

#[test]
fn a_thought_that_waits_for_the_person_keeps_thinking_alone_for_the_notice_of_the_wait_says_it_in_full() {
    // Codex titles the thought with the wait itself (`Waiting for your response`), which the notice of the wait says after twenty seconds with what to do: the title is not
    // said beside `Thinking` too, so that a narrow pane keeps its room for the notice.
    let waiting = |who: &str, text: &str| crate::chat_ui::live_line::facts(&thread_of(who, vec![Event::Thought { text: text.into() }]), false, None).expect("an agent at work has facts");
    let told = waiting("Codex", "**Waiting for your response**");
    assert!(told.waits, "{told:?}");
    assert_eq!(told.doing.as_deref(), Some("Thinking"));
    // A thought of the same agent that does not wait, and the same title in a thought of an agent that is not said to wait on it, are titles.
    assert_eq!(waiting("Codex", "**Checking the folder**").doing.as_deref(), Some("Thinking \u{b7} Checking the folder"));
    let other = waiting("Claude", "**Waiting for your response**");
    assert!(!other.waits);
    assert_eq!(other.doing.as_deref(), Some("Thinking \u{b7} Waiting for your response"));
}

// ---- 3. `Wrapping up` ------------------------------------------------------------------------------------------------------------

#[test]
fn nothing_says_wrapping_up_because_no_engine_says_that_the_agent_is_done_before_its_turn_ends() {
    // An engine tells that a turn is over once: the stop reason of the prompt (`turn_ended` of the ACP engine), `agent_end` of omp's RPC and `turn/completed` of Codex's bridge, and each of
    // them is the `Done` that takes the line away in the very frame in which it comes. There is no moment in which the agent has said that it is done and the Thread still waits for
    // its words, so the last row being the result of a call (what a guess would take for the end) is `Planning next moves`, and no word is made up for the rest.
    let finished = [user(), match call("execute", "cargo test", None) {
        Item::Tool(tool) => Item::Tool(Tool { state: ToolState::Done, ..tool }),
        other => other,
    }];
    assert_eq!(doing_of(&finished).as_deref(), Some("Planning next moves"));
    for state in [ToolState::Done, ToolState::Failed, ToolState::Stopped] {
        let items = [user(), match call("edit", "Edit src/main.rs", None) {
            Item::Tool(tool) => Item::Tool(Tool { state, ..tool }),
            other => other,
        }];
        let said = doing_of(&items);
        assert_ne!(said.as_deref(), Some("Wrapping up"), "{state:?}");
    }
}

// ---- 4. a helper that works --------------------------------------------------------------------------------------------------------

#[test]
fn a_helper_whose_call_says_nothing_is_named_by_its_kind() {
    // The name of the tool that starts a helper is no name: `Task` (Claude Code, OpenCode, Cursor Agent), `tool call` (pi's adapter), an empty title.
    for title in ["Task", "task", "Agent", "tool call", ""] {
        assert_eq!(says(call("subagent", title, Some("Explore"))).as_deref(), Some("Helper: Explore"), "{title:?}");
    }
    assert_eq!(says(call("subagent", "Task", None)).as_deref(), Some("Helper"), "a call that does not tell the kind of helper says that it is one");
    assert_eq!(says(call("subagent", "Task", Some("  "))).as_deref(), Some("Helper"));
    let line = words(true, says(call("subagent", "Task", Some("Explore"))).as_deref(), 3).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Helper:", "Explore"));
    // A call that says what the helper was sent to do keeps those words, and so does the one of omp that names the batch.
    assert_eq!(says(call("subagent", "Explore the parser", Some("Explore"))).as_deref(), Some("Explore the parser"));
    assert_eq!(says(call("subagent", "Task (explore): 2 tasks", Some("explore"))).as_deref(), Some("Task (explore): 2 tasks"));
    // Codex's adapter titles the start of a helper with its name, which says what it is and not what it was sent to do: the line names it.
    assert_eq!(says(call("subagent", "Start subagent Ada", Some("Ada"))).as_deref(), Some("Helper: Ada"));
    assert_eq!(says(call("subagent", "Start subagent Ada", None)).as_deref(), Some("Helper: Ada"), "the name is in the title where the call tells no kind");
}

#[test]
fn a_helper_pane_that_works_is_named_where_the_line_knows_nothing_better() {
    let nothing = || Facts { doing: None, secs: 3, ..Facts::default() };
    let names = |names: &[&str]| -> Vec<String> { names.iter().map(|name| name.to_string()).collect() };
    // One helper, as its pane and its tab call it; several are listed.
    assert_eq!(nothing().helped_by(|| names(&["reviewer"])).said().as_deref(), Some("Helper: reviewer"));
    assert_eq!(nothing().helped_by(|| names(&["reviewer", "fixer"])).said().as_deref(), Some("Helpers: reviewer, fixer"));
    let line = words(true, nothing().helped_by(|| names(&["reviewer"])).said().as_deref(), 3).unwrap();
    assert_eq!((line.verb.as_str(), line.rest.as_str()), ("Helper:", "reviewer"));
    // A name that is no words is left out, and a long one is cut where the names of the helpers of a call are (a whole cluster).
    assert_eq!(nothing().helped_by(|| names(&["", "  ", "fixer"])).said().as_deref(), Some("Helper: fixer"));
    assert_eq!(nothing().helped_by(|| names(&["", " "])).said(), None, "no name says nothing: the line says Working");
    assert_eq!(nothing().helped_by(Vec::new).said(), None, "no helper at work, nothing is named");
    let long = "n".repeat(100);
    assert_eq!(nothing().helped_by(|| names(&[long.as_str()])).said(), Some(format!("Helper: {}", "n".repeat(40))));
    // A turn that has only got a result and has not planned anything yet is waiting on its helper, and says which; it is `Planning next moves` where no helper works.
    let planning = Facts { doing: Some("Planning next moves".into()), ..nothing() };
    assert_eq!(planning.clone().helped_by(|| names(&["reviewer"])).said().as_deref(), Some("Helper: reviewer"));
    assert_eq!(planning.helped_by(Vec::new).said().as_deref(), Some("Planning next moves"), "no helper at work: the words stay");
    // What the agent does has words of its own, and they stay; the roster is not even asked for. (`Writing src/a.rs` is a call that writes a file; the word `Writing` alone was the
    // agent's own text until b2493.)
    for own in ["Reading src/main.rs", "Writing src/a.rs", "Thinking \u{b7} Mapping the loader"] {
        let busy = Facts { doing: Some(own.into()), ..nothing() };
        assert_eq!(busy.helped_by(|| panic!("asked for the panes of a line that has its words")).said().as_deref(), Some(own));
    }
    // MENDED to the new fact (b2493, his A987a): the agent's own text says the work by streaming, the line is silent under it (`Facts::writes`) and no helper is named over the text;
    // the roster is not asked for either.
    let writing = Facts { writes: true, ..nothing() };
    assert_eq!(writing.helped_by(|| panic!("asked for the panes of a line that is silent under the text")).said(), None);
    // A Stop says the stop, and the line of a start has no helper to name.
    let stopping = Facts { stopped: crate::chat_ui::live_line::Stopped::Told, ..nothing() };
    assert_eq!(stopping.helped_by(|| names(&["reviewer"])).said().as_deref(), Some("Stopping the agent"));
    let start = Facts { start: true, ..nothing() };
    assert_eq!(start.helped_by(|| names(&["reviewer"])).said(), None);
}

// ---- 5. calls that had no words, by the agent that sends them ------------------------------------------------------------------------
//
// What each agent sends, and how sure that is: `[wire]` is seen in a recorded wire (`src/vendors/traces`, the pins of `acp::tests`), `[code]` is a name that our own code
// already keys on (`activity::Verb::of_tool`, `acp::dialect`, `acp::child`, `vendors::cursor`), `[docs]` is the agent's own list of tools and has not been seen on our wire.
// A name that never reaches the Thread as a call is not in the table of a verb (Cursor Agent's `cursor/ask_question`, `cursor/create_plan` and `cursor/update_todos` are
// requests that become a card, a plan and the to-dos, `vendors::cursor`; a to-do update that is titled `Update todos` is kept out of the Thread's items, `ChatLog::hushes`).

#[test]
fn claude_code_calls_have_the_verb_of_the_step() {
    // `ExitPlanMode` is told as the call that asks to approve the plan [code], `AskUserQuestion`, `EnterPlanMode`, `TaskCreate` and `TaskUpdate` by their names [code, docs],
    // `Task` as a helper whose title is its description, which says what it was sent to do and is kept.
    assert_eq!(call_says("switch_mode", "Approve Plan"), "Switching mode");
    assert_eq!(call_says("other", "AskUserQuestion"), "Asking questions");
    assert_eq!(call_says("other", "EnterPlanMode"), "Planning");
    assert_eq!(call_says("other", "ExitPlanMode"), "Switching mode");
    assert_eq!(call_says("other", "TodoWrite"), "Updating todos");
    assert_eq!(call_says("other", "TaskCreate"), "Updating todos");
    assert_eq!(call_says("other", "TaskUpdate"), "Updating todos");
    assert_eq!(call_says("other", "SendMessage"), "Messaging agent");
    assert_eq!(says(call("subagent", "Task", Some("Explore"))).as_deref(), Some("Helper: Explore"));
    assert_eq!(says(call("subagent", "Map the loaders", Some("Explore"))).as_deref(), Some("Map the loaders"));
    // A tool of a server says what the row says, `Running`, the tool and `in` the server (`chat_tools::server_call_verb`), and not the whole raw name as a verb [wire]; Cursio's own question tool is a question.
    assert_eq!(call_says("other", "mcp__github__search_issues"), "Running search_issues in github");
    assert_eq!(call_says("other", &format!("mcp__{}__{}", crate::mcp_setup::NAME, crate::mcp::ask::NAME)), "Asking questions");
    // A fetch that says which page keeps it [wire]; one that says only what tool it is is the fetch of a page.
    assert_eq!(call_says("fetch", "Fetch https://docs.rs/serde/latest/serde/#derive"), "Fetching https://docs.rs/serde/latest/serde/#derive");
    assert_eq!(call_says("fetch", "WebFetch"), "Fetching page");
    // What had a verb already is as it was.
    assert_eq!(call_says("read", "Read src/main.rs"), "Reading src/main.rs");
}

#[test]
fn codex_calls_have_the_verb_of_the_step() {
    // The tools that the adapter titles by their names, `update_plan` and `request_user_input` [code] and the two calls of a child that are no stage of it, `sendInput` and
    // `wait` [docs: `CollabAgentTool`].
    assert_eq!(call_says("other", "update_plan"), "Updating todos");
    assert_eq!(call_says("other", "request_user_input"), "Asking questions");
    assert_eq!(call_says("other", "sendInput"), "Messaging agent");
    assert_eq!(call_says("other", "wait"), "Waiting");
    assert_eq!(call_says("other", "Update todos"), "Updating todos", "the title that the real wire gives it [wire], which the log keeps out of the Thread before it gets here");
    assert_eq!(call_says("other", "Tool: github/search_issues"), "Running search_issues in github");
    // The adapter tells a helper's life as calls of the helper's kind [code]: a message to it is a message, the start of one is the helper and the end of one keeps its words.
    assert_eq!(call_says("subagent", "Interact with subagent Ada"), "Messaging agent Ada");
    assert_eq!(call_says("subagent", "Start subagent Ada"), "Helper: Ada");
    assert_eq!(call_says("subagent", "Complete subagent Ada"), "Complete subagent Ada");
    assert_eq!(call_says("subagent", "Interrupt subagent Ada"), "Interrupt subagent Ada");
    // A patch is an edit and says so already.
    assert_eq!(call_says("edit", "Edit src/main.rs"), "Editing src/main.rs");
}

#[test]
fn opencode_calls_have_the_verb_of_the_step() {
    // `todowrite` [code] and `Update todos` [wire]; `question`, `plan_enter`, `plan_exit` and `task` are in the agent's own list of tools [docs]; `webfetch` is a kind of fetch
    // that the row's verbs know by that name [code].
    assert_eq!(call_says("other", "todowrite"), "Updating todos");
    assert_eq!(call_says("other", "question"), "Asking questions");
    assert_eq!(call_says("other", "plan_enter"), "Planning");
    assert_eq!(call_says("other", "plan_exit"), "Switching mode");
    assert_eq!(says(call("subagent", "task", Some("explore"))).as_deref(), Some("Helper: explore"));
    assert_eq!(call_says("fetch", "webfetch"), "Fetching page");
    assert_eq!(call_says("fetch", "webfetch https://example.com/a"), "Fetching https://example.com/a");
}

#[test]
fn cursor_agent_calls_have_the_verb_of_the_step() {
    // What Cursor Agent asks, plans, lists as to-dos or hands to a helper comes as `cursor/*` requests, which are a card, a plan, the to-dos and a helper's row and no call of
    // the Thread's items [code]: only its `Update todos` [wire] and its plan switch could be one, and the helper that the wire titles `Task: ...` says what it was sent to do.
    assert_eq!(call_says("other", "Update todos"), "Updating todos");
    assert_eq!(call_says("switch_mode", "Switch mode"), "Switching mode");
    assert_eq!(says(call("subagent", "Task: Count files in current folder", Some("Task"))).as_deref(), Some("Task: Count files in current folder"));
}

#[test]
fn omp_calls_have_the_verb_of_the_step() {
    // `ask` is the name the agent's own events give its question tool [code in its source], `todo_write` the one our dialect reads [code], `await` is in its list of tools [docs].
    assert_eq!(call_says("other", "ask"), "Asking questions");
    assert_eq!(call_says("other", "todo_write"), "Updating todos");
    assert_eq!(call_says("other", "await"), "Waiting");
    // A batch of tasks names the kind and how many, which is more than the kind alone [wire]; a call of `task` that says none is the helper.
    assert_eq!(says(call("subagent", "Task (explore): 2 tasks", Some("explore"))).as_deref(), Some("Task (explore): 2 tasks"));
    assert_eq!(says(call("subagent", "Task (explore)", Some("explore"))).as_deref(), Some("Helper: explore"));
    assert_eq!(says(call("subagent", "Inspect tsp.rs types", Some("explore"))).as_deref(), Some("Inspect tsp.rs types"));
}

#[test]
fn pi_calls_have_the_verb_of_the_step() {
    // pi's adapter titles the call of a helper `tool call` and tells the kind of the helper under it [wire]; its to-dos are `Update todos` [wire].
    assert_eq!(says(call("subagent", "tool call", Some("explore"))).as_deref(), Some("Helper: explore"));
    assert_eq!(says(call("subagent", "tool call", None)).as_deref(), Some("Helper"));
    assert_eq!(call_says("other", "Update todos"), "Updating todos");
}

#[test]
fn a_call_that_has_words_or_a_name_that_is_not_in_the_table_is_said_as_it_was() {
    for (kind, title, said) in [
        ("other", "Skill", "Calling Skill"),
        ("other", "KillShell", "Calling KillShell"),
        ("execute", "cargo test --release", "Running cargo test --release"),
        ("read", "Read src/main.rs", "Reading src/main.rs"),
        // A command is a command whatever its name says: `wait` is no wait of the agent's when it is a program that it runs.
        ("execute", "wait", "Running wait"),
        ("execute", "ask", "Running ask"),
    ] {
        assert_eq!(call_says(kind, title), said, "{kind} {title}");
    }
    // The rows of the Thread say these calls as they always did: `chat_tools::said` is not what changed.
    let row = |kind: &str, title: &str| match call(kind, title, None) {
        Item::Tool(tool) => crate::chat_tools::words(&tool, ToolState::Running),
        _ => unreachable!(),
    };
    assert_eq!(row("other", "AskUserQuestion"), ("Calling".to_string(), "AskUserQuestion".to_string()));
    assert_eq!(row("fetch", "WebFetch"), ("Fetching".to_string(), "WebFetch".to_string()));
}
