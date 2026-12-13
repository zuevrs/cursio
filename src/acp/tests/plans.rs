use super::*;


#[test]
fn a_plan_that_the_agent_sends_is_told_to_a_window_that_says_how_far_it_has_come() {
    let mut talk = Talk::new(Options { prompt: Some("fix it".into()), ..chatty() });
    talk.up();
    let mut log = chat::ChatLog::default();
    let mut tell = |talk: &mut Talk| {
        for event in talk.heard() {
            log.apply(event);
        }
        log.progress().map(|progress| (progress.done, progress.of, progress.doing))
    };
    assert_eq!(tell(&mut talk), None);
    let plan = |first: &str, second: &str| {
        json!({"sessionUpdate": "plan", "entries": [
            {"content": "Read the code", "priority": "high", "status": first},
            {"content": "Fix the bug", "priority": "high", "status": second},
        ]})
    };
    talk.update(plan("in_progress", "pending"));
    assert_eq!(tell(&mut talk), Some((0, 2, Some("Read the code".to_string()))));
    // The same again is no news; as it goes on, it is the one plan with its step that is at work now.
    talk.update(plan("in_progress", "pending"));
    talk.update(plan("completed", "in_progress"));
    assert_eq!(tell(&mut talk), Some((1, 2, Some("Fix the bug".to_string()))));
    // The turn ends with a step not taken: the agent is not at work on it any more.
    talk.hears(json!({"jsonrpc": "2.0", "id": 3, "result": {"stopReason": "end_turn"}}));
    assert_eq!(tell(&mut talk), None);
}

#[test]
fn how_much_of_its_context_a_session_uses_and_what_it_cost_is_told_to_a_window_when_it_changes() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    let usage = |used: u64, cost: Value| json!({"sessionUpdate": "usage_update", "used": used, "size": 200000, "cost": cost});
    talk.update(usage(42_000, json!({"amount": 0.31, "currency": "USD"})));
    let first = chat::Event::Usage { used: 42_000, size: 200_000, cost: Some(chat::Cost { amount: 0.31, currency: "USD".into() }) };
    assert_eq!(talk.heard(), [first]);
    // The same again is no news; what is not the same is, in whatever number it is said.
    talk.update(usage(42_000, json!({"amount": 0.31, "currency": "USD"})));
    assert!(talk.heard().is_empty());
    talk.update(json!({"sessionUpdate": "usage_update", "used": 50_000.0, "size": 200_000}));
    assert_eq!(talk.heard(), [chat::Event::Usage { used: 50_000, size: 200_000, cost: None }]);
    // A cost has its amount and its currency or it is left out; an update that has not both counts is not taken.
    talk.update(usage(51_000, json!({"amount": 0.4})));
    assert_eq!(talk.heard(), [chat::Event::Usage { used: 51_000, size: 200_000, cost: None }]);
    talk.update(json!({"sessionUpdate": "usage_update", "used": 52_000}));
    talk.update(json!({"sessionUpdate": "usage_update", "used": "many", "size": 200_000}));
    assert!(talk.heard().is_empty());
    // A window that comes later is told what it is now, after what the agent is and before the conversation.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
    assert_eq!(again.iter().filter(|event| matches!(event, chat::Event::Usage { .. })).count(), 1, "{again:?}");
    // Mended to the new fact: what a window that comes later is told is the last good reading, which keeps the cost that an earlier report said when a later one says none.
    let kept = chat::Cost { amount: 0.31, currency: "USD".into() };
    assert!(again.contains(&chat::Event::Usage { used: 51_000, size: 200_000, cost: Some(kept) }), "{again:?}");
    // It is no part of what the screen of the program says; and an agent that never says it has nothing told.
    assert!(!talk.plain().contains("51000") && !talk.plain().contains("200000"), "{}", talk.plain());
    let mut quiet = Talk::new(chatty());
    quiet.up();
    quiet.update(said("Hello"));
    assert!(!quiet.heard().iter().any(|event| matches!(event, chat::Event::Usage { .. })));
}

