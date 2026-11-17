//! Tests for the orchestration tools' answers (`pane_wait`, `agent_start`, `agent_prompt`) and tool descriptions.

use super::*;

#[test]
fn wait_tools_answer_without_is_error_on_waiting_stalled_exited_and_timeout_and_fail_on_errors() {
    for (tool, args) in [
        ("pane_wait", json!({ "pane": 7 })),
        ("agent_start", json!({ "command": "codex", "prompt": "go", "wait": true })),
        ("agent_prompt", json!({ "pane": 7, "prompt": "go", "wait": true })),
    ] {
        let call = comes_to(tool, args.clone(), &Options::default()).unwrap();
        assert_eq!(call.fine, [0, 1, 2, 3, 4, 124], "{tool} fine exit codes");

        for (code, out, err, expected) in [
            (0, "done: All green\n", "", "done: All green"),
            (2, "waiting: Run cargo test?\n", "", "waiting: Run cargo test?"),
            (2, "failed: Permission denied\n", "", "failed: Permission denied"),
            (3, "", "cursio: the program in pane 7 ended (status 1)\n", "the program in pane 7 ended (status 1)"),
            (4, "stalled: Working on src/lib.rs\n", "", "stalled: Working on src/lib.rs"),
            (124, "", "cursio: not in time; it is working\n", "not in time; it is working"),
            (124, "1048577\n", "cursio: not in time; it is working\n", "1048577\nnot in time; it is working"),
        ] {
            let fake = Fake::giving(move |_| outcome(code, out, err));
            let srv = server(&Options::default(), &fake);
            let answer = call_tool(&srv, tool, args.clone());
            assert_eq!(
                answer["result"]["isError"], false,
                "{tool} with exit {code} must be an answer, not an error: {answer}"
            );
            // Mended to the new fact (his A984d): a start that made a pane, its number the first line, says after its words where more work for that helper goes;
            // the other two tools say what they said, and so does a start whose words do not begin with a pane's number.
            let expected = if tool == "agent_start" && out.starts_with("1048577") {
                format!("{expected}\nMore work for it: agent_prompt {{pane: 1048577, prompt}}; a new agent_start only for separate work that has to run beside it.")
            } else {
                expected.to_string()
            };
            assert_eq!(text_of(&answer), expected, "{tool} with exit {code}");
        }

        // Plain CLI errors also exit with code 2, on stderr (`cursio: ...`), and must stay `isError: true`.
        for (code, out, err, expected) in [
            (2, "", "cursio: no pane 999\n", "no pane 999"),
            (2, "1048577\n", "cursio: the program did not come up (is it installed?)\n", "the program did not come up (is it installed?)"),
            (5, "", "cursio: refused: pane 1 already started 4 agents\n", "refused: pane 1 already started 4 agents"),
        ] {
            let fake = Fake::giving(move |_| outcome(code, out, err));
            let srv = server(&Options::default(), &fake);
            let answer = call_tool(&srv, tool, args.clone());
            assert_eq!(
                answer["result"]["isError"], true,
                "{tool} with error exit {code} must stay an error: {answer}"
            );
            assert_eq!(text_of(&answer), expected, "{tool} with error exit {code}");
        }
    }
}

#[test]
fn pane_keys_and_agent_prompt_descriptions_explain_esc_stop_and_queued_prompt_drop() {
    let tools = all_tools(&Options::default());
    let pane_keys = tools.iter().find(|t| t.name == "pane_keys").unwrap();
    assert!(
        pane_keys.about.contains("esc") && pane_keys.about.contains("Stop"),
        "pane_keys description must explain esc for Stop: {}",
        pane_keys.about
    );
    let agent_prompt = tools.iter().find(|t| t.name == "agent_prompt").unwrap();
    assert!(
        agent_prompt.about.contains("waits until its turn ends") && agent_prompt.about.contains("stopping the helper drops it"),
        "agent_prompt description must explain queued prompt drop on stop: {}",
        agent_prompt.about
    );
}

