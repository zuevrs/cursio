//! Herdr: `~/.config/herdr/config.toml`, where the `[keys]` table names a prefix (`prefix = "ctrl+b"`, or a list of keys that are each a prefix: the
//! alternatives) and gives each action a key (`new_tab = "prefix+c"` is the key `c` after the prefix, `focus_pane_left = "alt+h"` a key of its own).
//! The settings of the look and of the notifications are not keys and are not read. What this reader knows of the file comes from the notes of another
//! terminal's migration and not from Herdr's own documents, so it takes only a binding whose action it knows and whose key it can read, and lists the
//! rest with the reason: a key it cannot place is never guessed.
//!
//! A `[[keys.command]]` binding runs a program, a plugin key runs a plugin, and a key of a mode (`navigate`, `resize`) is a key of a mode that Cursio
//! does not have: each is listed. The two splits are listed too: the file's words for them (`split_vertical`, `split_horizontal`) do not say which
//! side the new pane goes to, and Cursio does not guess.

use super::keys::{self, Gather, KeyPlan, KeyRead, PrefixPlan, Rule, Stroke, Theirs};

/// Herdr's actions, and the command of Cursio's that does the same.
pub(crate) const RULES: &[Rule] = &[
    Rule { theirs: "new_tab", ours: "new-tab" },
    Rule { theirs: "close_tab", ours: "close-tab" },
    Rule { theirs: "next_tab", ours: "next-tab" },
    Rule { theirs: "previous_tab", ours: "previous-tab" },
    Rule { theirs: "rename_tab", ours: "rename-tab" },
    Rule { theirs: "move_tab_previous", ours: "move-tab-left" },
    Rule { theirs: "move_tab_next", ours: "move-tab-right" },
    Rule { theirs: "close_pane", ours: "close-pane" },
    Rule { theirs: "focus_pane_left", ours: "focus-pane-left" },
    Rule { theirs: "focus_pane_right", ours: "focus-pane-right" },
    Rule { theirs: "focus_pane_up", ours: "focus-pane-up" },
    Rule { theirs: "focus_pane_down", ours: "focus-pane-down" },
    Rule { theirs: "cycle_pane_next", ours: "next-pane" },
    Rule { theirs: "cycle_pane_previous", ours: "previous-pane" },
    Rule { theirs: "resize_pane_left", ours: "resize-pane-left" },
    Rule { theirs: "resize_pane_right", ours: "resize-pane-right" },
    Rule { theirs: "resize_pane_up", ours: "resize-pane-up" },
    Rule { theirs: "resize_pane_down", ours: "resize-pane-down" },
];

/// The keys that are not actions: what the `[keys]` table holds besides them.
const NOT_ACTIONS: [&str; 2] = ["prefix", "command"];

/// A key of Herdr's as the file writes it: `prefix+c`, `alt+h`, `ctrl+shift+t`, `shift+tab`. Whether it follows the prefix is the second thing returned.
fn stroke_of(text: &str) -> Result<(Stroke, bool), String> {
    let text = text.trim();
    let (after_prefix, rest) = match text.strip_prefix("prefix+") {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mods, key) = keys::split_plus(rest);
    let mut stroke = Stroke::default();
    for word in mods.split('+').filter(|word| !word.is_empty()) {
        match keys::modifier(word) {
            Some(Ok(modifier)) => stroke.hold(modifier),
            Some(Err(why)) => return Err(why),
            None => return Err(format!("Cursio does not know the modifier {}", keys::shown(word))),
        }
    }
    stroke.key = keys::key_word(key)?;
    Ok((stroke, after_prefix))
}

