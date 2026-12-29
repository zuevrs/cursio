//! What `[messages]` of `plugin.toml` may say, and the one word that a plugin declares for it: a plugin of Luau code that draws the messages of a Thread (`plugin_message`).
//!
//! The permission is the word `messages` of `capabilities`, and it is one that Cursio keeps (`needs::ENFORCED_WORDS`): a manifest that has the table and does not declare the word is refused where it is read
//! (`check`), and the choice of which plugin draws (`plugin_message::choice`) asks `grant` of every manifest it looks at, so that nothing is asked of a plugin that is not allowed whatever else is true of it.
//! The turn-on says what the word lets a plugin do (`line`), and the approval pins the manifest's bytes, so a plugin that adds the table or the word is turned on again.
//!
//! Nothing is drawn until a person says so. The card of a plugin that has the table gets a switch that is off (`with_switch`, the key `plugin_message::SWITCH`), added where the manifest is read:
//! a plugin does not write it, and cannot write one of its own with that key that is on or that means something else (`check` refuses it).

use super::*;
use crate::plugin_message::{API, Role, SWITCH};
use serde_json::json;

/// The word of `capabilities` that a plugin declares to draw the messages of a Thread.
pub const PERMISSION: &str = "messages";

/// What the word lets a plugin do, in the words of the turn-on (`Messages: ...`).
pub const WHAT: &str = tr_const!("draws what you and an agent say in a Thread, one message at a time");

/// The title and the words under it of the switch that a plugin with the table gets in its card.
pub const SWITCH_TITLE: &str = tr_const!("Draw the messages of Threads");
pub const SWITCH_HELP: &str = tr_const!("In place of Cursio's own look for them. Turn it off to go back.");

/// What the plugin is allowed to draw, once `grant` has looked at its manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    /// The version of the contract it was written for.
    pub api: u32,
    /// The kinds of message it asked for.
    pub roles: Vec<Role>,
}

/// Whether the words that a plugin declares have the one that lets it draw messages.
pub fn declares(words: &[String]) -> bool {
    words.iter().any(|word| word == PERMISSION)
}

/// The line of the turn-on that says what a plugin may do with the word, or none when it did not declare it: `Messages: draws what you and an agent say ...`.
pub fn line(manifest: &PluginManifest) -> Option<String> {
    declares(&needs::declared(manifest)).then(|| format!("Messages: {WHAT}"))
}

/// The kinds of message that the table asks for, both when it names none. A word that is none of the two is left out (`check` refuses a manifest that has one).
pub fn roles_of(spec: &PluginMessagesSpec) -> Vec<Role> {
    if spec.roles.is_empty() {
        return vec![Role::Agent, Role::User];
    }
    spec.roles.iter().filter_map(|word| Role::parse(word)).collect()
}

/// What a manifest may draw: its table, when it is code that runs in the window, declares the word, and names the contract that this Cursio speaks. None for every other manifest.
pub fn grant(manifest: &PluginManifest) -> Option<Grant> {
    let spec = manifest.messages.as_ref()?;
    let allowed = manifest.kind == PluginKind::Luau && declares(&needs::declared(manifest)) && spec.api == API;
    allowed.then(|| Grant { api: spec.api, roles: roles_of(spec) })
}

/// What a manifest may say of messages, checked where it is read. A manifest with no table is not looked at.
pub(super) fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    let Some(spec) = &manifest.messages else {
        return Ok(());
    };
    let line = line_of(raw, "[messages]");
    if manifest.kind != PluginKind::Luau {
        return Err(format!(
            "line {line}: `[messages]` is for a plugin of kind `luau`: the layout is drawn from Luau code that runs in the window, and a program is never asked to draw a message (make it `kind = \"luau\"`)"
        ));
    }
    if spec.api != API {
        return Err(format!("line {line}: `[messages] api = {}` is not a contract that this Cursio reads (it reads `api = {API}`)", spec.api));
    }
    if !declares(&needs::declared(manifest)) {
        return Err(format!(
            "line {line}: `[messages]` needs `capabilities = [\"{PERMISSION}\"]`: a plugin may draw messages only when it declares the word, and the person who turns the plugin on is told so"
        ));
    }
    let mut seen: Vec<Role> = Vec::new();
    for word in &spec.roles {
        let Some(role) = Role::parse(word) else {
            return Err(format!("line {line}: `roles` names `{}`, and the kinds of message are {}", shown(word, 24), Role::WORDS.join(" and ")));
        };
        if seen.contains(&role) {
            return Err(format!("line {line}: `roles` names `{}` twice", role.word()));
        }
        seen.push(role);
    }
    if manifest.settings.iter().any(|row| row.key == SWITCH) {
        let at = line_of(raw, "[[settings]]");
        return Err(format!(
            "line {at}: `{SWITCH}` is the key of the switch that Cursio gives a plugin that has `[messages]`, which is off until a person turns it on: take the setting out, or use another key"
        ));
    }
    if manifest.settings.len() >= MAX_SETTINGS {
        let at = line_of(raw, "[[settings]]");
        return Err(format!("line {at}: a plugin that has `[messages]` declares at most {} settings: Cursio adds the switch as the last", MAX_SETTINGS - 1));
    }
    Ok(())
}

/// Gives the card of a plugin that has the table the switch that chooses it (`plugin_message::SWITCH`): a switch that is off, and the only way that drawing is turned on.
pub(super) fn with_switch(manifest: &mut PluginManifest) {
    if manifest.messages.is_none() || manifest.settings.len() >= MAX_SETTINGS || manifest.settings.iter().any(|row| row.key == SWITCH) {
        return;
    }
    manifest.settings.push(PluginSettingSpec {
        key: SWITCH.to_string(),
        kind: SettingKind::Switch,
        title: SWITCH_TITLE.to_string(),
        default: json!(false),
        choices: Vec::new(),
        min: None,
        max: None,
        description: Some(SWITCH_HELP.to_string()),
    });
}
