use super::*;

#[test]
fn agent_list_tool_is_in_pane_tools_and_calls_agent_list_json() {
    let tools = pane_tools();
    let tool = tools.iter().find(|tool| tool.name == "agent_list").expect("agent_list in pane_tools");
    assert_eq!(tool.group, Group::Panes);
    assert_eq!(tool.effect, Effect::Reads);
    let call = comes_to("agent_list", json!({}), &Options::default()).expect("agent_list call");
    assert_eq!(call.argv, words(&["agent", "list", "--json"]));
}

#[test]
fn agent_start_passes_model_option_at_the_end_of_args() {
    let tools = pane_tools();
    let tool = tools.iter().find(|tool| tool.name == "agent_start").expect("agent_start in pane_tools");
    assert_eq!(tool.args.last().map(|arg| arg.name), Some("model"));
    let call = comes_to(
        "agent_start",
        json!({ "command": "claude", "model": "claude-opus-4-1", "prompt": "do it" }),
        &Options::default(),
    )
    .expect("agent_start with model");
    assert_eq!(
        call.argv,
        words(&["agent", "start", "--model", "claude-opus-4-1", "--prompt", "do it", "--", "claude"])
    );
}
