//! `cursio doctor --agents`, the part that is of THIS computer: how each agent stands here, the six facts that the Agents page shows under a row
//! (`agents_health`, `build231_agents_page_health`), for a person or an agent that has no window to look at.
//!
//! The document of the cards (`cards.rs`) is the same on every computer that runs the same build; this part is not, so it stands beside the
//! document and does not change it (`"health"` is one more key of the JSON, and a table of lines after the cards in the text). It is read only: files and
//! folders are looked at, no agent is run, nothing asks the network, and no path of the person's is printed: a fix is told as the card's own
//! words for it (`Fix::says`), and a folder that a fix would open is named as `its folder`.

use super::cards;
use crate::agents_health::{self, Fact, Grade, Health, Where};
use crate::vendors::pi::{self, Route};
use crate::vendors::{VendorId, VendorSpec};
use serde_json::{Value, json};

/// The six facts of every agent, in the order of the Settings Agents page, as this computer shows them now.
pub fn read() -> Vec<Health> {
    read_in(&here(), cfg!(windows))
}

/// Where the agents of this computer are looked for: the person's own folders, with what the last look at the agents found told where that look is made (with a
/// repository told, or in a person's own run: `update_check::agents_half_runs`). `read` and the Diagnostics page of the settings (`standing`) look in the same places.
pub fn here() -> Where {
    let (config, _) = crate::config::Config::load();
    let updates = config.check_updates() && crate::update_check::agents_half_runs(crate::update_check::release_repo().is_some(), crate::update_check::own_run());
    Where::here(updates)
}

/// The same for the places that are given (a test gives its own home) and whether this is a Windows computer.
pub fn read_in(place: &Where, windows: bool) -> Vec<Health> {
    agents_health::read_all(place).into_iter().map(|(id, found)| agents_health::judge(id.spec(), &found, windows)).collect()
}

/// What a fact offers to do, in the word of the JSON, or null.
fn fix_key(fact: &Fact) -> Value {
    fact.fix.as_ref().map_or(Value::Null, |fix| json!(fix.key()))
}

/// The road that a Thread of an agent takes here and where the word that picked it was said, for the one agent that has two roads (pi); none for any other. `env` is the word of the
/// environment and `setting` the config's `route`: what the Thread's start reads (`pi::route_here`).
pub fn road_of(card: &VendorSpec, env: Option<&str>, setting: Option<&str>) -> Option<(Route, &'static str)> {
    (card.id == VendorId::Pi).then(|| (pi::route_chosen(env, setting), pi::route_source(env, setting)))
}

/// The road of an agent on this computer, read as the start of a Thread reads it. The config is read only for the agent that has two roads.
fn road_here(card: &VendorSpec) -> Option<(Route, &'static str)> {
    if card.id != VendorId::Pi {
        return None;
    }
    let env = std::env::var(pi::ROUTE_ENV).ok();
    road_of(card, env.as_deref(), crate::config::Config::load().0.pi_route_setting())
}

/// What the table says beside the name of an agent that has two roads: the one that is on, and why it is.
fn road_words((route, by): (Route, &str)) -> String {
    let from = match by {
        "environment" => format!("set by {}", pi::ROUTE_ENV),
        "config" => "set in the config".to_string(),
        _ => "the default".to_string(),
    };
    format!("  (Thread road: {}, {from})", route.key())
}

/// The facts as JSON: for each agent its key, the kind of its worst fact, and for each of the six facts the grade, the words that say it and the fix that it
/// offers; and `road`, which of its two roads a Thread of it takes here and where that was said, null for an agent with one road. No path.
pub fn json_of(health: &[Health]) -> Value {
    json_with_roads(health, &road_here)
}

/// `json_of` with the roads given (a test gives its own).
pub fn json_with_roads(health: &[Health], roads: &dyn Fn(&VendorSpec) -> Option<(Route, &'static str)>) -> Value {
    json!(health
        .iter()
        .map(|one| {
            json!({
                "agent": one.vendor.spec().key,
                "worst": one.worst().map_or(Value::Null, |fact| json!(fact.kind.key())),
                "road": roads(one.vendor.spec()).map_or(Value::Null, |(route, by)| json!({"on": route.key(), "by": by})),
                "facts": one.facts.iter().map(|fact| json!({
                    "kind": fact.kind.key(),
                    "grade": fact.grade.word(),
                    "words": fact.line(),
                    "fix": fix_key(fact),
                })).collect::<Vec<_>>(),
            })
        })
        .collect::<Vec<_>>())
}

/// The line of one fact: its name, how it stands, the words, and where there is a fix what to do by hand (the window's button does it).
fn line_of(card: &VendorSpec, fact: &Fact) -> String {
    let by_hand = match (&fact.fix, &fact.grade) {
        (Some(fix), Grade::Attention(_) | Grade::Missing(_)) => format!("  -> {}", fix.says(card)),
        _ => String::new(),
    };
    format!("          {:<10} {:<9} {}{by_hand}\n", fact.kind.label(), fact.grade.word(), fact.line())
}

/// The facts as the table that the Agents page shows under a row, six lines for each agent; the line of an agent that has two roads says the one that is on.
pub fn text_of(health: &[Health]) -> String {
    text_with_roads(health, &road_here)
}

/// `text_of` with the roads given (a test gives its own).
pub fn text_with_roads(health: &[Health], roads: &dyn Fn(&VendorSpec) -> Option<(Route, &'static str)>) -> String {
    let mut out = String::from("How each agent stands on this computer (files only: no agent is run)\n");
    for one in health {
        let card = one.vendor.spec();
        let road = roads(card).map(road_words).unwrap_or_default();
        out.push_str(&format!("{:<9} {}{road}\n", card.key, card.display_name));
        for fact in &one.facts {
            out.push_str(&line_of(card, fact));
        }
    }
    out
}

/// The document of the cards with the facts of this computer laid beside it, under the key `health`.
pub fn document_with(health: &[Health]) -> Value {
    let mut document = cards::document();
    document["health"] = json_of(health);
    document
}

/// The text of the cards and, after a blank line, the table of how each agent stands.
pub fn text_with(document: &Value, health: &[Health]) -> String {
    format!("{}\n{}", cards::text(document), text_of(health))
}

/// `cursio doctor --agents [--json]`.
pub fn agents(json: bool) -> i32 {
    let health = read();
    if json {
        println!("{}", serde_json::to_string_pretty(&document_with(&health)).unwrap_or_default());
    } else {
        print!("{}", text_with(&cards::document(), &health));
    }
    0
}
