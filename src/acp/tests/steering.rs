use super::*;

#[test]
fn a_window_is_told_that_the_agent_takes_steer_and_cancel_of_a_subagent_only_when_omp_rpc_is_enabled_and_a_late_window_is_told_too() {
    // Without omp's RPC bridge the notices `omp/steer_subagent` and `omp/cancel_subagent` reach nobody: the window must not offer them.
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.says(chat::Input::Resend);
    let told = plain.heard();
    assert!(!told.iter().any(|ev| matches!(ev, chat::Event::Steerable { .. })), "a plain ACP session says nothing of it: {told:?}");
    let mut plain_log = chat::ChatLog::default();
    for ev in told {
        plain_log.apply(ev);
    }
    assert!(!plain_log.can_steer_subagents, "a plain ACP session has no way to steer or cancel a subagent");

    // With the bridge the window is told so when the program is up, and a window that comes later is told again when it asks what it missed.
    let mut rpc = Talk::new(Options { omp_rpc: true, ..chatty() });
    rpc.up();
    let told = rpc.heard();
    assert!(told.iter().any(|ev| matches!(ev, chat::Event::Steerable { can: true })), "the first window is told: {told:?}");
    let mut rpc_log = chat::ChatLog::default();
    for ev in told {
        rpc_log.apply(ev);
    }
    assert!(rpc_log.can_steer_subagents, "omp over RPC takes the steering and the cancelling of its subagents");
    rpc.says(chat::Input::Resend);
    let again = rpc.heard();
    assert!(again.iter().any(|ev| matches!(ev, chat::Event::Steerable { can: true })), "a window that comes later is told as well: {again:?}");
    // What the log keeps when the conversation begins again: the program is the same, and so is what it takes.
    rpc_log.apply(chat::Event::Reset);
    assert!(rpc_log.can_steer_subagents, "a conversation that begins again is with the same program");
}
