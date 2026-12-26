//! Signing in to omp from the Thread over its RPC (`get_login_providers` and `login`): what the bridge sends, what it tells the engine of the answers and of
//! the link that omp opens a sign-in with, and what the engine says to the window and in the Thread. omp's own words of the two commands are in
//! `rpc-types.ts` and `rpc-mode.ts` of 18.6.1 (the `login` case of the switch), which the frames here are copies of; nothing here runs omp.

use super::*;
use crate::acp::omp_rpc::{OmpRpcBridge, RpcCommand, parse_command};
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

fn answer(command: &str, success: bool, data: Value) -> String {
    json!({"id": "rpc_9", "type": "response", "command": command, "success": success, "data": data}).to_string()
}

fn failure(command: &str, why: &str) -> String {
    json!({"id": "rpc_9", "type": "response", "command": command, "success": false, "error": why}).to_string()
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
        {"id": "cloudflare", "name": "Cloudflare", "available": false, "authenticated": false},
    ]})
}

fn open_url_frame(url: &str, launch: Option<&str>, instructions: Option<&str>) -> String {
    let mut frame = json!({"type": "extension_ui_request", "id": "ui_1", "method": "open_url", "url": url});
    if let Some(launch) = launch {
        frame["launchUrl"] = json!(launch);
    }
    if let Some(words) = instructions {
        frame["instructions"] = json!(words);
    }
    frame.to_string()
}

/// A bridge that was asked to sign in to `provider`, and the lines it sent.
fn signing_in(provider: &str, name: &str) -> (OmpRpcBridge, Vec<String>) {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&notice("omp/login", json!({"providerId": provider, "name": name})));
    assert!(told.is_empty(), "{told:?}");
    (bridge, sent)
}

#[test]
fn the_two_commands_are_written_as_omp_reads_them() {
    let list = RpcCommand::GetLoginProviders;
    assert_eq!(serde_json::to_value(&list).unwrap(), json!({"type": "get_login_providers"}));
    assert_eq!(list.kind_name(), "get_login_providers");
    let login = RpcCommand::Login { provider_id: "github-copilot".into() };
    assert_eq!(serde_json::to_value(&login).unwrap(), json!({"type": "login", "providerId": "github-copilot"}));
    assert_eq!(login.kind_name(), "login");
    for sent in [list, login] {
        let framed = sent.clone().into_frame("req_3").to_json_line();
        let back = parse_command(&framed).unwrap_or_else(|| panic!("{framed} is read back"));
        assert_eq!((back.id.as_deref(), back.command), (Some("req_3"), sent));
    }
}

// ---- the engine: the window asks, and what comes back reaches the window ----

#[test]
fn a_window_of_providers_that_opens_has_omp_asked_for_them() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::ReadLoginProviders);
    assert_eq!(talk.sent.len(), before + 1);
    assert_eq!(talk.sent.last().expect("the engine tells omp's bridge")["method"], "omp/login_providers");
}

#[test]
fn a_pick_in_it_tells_omp_to_sign_in_and_says_so_in_the_thread() {
    let mut talk = omp_thread();
    let before = talk.sent.len();
    talk.says(chat::Input::SignIn { provider: "github-copilot".into(), name: "GitHub Copilot".into() });
    assert_eq!(talk.sent.len(), before + 1);
    let asked = talk.sent.last().expect("the engine tells omp's bridge");
    assert_eq!((asked["method"].as_str(), asked["params"]["providerId"].as_str(), asked["params"]["name"].as_str()), (Some("omp/login"), Some("github-copilot"), Some("GitHub Copilot")));
    let said: Vec<String> = talk.heard().into_iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text), _ => None }).collect();
    assert_eq!(said, ["Signing in to GitHub Copilot\u{2026}"], "the person is told at once that the pick did something");
}

