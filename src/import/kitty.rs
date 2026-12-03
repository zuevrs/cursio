//! kitty: `kitty.conf`, a setting on each line (`kitty_mod ctrl+shift`, `map ctrl+shift+t new_tab`), a `#` at the start of a line a comment. Only the `map`
//! lines of the file are read, never kitty's own default keys. A key is its modifiers and its name joined with `+` (`kitty_mod` stands for
//! the modifiers that the file gave it, `ctrl+shift` where it did not), a sequence of keys is joined with `>`, and `super` is Command on a Mac.
//! A kitty window is what Cursio calls a pane and a kitty OS window has no counterpart.
//!
//! A sequence of two keys is a prefix and a key after it: the most used first key is the prefix that comes along, and the keys that follow
//! another first key are listed with the reason. A key that is made only for the windows that match a rule (`--when-focus-on`), that is in a
//! mode of kitty's, that runs several actions or a program, or that has no action of Cursio's twin is listed and not guessed.

use super::keys::{self, Gather, KeyPlan, KeyRead, Rule, Stroke};

/// kitty's actions, with the words that tell a kind of one from another, and the command of Cursio's that does the same. A kitty window is
/// a pane; `new_window` is not here, for where it goes is up to the layout.
pub(crate) const RULES: &[Rule] = &[
    Rule { theirs: "new_tab|new_tab_with_cwd", ours: "new-tab" },
    Rule { theirs: "close_tab", ours: "close-tab" },
    Rule { theirs: "next_tab", ours: "next-tab" },
    Rule { theirs: "previous_tab", ours: "previous-tab" },
    Rule { theirs: "set_tab_title", ours: "rename-tab" },
    Rule { theirs: "move_tab_forward", ours: "move-tab-right" },
    Rule { theirs: "move_tab_backward", ours: "move-tab-left" },
    Rule { theirs: "close_window", ours: "close-pane" },
    Rule { theirs: "next_window", ours: "next-pane" },
    Rule { theirs: "previous_window", ours: "previous-pane" },
    Rule { theirs: "neighboring_window left", ours: "focus-pane-left" },
    Rule { theirs: "neighboring_window right", ours: "focus-pane-right" },
    Rule { theirs: "neighboring_window up", ours: "focus-pane-up" },
    Rule { theirs: "neighboring_window down", ours: "focus-pane-down" },
    Rule { theirs: "move_window left", ours: "move-pane-left" },
    Rule { theirs: "move_window right", ours: "move-pane-right" },
    Rule { theirs: "move_window up", ours: "move-pane-up" },
    Rule { theirs: "move_window down", ours: "move-pane-down" },
    Rule { theirs: "toggle_layout stack", ours: "zoom-pane" },
    Rule { theirs: "change_font_size +*", ours: "bigger-text" },
    Rule { theirs: "change_font_size -*", ours: "smaller-text" },
    Rule { theirs: "change_font_size 0", ours: "actual-text-size" },
    Rule { theirs: "copy_to_clipboard", ours: "copy" },
    Rule { theirs: "paste_from_clipboard", ours: "paste" },
    Rule { theirs: "scroll_to_prompt -1", ours: "previous-prompt" },
    Rule { theirs: "scroll_to_prompt 1", ours: "next-prompt" },
    Rule { theirs: "scroll_to_prompt +1", ours: "next-prompt" },
];

/// The options of `map` that take a word after them (the others have their value in the same word, after an `=`).
const MAP_FLAGS_WITH_VALUE: [&str; 6] = ["--when-focus-on", "--new-mode", "--mode", "--on-unknown", "--on-action", "--allow-fallback"];

/// The modifiers of a `kitty_mod` or of a key's start, as strokes hold them.
fn held(words: &str, kitty_mod: &Stroke) -> Result<Stroke, String> {
    let mut stroke = Stroke::default();
    for word in words.split('+').filter(|word| !word.is_empty()) {
        if word.eq_ignore_ascii_case("kitty_mod") {
            stroke.ctrl |= kitty_mod.ctrl;
            stroke.alt |= kitty_mod.alt;
            stroke.cmd |= kitty_mod.cmd;
            stroke.shift |= kitty_mod.shift;
            continue;
        }
        match keys::modifier(word) {
            Some(Ok(modifier)) => stroke.hold(modifier),
            Some(Err(why)) => return Err(why),
            None => return Err(format!("Cursio does not know the modifier {}", keys::shown(word))),
        }
    }
    Ok(stroke)
}

