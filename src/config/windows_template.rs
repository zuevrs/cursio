//! The settings file as a Windows computer gets it (`build208_win_words_and_dead_rows`, w4).
//!
//! `TEMPLATE` is the one template of the file, and it is written in a Mac's words (Option, Cmd, the menu bar, macOS, the Dock) and has the keys that only a Mac has.
//! It is not kept twice. On Windows the file is made from it when it is written (`config::template`): the keys that only a Mac has are left out, with the words
//! above them, and the other words are said as Windows says them, by the rules of `windows_template.txt` (the first lines of that file say how a rule is written).
//! A Mac's file, and a Linux one, is `TEMPLATE` itself, the same bytes: `windows_template_tests` holds that, and holds that no word of a Mac stays in the file of
//! Windows except the ones that a table there gives a reason for.

use std::borrow::Cow;

/// The rules, a text that anyone can read: what is left out of the template and what is said another way.
pub(super) const RULES: &str = include_str!("windows_template.txt");

/// Whether the file that Cursio makes is made for Windows: it is on Windows, in the program itself. A test reads the Mac's template on every system, as the words of
/// a screen are read for a Mac in a test, and asks for the other by `template_for(true)`.
pub(super) fn here() -> bool {
    cfg!(windows) && !cfg!(test)
}

/// The template for a system: a Mac's, and a Linux one's, is `TEMPLATE` itself, the very same bytes; Windows' is made from it by the rules.
pub(super) fn template_for(windows: bool) -> Cow<'static, str> {
    if !windows {
        return Cow::Borrowed(super::TEMPLATE);
    }
    match for_windows(super::TEMPLATE, RULES) {
        Ok((text, _)) => Cow::Owned(text),
        // The rules are read by a test of their own, so a build that passes it never gets here; the template is still a file that works.
        Err(_) => Cow::Borrowed(super::TEMPLATE),
    }
}

/// One line of the rules.
enum Rule {
    /// `leave key NAME` or `leave key TABLE.NAME`: the key and the words directly above it.
    LeaveKey { table: Option<String>, key: String },
    /// `leave table NAME`: the table `[NAME]` whole.
    LeaveTable(String),
    /// `as MAC => WINDOWS`: each MAC of what is left, said as WINDOWS.
    Say { mac: String, windows: String },
}

/// The rules of a text, or the first line that is not one. A line that is empty or begins with `#` is a note.
fn parse(rules: &str) -> Result<Vec<Rule>, String> {
    let mut parsed = Vec::new();
    for (at, line) in rules.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("line {} of the rules, `{line}`, is not a rule", at + 1);
        if let Some(name) = line.strip_prefix("leave table ") {
            parsed.push(Rule::LeaveTable(name.to_string()));
        } else if let Some(name) = line.strip_prefix("leave key ") {
            let (table, key) = match name.split_once('.') {
                Some((table, key)) => (Some(table.to_string()), key),
                None => (None, name),
            };
            parsed.push(Rule::LeaveKey { table, key: key.to_string() });
        } else if let Some(rest) = line.strip_prefix("as ") {
            let (mac, windows) = rest.split_once(" =>").ok_or_else(bad)?;
            if mac.is_empty() {
                return Err(bad());
            }
            let windows = windows.strip_prefix(' ').unwrap_or(windows);
            parsed.push(Rule::Say { mac: unescaped(mac), windows: unescaped(windows) });
        } else {
            return Err(bad());
        }
    }
    Ok(parsed)
}

/// `\n` is a line end and `\\` is one backslash; any other backslash is itself.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('\\', Some('n')) => {
                chars.next();
                out.push('\n');
            }
            ('\\', Some('\\')) => {
                chars.next();
                out.push('\\');
            }
            _ => out.push(c),
        }
    }
    out
}

fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase() || c == '_') && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The table that a line opens, as the template writes one: `# [name]` or `# [[name]]`.
fn table_of(line: &str) -> Option<&str> {
    let inner = line.strip_prefix("# [")?.strip_suffix(']')?;
    let name = inner.strip_prefix('[').and_then(|name| name.strip_suffix(']')).unwrap_or(inner);
    is_name(name).then_some(name)
}

/// Whether a line is a key of the template, as it writes one: `# name = value`.
fn is_key_line(line: &str) -> bool {
    line.strip_prefix("# ").and_then(|rest| rest.split_once(" = ")).is_some_and(|(name, _)| is_name(name))
}

/// The template made for Windows by `rules`, and the rules that found nothing to act on (a key or a table that the template has not, a phrase that is not in what was
/// left of it): a test says there are none. `Err` is for a text that is not a list of rules.
///
/// The template is read as paragraphs, which a blank line ends. A key is taken out with the lines of words directly above it, up to the key or the table before; a
/// paragraph that has nothing left is taken out. With no rules the result is the template itself, byte for byte.
pub(super) fn for_windows(template: &str, rules: &str) -> Result<(String, Vec<String>), String> {
    let rules = parse(rules)?;
    let mut lost: Vec<bool> = vec![true; rules.len()];
    let mut paragraphs: Vec<Vec<&str>> = Vec::new();
    for paragraph in template.split("\n\n") {
        let mut lines: Vec<&str> = paragraph.split('\n').collect();
        let table = lines.iter().find_map(|line| table_of(*line));
        let mut gone = false;
        for (at, rule) in rules.iter().enumerate() {
            match rule {
                Rule::LeaveTable(name) if table == Some(name.as_str()) => {
                    lost[at] = false;
                    gone = true;
                }
                Rule::LeaveKey { table: only, key } if only.as_deref().is_none_or(|only| table == Some(only)) => {
                    let start = format!("# {key} = ");
                    while let Some(row) = lines.iter().position(|line| line.starts_with(&start)) {
                        lost[at] = false;
                        let mut from = row;
                        while from > 0 && !is_key_line(lines[from - 1]) && table_of(lines[from - 1]).is_none() {
                            from -= 1;
                        }
                        lines.drain(from..=row);
                    }
                }
                _ => {}
            }
        }
        if !gone && !lines.is_empty() {
            paragraphs.push(lines);
        }
    }
    let mut text = paragraphs.iter().map(|lines| lines.join("\n")).collect::<Vec<_>>().join("\n\n");
    for (at, rule) in rules.iter().enumerate() {
        if let Rule::Say { mac, windows } = rule {
            if text.contains(mac.as_str()) {
                lost[at] = false;
                text = text.replace(mac.as_str(), windows);
            }
        }
    }
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let said = |rule: &Rule| match rule {
        Rule::LeaveKey { table: Some(table), key } => format!("leave key {table}.{key}"),
        Rule::LeaveKey { table: None, key } => format!("leave key {key}"),
        Rule::LeaveTable(name) => format!("leave table {name}"),
        Rule::Say { mac, .. } => format!("as {}", mac.replace('\n', "\\n")),
    };
    let lost = rules.iter().zip(lost).filter(|(_, lost)| *lost).map(|(rule, _)| said(rule)).collect();
    Ok((text, lost))
}