#[test]
fn a_plan_is_shown_when_it_changes() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    let plan = |first: &str, second: &str| {
        json!({"sessionUpdate": "plan", "entries": [
            {"content": "Read the code", "priority": "high", "status": first},
            {"content": "Fix the bug", "priority": "high", "status": second},
        ]})
    };
    talk.update(plan("in_progress", "pending"));
    talk.update(plan("in_progress", "pending"));
    talk.update(plan("completed", "in_progress"));
    let screen = talk.plain();
    assert_eq!(screen.matches("Read the code").count(), 2, "{screen}");
    assert!(screen.contains("\u{25b8} Read the code") && screen.contains("\u{25cb} Fix the bug"), "{screen}");
    assert!(screen.contains("\u{2713} Read the code") && screen.contains("\u{25b8} Fix the bug"), "{screen}");
    // How far it has come is said over the steps.
    assert!(screen.contains("Steps 0/2\n") && screen.contains("Steps 1/2\n"), "{screen}");
    // The new plan is set apart from the one it replaces.
    assert!(screen.contains("\u{25cb} Fix the bug\n\n  Steps 1/2\n  \u{2713} Read the code"), "{screen}");
}

#[test]
fn what_an_agent_writes_in_markdown_is_said_as_a_terminal_can_say_it() {
    let look = Look { color: true };
    assert_eq!(look.markdown("# The plan"), "\x1b[1mThe plan\x1b[0m");
    assert_eq!(look.markdown("### With `code`"), "\x1b[1mWith \x1b[36mcode\x1b[0m\x1b[0m");
    assert_eq!(look.markdown("- item with `code`"), "\u{2022} item with \x1b[36mcode\x1b[0m");
    assert_eq!(look.markdown("  * nested **bold** end"), "  \u{2022} nested \x1b[1mbold\x1b[0m end");
    // What is not Markdown is as it was, and so is a mark that is not closed or has nothing in it.
    for plain in ["1. Inspect the sizing.", "#hashtag", "a ` b", "**", "``", "x ** y", "snake_case and *star"] {
        assert_eq!(look.markdown(plain), plain, "{plain}");
    }
    // Where there is no colour it is left as it was written.
    let plain = Look { color: false };
    assert_eq!(plain.markdown("# The plan\n- `x` **y**"), "# The plan\n- `x` **y**");
}

#[test]
fn a_plan_is_shown_in_markdown_with_its_code_set_apart() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    talk.hears(json!({"jsonrpc": "2.0", "id": 80, "method": "cursor/create_plan", "params": {
        "toolCallId": "p9", "name": "Tidy", "plan": "# Steps\n- `a` **first**\n```\n- not a bullet\n```\n- last",
    }}));
    // Plain, as a person would read it in a file.
    let screen = talk.plain();
    assert!(screen.contains("Plan: Tidy") && screen.contains("# Steps") && screen.contains("- `a` **first**"), "{screen}");
    assert!(screen.contains("- not a bullet") && screen.contains("- last"), "{screen}");
}

#[test]
fn thoughts_are_a_word_unless_they_are_asked_for() {
    let thought = |text: &str| json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": text}});
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(false) });
    talk.up();
    talk.update(thought("secret "));
    talk.update(thought("plans"));
    let screen = talk.plain();
    assert!(screen.contains("\u{b7} thinking") && !screen.contains("secret"), "{screen}");
    assert_eq!(screen.matches("thinking").count(), 1, "{screen}");
    let mut talk = Talk::new(Options { prompt: Some("go".into()), thoughts: true, ..options(false) });
    talk.up();
    talk.update(thought("secret "));
    talk.update(thought("plans"));
    talk.update(said("Answer"));
    let screen = talk.plain();
    assert!(screen.contains("secret plans\n\nAnswer"), "{screen}");
}