/// One key of a shortcut: `ctrl+shift+t`, `kitty_mod+left`, `cmd++` (the plus key).
fn stroke_of(text: &str, kitty_mod: &Stroke) -> Result<Stroke, String> {
    let (mods, key) = keys::split_plus(text);
    let mut stroke = held(mods, kitty_mod)?;
    stroke.key = keys::key_word(key)?;
    Ok(stroke)
}

/// What an action comes to: a command of Cursio's, or why there is none. `None` is an action that takes the key away (`no_op`).
fn action_of(words: &[String]) -> Option<Result<&'static str, String>> {
    let name = words.first()?.as_str();
    let args = &words[1..];
    match name {
        "no_op" => return None,
        "goto_tab" => {
            let number = args.first().and_then(|word| word.parse::<i64>().ok());
            return Some(match number.and_then(keys::tab_id) {
                Some(command) => Ok(command),
                None => Err("Cursio goes to a tab by its number from one to nine".to_string()),
            });
        }
        "launch" => return Some(launch(args)),
        "combine" => return Some(Err("It runs more than one action, and a key of Cursio runs one".to_string())),
        "kitten" | "kitty_shell" | "remote_control" => return Some(Err("It starts a program of kitty's, and Cursio has none".to_string())),
        "send_text" | "send_key" => return Some(Err("It types text into the program, and Cursio's keys run commands of the window".to_string())),
        "new_window" | "new_window_with_cwd" => {
            return Some(Err("kitty puts the new window where its layout says, and Cursio splits to the right or below: set the one you want".to_string()));
        }
        "new_os_window" | "new_os_window_with_cwd" | "close_os_window" => return Some(Err(tr!("Cursio has no command for a window of its own").to_string())),
        _ => {}
    }
    Some(match keys::best(RULES, name, args) {
        Some(rule) => Ok(rule.ours),
        None => Err(tr_f!("Cursio has no command for {source}'s {name}", source = "kitty", name = keys::shown(name))),
    })
}

/// `launch` with no program is a window, a tab or a split, as its `--location` and `--type` say.
fn launch(args: &[String]) -> Result<&'static str, String> {
    let (mut location, mut kind, mut program) = (None::<String>, None::<String>, false);
    let mut at = 0;
    while at < args.len() {
        let word = &args[at];
        if let Some(flag) = word.strip_prefix("--") {
            let (name, value) = match flag.split_once('=') {
                Some((name, value)) => (name.to_string(), Some(value.to_string())),
                None => (flag.to_string(), None),
            };
            let value = value.or_else(|| {
                let takes = matches!(name.as_str(), "location" | "type" | "cwd" | "title" | "env" | "copy-env" | "stdin-source" | "tab-title" | "os-window-title");
                if takes {
                    at += 1;
                    args.get(at).cloned()
                } else {
                    None
                }
            });
            match name.as_str() {
                "location" => location = value,
                "type" => kind = value,
                _ => {}
            }
        } else {
            program = true;
        }
        at += 1;
    }
    if program {
        return Err("It starts a program, and Cursio's keys run commands of the window".to_string());
    }
    match (location.as_deref(), kind.as_deref()) {
        (Some("vsplit"), _) => Ok("split-right"),
        (Some("hsplit"), _) => Ok("split-down"),
        (None, Some("tab")) => Ok("new-tab"),
        _ => Err("kitty puts the new window where its layout says, and Cursio splits to the right or below: set the one you want".to_string()),
    }
}

