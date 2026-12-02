//! Signing out of omp from the Thread over its RPC (`get_logout_accounts` and `logout`, b2394): what the bridge sends, what it tells the engine of the answers, and what the engine says to
//! the window and in the Thread. omp's own words of the two commands are in `rpc-types.ts` and `rpc-mode.ts` of 19.1.0 (the `get_logout_accounts` and `logout` cases of the switch), which the
//! frames here are copies of; nothing here runs omp.

use super::*;
use crate::acp::omp_rpc::OmpRpcBridge;
use crate::acp::wire::Message;

/// The `type` of each command that went to omp.
fn types(lines: &[String]) -> Vec<String> {
    lines.iter().filter_map(|line| serde_json::from_str::<Value>(line).ok()).filter_map(|value| value["type"].as_str().map(str::to_string)).collect()
}

fn command(line: &str) -> Value {
    serde_json::from_str(line).expect("a line of JSON")
}

fn notice(method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string()
}

/// omp's answer to the command that was sent under `id`.
fn reply(id: &str, command: &str, success: bool, data: Value) -> String {
    json!({"id": id, "type": "response", "command": command, "success": success, "data": data}).to_string()
}

fn refusal(id: &str, command: &str, why: &str) -> String {
    json!({"id": id, "type": "response", "command": command, "success": false, "error": why}).to_string()
}

/// The ids of the commands that went to omp, in order.
fn ids(lines: &[String]) -> Vec<String> {
    lines.iter().map(|line| command(line)["id"].as_str().expect("a command has an id").to_string()).collect()
}

/// The updates of the kind `kind` that the bridge made.
fn updates(told: &[Message], kind: &str) -> Vec<Value> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == kind => Some(params["update"].clone()),
            _ => None,
        })
        .collect()
}

fn providers() -> Value {
    json!({"providers": [
        {"id": "anthropic", "name": "Anthropic (Claude Pro/Max)", "available": true, "authenticated": true},
        {"id": "github-copilot", "name": "GitHub Copilot", "available": true, "authenticated": false},
        {"id": "openai-codex", "name": "ChatGPT Plus/Pro (Codex)", "available": true, "authenticated": true},
    ]})
}

/// A bridge that was asked for the accounts, and the id of its question for the providers.
fn reading() -> (OmpRpcBridge, String) {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&notice("omp/logout_accounts", json!({})));
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(types(&sent), vec!["get_login_providers"], "the providers are asked first: accounts are asked of one provider at a time");
    let id = ids(&sent).remove(0);
    (bridge, id)
}

// ---- the engine: the window asks, and what comes back reaches the window ----

#[test]
fn a_window_of_accounts_that_opens_has_omp_asked_for_them() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::ReadLogoutAccounts);
    assert_eq!(talk.sent.len(), before + 1);
    assert_eq!(talk.sent.last().expect("the engine tells omp's bridge")["method"], "omp/logout_accounts");
}

#[test]
fn a_pick_in_it_tells_omp_to_sign_that_account_out() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::SignOut { provider: "anthropic".into(), credential: 12, label: "home@example.com".into(), name: "Anthropic".into() });
    assert_eq!(talk.sent.len(), before + 1);
    let asked = talk.sent.last().expect("the engine tells omp's bridge");
    assert_eq!(asked["method"], "omp/logout");
    assert_eq!((asked["params"]["providerId"].as_str(), asked["params"]["credentialId"].as_u64()), (Some("anthropic"), Some(12)));
    assert_eq!((asked["params"]["name"].as_str(), asked["params"]["label"].as_str()), (Some("Anthropic"), Some("home@example.com")));
}

#[test]
fn an_agent_that_is_not_omp_has_no_account_to_read_and_no_sign_out_to_begin() {
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.heard();
    let before = plain.sent.len();
    plain.says(chat::Input::ReadLogoutAccounts);
    plain.says(chat::Input::SignOut { provider: "anthropic".into(), credential: 1, label: "x".into(), name: "Anthropic".into() });
    assert_eq!(plain.sent.len(), before, "{:?}", plain.sent.last());
    assert!(plain.heard().is_empty(), "the window is told nothing either");
}

