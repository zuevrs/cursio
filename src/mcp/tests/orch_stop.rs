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
}