/// The keys of a `kitty.conf`.
pub fn keys(text: &str) -> KeyRead {
    let mut gather = Gather::default();
    let (lines, long, cut) = keys::lines_of(text);
    keys::say_limits(&mut gather, long, cut);
    let mut kitty_mod = Stroke { ctrl: true, shift: true, ..Stroke::default() };
    for (_, line) in lines {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(name, rest)| (name, rest.trim()));
        match name {
            "kitty_mod" => {
                if let Ok(mods) = held(rest, &Stroke::default()) {
                    kitty_mod = mods;
                }
            }
            "clear_all_shortcuts" if matches!(rest, "yes" | "y" | "true") => gather.note("The file clears kitty's own keys: only the keys it writes are read"),
            "include" | "globinclude" | "envinclude" | "geninclude" => gather.note("The files that an include line names are not followed: their keys are not read"),
            "map" => {
                let mut words = rest.split_whitespace();
                let mut conditions: Vec<String> = Vec::new();
                let mut mode = false;
                let shortcut = loop {
                    let Some(word) = words.next() else { break None };
                    let Some(flag) = word.strip_prefix("--") else { break Some(word) };
                    let flag_name = flag.split('=').next().unwrap_or(flag);
                    if !flag.contains('=') && MAP_FLAGS_WITH_VALUE.contains(&word) {
                        let value = words.next().unwrap_or("");
                        if flag_name == "when-focus-on" {
                            conditions.push(value.to_string());
                        }
                        mode |= flag_name == "new-mode" || flag_name == "mode";
                    } else if flag_name == "when-focus-on" {
                        conditions.push(flag.split_once('=').map_or("", |(_, value)| value).to_string());
                    } else if flag_name == "new-mode" || flag_name == "mode" {
                        mode = true;
                    }
                };
                let Some(shortcut) = shortcut else { continue };
                let action: Vec<String> = words.map(str::to_string).collect();
                let does = action.join(" ");
                let id = shortcut.to_ascii_lowercase();
                if mode {
                    gather.add(id, KeyPlan::left(shortcut, &does, "A key of a mode of kitty's, and Cursio has no key modes"));
                    continue;
                }
                if !conditions.is_empty() {
                    gather.add(id, KeyPlan::left(shortcut, &does, "kitty uses it only in the windows that match a rule, and Cursio has no such rule"));
                    continue;
                }
                let strokes: Vec<Result<Stroke, String>> = shortcut.split('>').map(|part| stroke_of(part, &kitty_mod)).collect();
                if strokes.iter().any(Result::is_err) {
                    let why = strokes.into_iter().find_map(Result::err).unwrap_or_default();
                    // An action that takes the key away is no binding, whatever the key is.
                    if action_of(&action).is_some() {
                        gather.add(id, KeyPlan::left(shortcut, &does, why));
                    } else {
                        gather.unbind(&id);
                    }
                    continue;
                }
                let strokes: Vec<Stroke> = strokes.into_iter().flatten().collect();
                let id = strokes.iter().map(Stroke::id).collect::<Vec<_>>().join(">");
                let Some(outcome) = action_of(&action) else {
                    gather.unbind(&id);
                    continue;
                };
                match (strokes.as_slice(), outcome) {
                    ([only], Ok(command)) => match only.chord() {
                        Ok(word) => gather.add(id, KeyPlan::mapped(shortcut, &does, command, word)),
                        Err(why) => gather.add(id, KeyPlan::left(shortcut, &does, why)),
                    },
                    ([first, second], Ok(command)) => match first.chord() {
                        Ok(leader) => {
                            let plan = KeyPlan::mapped(shortcut, &does, command, second.chain());
                            gather.add_after(id, (leader, first_of(shortcut).to_string()), plan);
                        }
                        Err(why) => gather.add(id, KeyPlan::left(shortcut, &does, why)),
                    },
                    (more, Ok(_)) if more.len() > 2 => {
                        gather.add(id, KeyPlan::left(shortcut, &does, format!("A sequence of {} keys, and Cursio has a prefix and one key after it", more.len())));
                    }
                    (_, Err(why)) => gather.add(id, KeyPlan::left(shortcut, &does, why)),
                    (_, Ok(_)) => {}
                }
            }
            _ => {}
        }
    }
    gather.finish()
}

/// The first key of a sequence, in the words of the file.
fn first_of(shortcut: &str) -> &str {
    shortcut.split('>').next().unwrap_or(shortcut)
}
