use super::*;
use crate::acp::options::{remember_parsed_choices, remember_parsed_model};

#[test]
fn ambiguous_profile_stops_before_prompt_and_exact_retry_uses_the_provider_id() {
    let offered = || vec![select("model", "Model", "model", "a/m", &[("a/m", "Shared"), ("b/m", "Shared")])];
    remember_parsed_model(Some("Shared".into()));
    let refused = up_with(offered());
    assert_eq!(refused.sent.len(), 2);
    assert_eq!(refused.exit, Some(1));

    remember_parsed_model(Some("b/m".into()));
    let retry = up_with(offered());
    assert_eq!(set_of(&retry.sent[2]), ("model".into(), "b/m".into()));
    let independent = up_with(offered());
    assert_eq!(independent.sent[2]["method"], "session/prompt");
}

#[test]
fn shared_effort_survives_a_model_that_resets_it_and_duplicate_ack() {
    let mut before = three();
    before[1]["currentValue"] = json!("high");
    remember_parsed_model(Some("opus".into()));
    remember_parsed_choices(Some("high".into()), None);
    let mut talk = up_with(before);
    assert_eq!(talk.sent.len(), 3);
    let mut after = three();
    after[0]["currentValue"] = json!("opus");
    let ack = json!({"jsonrpc":"2.0", "id":talk.sent[2]["id"], "result":{"configOptions":after}});
    talk.hears(ack.clone());
    assert_eq!(set_of(&talk.sent[3]), ("effort".into(), "high".into()));
    assert_eq!(talk.sent[4]["method"], "session/prompt");
    talk.hears(ack);
    assert_eq!(talk.sent.len(), 5);
}