#[test]
fn cursors_todos_helpers_and_pictures_are_shown_and_answered_when_asked_for() {
    let mut talk = Talk::new(Options { prompt: Some("go".into()), ..options(true) });
    talk.up();
    let todos = json!([
        {"id": "1", "content": "Set up", "status": "completed"},
        {"id": "2", "content": "Add auth", "status": "in_progress"},
        {"id": "3", "content": "Old idea", "status": "cancelled"},
        {"id": "4", "content": "Write tests", "status": "pending"},
    ]);
    // As a notice: shown, not answered.
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/update_todos", "params": {"toolCallId": "u1", "todos": todos, "merge": false}}));
    let screen = talk.plain();
    assert!(screen.contains("\u{2713} Set up") && screen.contains("\u{25b8} Add auth"), "{screen}");
    assert!(screen.contains("\u{2713} Old idea") && screen.contains("\u{25cb} Write tests"), "{screen}");
    // What is cancelled is done with.
    assert!(screen.contains("Steps 2/4"), "{screen}");
    let before = talk.sent.len();
    // As a request: answered as it was taken.
    talk.hears(json!({"jsonrpc": "2.0", "id": 70, "method": "cursor/update_todos", "params": {"toolCallId": "u2", "todos": todos, "merge": true}}));
    assert_eq!(talk.sent.len(), before + 1);
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "accepted");
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["todos"], todos);
    // A helper that did a task, and what it is called.
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/task", "params": {
        "toolCallId": "k1", "description": "Explore codebase", "prompt": "find auth", "subagentType": "explore", "durationMs": 3200,
    }}));
    assert!(talk.plain().contains("explore: Explore codebase"), "{}", talk.plain());
    let note = talk.told.last().unwrap().subagent.clone().expect("the rail is told of the helper");
    assert_eq!((note.name.as_deref(), note.task.as_deref(), note.done), (Some("explore"), Some("Explore codebase"), true));
    // A kind of its own.
    talk.hears(json!({"jsonrpc": "2.0", "method": "cursor/task", "params": {
        "toolCallId": "k2", "description": "Lint", "prompt": "lint", "subagentType": {"custom": "linter"},
    }}));
    assert!(talk.plain().contains("linter: Lint"), "{}", talk.plain());
    // A picture it made; this client makes none, and says so when asked to.
    talk.hears(json!({"jsonrpc": "2.0", "id": 71, "method": "cursor/generate_image", "params": {
        "toolCallId": "g1", "description": "An icon", "filePath": "/tmp/icon.png",
    }}));
    assert!(talk.plain().contains("picture: An icon"), "{}", talk.plain());
    assert_eq!(talk.sent.last().unwrap()["result"]["outcome"]["outcome"], "rejected");
}

#[test]
fn omps_usage_comes_when_a_turn_ends_and_the_usage_in_the_answer_to_the_prompt_is_not_the_chip() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "hello".into(), files: vec![] });
    let prompt = last_id(&talk);
    talk.heard();
    talk.update(said("Hi."));
    // omp says the context and the cost of the session at the end of a turn, before it answers the prompt; the answer has the tokens
    // of that turn (`usage`), which are not what is in the context.
    talk.update(json!({"sessionUpdate": "usage_update", "used": 12345, "size": 200000, "cost": {"amount": 0.0123, "currency": "USD"}}));
    talk.hears(json!({"jsonrpc": "2.0", "id": prompt, "result": {
        "stopReason": "end_turn", "usage": {"inputTokens": 1200, "outputTokens": 340, "totalTokens": 1540, "thoughtTokens": 0}}}));
    let told = talk.heard();
    let chips: Vec<&chat::Event> = told.iter().filter(|event| matches!(event, chat::Event::Usage { .. })).collect();
    let chip = chat::Event::Usage { used: 12_345, size: 200_000, cost: Some(chat::Cost { amount: 0.0123, currency: "USD".into() }) };
    assert_eq!(chips, [&chip], "{told:?}");
    assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Fine, .. })), "{told:?}");
}

// ---- omp's todo list and the subagents it runs, as data (`acp::plan`)
//
// The `todo` tool's result has the whole list, with its phases, in `details.phases` (acp-event-mapper.ts `extractTodoPhases`), where the
// `plan` update that is made of it has only the tasks; the `task` tool says the subagents it runs in `details.progress` of its updates.

