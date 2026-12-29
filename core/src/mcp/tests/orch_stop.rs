use super::*;

#[test]
fn agent_stop_plans_argv_with_answering_codes_and_refuses_own_pane() {
    let tools = all_tools(&Options::default());
    let stop = tools.iter().find(|t| t.name == "agent_stop").expect("agent_stop tool");
    assert_eq!(stop.group, Group::Panes);
    assert_eq!(stop.effect, Effect::Does);
    assert!(stop.args.iter().any(|a| a.name == "pane" && a.need));
    assert!(stop.args.iter().any(|a| a.name == "timeout" && !a.need));
    assert!(stop.args.iter().any(|a| a.name == "machine" && !a.need));

    let call = comes_to("agent_stop", json!({ "pane": 5 }), &Options::default()).unwrap();
    assert_eq!(call.argv, vec!["agent", "stop", "--", "5"]);
    assert_eq!(call.fine, &[0, 1, 2, 3, 4, 124]);

    let call_timeout = comes_to(
        "agent_stop",
        json!({ "pane": "worker", "timeout": 4, "machine": "devbox" }),
        &Options::default(),
    )
    .unwrap();
    assert_eq!(
        call_timeout.argv,
        vec!["agent", "stop", "--machine", "devbox", "--timeout", "4", "--", "worker"]
    );
    assert_eq!(call_timeout.fine, &[0, 1, 2, 3, 4, 124]);

    let prompt_interrupt = comes_to(
        "agent_prompt",
        json!({ "pane": 5, "prompt": "do Y instead", "interrupt": true }),
        &Options::default(),
    )
    .unwrap();
    assert_eq!(
        prompt_interrupt.argv,
        vec!["agent", "prompt", "--interrupt", "--", "5", "-"]
    );
    assert_eq!(prompt_interrupt.stdin.as_deref(), Some("do Y instead"));

    let prompt_interrupt_wait = comes_to(
        "agent_prompt",
        json!({ "pane": "worker", "prompt": "do Y", "interrupt": true, "wait": true, "timeout": 15 }),
        &Options::default(),
    )
    .unwrap();
    assert_eq!(
        prompt_interrupt_wait.argv,
        vec!["agent", "prompt", "--wait", "--interrupt", "--timeout", "15", "--", "worker", "-"]
    );

    let prompt = tools.iter().find(|t| t.name == "agent_prompt").expect("agent_prompt");
    assert!(
        prompt.about.contains("waits until its turn ends")
            && prompt.about.contains("stopping the worker drops it")
            && prompt.about.contains("interrupt: true"),
        "{}",
        prompt.about
    );
    assert!(
        stop.about.contains("Escape")
            && stop.about.contains("ctrl-c")
            && stop.about.contains("interrupt: true"),
        "{}",
        stop.about
    );
}
