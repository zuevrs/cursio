//! tmux: `~/.tmux.conf`, a command on each line (`bind-key`, `set -g`, `unbind`). Only the keys that the file itself binds are read, never tmux's own
//! default table: what a person wrote is what they chose. A key is in a table of tmux's: the prefix table (`bind`, a key after the prefix, which is
//! `prefix c` in Cursio's `[keys]` once the prefix is set), the root table (`bind -n`, a key pressed alone) or a table of its own (copy mode, a key
//! table that the file names), and only the first two have a counterpart.
//!
//! The prefix is listed as the prefix. Cursio has one (`keymap_prefix`, the key that opens a chain of two), so tmux's `set -g prefix C-a` is the prefix
//! that comes along and every key after it follows it; a second prefix (`prefix2`) is listed with the reason. A command is read by its name and
//! the flags that tell its kind apart (`RULES`: `split-window -h` and `split-window -v` are two rows); what runs several commands, a program or a
//! shell line, a prompt, a mouse event or a mode of tmux's is listed and not guessed.

use super::keys::{self, Gather, KeyPlan, KeyRead, PrefixPlan, Rule, Stroke, Theirs};

/// tmux's command words and the command of Cursio's that does the same. The rows are the commands that have a kind that is Cursio's too; what
/// tmux has beyond (the command that begins copy mode, whose flags say more than Cursio's one does, panes swapped, the layouts, sessions) is not here, and is listed when
/// a file binds it.
pub(crate) const RULES: &[Rule] = &[
    Rule { theirs: "new-window|neww", ours: "new-tab" },
    Rule { theirs: "kill-window|killw", ours: "close-tab" },
    Rule { theirs: "next-window|next", ours: "next-tab" },
    Rule { theirs: "previous-window|prev", ours: "previous-tab" },
    Rule { theirs: "select-window|selectw -n", ours: "next-tab" },
    Rule { theirs: "select-window|selectw -p", ours: "previous-tab" },
    // Panes side by side are `-h`, one above the other `-v`, and a split with neither is the second.
    Rule { theirs: "split-window|splitw", ours: "split-down" },
    Rule { theirs: "split-window|splitw -v", ours: "split-down" },
    Rule { theirs: "split-window|splitw -h", ours: "split-right" },
    Rule { theirs: "kill-pane|killp", ours: "close-pane" },
    Rule { theirs: "select-pane|selectp -L", ours: "focus-pane-left" },
    Rule { theirs: "select-pane|selectp -R", ours: "focus-pane-right" },
    Rule { theirs: "select-pane|selectp -U", ours: "focus-pane-up" },
    Rule { theirs: "select-pane|selectp -D", ours: "focus-pane-down" },
    Rule { theirs: "select-pane|selectp -t :.+", ours: "next-pane" },
    Rule { theirs: "select-pane|selectp -t :.-", ours: "previous-pane" },
    Rule { theirs: "resize-pane|resizep -L", ours: "resize-pane-left" },
    Rule { theirs: "resize-pane|resizep -R", ours: "resize-pane-right" },
    Rule { theirs: "resize-pane|resizep -U", ours: "resize-pane-up" },
    Rule { theirs: "resize-pane|resizep -D", ours: "resize-pane-down" },
    Rule { theirs: "resize-pane|resizep -Z", ours: "zoom-pane" },
];

/// A word of a line, as tmux reads it. A semicolon that is not escaped ends the command and is no word; one that is (`\;`) is a word of the
/// command that a `bind` holds.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tok {
    text: String,
}

