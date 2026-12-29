//! What `[[message_actions]]` and `[[draft_transforms]]` of `plugin.toml` may say: the lines that a plugin of Luau code adds to the menus of a Thread, and what each is allowed to be given.
//!
//! An action is DATA in the manifest and CODE in the plugin. The manifest names the line (`title`), what it may be run on and where the words that it makes may go; the plugin's function `act_ID` (a message
//! action) or `transform_ID` (a draft transform) makes those words from the one excerpt, the one message or the draft that the person chose it for (`plugin_action`). Nothing runs by itself: a line is a line
//! of a menu, picked by a person, and a plugin is asked nothing until it is. Where the words go is said in the manifest and held by the host (`Target`): the field of this Thread, the field of a new Thread
//! that nothing is sent from, or the clipboard; a plugin that is a program, and a plugin that did not declare the word, is offered nowhere and is never given a word of a Thread.
//!
//! The pair of the plugin's id, the kind of the line and its `id` is its identity (`Provider`): a title, an order or another line that stands beside it changes nothing of it, which is what a menu, a script and
//! the preview name it by. Where two or more lines are offered the order is fixed (`message_offers`, `transform_offers`): the plugin's id and then the line's id, whatever order the plugins were found in. A window
//! shows twelve lines at most (`MAX_SHOWN_CONTROLS`, as the other plugin menus do).
//!
//! A plugin that has either table declares the word `actions` in `capabilities` (the one that Cursio keeps, `needs::ENFORCED_WORDS`), is of kind `luau`, and names in `engines.cursio` the Cursio that first reads
//! the tables (`ACTIONS_SINCE`): a Cursio that does not know them would ignore them and offer nothing, so its turn-on refuses the plugin by the lowest build the manifest names (`needs::turn_on_refusal`), and this
//! one refuses a manifest that has a table and does not name that build. The approval pins the manifest's bytes, so a plugin that adds a line, or a way for its words to go, is turned on again.

use super::*;
use crate::plugin_message::Role;
use crate::plugin_proto::{ACTIONS_SINCE, MAX_SHOWN_CONTROLS, PluginDraftTransformSpec, PluginMessageActionSpec, PluginSummary};

/// The word of `capabilities` that lets a plugin add these lines and be given the words that a person chose one for. Cursio keeps it (`needs::ENFORCED_WORDS`).
pub const PERMISSION: &str = "actions";

/// What the word lets a plugin do, in the words of the turn-on (`Actions: ...`).
pub const WHAT: &str = tr_const!("the words that you select, one message or your draft, only when you pick its line; what it makes is shown to you first, and nothing is changed, copied or sent until you say yes");

/// The most lines that one plugin may declare in each table.
pub const MAX_ACTIONS: usize = 8;
/// The longest id of a line, in bytes, and the longest title, in letters.
pub const MAX_ID_BYTES: usize = 32;
pub const MAX_TITLE_LETTERS: usize = 40;

/// The kind of a line: what its code is called and what it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A line of the menu of selected words and of a message: given an excerpt or one message (`act_ID`).
    Message,
    /// A rewrite of the draft that a person asks for by name: given the draft or what is selected in it (`transform_ID`).
    Transform,
}

impl Kind {
    /// The start of the name of the function that the plugin's code answers it in.
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Message => "act_",
            Kind::Transform => "transform_",
        }
    }
}

/// The identity of a line: the plugin's id, the kind and the line's `id`. It does not change with the title, the order of the manifest, the other lines or the words that it is run on.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Provider {
    pub plugin: String,
    pub kind: Kind,
    pub id: String,
}

impl Provider {
    /// The function of the plugin's code that makes the words for this line: `act_` or `transform_`, and its id. The id is made of the letters that a name of Luau is made of, so no other name is ever made of it.
    pub fn function(&self) -> String {
        format!("{}{}", self.kind.prefix(), self.id)
    }
}

/// What a line of the menu of a message may be run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OnMessage {
    /// The words that the person selected in a message: the excerpt, and nothing around it.
    Selection,
    /// The one message whose menu it was picked from, all of its words.
    Message,
}

impl OnMessage {
    pub const WORDS: [&'static str; 2] = ["selection", "message"];

    pub fn word(self) -> &'static str {
        match self {
            OnMessage::Selection => "selection",
            OnMessage::Message => "message",
        }
    }
}

/// What a rewrite of the draft may be run on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OnDraft {
    /// All the words of the draft.
    Draft,
    /// The words that are selected in the draft.
    Selection,
}