#[test]
fn an_agent_that_is_not_omp_has_no_provider_to_read_and_no_sign_in_to_begin() {
    let mut plain = Talk::new(chatty());
    plain.up();
    plain.heard();
    let before = plain.sent.len();
    plain.says(chat::Input::ReadLoginProviders);
    plain.says(chat::Input::SignIn { provider: "anthropic".into(), name: "Anthropic".into() });
    assert_eq!(plain.sent.len(), before, "{:?}", plain.sent.last());
    assert!(plain.heard().is_empty(), "the window is told nothing either");
}

#[test]
fn the_providers_that_omp_listed_reach_the_window_as_they_are_and_a_failed_reading_as_its_reason() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_login_providers", "providers": providers()["providers"]}));
    let told = talk.heard();
    let listed = told.iter().find_map(|event| match event { chat::Event::LoginProviders { providers, error } => Some((providers.clone(), error.clone())), _ => None });
    let (listed, error) = listed.expect("the window is told the providers");
    assert_eq!(error, None);
    assert_eq!(listed.iter().map(|p| (p.id.as_str(), p.name.as_str(), p.available, p.authenticated)).collect::<Vec<_>>(), [
        ("anthropic", "Anthropic (Claude Pro/Max)", true, true),
        ("github-copilot", "GitHub Copilot", true, false),
        ("cloudflare", "Cloudflare", false, false),
    ]);
    talk.update(json!({"sessionUpdate": "omp_login_providers", "providers": [], "error": "Unknown command: get_login_providers"}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::LoginProviders { providers, error: Some(why) } if providers.is_empty() && why == "Unknown command: get_login_providers")), "{told:?}");
}

#[test]
fn the_link_of_a_sign_in_is_opened_and_said_with_the_words_omp_gave_with_it() {
    let mut talk = omp_thread();
    talk.update(json!({
        "sessionUpdate": "omp_login_link", "providerId": "github-copilot", "name": "GitHub Copilot",
        "url": "https://github.com/login/device", "instructions": "Enter code: ABCD-1234",
    }));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::OpenUrl { url } if url == "https://github.com/login/device")), "{told:?}");
    let notes: Vec<String> = told.iter().filter_map(|event| match event { chat::Event::Note { text, bad: false } => Some(text.clone()), _ => None }).collect();
    assert_eq!(notes.len(), 1, "{told:?}");
    assert!(notes[0].contains("GitHub Copilot") && notes[0].contains("https://github.com/login/device") && notes[0].contains("Enter code: ABCD-1234"), "{}", notes[0]);
}

#[test]
fn an_address_that_is_not_a_plain_web_address_is_said_and_never_opened() {
    for url in ["file:///etc/passwd", "javascript:alert(1)", "shortcuts://run-shortcut?name=x", "https://good.example@evil.example/", "https://exa mple.com/"] {
        let mut talk = omp_thread();
        talk.update(json!({"sessionUpdate": "omp_login_link", "providerId": "p", "name": "P", "url": url}));
        let told = talk.heard();
        assert!(!told.iter().any(|event| matches!(event, chat::Event::OpenUrl { .. })), "{url}: {told:?}");
        assert!(told.iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })), "the person is told that it was not opened, {url}: {told:?}");
    }
}

#[test]
fn the_end_of_a_sign_in_is_a_note_that_says_how_it_went() {
    let mut talk = omp_thread();
    talk.update(json!({"sessionUpdate": "omp_login_done", "providerId": "anthropic", "name": "Anthropic"}));
    let told = talk.heard();
    assert!(told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: false } if text == "Signed in to Anthropic.")), "{told:?}");
    talk.update(json!({"sessionUpdate": "omp_login_done", "providerId": "cloudflare", "name": "Cloudflare", "error": "Provider 'cloudflare' requires secret input, which is not supported in RPC mode. Use the terminal UI to log in."}));
    let told = talk.heard();
    assert!(
        told.iter().any(|event| matches!(event, chat::Event::Note { text, bad: true } if text.starts_with("Signing in to Cloudflare failed: ") && text.contains("Use the terminal UI to log in"))),
        "omp's own reason is said whole: {told:?}"
    );
}

