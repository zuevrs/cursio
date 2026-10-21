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