#[test]
fn the_accounts_that_omp_listed_reach_the_window_as_they_are_and_a_failed_reading_as_its_reason() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_logout_accounts", "accounts": [
        {"providerId": "anthropic", "providerName": "Anthropic (Claude Pro/Max)", "credentialId": 11, "label": "work@example.com"},
        {"providerId": "openai-codex", "credentialId": 31},
        {"providerId": "broken", "label": "no number"},
        {"credentialId": 5, "label": "no provider"},
    ]}));
    let told = talk.heard();
    let listed = told.iter().find_map(|event| match event { chat::Event::LogoutAccounts { accounts, error } => Some((accounts.clone(), error.clone())), _ => None });
    let (listed, error) = listed.expect("the window is told the accounts");
    assert_eq!(error, None);
    assert_eq!(
        listed.iter().map(|a| (a.provider.as_str(), a.provider_name.as_str(), a.id, a.label.as_str())).collect::<Vec<_>>(),
        [("anthropic", "Anthropic (Claude Pro/Max)", 11, "work@example.com"), ("openai-codex", "", 31, "")],
        "a row with no number or no provider is no account that `logout` could be given"
    );
    talk.update(json!({"sessionUpdate": "omp_logout_accounts", "accounts": [], "error": "Unknown command: get_login_providers"}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::LogoutAccounts { accounts, error: Some(why) } if accounts.is_empty() && why == "Unknown command: get_login_providers")), "{told:?}");
}

#[test]
fn a_list_of_accounts_is_bounded_and_so_is_each_of_its_words() {
    let mut talk = omp_thread();
    let many: Vec<Value> = (0..250).map(|at| json!({"providerId": "anthropic", "credentialId": at, "label": "x".repeat(500)})).collect();
    talk.update(json!({"sessionUpdate": "omp_logout_accounts", "accounts": many}));
    let told = talk.heard();
    let Some(chat::Event::LogoutAccounts { accounts, .. }) = told.into_iter().find(|event| matches!(event, chat::Event::LogoutAccounts { .. })) else { panic!("the window is told the accounts") };
    assert_eq!(accounts.len(), 200, "omp's words are bounded: a window takes an event of a bound size");
    assert!(accounts.iter().all(|account| account.label.chars().count() <= 120), "{}", accounts[0].label.chars().count());
}

#[test]
fn the_end_of_a_sign_out_is_a_note_that_names_the_account_and_says_how_it_went() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_logout_done", "providerId": "anthropic", "name": "Anthropic", "label": "home@example.com"}));
    let notes = |told: Vec<chat::Event>| -> Vec<(String, bool)> { told.into_iter().filter_map(|event| match event { chat::Event::Note { text, bad } => Some((text, bad)), _ => None }).collect() };
    let done = notes(talk.heard());
    assert_eq!(done.len(), 1, "{done:?}");
    assert!(!done[0].1 && done[0].0.contains("home@example.com") && done[0].0.contains("Anthropic"), "{done:?}");
    // An account with no label is named by the provider alone.
    talk.update(json!({"sessionUpdate": "omp_logout_done", "providerId": "anthropic", "name": "Anthropic"}));
    let bare = notes(talk.heard());
    assert!(bare.len() == 1 && !bare[0].1 && bare[0].0.contains("Anthropic"), "{bare:?}");
    // What omp says is left in the provider, through another way than the account that went, is said after it.
    talk.update(json!({"sessionUpdate": "omp_logout_done", "providerId": "openai-codex", "name": "Codex", "label": "me@example.com", "remaining": "environment variable OPENAI_API_KEY"}));
    let still = notes(talk.heard());
    assert!(still.len() == 1 && !still[0].1 && still[0].0.contains("environment variable OPENAI_API_KEY") && still[0].0.contains("Codex"), "{still:?}");
    // omp's own reason is said whole where it did not end well.
    talk.update(json!({"sessionUpdate": "omp_logout_done", "providerId": "anthropic", "name": "Anthropic", "label": "home@example.com", "error": "Credential 12 is not stored for anthropic"}));
    let failed = notes(talk.heard());
    assert!(failed.len() == 1 && failed[0].1 && failed[0].0.contains("Credential 12 is not stored for anthropic") && failed[0].0.contains("Anthropic"), "{failed:?}");
}