/// The result of omp's `todo` tool, as its ACP server tells it (`rawOutput` of the update that ends the call): the whole list is in
/// `details.phases` (`extractTodoPhases` of acp-event-mapper.ts), each task as `TodoItem` of omp's RPC wire.
fn omp_todo_result() -> Value {
    json!({"content": [{"type": "text", "text": "Todo list updated"}], "details": {"phases": [
        {"name": "Setup", "tasks": [{"content": "Read the spec", "status": "completed"}, {"content": "Write the parser", "status": "in_progress"}]},
        {"name": "Ship", "tasks": [{"content": "Get a review", "status": "blocked", "blocker": "waits for CI"}, {"content": "An old idea", "status": "abandoned"}]},
    ]}})
}

/// The flat plan that omp's event mapper makes of it: abandoned is completed, blocked is pending (`todoStatusMap`).
fn omp_flat_plan() -> Value {
    json!({"sessionUpdate": "plan", "entries": [
        {"content": "Read the spec", "priority": "medium", "status": "completed"},
        {"content": "Write the parser", "priority": "medium", "status": "in_progress"},
        {"content": "Get a review", "priority": "medium", "status": "pending"},
        {"content": "An old idea", "priority": "medium", "status": "completed"},
    ]})
}

fn todos_told(told: &[chat::Event]) -> Vec<Vec<plan::Phase>> {
    told.iter().filter_map(|event| if let chat::Event::Todos { phases } = event { Some(phases.clone()) } else { None }).collect()
}

#[test]
fn omps_todo_list_is_told_whole_with_its_phases_and_cleared_when_omp_clears_it() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "plan it".into(), files: vec![] });
    talk.heard();
    talk.update(call("t1", "Update todos", "other", "in_progress"));
    let ended = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": omp_todo_result()});
    talk.update(ended.clone());
    talk.update(omp_flat_plan());
    let told = talk.heard();
    let lists = todos_told(&told);
    assert_eq!(lists.len(), 1, "{told:?}");
    // What the flat plan loses is there: the names of the phases, what blocks a task, what was given up.
    assert_eq!(lists[0].iter().map(|phase| phase.name.as_str()).collect::<Vec<_>>(), ["Setup", "Ship"]);
    assert_eq!(lists[0][1].tasks[0].blocker.as_deref(), Some("waits for CI"));
    assert_eq!(lists[0][1].tasks[1].status, plan::TodoStatus::Abandoned);
    // The flat plan is told as it was before, for the row of the plan and its chip.
    assert!(told.iter().any(|event| matches!(event, chat::Event::Plan { steps } if steps.len() == 4)), "{told:?}");
    // The window reads it, and a script can: the same lines as for the plan chip, and the list.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    let lines = log.describe();
    assert!(lines.contains(&"todos 2/4, 1 blocked".to_string()), "{lines:?}");
    assert!(lines.contains(&"  [!] Get a review (blocked: waits for CI)".to_string()), "{lines:?}");
    assert!(lines.contains(&"todo at: Write the parser".to_string()), "{lines:?}");

    // The same list told again is no news; a call that failed says no list; what is not a list is not one.
    talk.update(ended);
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "failed", "rawOutput": {"details": {"phases": []}}}));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t3", "status": "completed", "rawOutput": {"details": {"path": "a.rs"}}}));
    assert!(todos_told(&talk.heard()).is_empty());
    // A window that comes later is told the list, after what the agent is.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(todos_told(&again), lists);
    assert!(matches!(again[0], chat::Event::Reset), "{again:?}");
    // omp clears the list (`todo_auto_clear`, a plan with no entries) and the window is told that there is none.
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    assert_eq!(todos_told(&talk.heard()), vec![Vec::<plan::Phase>::new()]);
    // An agent that has no list and says a plan with nothing in it says nothing new.
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    assert!(todos_told(&talk.heard()).is_empty());

    // A `todo_write` call with phases in `rawInput` or a `todo_reminder` update emits `Event::Plan` even without a separate `plan` update.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "t4",
        "title": "todo_write",
        "kind": "other",
        "status": "in_progress",
        "rawInput": {"phases": [{"id": "p1", "name": " Verify ", "tasks": [
            {"id": "task-1", "content": "Check plan steps", "status": "in_progress"},
            {"id": "task-2", "content": "Ship commit", "status": "pending"},
        ]}]}
    }));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(
            event,
            chat::Event::Plan { steps }
                if steps == &[
                    chat::Step { what: "Check plan steps".into(), status: chat::StepStatus::Doing },
                    chat::Step { what: "Ship commit".into(), status: chat::StepStatus::Pending },
                ]
        )),
        "{told:?}"
    );
}