impl OnDraft {
    pub const WORDS: [&'static str; 2] = ["draft", "selection"];

    pub fn word(self) -> &'static str {
        match self {
            OnDraft::Draft => "draft",
            OnDraft::Selection => "selection",
        }
    }
}

/// Where the words that a message action makes may go, once the person has seen them and said yes. It is the manifest's word and the host's to hold: a plugin has no way to say another place when it answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Target {
    /// The field of this Thread, at the caret or in place of the selected words. Nothing is sent from it.
    #[default]
    Draft,
    /// The field of a new Thread of the same agent, in the same folder, unsent.
    NewThread,
    /// The clipboard.
    Clipboard,
}

impl Target {
    pub const WORDS: [&'static str; 3] = ["draft", "new_thread", "clipboard"];

    #[cfg(any(test, test_support))]
    pub fn word(self) -> &'static str {
        match self {
            Target::Draft => "draft",
            Target::NewThread => "new_thread",
            Target::Clipboard => "clipboard",
        }
    }

    /// The target that a word of the manifest names: none for a word that is none of them. No word is the field of this Thread.
    pub fn parse(word: &str) -> Option<Target> {
        match word {
            "" | "draft" => Some(Target::Draft),
            "new_thread" => Some(Target::NewThread),
            "clipboard" => Some(Target::Clipboard),
            _ => None,
        }
    }
}

/// A line that is offered: what a menu draws, and what the host holds it to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub provider: Provider,
    /// The name that the person knows the plugin by.
    pub plugin_name: String,
    pub title: String,
    /// Where its words may go. A rewrite of the draft always goes back to the draft, so it says `Draft`.
    pub target: Target,
}

/// Whether the words that a plugin declares have the one that lets it add these lines.
pub fn declares(words: &[String]) -> bool {
    words.iter().any(|word| word == PERMISSION)
}

/// The line of the turn-on that says what a plugin may do with the word, or none when it did not declare it: `Actions: the words that you select, ...`.
pub fn line(manifest: &PluginManifest) -> Option<String> {
    declares(&needs::declared(manifest)).then(|| format!("Actions: {WHAT}"))
}

/// Whether `id` is a plain id for a line: lower-case letters, digits and `_` from a letter, at most `MAX_ID_BYTES` long.
pub fn is_action_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= MAX_ID_BYTES
        && bytes[0].is_ascii_lowercase()
        && bytes.iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_')
}

/// Whether `title` is plain words for a line of a menu: one to `MAX_TITLE_LETTERS` letters once the blanks at its ends are taken off, with no control character and no mark that shows nothing in it.
pub fn is_title(title: &str) -> bool {
    let title = title.trim();
    (1..=MAX_TITLE_LETTERS).contains(&title.chars().count()) && !title.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch))
}

/// What a manifest that has either table may say, and a manifest that has none is not looked at: the plugin is of kind `luau`, declares `actions`, names the Cursio that reads the tables, has at most
/// `MAX_ACTIONS` lines in each, and each has a plain id that no other of its table has, plain words for a title, and only the words of `on`, `roles` and `to` that this Cursio knows, each said once.
pub(super) fn check(manifest: &PluginManifest, raw: &str) -> Result<(), String> {
    if manifest.message_actions.is_empty() && manifest.draft_transforms.is_empty() {
        return Ok(());
    }
    let table = if manifest.message_actions.is_empty() { "[[draft_transforms]]" } else { "[[message_actions]]" };
    let line = line_of(raw, table);
    if !manifest.is_luau() {
        return Err(format!("line {line}: `{table}` is for a plugin of kind `luau`: a line is code that the window runs, and a program is not given the words of a Thread"));
    }
    if !declares(&needs::declared(manifest)) {
        return Err(format!(
            "line {line}: `{table}` needs `capabilities = [\"{PERMISSION}\"]`: it is the word that lets the plugin be given the words that a person chooses one of its lines for"
        ));
    }
    let named = manifest.engines.cursio.as_deref();
    if named.is_none_or(|needs| crate::update_version::is_newer(needs, ACTIONS_SINCE)) {
        let said = named.map(|needs| format!(" (it names {})", shown(needs, 40))).unwrap_or_default();
        return Err(format!("line {line}: `{table}` needs `engines.cursio = \"{ACTIONS_SINCE}\"` or newer: a Cursio that does not know the table would ignore it, and offer no line{said}"));
    }
    check_actions(&manifest.message_actions, raw)?;
    check_transforms(&manifest.draft_transforms, raw)
}