#[test]
fn a_sign_out_that_the_provider_could_not_confirm_says_so_in_the_same_note_as_a_bad_one() {
    // omp 19.4.1 adds `signOutError` to the answer of `logout` where the provider could not confirm revoking the login (b4772): omp forgot the account, and the login may still stand at the
    // provider. The Thread said `Signed out of ...` and no more; the same note says why the login may stand, and a person who reads it knows to look at the provider.
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_logout_done", "providerId": "anthropic", "name": "Anthropic", "label": "home@example.com", "signOutError": "the provider timed out"}));
    let told = notes(&talk.heard());
    assert_eq!(told.len(), 1, "one note says both that the account went and that the login may stand: {told:?}");
    let (text, bad) = &told[0];
    assert!(text.contains("home@example.com") && text.contains("Anthropic") && text.contains("the provider timed out"), "{text}");
    assert!(*bad, "the login may still stand, which is no quiet note: {text}");
    // The reason is omp's own words and is bounded as the other reasons are; where there is none the note is the quiet one it was.
    talk.update(json!({"sessionUpdate": "omp_logout_done", "providerId": "anthropic", "name": "Anthropic", "signOutError": "x".repeat(2000)}));
    let long = notes(&talk.heard());
    assert!(long.len() == 1 && long[0].0.chars().count() < 600, "{:?}", long.iter().map(|(text, _)| text.chars().count()).collect::<Vec<_>>());
    for odd in [json!(""), json!("   "), json!(5), json!(null), json!({"why": "x"})] {
        talk.update(json!({"sessionUpdate": "omp_logout_done", "providerId": "anthropic", "name": "Anthropic", "label": "home@example.com", "signOutError": odd.clone()}));
        let quiet = notes(&talk.heard());
        assert!(quiet.len() == 1 && !quiet[0].1, "{odd}: {quiet:?}");
    }
}

// ---- the bridge ----

#[test]
fn the_bridge_asks_for_the_accounts_of_each_provider_that_has_a_key_and_tells_the_list_when_the_last_answer_is_in() {
    let (mut bridge, providers_id) = reading();
    let (sent, told) = bridge.from_rpc(&reply(&providers_id, "get_login_providers", true, providers()));
    assert_eq!(types(&sent), vec!["get_logout_accounts", "get_logout_accounts"], "a provider omp has no key for has no account to ask of");
    assert_eq!(sent.iter().map(|line| command(line)["providerId"].as_str().unwrap_or_default().to_string()).collect::<Vec<_>>(), ["anthropic", "openai-codex"]);
    assert!(updates(&told, "omp_login_providers").is_empty(), "the providers are not the window's of the sign-in: {told:?}");
    assert!(updates(&told, "omp_logout_accounts").is_empty(), "no account is known yet: {told:?}");
    let asked = ids(&sent);
    let (more, told) = bridge.from_rpc(&reply(&asked[1], "get_logout_accounts", true, json!({"accounts": [{"credentialId": 31, "label": "me@example.com"}]})));
    assert!(more.is_empty() && updates(&told, "omp_logout_accounts").is_empty(), "one answer is still to come: {told:?}");
    let (more, told) = bridge.from_rpc(&reply(&asked[0], "get_logout_accounts", true, json!({"accounts": [{"credentialId": 11, "label": "work@example.com"}, {"credentialId": 12, "label": "home@example.com"}]})));
    assert!(more.is_empty(), "{more:?}");
    let listed = updates(&told, "omp_logout_accounts");
    assert_eq!(listed.len(), 1, "{told:?}");
    let rows: Vec<(&str, u64, &str)> =
        listed[0]["accounts"].as_array().unwrap().iter().map(|row| (row["providerId"].as_str().unwrap(), row["credentialId"].as_u64().unwrap(), row["label"].as_str().unwrap())).collect();
    assert_eq!(rows, [("openai-codex", 31, "me@example.com"), ("anthropic", 11, "work@example.com"), ("anthropic", 12, "home@example.com")]);
    assert_eq!(listed[0]["accounts"][1]["providerName"], "Anthropic (Claude Pro/Max)", "the name omp gave the provider goes with each of its accounts");
    assert!(listed[0].get("error").is_none(), "{}", listed[0]);
}

#[test]
fn a_refused_list_of_providers_is_told_with_omps_reason_and_no_account() {
    let (mut bridge, providers_id) = reading();
    let (sent, told) = bridge.from_rpc(&refusal(&providers_id, "get_login_providers", "Unknown command: get_login_providers"));
    assert!(sent.is_empty(), "{sent:?}");
    let listed = updates(&told, "omp_logout_accounts");
    assert_eq!(listed.len(), 1, "{told:?}");
    assert_eq!((listed[0]["accounts"].as_array().map(Vec::len), listed[0]["error"].as_str()), (Some(0), Some("Unknown command: get_login_providers")));
}