/// The strings that a value is: a string, or a list of them (several keys for one action).
fn strings_of(value: &toml::Value) -> Vec<&str> {
    match value {
        toml::Value::String(text) => vec![text.as_str()],
        toml::Value::Array(list) => list.iter().filter_map(toml::Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The keys of a Herdr `config.toml`.
pub fn keys(text: &str) -> KeyRead {
    let mut gather = Gather::default();
    let (_, long, cut) = keys::lines_of(text);
    keys::say_limits(&mut gather, long, cut);
    let Ok(root) = toml::from_str::<toml::Table>(text) else {
        gather.note("The file is not TOML that can be read");
        return gather.finish();
    };
    let Some(table) = root.get("keys").and_then(toml::Value::as_table) else { return gather.finish() };
    // The prefix: the first key is it, and a list of more is told.
    let prefixes: Vec<&str> = table.get("prefix").map(strings_of).unwrap_or_default();
    let prefix_word = prefixes.first().map(|first| stroke_of(first).and_then(|(stroke, after)| if after { Err("The prefix cannot follow itself".to_string()) } else { stroke.chord() }));
    if let (Some(first), Some(word)) = (prefixes.first(), &prefix_word) {
        let found = Theirs::new(first, "the prefix");
        gather.prefix = Some(match word {
            Ok(word) => PrefixPlan { found, word: Some(word.clone()), why: None },
            Err(why) => PrefixPlan { found, word: None, why: Some(why.clone()) },
        });
    }
    if prefixes.len() > 1 {
        gather.note("Herdr takes any of several keys as the prefix, and Cursio has one: the first is read");
    }
    let prefix_ok = matches!(prefix_word, Some(Ok(_)));
    for (name, value) in table {
        if NOT_ACTIONS.contains(&name.as_str()) {
            continue;
        }
        for key in strings_of(value) {
            let id = format!("{name}|{}", key.to_ascii_lowercase());
            let parsed = stroke_of(key);
            let action_is_split = name == "split_vertical" || name == "split_horizontal";
            let outcome: Result<&'static str, String> = if action_is_split {
                Err("Herdr's word for the split does not say which side the new pane goes to, and Cursio does not guess".to_string())
            } else if name == "switch_tab" {
                match &parsed {
                    Ok((stroke, _)) => stroke.key.parse::<i64>().ok().and_then(keys::tab_id).ok_or_else(|| "Cursio goes to a tab by its number from one to nine, and this key is not one".to_string()),
                    Err(why) => Err(why.clone()),
                }
            } else {
                match keys::best(RULES, name, &[]) {
                    Some(rule) => Ok(rule.ours),
                    None => Err(tr_f!("Cursio has no command for {source}'s {name}", source = "Herdr", name = keys::shown(name))),
                }
            };
            match (parsed, outcome) {
                (Ok((stroke, false)), Ok(command)) => match stroke.chord() {
                    Ok(word) => gather.add(id, KeyPlan::mapped(key, name, command, word)),
                    Err(why) => gather.add(id, KeyPlan::left(key, name, why)),
                },
                (Ok((stroke, true)), Ok(command)) => {
                    if prefix_ok {
                        gather.add(id, KeyPlan::mapped(key, name, command, stroke.chain()));
                    } else {
                        gather.add(id, KeyPlan::left(key, name, "It follows the prefix, and the file's prefix is not a key that Cursio can have"));
                    }
                }
                (Err(why), _) | (_, Err(why)) => gather.add(id, KeyPlan::left(key, name, why)),
            }
        }
    }
    // `[[keys.command]]`: a key that runs a program.
    if let Some(commands) = table.get("command").and_then(toml::Value::as_array) {
        for one in commands.iter().filter_map(toml::Value::as_table) {
            let key = one.get("key").and_then(toml::Value::as_str).unwrap_or("");
            let runs = one.get("command").or_else(|| one.get("run")).and_then(toml::Value::as_str).unwrap_or("a program");
            gather.add(format!("command|{}", key.to_ascii_lowercase()), KeyPlan::left(key, runs, "It runs a program, and Cursio's keys run commands of the window"));
        }
    }
    gather.finish()
}
