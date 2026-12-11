//! The permission that an agent asks, held against the answers that it offered when it asked. A person answers a permission with a card: `Allow`, `Reject` and at most one `Always allow` where
//! those are the three answers that the agent offered, and a list of every one of them where it offered another (`ask_card::plan_of`), so that no answer of the agent's is lost on the way.
//! Each permission that a recording of the tree holds (the agent's own `session/request_permission`, once for each distinct list of answers) is told to a Thread of its agent, and what the
//! window is told and what its card draws is held to the recording: the answers are the agent's, in its order and its words, each is a button or a row, each sends the id that the agent
//! gave it, a button never sends an answer of another sort than its own, and an ask that offers nothing is answered `cancelled` and put to nobody. The agents that no recording holds an
//! ask of are named in `UNSEEN`, with the reason, so that the first recording of one is a red test that says to take it out.

use super::kit::*;
use super::*;
use crate::chat_ui::ask_card::{spec_of, Foot, Spec};
use crate::vendors::VendorId;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The agents of which no recording of the tree holds a permission, and what is known of why: where an agent asks another way, the way is said.
const UNSEEN: [(VendorId, &str); 5] = [
    (VendorId::Codex, "none of its recordings holds a `session/request_permission`"),
    (VendorId::Omp, "it asks through its own screen protocol (its Ask dialog, `src/tsp.rs`), which the Thread draws as the permission card"),
    (VendorId::Pi, "its adapter asks as select, confirm and input dialogs (`pi-ui-*`), which are questions and not permissions"),
    (VendorId::OpenCode, "none of its recordings holds a `session/request_permission`"),
    (VendorId::Dsh, "none of its recordings holds a `session/request_permission`"),
];

/// One permission that an agent asked in a recording.
struct Asked {
    agent: VendorId,
    /// Where it stands, for the words of a fault.
    at: String,
    params: Value,
    /// The answers it offered: the id, the name and the kind, as the agent wrote them.
    offered: Vec<(String, String, String)>,
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "jsonl") {
            out.push(path);
        }
    }
}

/// The agent whose recording a file is: its name begins with the agent's key (`claude-2026-12-10-permission.jsonl`), or its folder is the agent's (`traces/grok/`).
fn agent_of(path: &Path) -> Option<VendorId> {
    let word = path.file_stem()?.to_str()?.split(['-', '_', '.']).next()?;
    let folder = path.parent()?.file_name()?.to_str()?;
    VendorId::ALL.iter().copied().find(|agent| agent.spec().key == word || agent.spec().key == folder)
}

/// The `params` of every `session/request_permission` that the agent sent in a recording (a trace holds the agent's side only; a capture or a wire marks it `<`).
fn asks_in(text: &str) -> Vec<Value> {
    text.lines()
        .filter(|raw| raw.contains("request_permission"))
        .filter_map(|raw| {
            let outer: Value = serde_json::from_str(&raw.replace("<removed>", "null")).ok()?;
            let message = match outer.get("line").and_then(Value::as_str) {
                Some(inner) if outer.get("d").and_then(Value::as_str) == Some("<") => serde_json::from_str::<Value>(&inner.replace("<removed>", "null")).ok()?,
                Some(_) => return None,
                None => outer,
            };
            (message["method"] == "session/request_permission").then(|| message["params"].clone())
        })
        .collect()
}

/// Every distinct list of answers that an agent offered in the tree, with where it stood first, and the files that hold an ask that no agent owns.
fn asked_in_the_tree() -> (Vec<Asked>, Vec<String>) {
    let root = crate::testkit::tree::root();
    let mut files = Vec::new();
    for folder in ["src/acp/tests/captures", "src/acp/tests/wires", "src/vendors/traces"] {
        collect(&root.join(folder), &mut files);
    }
    files.sort();
    let (mut found, mut faults): (Vec<Asked>, Vec<String>) = (Vec::new(), Vec::new());
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        if !text.contains("request_permission") {
            continue;
        }
        let shown = path.strip_prefix(root).unwrap_or(&path).display().to_string();
        let asks = asks_in(&text);
        if asks.is_empty() {
            continue;
        }
        let Some(agent) = agent_of(&path) else {
            faults.push(format!("{shown}: holds an ask and its name is no agent's key"));
            continue;
        };
        for params in asks {
            let text_of = |option: &Value, key: &str| option.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
            let offered: Vec<(String, String, String)> =
                params["options"].as_array().map(|options| options.iter().map(|option| (text_of(option, "optionId"), text_of(option, "name"), text_of(option, "kind"))).collect()).unwrap_or_default();
            if !found.iter().any(|seen| seen.agent == agent && seen.offered == offered) {
                found.push(Asked { agent, at: shown.clone(), params, offered });
            }
        }
    }
    (found, faults)
}