#[test]
fn an_omp_with_no_provider_it_has_a_key_for_tells_an_empty_list_and_no_error() {
    let (mut bridge, providers_id) = reading();
    let (sent, told) = bridge.from_rpc(&reply(&providers_id, "get_login_providers", true, json!({"providers": [{"id": "anthropic", "name": "A", "available": true, "authenticated": false}]})));
    assert!(sent.is_empty(), "{sent:?}");
    let listed = updates(&told, "omp_logout_accounts");
    assert_eq!(listed.len(), 1, "{told:?}");
    assert!(listed[0]["accounts"].as_array().is_some_and(Vec::is_empty) && listed[0].get("error").is_none(), "{}", listed[0]);
}

#[test]
fn the_providers_that_the_window_of_the_sign_in_asked_for_are_still_told_to_it_while_the_accounts_are_read() {
    let (mut bridge, _) = reading();
    let (_, told) = bridge.from_rpc(&reply("rpc_90", "get_login_providers", true, providers()));
    assert_eq!(updates(&told, "omp_login_providers").len(), 1, "a question of the other window is answered to it, as it was: {told:?}");
    assert!(updates(&told, "omp_logout_accounts").is_empty(), "{told:?}");
}

#[test]
fn a_second_reading_takes_the_place_of_the_first_and_the_late_answers_of_the_first_change_nothing() {
    let (mut bridge, first) = reading();
    let (sent, _) = bridge.from_rpc(&reply(&first, "get_login_providers", true, providers()));
    let early = ids(&sent);
    let (again, _) = bridge.from_engine(&notice("omp/logout_accounts", json!({})));
    let second = ids(&again).remove(0);
    let (_, told) = bridge.from_rpc(&reply(&early[0], "get_logout_accounts", true, json!({"accounts": [{"credentialId": 1, "label": "old"}]})));
    assert!(updates(&told, "omp_logout_accounts").is_empty(), "the answer of the reading that was given up is nobody's: {told:?}");
    let (sent, _) = bridge.from_rpc(&reply(&second, "get_login_providers", true, json!({"providers": [{"id": "anthropic", "authenticated": true}]})));
    let asked = ids(&sent);
    let (_, told) = bridge.from_rpc(&reply(&asked[0], "get_logout_accounts", true, json!({"accounts": [{"credentialId": 2, "label": "new"}]})));
    let listed = updates(&told, "omp_logout_accounts");
    assert_eq!(listed.len(), 1, "{told:?}");
    assert_eq!(listed[0]["accounts"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_pick_sends_logout_with_the_provider_and_the_number_of_the_account() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 12, "name": "Anthropic", "label": "home@example.com"})));
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(types(&sent), vec!["logout"]);
    let frame = command(&sent[0]);
    assert_eq!((frame["providerId"].as_str(), frame["credentialId"].as_u64()), (Some("anthropic"), Some(12)), "the number goes as a number, as omp reads it: {frame}");
}

#[test]
fn a_pick_that_names_no_provider_or_no_number_sends_nothing() {
    for params in [json!({"credentialId": 12}), json!({"providerId": "  ", "credentialId": 12}), json!({"providerId": "anthropic"}), json!({"providerId": "anthropic", "credentialId": "12"}), json!({})] {
        let mut bridge = OmpRpcBridge::new();
        let (sent, told) = bridge.from_engine(&notice("omp/logout", params.clone()));
        assert!(sent.is_empty() && told.is_empty(), "{params}: {sent:?} {told:?}");
    }
}

#[test]
fn a_sign_out_that_worked_reads_the_models_again_and_tells_the_engine_which_account_and_what_remains() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "openai-codex", "credentialId": 31, "name": "Codex", "label": "me@example.com"})));
    let id = ids(&sent).remove(0);
    let (sent, told) = bridge.from_rpc(&reply(&id, "logout", true, json!({"remainingSource": "environment variable OPENAI_API_KEY"})));
    assert_eq!(types(&sent), vec!["get_available_models"], "a sign-out takes models away");
    let ended = updates(&told, "omp_logout_done");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert_eq!((ended[0]["providerId"].as_str(), ended[0]["name"].as_str(), ended[0]["label"].as_str()), (Some("openai-codex"), Some("Codex"), Some("me@example.com")));
    assert_eq!(ended[0]["remaining"], "environment variable OPENAI_API_KEY");
    assert!(ended[0].get("error").is_none(), "{}", ended[0]);
}