/// The commands of one line of the file as words: quotes (`'...'` as it is, `"..."` with a backslash), a backslash before a character, a block
/// `{ ... }` kept as one word, and a `#` at the start of a word, which begins a comment.
fn commands(line: &str) -> Vec<Vec<Tok>> {
    let chars: Vec<char> = line.chars().collect();
    let mut out: Vec<Vec<Tok>> = vec![Vec::new()];
    let mut at = 0;
    while at < chars.len() {
        let ch = chars[at];
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        if ch == '#' {
            break;
        }
        if ch == ';' {
            out.push(Vec::new());
            at += 1;
            continue;
        }
        let mut text = String::new();
        let mut made = false;
        while at < chars.len() && !chars[at].is_whitespace() {
            match chars[at] {
                '\'' => {
                    made = true;
                    at += 1;
                    while at < chars.len() && chars[at] != '\'' {
                        text.push(chars[at]);
                        at += 1;
                    }
                    at += 1;
                }
                '"' => {
                    made = true;
                    at += 1;
                    while at < chars.len() && chars[at] != '"' {
                        if chars[at] == '\\' && at + 1 < chars.len() {
                            at += 1;
                        }
                        text.push(chars[at]);
                        at += 1;
                    }
                    at += 1;
                }
                '{' => {
                    made = true;
                    let mut depth = 0usize;
                    while at < chars.len() {
                        match chars[at] {
                            '{' => depth += 1,
                            '}' => depth = depth.saturating_sub(1),
                            _ => {}
                        }
                        text.push(chars[at]);
                        at += 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                '\\' if at + 1 < chars.len() => {
                    made = true;
                    text.push(chars[at + 1]);
                    at += 2;
                }
                ';' => break,
                other => {
                    made = true;
                    text.push(other);
                    at += 1;
                }
            }
        }
        if made && let Some(last) = out.last_mut() {
            last.push(Tok { text });
        }
    }
    out.retain(|command| !command.is_empty());
    out
}

/// The text with the lines that end in a backslash joined to the next, as tmux does.
fn joined(text: &str) -> Vec<String> {
    let (lines, _, _) = keys::lines_of(text);
    let mut out: Vec<String> = Vec::new();
    let mut carry = String::new();
    for (_, line) in lines {
        let line = line.trim_end();
        let continued = line.ends_with('\\') && !line.ends_with("\\\\");
        if continued {
            carry.push_str(&line[..line.len() - 1]);
            carry.push(' ');
        } else {
            carry.push_str(line);
            out.push(std::mem::take(&mut carry));
        }
    }
    if !carry.is_empty() {
        out.push(carry);
    }
    out
}

/// A key as tmux spells it (`C-a`, `M-Left`, `S-Tab`, `BTab`, `%`), as a stroke.
fn stroke_of(text: &str) -> Result<Stroke, String> {
    let mut rest = text;
    let mut stroke = Stroke::default();
    if let Some(after) = rest.strip_prefix('^')
        && after.chars().count() == 1
    {
        stroke.ctrl = true;
        rest = after;
    }
    // `C-`, `M-` and `S-` in any order; `C--` is Control and the minus key.
    loop {
        let mut chars = rest.chars();
        let (Some(first), Some('-')) = (chars.next(), chars.next()) else { break };
        if rest.chars().count() < 3 {
            break;
        }
        match first {
            'C' | 'c' => stroke.ctrl = true,
            'M' | 'm' => stroke.alt = true,
            'S' | 's' => stroke.shift = true,
            _ => break,
        }
        rest = &rest[2..];
    }
    if rest == "BTab" {
        stroke.shift = true;
        stroke.key = "tab".to_string();
        return Ok(stroke);
    }
    let mut only = rest.chars();
    if let (Some(letter), None) = (only.next(), only.next())
        && letter.is_ascii_uppercase()
    {
        stroke.shift = true;
    }
    stroke.key = keys::key_word(rest)?;
    Ok(stroke)
}

/// Whether the key is an event of the mouse and not a key.
fn is_mouse(key: &str) -> bool {
    ["Mouse", "Wheel", "DoubleClick", "TripleClick", "SecondClick", "Drag"].iter().any(|start| key.starts_with(start))
}

/// The words of a command split into the flags (`-h`), the values of the flags that take one (`-c DIR`) and the rest: a program or a shell line.
fn split_flags(words: &[Tok], with_value: &[char]) -> (Vec<String>, Vec<String>) {
    let mut flags = Vec::new();
    let mut rest = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let text = &words[at].text;
        let is_flag = text.len() > 1 && text.starts_with('-') && text[1..].chars().all(|ch| ch.is_ascii_alphabetic());
        if is_flag {
            let letters: Vec<char> = text[1..].chars().collect();
            for (place, letter) in letters.iter().enumerate() {
                flags.push(format!("-{letter}"));
                // The flag that takes a value takes the rest of its word, or the word that follows.
                if with_value.contains(letter) {
                    if place + 1 == letters.len() {
                        at += 1;
                    }
                    break;
                }
            }
        } else {
            rest.push(text.clone());
        }
        at += 1;
    }
    (flags, rest)
}

/// The value of a flag: the word after it (`-t :2`) or what is left of its own word (`-t:2` is `-t` and `:2`).
fn value_of(words: &[Tok], flag: char) -> Option<String> {
    for (at, word) in words.iter().enumerate() {
        let text = &word.text;
        if let Some(rest) = text.strip_prefix('-')
            && let Some(after) = rest.strip_prefix(flag)
        {
            if after.is_empty() {
                return words.get(at + 1).map(|next| next.text.clone());
            }
            return Some(after.to_string());
        }
    }
    None
}

/// The number of the window that `select-window -t N` goes to, where the first window is numbered `base`. Both are numbers that a hand wrote, and a
/// sum of them that does not fit in a word of 64 bits is no number of a window.
fn window_number(target: &str, base: i64) -> Option<i64> {
    let digits = target.trim_start_matches([':', '=', '^']);
    digits.parse::<i64>().ok()?.checked_sub(base)?.checked_add(1)
}

/// What a command, with the words after it, comes to: a command of Cursio's, or why there is none.
fn command_of(command: &[Tok], base: i64) -> Result<&'static str, String> {
    let Some(name) = command.first().map(|word| word.text.clone()) else { return Err("It runs nothing".to_string()) };
    let args = &command[1..];
    match name.as_str() {
        "send-prefix" => return Err("Cursio sends the prefix key on to the program when it is pressed twice".to_string()),
        "confirm-before" | "confirm" => {
            // The command that it asks about is the last word that is not a flag or the value of one.
            let (_, rest) = split_flags(args, &['p', 'c', 't']);
            let Some(asked) = rest.last() else { return Err("It asks about nothing".to_string()) };
            let inner: Vec<Tok> = asked.split_whitespace().map(|text| Tok { text: text.to_string() }).collect();
            return command_of(&inner, base);
        }
        "command-prompt" => {
            return if args.iter().any(|word| word.text.contains("rename-window") || word.text.contains("renamew")) {
                Ok("rename-tab")
            } else {
                Err("It asks for a line in tmux's own prompt, and Cursio has no such prompt".to_string())
            };
        }
        "select-window" | "selectw" if value_of(args, 't').is_some() && !args.iter().any(|word| matches!(word.text.as_str(), "-n" | "-p" | "-l" | "-T")) => {
            let target = value_of(args, 't').unwrap_or_default();
            return match window_number(&target, base) {
                Some(number) => keys::tab_id(number).ok_or_else(|| format!("Cursio goes to a tab by its number from one to nine, and this is {target}")),
                None => Err(tr_f!("tmux goes to the window {} and Cursio has no command for that", keys::shown(&target))),
            };
        }
        _ => {}
    }
    let (flags, _) = split_flags(args, &['t', 'c', 'l', 'p', 'n', 'F', 'e', 'x', 'y', 'T']);
    // What a pattern looks at: the flags, and the target of `-t` (`-t :.+` is the next pane).
    let mut words: Vec<String> = flags.clone();
    if let Some(target) = value_of(args, 't') {
        words.push("-t".to_string());
        words.push(target);
    }
    match name.as_str() {
        "split-window" | "splitw" => {
            if flags.iter().any(|flag| flag == "-b" || flag == "-f") {
                return Err("tmux puts the new pane before the others or across them, and Cursio splits to the right or below".to_string());
            }
            if has_program(args, &['c', 'l', 'p', 't', 'e', 'F']) {
                return Err("It starts a program in the new pane, and Cursio's split starts a shell".to_string());
            }
        }
        "new-window" | "neww" if has_program(args, &['c', 'n', 't', 'e', 'F']) => {
            return Err("It starts a program in the new window, and Cursio's new tab starts a shell".to_string());
        }
        _ => {}
    }
    match keys::best(RULES, &name, &words) {
        Some(rule) => Ok(rule.ours),
        None => Err(tr_f!("Cursio has no command for {source}'s {name}", source = "tmux", name = keys::shown(&name))),
    }
}