/// The lines of `[[message_actions]]`.
fn check_actions(actions: &[PluginMessageActionSpec], raw: &str) -> Result<(), String> {
    if actions.len() > MAX_ACTIONS {
        return Err(format!("line {}: plugin declares {} message actions (at most {MAX_ACTIONS} allowed)", line_of(raw, "[[message_actions]]"), actions.len()));
    }
    let mut seen = HashSet::new();
    for action in actions {
        let line = line_of(raw, &action.id);
        let id = shown(&action.id, 40);
        check_id_and_title("message action", &action.id, &action.title, "act_ID", line)?;
        check_words("message action", &id, "on", &action.on, &OnMessage::WORDS, line)?;
        check_words("message action", &id, "roles", &action.roles, &Role::WORDS, line)?;
        if Target::parse(&action.to).is_none() {
            return Err(format!("line {line}: message action `{id}` has `to = \"{}\"`, and the places are {}", shown(&action.to, 24).escape_debug(), Target::WORDS.join(", ")));
        }
        if !seen.insert(action.id.as_str()) {
            return Err(format!("line {line}: duplicate message action id `{id}`"));
        }
    }
    Ok(())
}

/// The lines of `[[draft_transforms]]`.
fn check_transforms(transforms: &[PluginDraftTransformSpec], raw: &str) -> Result<(), String> {
    if transforms.len() > MAX_ACTIONS {
        return Err(format!("line {}: plugin declares {} draft transforms (at most {MAX_ACTIONS} allowed)", line_of(raw, "[[draft_transforms]]"), transforms.len()));
    }
    let mut seen = HashSet::new();
    for transform in transforms {
        let line = line_of(raw, &transform.id);
        let id = shown(&transform.id, 40);
        check_id_and_title("draft transform", &transform.id, &transform.title, "transform_ID", line)?;
        check_words("draft transform", &id, "on", &transform.on, &OnDraft::WORDS, line)?;
        if !seen.insert(transform.id.as_str()) {
            return Err(format!("line {line}: duplicate draft transform id `{id}`"));
        }
    }
    Ok(())
}

/// The id and the title of one line: plain words, as a menu says them.
fn check_id_and_title(what: &str, id: &str, title: &str, function: &str, line: usize) -> Result<(), String> {
    let shown_id = shown(id, 40);
    if !is_action_id(id) {
        return Err(format!("line {line}: {what} id `{shown_id}` must be lower-case letters, digits and `_` from a letter, at most {MAX_ID_BYTES} long: its code is the function `{function}`"));
    }
    if !is_title(title) {
        return Err(format!("line {line}: {what} `{shown_id}` needs a `title` of 1 to {MAX_TITLE_LETTERS} letters with no control character: it is what the line of the menu says"));
    }
    Ok(())
}

/// One list of words of a line (`on`, `roles`): each is one that this Cursio knows and each is said once.
fn check_words(what: &str, id: &str, key: &str, said: &[String], known: &[&str], line: usize) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for word in said {
        if !known.contains(&word.as_str()) {
            return Err(format!("line {line}: {what} `{id}` has `{key}` with `{}`, and the words are {}", shown(word, 24).escape_debug(), known.join(" and ")));
        }
        if seen.contains(&word.as_str()) {
            return Err(format!("line {line}: {what} `{id}` says `{word}` twice in `{key}`"));
        }
        seen.push(word);
    }
    Ok(())
}

/// The name that a plugin is known by: its name, or its id where it has none.
fn name_of(plugin: &PluginSummary) -> String {
    if plugin.name.trim().is_empty() { plugin.id.clone() } else { plugin.name.clone() }
}

/// Whether a plugin may be offered at all: it runs, is of kind `luau` and declared `actions`. No other plugin is given a word of a Thread.
fn may_offer(plugin: &PluginSummary) -> bool {
    plugin.status == PluginStatus::Running && plugin.kind == PluginKind::Luau && declares(&plugin.capabilities)
}

/// Whether a table's `on` names `word`; a table that names none is for all of them.
fn takes(on: &[String], word: &str) -> bool {
    on.is_empty() || on.iter().any(|said| said == word)
}