#[test]
fn a_sign_out_that_left_nothing_remaining_says_none() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 12, "name": "Anthropic", "label": "home@example.com"})));
    let id = ids(&sent).remove(0);
    let (_, told) = bridge.from_rpc(&reply(&id, "logout", true, json!({})));
    let ended = updates(&told, "omp_logout_done");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert!(ended[0].get("remaining").is_none() && ended[0].get("error").is_none() && ended[0].get("signOutError").is_none(), "{}", ended[0]);
}

#[test]
fn a_sign_out_that_the_provider_could_not_confirm_carries_omps_words_to_the_engine_and_still_reads_the_models_again() {
    // The stand-in answer holds the key that omp 19.4.1 adds (`signOutError`, b4772): the account is gone from omp, so the models are read again, and the reason goes on to the engine. It is
    // the program's answer and nothing of any credential: this reads no file and asks nobody.
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 12, "name": "Anthropic", "label": "home@example.com"})));
    let id = ids(&sent).remove(0);
    let (sent, told) = bridge.from_rpc(&reply(&id, "logout", true, json!({"signOutError": "the provider timed out"})));
    assert_eq!(types(&sent), vec!["get_available_models"], "a sign-out takes models away, confirmed or not");
    let ended = updates(&told, "omp_logout_done");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert_eq!(ended[0]["signOutError"], "the provider timed out");
    assert!(ended[0].get("error").is_none(), "the sign-out itself went well: {}", ended[0]);
    // A refusal has no such reason of its own to carry (omp's `error` says it), and an answer whose key is empty or no words carries none.
    let (sent, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 13, "name": "Anthropic", "label": "work@example.com"})));
    let id = ids(&sent).remove(0);
    let (_, told) = bridge.from_rpc(&refusal(&id, "logout", "Credential 13 is not stored for anthropic"));
    assert!(updates(&told, "omp_logout_done")[0].get("signOutError").is_none(), "{told:?}");
    for odd in [json!(""), json!(5), json!(null)] {
        let (sent, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 14, "name": "Anthropic", "label": "x"})));
        let id = ids(&sent).remove(0);
        let (_, told) = bridge.from_rpc(&reply(&id, "logout", true, json!({"signOutError": odd.clone()})));
        assert!(updates(&told, "omp_logout_done")[0].get("signOutError").is_none(), "{odd}: {told:?}");
    }
}

#[test]
fn a_sign_out_that_failed_tells_omps_reason_and_changes_no_list() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 12, "name": "Anthropic", "label": "home@example.com"})));
    let id = ids(&sent).remove(0);
    let (sent, told) = bridge.from_rpc(&refusal(&id, "logout", "Credential 12 is not stored for anthropic"));
    assert!(sent.is_empty(), "no model was taken away: {sent:?}");
    let ended = updates(&told, "omp_logout_done");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert_eq!(ended[0]["error"], "Credential 12 is not stored for anthropic");
}

#[test]
fn a_sign_out_that_the_window_did_not_begin_is_told_to_nobody() {
    // A `logout` answer that no window asked for only reads the models again, and a failed one says nothing.
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_rpc(&reply("rpc_9", "logout", true, json!({"remainingSource": "env"})));
    assert_eq!(types(&sent), vec!["get_available_models"]);
    assert!(updates(&told, "omp_logout_done").is_empty(), "{told:?}");
    let (sent, told) = bridge.from_rpc(&refusal("rpc_9", "logout", "no such credential"));
    assert!(sent.is_empty() && told.is_empty(), "{sent:?} {told:?}");
}

#[test]
fn two_sign_outs_at_once_are_told_each_for_its_own_account() {
    let mut bridge = OmpRpcBridge::new();
    let (first, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 11, "name": "Anthropic", "label": "work@example.com"})));
    let (second, _) = bridge.from_engine(&notice("omp/logout", json!({"providerId": "anthropic", "credentialId": 12, "name": "Anthropic", "label": "home@example.com"})));
    let (first, second) = (ids(&first).remove(0), ids(&second).remove(0));
    let (_, told) = bridge.from_rpc(&reply(&second, "logout", true, json!({})));
    assert_eq!(updates(&told, "omp_logout_done")[0]["label"], "home@example.com");
    let (_, told) = bridge.from_rpc(&reply(&first, "logout", true, json!({})));
    assert_eq!(updates(&told, "omp_logout_done")[0]["label"], "work@example.com");
}