#[test]
fn an_agent_that_is_not_omp_has_no_todo_list_to_tell() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(omp_flat_plan());
    talk.update(call("t1", "Read main.rs", "read", "in_progress"));
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": {"content": [], "details": {"path": "main.rs"}}}));
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    let told = talk.heard();
    assert!(todos_told(&told).is_empty() && !told.iter().any(|event| matches!(event, chat::Event::Subagents { .. })), "{told:?}");
}

#[test]
fn the_subagents_that_omps_task_tool_says_it_runs_are_told_to_the_window_as_a_roster() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "look into it".into(), files: vec![] });
    talk.heard();
    talk.update(call("t1", "Searching the loaders", "other", "in_progress"));
    let running = |first: &str, second: &str, tokens: u64| {
        json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "in_progress", "rawOutput": {"content": [], "details": {"results": [], "progress": [
            {"id": "FindLoader", "index": 0, "agent": "explore", "agentSource": "bundled", "status": first, "task": "FindLoader", "description": "Find the loader",
             "toolCount": 2, "tokens": tokens, "durationMs": 1500, "currentTool": "grep"},
            {"id": "FindWriter", "index": 1, "agent": "explore", "agentSource": "bundled", "status": second, "task": "FindWriter", "description": "Find the writer"},
        ]}}})
    };
    let roster_of = |told: &[chat::Event]| -> Vec<Vec<plan::Subagent>> {
        told.iter().filter_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).collect()
    };
    talk.update(running("running", "pending", 900));
    let told = talk.heard();
    let rosters = roster_of(&told);
    assert_eq!(rosters.len(), 1, "{told:?}");
    assert_eq!(rosters[0].iter().map(|agent| (agent.id.as_str(), agent.status)).collect::<Vec<_>>(), [("FindLoader", plan::AgentStatus::Running), ("FindWriter", plan::AgentStatus::Pending)]);
    assert_eq!(rosters[0][0].parent_call.as_deref(), Some("t1"), "the card it belongs to");
    assert_eq!(rosters[0][0].glance.as_ref().map(|glance| (glance.tokens, glance.tool.as_deref())), Some((900, Some("grep"))));
    // The same again is no news; what moves on is told whole.
    talk.update(running("running", "pending", 900));
    assert!(roster_of(&talk.heard()).is_empty());
    talk.update(running("completed", "running", 2400));
    let told = talk.heard();
    let rosters = roster_of(&told);
    assert_eq!(rosters.len(), 1, "{told:?}");
    assert_eq!((rosters[0][0].status, rosters[0][1].status), (plan::AgentStatus::Completed, plan::AgentStatus::Running));
    // The window reads it, and so does a script.
    let mut log = chat::ChatLog::default();
    for event in told {
        log.apply(event);
    }
    assert_eq!(log.subagents.len(), 2);
    let lines = log.describe();
    assert!(lines.contains(&"subagents 1/2 running".to_string()), "{lines:?}");
    assert!(lines.contains(&"subagent running explore#1: Find the writer".to_string()), "{lines:?}");
    // A window that comes later is told the roster.
    talk.says(chat::Input::Resend);
    let again = talk.heard();
    assert_eq!(roster_of(&again), rosters);
    // A call that failed says no roster.
    talk.update(json!({"sessionUpdate": "tool_call_update", "toolCallId": "t9", "status": "failed", "rawOutput": {"details": {"progress": [{"id": "x", "status": "running"}]}}}));
    assert!(roster_of(&talk.heard()).is_empty());
}