/// Every line of the menu of selected words or of a message that is for `on` and for the message of `role`: those of the plugins that RUN and declared `actions`, and no others, in the fixed order.
fn message_matching(plugins: &[PluginSummary], on: OnMessage, role: Role) -> Vec<Offer> {
    let mut offers: Vec<Offer> = plugins
        .iter()
        .filter(|plugin| may_offer(plugin))
        .flat_map(|plugin| {
            plugin.message_actions.iter().filter(|action| is_title(&action.title) && is_action_id(&action.id)).filter_map(move |action| {
                (takes(&action.on, on.word()) && takes(&action.roles, role.word())).then(|| Offer {
                    provider: Provider { plugin: plugin.id.clone(), kind: Kind::Message, id: action.id.clone() },
                    plugin_name: name_of(plugin),
                    title: action.title.trim().to_string(),
                    target: Target::parse(&action.to).unwrap_or_default(),
                })
            })
        })
        .collect();
    offers.sort_by(|a, b| a.provider.cmp(&b.provider));
    offers
}

/// Every rewrite of the draft that is for `on`, of the plugins that RUN and declared `actions`, in the fixed order.
fn transform_matching(plugins: &[PluginSummary], on: OnDraft) -> Vec<Offer> {
    let mut offers: Vec<Offer> = plugins
        .iter()
        .filter(|plugin| may_offer(plugin))
        .flat_map(|plugin| {
            plugin.draft_transforms.iter().filter(|transform| is_title(&transform.title) && is_action_id(&transform.id)).filter_map(move |transform| {
                takes(&transform.on, on.word()).then(|| Offer {
                    provider: Provider { plugin: plugin.id.clone(), kind: Kind::Transform, id: transform.id.clone() },
                    plugin_name: name_of(plugin),
                    title: transform.title.trim().to_string(),
                    target: Target::Draft,
                })
            })
        })
        .collect();
    offers.sort_by(|a, b| a.provider.cmp(&b.provider));
    offers
}

/// The lines that selected words, or a message, of `role` are offered: the lines of the menu, at most twelve (`MAX_SHOWN_CONTROLS`, as the other plugin menus show). Cursio's own lines are never in this list:
/// what a plugin adds stands beside them, and no line takes their place.
pub fn message_offers(plugins: &[PluginSummary], on: OnMessage, role: Role) -> Vec<Offer> {
    let mut offers = message_matching(plugins, on, role);
    offers.truncate(MAX_SHOWN_CONTROLS);
    offers
}

/// The rewrites that the draft, or the words selected in it, are offered, at most twelve.
pub fn transform_offers(plugins: &[PluginSummary], on: OnDraft) -> Vec<Offer> {
    let mut offers = transform_matching(plugins, on);
    offers.truncate(MAX_SHOWN_CONTROLS);
    offers
}

/// Whether the plugins still offer the line `provider` for the words `on` of a message of `role`, and what it is now (its target may have changed): it runs, declared `actions`, still has that line and the line
/// is still for those words. What a menu offered a moment ago is not what is asked for when it is chosen: a plugin that has been turned off or changed since is asked nothing.
pub fn allowed_message(plugins: &[PluginSummary], provider: &Provider, on: OnMessage, role: Role) -> Option<Offer> {
    message_matching(plugins, on, role).into_iter().find(|offer| &offer.provider == provider)
}

/// The same for a rewrite of the draft, `on` the words that were chosen for it.
pub fn allowed_transform(plugins: &[PluginSummary], provider: &Provider, on: OnDraft) -> Option<Offer> {
    transform_matching(plugins, on).into_iter().find(|offer| &offer.provider == provider)
}

/// The plugins whose lines must not be acted on any more when the list goes from `before` to `now`: one that could be asked and is gone from the list, does not run, is no code of this kind or does not
/// declare the word any more, or is not the plugin that was asked (its folder was read again as another, which its pin says, or it says other lines or another name). A plugin that offered nothing before is
/// never named. What was asked of a plugin and what it made are of the plugin as it stood: one that is back, turned on or approved again, is asked afresh.
pub fn withdrawn(before: &[PluginSummary], now: &[PluginSummary]) -> Vec<String> {
    before
        .iter()
        .filter(|old| may_offer(old))
        .filter(|old| now.iter().find(|new| new.id == old.id).is_none_or(|new| !may_offer(new) || stands_apart(old, new)))
        .map(|old| old.id.clone())
        .collect()
}

/// Whether two summaries of one plugin that may both be offered are not the same plugin: its folder was read again as another, its lines are other lines, or it calls itself by another name.
fn stands_apart(old: &PluginSummary, new: &PluginSummary) -> bool {
    old.pin != new.pin || old.name != new.name || old.message_actions != new.message_actions || old.draft_transforms != new.draft_transforms
}