// ---- the bridge ----

#[test]
fn the_bridge_asks_omp_for_the_providers_when_the_engine_asks() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_engine(&notice("omp/login_providers", json!({})));
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(types(&sent), vec!["get_login_providers"]);
}

#[test]
fn the_answer_with_the_providers_is_told_to_the_engine_as_one_update() {
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_rpc(&answer("get_login_providers", true, providers()));
    assert!(sent.is_empty(), "nothing goes back to omp: {sent:?}");
    let listed = updates(&told, "omp_login_providers");
    assert_eq!(listed.len(), 1, "{told:?}");
    assert_eq!(listed[0]["providers"], providers()["providers"]);
    assert!(listed[0].get("error").is_none(), "{}", listed[0]);
}

#[test]
fn a_refused_list_is_told_with_omps_reason_and_no_provider() {
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&failure("get_login_providers", "Unknown command: get_login_providers"));
    let listed = updates(&told, "omp_login_providers");
    assert_eq!(listed.len(), 1, "{told:?}");
    assert_eq!((listed[0]["providers"].as_array().map(Vec::len), listed[0]["error"].as_str()), (Some(0), Some("Unknown command: get_login_providers")));
}

#[test]
fn a_sign_in_sends_login_with_the_provider_and_a_second_one_waits_for_the_first() {
    let (mut bridge, sent) = signing_in("github-copilot", "GitHub Copilot");
    assert_eq!(types(&sent), vec!["login"]);
    assert_eq!(command(&sent[0])["providerId"], "github-copilot");
    // omp answers `login` when the sign-in is over, which may be minutes later: another one meanwhile is not sent, and says why.
    let (again, told) = bridge.from_engine(&notice("omp/login", json!({"providerId": "anthropic", "name": "Anthropic"})));
    assert!(again.is_empty(), "{again:?}");
    let ended = updates(&told, "omp_login_done");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert_eq!((ended[0]["providerId"].as_str(), ended[0]["name"].as_str()), (Some("anthropic"), Some("Anthropic")));
    assert!(ended[0]["error"].as_str().is_some_and(|why| why.contains("still waiting")), "{}", ended[0]);
}

#[test]
fn the_link_that_omp_opens_a_sign_in_with_is_the_sign_ins_and_not_talk() {
    let (mut bridge, _) = signing_in("github-copilot", "GitHub Copilot");
    let (sent, told) = bridge.from_rpc(&open_url_frame("https://github.com/login/device", Some("http://127.0.0.1:1455/launch"), Some("Enter code: ABCD-1234")));
    assert!(sent.is_empty(), "{sent:?}");
    let links = updates(&told, "omp_login_link");
    assert_eq!(links.len(), 1, "{told:?}");
    // omp also gives a short loopback address for a terminal that cuts a long one (`launchUrl`): a Thread does not cut it, so it is not carried.
    assert_eq!(
        (links[0]["providerId"].as_str(), links[0]["name"].as_str(), links[0]["url"].as_str(), links[0]["instructions"].as_str()),
        (Some("github-copilot"), Some("GitHub Copilot"), Some("https://github.com/login/device"), Some("Enter code: ABCD-1234"))
    );
    assert!(links[0].get("launchUrl").is_none(), "{}", links[0]);
    assert!(updates(&told, "open_url").is_empty(), "it is not also a plain note: {told:?}");
}

#[test]
fn a_link_that_no_sign_in_asked_for_stays_a_note_and_is_never_opened() {
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&open_url_frame("https://example.com/docs", None, None));
    assert!(updates(&told, "omp_login_link").is_empty(), "{told:?}");
    assert_eq!(updates(&told, "open_url").len(), 1, "what it was before: a note with the address: {told:?}");
}