/// Whether the words of a command have one that is not a flag or the value of one: a program to run.
fn has_program(args: &[Tok], with_value: &[char]) -> bool {
    let mut at = 0;
    while at < args.len() {
        let text = &args[at].text;
        let is_flag = text.len() > 1 && text.starts_with('-') && text[1..].chars().all(|ch| ch.is_ascii_alphabetic());
        if !is_flag {
            return true;
        }
        let letters: Vec<char> = text[1..].chars().collect();
        if let Some(place) = letters.iter().position(|letter| with_value.contains(letter))
            && place + 1 == letters.len()
        {
            at += 1;
        }
        at += 1;
    }
    false
}

/// The settings that the keys depend on: the prefix, a second one, and where the numbering of windows begins.
struct Settings {
    prefix: Option<String>,
    prefix2: Option<String>,
    base: i64,
}

fn settings_of(all: &[Vec<Tok>]) -> Settings {
    let mut found = Settings { prefix: Some("C-b".to_string()), prefix2: None, base: 0 };
    for command in all {
        let Some(name) = command.first().map(|word| word.text.as_str()) else { continue };
        if !matches!(name, "set" | "set-option" | "setw" | "set-window-option") {
            continue;
        }
        let rest = &command[1..];
        // The flags (`-g`, `-gq`, `-t TARGET`), then the option and its value.
        let mut at = 0;
        while at < rest.len() && rest[at].text.starts_with('-') && rest[at].text.len() > 1 {
            at += if rest[at].text == "-t" { 2 } else { 1 };
        }
        let (Some(option), value) = (rest.get(at).map(|word| word.text.as_str()), rest.get(at + 1).map(|word| word.text.clone())) else { continue };
        match option {
            "prefix" => found.prefix = value.filter(|value| !value.eq_ignore_ascii_case("none")),
            "prefix2" => found.prefix2 = value.filter(|value| !value.eq_ignore_ascii_case("none")),
            "base-index" => found.base = value.and_then(|value| value.parse().ok()).unwrap_or(0),
            _ => {}
        }
    }
    found
}