#[test]
fn omps_task_tool_and_subagent_progress_link_spawned_subagents_into_the_parent_tool_tree() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "inspect repo".into(), files: vec![] });
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "task-1",
        "title": "Task (explore)",
        "kind": "other",
        "status": "in_progress",
        "rawInput": {
            "agent": "explore",
            "context": "Inspect the ACP adapter",
            "tasks": [
                {"id": "FindLoader", "description": "Find the loader", "assignment": "Locate loader"},
                {"id": "FindWriter", "description": "Find the writer", "assignment": "Locate writer"}
            ]
        }
    }));
    talk.update(json!({
        "sessionUpdate": "tool_call_update",
        "toolCallId": "task-1",
        "status": "in_progress",
        "rawOutput": {
            "content": [],
            "details": {
                "results": [],
                "progress": [
                    {
                        "id": "FindLoader",
                        "index": 0,
                        "agent": "explore",
                        "status": "running",
                        "task": "FindLoader",
                        "description": "Find the loader",
                        "toolCount": 2,
                        "tokens": 900,
                        "durationMs": 1500,
                        "currentTool": "grep"
                    },
                    {
                        "id": "FindWriter",
                        "index": 1,
                        "agent": "code-review",
                        "status": "aborted",
                        "task": "FindWriter",
                        "description": "Find the writer",
                        "toolCount": 1,
                        "durationMs": 800,
                        "recentTools": [{"tool": "read"}]
                    }
                ]
            }
        }
    }));
    talk.update(json!({
        "sessionUpdate": "subagent_progress",
        "toolCallId": "task-1",
        "progress": {
            "id": "FindLoader",
            "index": 0,
            "agent": "explore",
            "status": "completed",
            "task": "FindLoader",
            "description": "Find the loader",
            "toolCount": 4,
            "tokens": 1800,
            "durationMs": 2500
        }
    }));

    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    #[cfg(feature = "gui")]
    {
        let tree = crate::chat_tools::Tree::of(&log.items);
        assert_eq!(tree.steps(0), &[1, 2], "{:?}", log.items);
    }
    let chat::Item::Tool(parent) = &log.items[0] else { panic!("{:?}", log.items) };
    assert_eq!(parent.kind, "subagent");
    assert_eq!(parent.agent.as_deref(), Some("explore"));
    assert_eq!(parent.title, "Find the loader (+1 more)");

    let chat::Item::Tool(first) = &log.items[1] else { panic!("{:?}", log.items) };
    assert_eq!(first.id, "task-1:FindLoader");
    assert_eq!(first.parent.as_deref(), Some("task-1"));
    assert_eq!(first.agent.as_deref(), Some("explore"));
    assert_eq!(first.state, chat::ToolState::Done);
    assert_eq!(first.args.as_deref(), Some("4 tools \u{b7} 2.5s"));

    let chat::Item::Tool(second) = &log.items[2] else { panic!("{:?}", log.items) };
    assert_eq!(second.id, "task-1:FindWriter");
    assert_eq!(second.parent.as_deref(), Some("task-1"));
    assert_eq!(second.agent.as_deref(), Some("code-review"));
    assert_eq!(second.state, chat::ToolState::Stopped);
    assert_eq!(second.args.as_deref(), Some("aborted \u{b7} read \u{b7} 1 tool \u{b7} 800ms"));
}