#[test]
fn a_sign_in_that_worked_reads_the_models_again_and_tells_the_engine_so() {
    let (mut bridge, login) = signing_in("anthropic", "Anthropic");
    let id = command(&login[0])["id"].as_str().unwrap().to_owned();
    let (late, stale) = bridge.from_rpc(&answer("login", true, json!({"providerId": "previous"})).replace("rpc_9", "rpc_0"));
    assert!(late.is_empty());
    assert!(updates(&stale, "omp_login_done").is_empty());
    let (sent, told) = bridge.from_rpc(&answer("login", true, json!({"providerId": "anthropic"})).replace("rpc_9", &id));
    assert_eq!(types(&sent), vec!["get_available_models"], "a sign-in adds models");
    let ended = updates(&told, "omp_login_done");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert_eq!((ended[0]["providerId"].as_str(), ended[0]["name"].as_str()), (Some("anthropic"), Some("Anthropic")));
    assert!(ended[0].get("error").is_none(), "{}", ended[0]);
    // It is over: the next one is sent.
    let (next, _) = bridge.from_engine(&notice("omp/login", json!({"providerId": "github-copilot", "name": "GitHub Copilot"})));
    assert_eq!(types(&next), vec!["login"]);
}

#[test]
fn a_sign_in_that_failed_tells_omps_reason_changes_no_list_and_lets_the_next_one_go() {
    let (mut bridge, login) = signing_in("cloudflare", "Cloudflare");
    let id = command(&login[0])["id"].as_str().unwrap().to_owned();
    let (sent, told) = bridge.from_rpc(&failure("login", "Provider 'cloudflare' requires secret input, which is not supported in RPC mode. Use the terminal UI to log in.").replace("rpc_9", &id));
    assert!(sent.is_empty(), "no models were added: {sent:?}");
    let ended = updates(&told, "omp_login_done");
    assert_eq!(ended.len(), 1, "{told:?}");
    assert!(ended[0]["error"].as_str().is_some_and(|why| why.contains("Use the terminal UI to log in")), "{}", ended[0]);
    let (next, _) = bridge.from_engine(&notice("omp/login", json!({"providerId": "anthropic", "name": "Anthropic"})));
    assert_eq!(types(&next), vec!["login"]);
}

#[test]
fn a_sign_in_that_the_window_did_not_begin_is_told_to_nobody() {
    // As it was before: a `login` answer that no window asked for only reads the models again, and a failed one says nothing.
    let mut bridge = OmpRpcBridge::new();
    let (sent, told) = bridge.from_rpc(&answer("login", true, json!({"providerId": "anthropic"})));
    assert_eq!(types(&sent), vec!["get_available_models"]);
    assert!(updates(&told, "omp_login_done").is_empty(), "{told:?}");
    let (sent, told) = bridge.from_rpc(&failure("login", "cancelled"));
    assert!(sent.is_empty() && told.is_empty(), "{sent:?} {told:?}");
}

#[test]
fn the_code_that_omp_asks_for_after_the_link_is_a_question_of_the_thread() {
    // omp's `input` request is the pasted code of a flow with no loopback: the Thread's ordinary question, kept, and a secret one masked.
    let (mut bridge, _) = signing_in("anthropic", "Anthropic");
    let (_, link) = bridge.from_rpc(&open_url_frame("https://claude.ai/oauth/authorize?code=true", None, None));
    assert_eq!(updates(&link, "omp_login_link").len(), 1);
    let ask = json!({"type": "extension_ui_request", "id": "ui_2", "method": "input", "title": "Paste the authorization code (or full redirect URL):", "placeholder": "code"}).to_string();
    let (sent, told) = bridge.from_rpc(&ask);
    assert!(sent.is_empty(), "{sent:?}");
    let asked: Vec<&Value> = told
        .iter()
        .filter_map(|message| match message {
            Message::Request { method, params, .. } if method == "elicitation/create" => Some(params),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 1, "the engine is asked the question: {told:?}");
    assert!(asked[0]["message"].as_str().is_some_and(|words| words.contains("Paste the authorization code")), "{}", asked[0]);
}