/// The keys of a `tmux.conf`.
pub fn keys(text: &str) -> KeyRead {
    let mut gather = Gather::default();
    let (_, long, cut) = keys::lines_of(text);
    keys::say_limits(&mut gather, long, cut);
    let all: Vec<Vec<Tok>> = joined(text).iter().flat_map(|line| commands(line)).collect();
    let settings = settings_of(&all);
    let prefix_text = settings.prefix.clone();
    let prefix_stroke = prefix_text.as_deref().map(stroke_of);
    let mut uses_prefix = false;
    for command in &all {
        let Some(name) = command.first().map(|word| word.text.as_str()) else { continue };
        let args = &command[1..];
        match name {
            "bind" | "bind-key" => {
                // `bind [-nr] [-T table] [-N note] key command`.
                let (mut table, mut at) = ("prefix".to_string(), 0);
                while at < args.len() && args[at].text.starts_with('-') && args[at].text.len() > 1 {
                    let flag = args[at].text.clone();
                    at += 1;
                    if flag.contains('n') && !flag.contains('N') {
                        table = "root".to_string();
                    }
                    if flag.contains('T') && !flag.contains('N') {
                        if let Some(named) = args.get(at) {
                            table = named.text.clone();
                        }
                        at += 1;
                    } else if flag.contains('N') && !flag.contains('T') {
                        at += 1;
                    }
                }
                let Some(key) = args.get(at).map(|word| word.text.clone()) else { continue };
                let words = &args[at + 1..];
                let does = words.iter().map(|word| word.text.as_str()).collect::<Vec<_>>().join(" ");
                let shown_key = |table: &str| if table == "prefix" { format!("{} {key}", prefix_text.as_deref().unwrap_or("prefix")) } else { key.clone() };
                let id = format!("{table}:{key}");
                if is_mouse(&key) {
                    gather.add(id, KeyPlan::left(&key, &does, "A binding of the mouse, and Cursio's keys are keys"));
                    continue;
                }
                if table != "prefix" && table != "root" {
                    let why = if table.starts_with("copy-mode") {
                        "A key of tmux's copy mode; the keys of Cursio's copy mode are fixed, and no file sets them".to_string()
                    } else {
                        format!("A key of the key table {}, and Cursio has one prefix and no key tables", keys::shown(&table))
                    };
                    gather.add(id, KeyPlan::left(&shown_key(&table), &does, why));
                    continue;
                }
                let stroke = match stroke_of(&key) {
                    Ok(stroke) => stroke,
                    Err(why) => {
                        gather.add(id, KeyPlan::left(&shown_key(&table), &does, why));
                        continue;
                    }
                };
                // More than one command in a row (`\;` between them) comes to nothing, except the pair that moves a window along.
                let segments: Vec<&[Tok]> = words.split(|word| word.text == ";").filter(|segment| !segment.is_empty()).collect();
                let outcome = match segments.as_slice() {
                    [] => Err("It runs nothing".to_string()),
                    [one] => command_of(one, settings.base),
                    [first, second] => match (first.first().map(|word| word.text.as_str()), second.first().map(|word| word.text.as_str())) {
                        (Some("swap-window" | "swapw"), Some("select-window" | "selectw"))
                            if value_of(&first[1..], 't') == value_of(&second[1..], 't') && value_of(&first[1..], 't').as_deref() == Some("-1") =>
                        {
                            Ok("move-tab-left")
                        }
                        (Some("swap-window" | "swapw"), Some("select-window" | "selectw"))
                            if value_of(&first[1..], 't') == value_of(&second[1..], 't') && value_of(&first[1..], 't').as_deref() == Some("+1") =>
                        {
                            Ok("move-tab-right")
                        }
                        _ => Err("It runs more than one command in a row, and a key of Cursio runs one".to_string()),
                    },
                    _ => Err("It runs more than one command in a row, and a key of Cursio runs one".to_string()),
                };
                let word = if table == "prefix" { Ok(stroke.chain()) } else { stroke.chord() };
                let plan = match (outcome, word) {
                    (Ok(command), Ok(word)) => {
                        uses_prefix |= table == "prefix";
                        KeyPlan::mapped(&shown_key(&table), &does, command, word)
                    }
                    (Err(why), _) | (_, Err(why)) => KeyPlan::left(&shown_key(&table), &does, why),
                };
                gather.add(id, plan);
            }
            "unbind" | "unbind-key" => {
                let mut table = "prefix".to_string();
                let mut at = 0;
                while at < args.len() && args[at].text.starts_with('-') && args[at].text.len() > 1 {
                    let flag = args[at].text.clone();
                    at += 1;
                    if flag.contains('n') {
                        table = "root".to_string();
                    }
                    if flag.contains('T') {
                        if let Some(named) = args.get(at) {
                            table = named.text.clone();
                        }
                        at += 1;
                    }
                    if flag.contains('a') {
                        at = args.len();
                    }
                }
                if let Some(key) = args.get(at) {
                    gather.unbind(&format!("{table}:{}", key.text));
                }
            }
            _ => {}
        }
    }
    if let Some(second) = &settings.prefix2 {
        gather.add("set:prefix2".to_string(), KeyPlan::left(second, "prefix2", "A second prefix, and Cursio has one"));
    }
    match (&prefix_text, &prefix_stroke) {
        (Some(text), Some(Ok(stroke))) => {
            let (word, why) = match stroke.chord() {
                Ok(word) => (Some(word), None),
                Err(why) => (None, Some(why)),
            };
            if uses_prefix || (word.is_some() && settings.prefix.as_deref() != Some("C-b")) {
                gather.prefix = Some(PrefixPlan { found: Theirs::new(text, "prefix"), word, why });
            }
        }
        (Some(text), Some(Err(why))) => {
            gather.prefix = Some(PrefixPlan { found: Theirs::new(text, "prefix"), word: None, why: Some(why.clone()) });
        }
        _ => {
            if all.iter().any(|command| matches!(command.first().map(|word| word.text.as_str()), Some("bind" | "bind-key"))) {
                gather.note("The file turns tmux's prefix off, so its keys after the prefix cannot be pressed");
            }
        }
    }
    let mut read = gather.finish();
    // With no prefix, or a prefix that Cursio cannot have, a key after it is a key that cannot be pressed.
    let unusable = read.prefix.as_ref().is_some_and(|prefix| prefix.word.is_none());
    if settings.prefix.is_none() || unusable {
        let why = if unusable { "tmux's prefix is a key that Cursio cannot have, so this key cannot be pressed" } else { "The file turns tmux's prefix off, so this key cannot be pressed" };
        for plan in &mut read.plans {
            if plan.line.as_deref().is_some_and(|line| line.starts_with("prefix ")) {
                *plan = plan.clone().demoted(why);
            }
        }
    }
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_read_as_tmux_reads_them() {
        let one = |line: &str| -> Vec<Vec<String>> { commands(line).into_iter().map(|command| command.into_iter().map(|word| word.text).collect()).collect() };
        assert_eq!(one("bind c new-window"), [["bind", "c", "new-window"]]);
        assert_eq!(one("bind '\"' split-window -v # why"), [["bind", "\"", "split-window", "-v"]]);
        assert_eq!(one("bind x split-window \\; select-pane -U"), [["bind", "x", "split-window", ";", "select-pane", "-U"]]);
        assert_eq!(one("set -g a b; set -g c d"), [["set", "-g", "a", "b"], ["set", "-g", "c", "d"]]);
        assert_eq!(one("bind r { source-file ~/.tmux.conf }"), [["bind", "r", "{ source-file ~/.tmux.conf }"]]);
        assert!(one("# bind c new-window").is_empty());
    }

    #[test]
    fn a_key_is_spelled_as_tmux_spells_it() {
        let word = |text: &str| stroke_of(text).map(|stroke| stroke.chord().unwrap_or_else(|_| stroke.chain()));
        assert_eq!(word("C-a").as_deref(), Ok("ctrl-a"));
        assert_eq!(word("M-Left").as_deref(), Ok("alt-left"));
        assert_eq!(word("C-M-Up").as_deref(), Ok("ctrl-alt-up"));
        assert_eq!(word("M-C-Up").as_deref(), Ok("ctrl-alt-up"));
        assert_eq!(word("C-S-Left").as_deref(), Ok("ctrl-shift-left"));
        assert_eq!(word("C--").as_deref(), Ok("ctrl--"));
        assert_eq!(word("^b").as_deref(), Ok("ctrl-b"));
        assert_eq!(word("BTab").as_deref(), Ok("prefix shift-tab"), "no modifier but Shift: it is a key after a prefix or nothing");
        assert!(stroke_of("KP0").is_err());
    }
}

#[cfg(test)]
mod hostile_tests;