#[test]
fn the_todo_list_that_an_omp_session_had_is_there_when_it_is_gone_back_to() {
    let id = "01a0fb89-997a-7000-8000-0123456789ab";
    let mut talk = Talk::new(Options { resume: Some(id.into()), ..chatty() });
    up_with(&mut talk, omp_capabilities());
    // The result of the `todo` tool is replayed with the rest, and has the whole list in it; the flat plan follows it.
    in_session(&mut talk, id, user_said("m1", "plan the parser"));
    in_session(&mut talk, id, call("t1", "Update todos", "other", "in_progress"));
    in_session(&mut talk, id, json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed", "rawOutput": omp_todo_result()}));
    in_session(&mut talk, id, omp_flat_plan());
    talk.hears(json!({"jsonrpc": "2.0", "id": 2, "result": {"configOptions": omp_session("openai/gpt-5.2", "medium", &["low", "medium", "high"], "default")["configOptions"]}}));
    let told = talk.heard();
    let lists = todos_told(&told);
    assert_eq!(lists.len(), 1, "the list it had comes back with the conversation: {told:?}");
    assert_eq!(lists[0].iter().map(|phase| phase.name.as_str()).collect::<Vec<_>>(), ["Setup", "Ship"]);
    assert!(told.iter().any(|event| matches!(event, chat::Event::Resumed { loaded: true, .. })), "{told:?}");
    // A window that comes later is told it as well.
    talk.says(chat::Input::Resend);
    assert_eq!(todos_told(&talk.heard()), lists);
}


#[test]
fn omp_usage_reports_and_task_done_updates_populate_session_tokens_and_cost() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.update(json!({
        "sessionUpdate": "usage_update",
        "inputTokens": 14_000,
        "outputTokens": 2_000,
        "cacheReadTokens": 4_000,
        "contextWindow": 200_000,
        "cost": {"total": 0.085, "input": 0.06, "output": 0.025}
    }));
    assert_eq!(
        talk.heard(),
        [chat::Event::Usage {
            used: 20_000,
            size: 200_000,
            cost: Some(chat::Cost { amount: 0.085, currency: "USD".into() }),
        }]
    );

    talk.update(json!({
        "sessionUpdate": "task_done",
        "usage": {
            "total_tokens": 35_000,
            "context_window": 200_000,
            "cost_usd": 0.14
        }
    }));
    assert_eq!(
        talk.heard(),
        [chat::Event::Usage {
            used: 35_000,
            size: 200_000,
            cost: Some(chat::Cost { amount: 0.14, currency: "USD".into() }),
        }]
    );
}

#[test]
fn clearing_plan_clears_chat_log_plan_and_arbitrary_tool_calls_do_not_hijack_todos() {
    let mut talk = Talk::new(chatty());
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "plan".into(), files: vec![] });
    talk.heard();

    talk.update(omp_flat_plan());
    let mut log = chat::ChatLog::default();
    for event in talk.heard() {
        log.apply(event);
    }
    let plan_steps = |log: &chat::ChatLog| -> Vec<Step> {
        log.items
            .iter()
            .rev()
            .find_map(|item| match item {
                chat::Item::Plan(steps) => Some(steps.clone()),
                _ => None,
            })
            .unwrap_or_default()
    };
    assert_eq!(plan_steps(&log).len(), 4);

    // Clearing the plan via `plan` with `entries: []` emits `Event::Plan { steps: [] }` and clears the plan item.
    talk.update(json!({"sessionUpdate": "plan", "entries": []}));
    for event in talk.heard() {
        log.apply(event);
    }
    assert!(plan_steps(&log).is_empty(), "plan must be cleared when plan entries become empty: {:?}", plan_steps(&log));

    // Re-emitting the exact same plan after clearing must not be suppressed by Transcript.
    talk.update(omp_flat_plan());
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(plan_steps(&log).len(), 4);

    // Populate via `todo_state` and clear via `todo_auto_clear`.
    talk.update(json!({
        "sessionUpdate": "todo_state",
        "todos": [{"content": "Step one", "status": "in_progress"}]
    }));
    for event in talk.heard() {
        log.apply(event);
    }
    assert_eq!(plan_steps(&log).len(), 1);
    assert_eq!(log.todos.len(), 1);

    talk.update(json!({"sessionUpdate": "todo_auto_clear"}));
    for event in talk.heard() {
        log.apply(event);
    }
    assert!(plan_steps(&log).is_empty(), "plan must be cleared by todo_auto_clear");
    assert!(log.todos.is_empty(), "log.todos must be cleared by todo_auto_clear");

    // An unrelated tool call whose output contains a `steps` or `entries` array must not hijack `log.todos` or `log.plan`.
    talk.update(json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "search-1",
        "title": "Search workflow",
        "kind": "search",
        "status": "completed",
        "rawOutput": {
            "steps": [{"title": "Build", "status": "completed"}],
            "entries": [{"content": "Deploy", "status": "pending"}]
        }
    }));
    let told = talk.heard();
    assert!(
        !told.iter().any(|ev| matches!(ev, chat::Event::Todos { .. } | chat::Event::Plan { .. })),
        "arbitrary tool output must not emit Todos or Plan: {told:?}"
    );
}