/// The word that the protocol has for what an answer does, and `other` for a kind that it has no word for.
fn way_word(kind: &str) -> &'static str {
    match kind {
        "allow_once" => "allow_once",
        "allow_always" => "allow_always",
        "reject_once" => "reject_once",
        "reject_always" => "reject_always",
        _ => "other",
    }
}

/// A Thread of the agent, told the ask: the Thread, the id of the request, and what the window heard.
fn put(asked: &Asked) -> (Thread, u64, Vec<chat::Event>) {
    let canon = CANON.iter().find(|shape| shape.agent == asked.agent).expect("every agent has a canonical start");
    let mut thread = begin(asked.agent, &Recording::read(canon.file));
    let mut params = asked.params.clone();
    params["sessionId"] = json!("s1");
    thread.talk.hears(json!({"jsonrpc": "2.0", "id": 9000, "method": "session/request_permission", "params": params}));
    let told = thread.hear();
    (thread, 9000, told)
}

/// The ask that the window was told: its number, what it is, the answers and their shape.
fn ask_told(told: &[chat::Event]) -> Option<(u64, chat::AskKind, Vec<String>, chat::Shape)> {
    told.iter().find_map(|event| match event {
        chat::Event::Ask { id, what, offers, shape, .. } => Some((*id, *what, offers.clone(), shape.clone())),
        _ => None,
    })
}

/// What the card draws for the ask, as a window that heard it draws it.
fn card_of(told: &[chat::Event], kind: &str) -> Spec {
    let mut log = chat::ChatLog::default();
    log.apply(chat::Event::Hello { who: "Agent".into(), cwd: "/work".into(), ready: true, session: None });
    for event in told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })) {
        log.apply(event.clone());
    }
    let ask = log.asked().expect("the ask waits for an answer");
    spec_of(ask, kind, None, None)
}

/// The offers that a card can send: its buttons and its rows.
fn reach(spec: &Spec) -> BTreeSet<usize> {
    let mut reach: BTreeSet<usize> = spec.rows.iter().map(|row| row.offer).collect();
    if let Foot::Permit { allow, reject, always } = &spec.foot {
        reach.insert(allow.offer);
        reach.extend(reject.iter().map(|verb| verb.offer));
        reach.extend(always.iter().filter_map(|always| always.offer));
    }
    reach
}

#[test]
fn every_answer_an_agent_offers_to_a_permission_is_a_button_or_a_row_and_sends_the_id_it_gave() {
    let (asks, mut faults) = asked_in_the_tree();
    let mut agents: BTreeSet<&'static str> = BTreeSet::new();
    let mut buttons = 0;
    let mut lists = 0;
    for asked in &asks {
        let name = asked.agent.spec().display_name;
        agents.insert(name);
        let here = format!("{name} ({})", asked.at.rsplit('/').next().unwrap_or(&asked.at));
        let (_, _, told) = put(asked);
        let Some((_, what, offers, shape)) = ask_told(&told) else {
            faults.push(format!("{here}: the Thread told its window nothing of an ask that offered {:?}", asked.offered));
            continue;
        };
        let names: Vec<&str> = asked.offered.iter().map(|(_, name, _)| if name.is_empty() { "?" } else { name.as_str() }).collect();
        if what != chat::AskKind::Permission || offers != names {
            faults.push(format!("{here}: the window is told a {what:?} with the answers {offers:?} and the agent offered {names:?}"));
        }
        let ways: Vec<&str> = asked.offered.iter().map(|(_, _, kind)| way_word(kind)).collect();
        if shape.ways != ways {
            faults.push(format!("{here}: the window is told what the answers do as {:?} and the agent's kinds are {ways:?}", shape.ways));
        }
        let kind = asked.params["toolCall"]["kind"].as_str().unwrap_or_default();
        let spec = card_of(&told, kind);
        let reach = reach(&spec);
        let all: BTreeSet<usize> = (0..offers.len()).collect();
        if reach != all {
            faults.push(format!("{here}: the card can send {reach:?} of the {} answers that the agent offered", offers.len()));
        }
        if let Foot::Permit { allow, reject, always } = &spec.foot {
            buttons += 1;
            let way_at = |offer: usize| ways.get(offer).copied().unwrap_or("none");
            let has_allow_once = ways.contains(&"allow_once");
            if !(way_at(allow.offer) == "allow_once" || (!has_allow_once && way_at(allow.offer) == "allow_always")) {
                faults.push(format!("{here}: the Allow button sends an answer that is {:?}", way_at(allow.offer)));
            }
            if let Some(reject) = reject
                && !way_at(reject.offer).starts_with("reject")
            {
                faults.push(format!("{here}: the Reject button sends an answer that is {:?}", way_at(reject.offer)));
            }
            if let Some(offer) = always.as_ref().and_then(|always| always.offer)
                && way_at(offer) != "allow_always"
            {
                faults.push(format!("{here}: the Always allow button sends an answer that is {:?}", way_at(offer)));
            }
        } else {
            lists += 1;
        }
        // Each answer sends the id that the agent gave it, and the request that it answers.
        for (at, (id, _, _)) in asked.offered.iter().enumerate() {
            let (mut thread, request, told) = put(asked);
            let Some((ask, ..)) = ask_told(&told) else { continue };
            thread.talk.says(chat::Input::Answer { ask, choice: Some(at) });
            let sent = thread.talk.sent.iter().rev().find(|message| message["id"] == request && message.get("result").is_some()).cloned();
            let wanted = json!({"outcome": "selected", "optionId": id});
            if sent.as_ref().map(|message| &message["result"]["outcome"]) != Some(&wanted) {
                faults.push(format!("{here}: the answer {:?} was sent to the agent as {:?}, and its id is {id:?}", names[at], sent.map(|message| message["result"].clone())));
            }
        }
    }
    let unseen: BTreeSet<&'static str> = UNSEEN.iter().map(|(agent, _)| agent.spec().display_name).collect();
    for name in agents.intersection(&unseen) {
        faults.push(format!("{name}: a recording holds an ask of it now, and `UNSEEN` still names it"));
    }
    for agent in VendorId::ALL {
        let name = agent.spec().display_name;
        if !agents.contains(name) && !unseen.contains(name) {
            faults.push(format!("{name}: no recording holds an ask of it, and `UNSEEN` does not name it"));
        }
    }
    no_faults(faults, "a permission card that does not offer what the agent offered");
    assert!(asks.len() >= 15, "only {} distinct asks were read", asks.len());
    assert!(buttons >= 5 && lists >= 3, "{buttons} cards with buttons and {lists} with a list were drawn: the tree should hold both");
}

#[test]
fn an_ask_that_offers_nothing_is_answered_cancelled_and_put_to_nobody_by_every_agent() {
    let mut faults = Vec::new();
    for shape in &CANON {
        let asked = Asked { agent: shape.agent, at: shape.file.to_string(), params: json!({"toolCall": {"toolCallId": "T1", "title": "Run a command", "kind": "execute"}, "options": []}), offered: Vec::new() };
        let (thread, request, told) = put(&asked);
        let name = thread.name();
        if ask_told(&told).is_some() {
            faults.push(format!("{name}: an ask with no answer to choose from was put to the person"));
        }
        let sent = thread.talk.sent.iter().rev().find(|message| message["id"] == request && message.get("result").is_some()).cloned();
        if sent.as_ref().map(|message| &message["result"]["outcome"]) != Some(&json!({"outcome": "cancelled"})) {
            faults.push(format!("{name}: an ask with no answer to choose from was answered {:?}", sent.map(|message| message["result"].clone())));
        }
    }
    no_faults(faults, "an ask that offers nothing");
}
