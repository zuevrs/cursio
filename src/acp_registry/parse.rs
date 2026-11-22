//! What a row of the registry is made of, read from a file of a stranger. Each row is read on its own: one that is odd is left out and counted,
//! never a crash, and never a reason to lose the others. What decides WHAT would run (a package, a program, a word after it) is checked here
//! strictly, so that a word that could be an option, that has a control sign, one that takes no room or one that turns the line round in it is no
//! command. What is only shown (a name, a line of what it is) is cleaned to one line and cut whole by `graphemes`. Text is data: nothing here
//! is given to a shell, and `Row::line` puts a word that a shell would take in quotes.

use super::{How, MOST_ABOUT, MOST_NAME_SHOWN, MOST_ROWS, Registry, Row, Why};
use crate::{catalogue, graphemes};
use serde_json::{Map, Value};

/// The longest id, and the most words that the form of an agent of your own takes after its program (as `catalogue.rs` has it).
const MOST_ID: usize = 64;
const MOST_WORD: usize = 400;
const MOST_WORDS: usize = 40;
const MOST_HOMEPAGE: usize = 200;
/// The longest name that the form takes.
const MOST_FORM_NAME: usize = 40;

/// The rows of a registry file, in the order of their names, and how many agents were left out. The file is an object with a list `agents`, or
/// the list itself; anything else, or text that is not json, is `Unreadable`. The window parses the bytes itself (it keeps the parsed file as its copy),
/// so this is the way in of the tests, which give a file as bytes.
#[cfg(test)]
pub fn rows_of(body: &[u8], platform: &str) -> Result<Registry, Why> {
    let value: Value = serde_json::from_slice(body).map_err(|_| Why::Unreadable)?;
    rows_of_value(&value, platform)
}

/// `rows_of` for a file that is parsed already.
pub fn rows_of_value(value: &Value, platform: &str) -> Result<Registry, Why> {
    let list = match value {
        Value::Array(list) => list,
        Value::Object(map) => map.get("agents").and_then(Value::as_array).ok_or(Why::Unreadable)?,
        _ => return Err(Why::Unreadable),
    };
    let mut registry = Registry::default();
    for (at, agent) in list.iter().enumerate() {
        if at >= MOST_ROWS {
            registry.skipped += list.len() - MOST_ROWS;
            break;
        }
        match read_row(agent, platform) {
            Some(row) if !registry.rows.iter().any(|known| known.id == row.id) => registry.rows.push(row),
            _ => registry.skipped += 1,
        }
    }
    registry.rows.sort_by_cached_key(|row| (row.name.to_lowercase(), row.id.clone()));
    Ok(registry)
}

fn read_row(agent: &Value, platform: &str) -> Option<Row> {
    let map = agent.as_object()?;
    let id = map.get("id")?.as_str().filter(|id| is_id(id))?.to_string();
    let (how, command) = command_of(map.get("distribution")?, platform)?;
    let name = text_of(map, "name", MOST_NAME_SHOWN);
    let name = if name.is_empty() { id.clone() } else { name };
    let about = text_of(map, "description", MOST_ABOUT);
    let homepage = ["website", "homepage", "repository"].into_iter().find_map(|key| map.get(key)?.as_str().filter(|page| is_page(page))).unwrap_or_default().to_string();
    Some(Row { id, name, about, homepage, how, command })
}

/// How the agent is started: the first of `npx`, `uvx` and a program for this platform that can be read, which is the order of what the person
/// has to bring (nothing, nothing, the program).
fn command_of(distribution: &Value, platform: &str) -> Option<(How, Vec<String>)> {
    let ways = distribution.as_object()?;
    if let Some(words) = ways.get("npx").and_then(|way| package_words(way, &["npx", "-y"])) {
        return Some((How::Npx, words));
    }
    if let Some(words) = ways.get("uvx").and_then(|way| package_words(way, &["uvx"])) {
        return Some((How::Uvx, words));
    }
    let words = ways.get("binary")?.get(platform).and_then(binary_words)?;
    Some((How::Binary, words))
}

/// `lead` (the program, and what it must be given), the package and the words after it. The package is the first thing `npx` and `uvx` take that
/// is not an option, so a package that begins with a dash would be an option of theirs and not what they run: it is no command.
fn package_words(way: &Value, lead: &[&str]) -> Option<Vec<String>> {
    let way = way.as_object()?;
    let package = way.get("package")?.as_str().filter(|package| is_package(package))?;
    let mut words: Vec<String> = lead.iter().map(|word| word.to_string()).collect();
    words.push(package.to_string());
    more_words(way, &mut words)?;
    Some(words)
}

/// A program that the person brings: the name of its file, as the archive has it (`./bin/agent` is `agent`).
fn binary_words(way: &Value) -> Option<Vec<String>> {
    let way = way.as_object()?;
    let mut words = vec![binary_name(way.get("cmd")?.as_str()?)?.to_string()];
    more_words(way, &mut words)?;
    Some(words)
}

/// The words that follow in `args`, each a word that may be run with; none when it is not said.
fn more_words(way: &Map<String, Value>, words: &mut Vec<String>) -> Option<()> {
    if let Some(args) = way.get("args").filter(|args| !args.is_null()) {
        for arg in args.as_array()? {
            words.push(arg.as_str().filter(|arg| is_word(arg))?.to_string());
        }
    }
    (words.len() - 1 <= MOST_WORDS).then_some(())
}

/// A word that is run with: not long, and no control sign, no sign that takes no room and none that turns what is round it the other way.
fn is_word(word: &str) -> bool {
    word.chars().count() <= MOST_WORD && !word.chars().any(|ch| ch.is_control() || graphemes::is_unseen(ch))
}

fn is_package(word: &str) -> bool {
    !word.is_empty() && !word.starts_with('-') && is_word(word) && !word.chars().any(char::is_whitespace)
}

/// The file's name of a program: the last part of a relative path that does not go up, which is a plain name.
fn binary_name(cmd: &str) -> Option<&str> {
    if cmd.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = cmd.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    if parts.contains(&"..") {
        return None;
    }
    let name = parts.pop()?;
    let plain = name.len() <= MOST_WORD
        && name.chars().next().is_some_and(|first| first.is_ascii_alphanumeric())
        && name.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '+' | '-'));
    plain.then_some(name)
}

/// The registry's own name for an agent: a short word of letters, digits and `. _ -` that begins with a letter or a digit.
fn is_id(id: &str) -> bool {
    id.len() <= MOST_ID
        && id.chars().next().is_some_and(|first| first.is_ascii_alphanumeric())
        && id.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// A page that may be opened: `https`, a plain host (letters, digits, `.` and `-`, and a port), no name and no secret before it, and nothing in it
/// that is a space, a control sign, a sign that takes no room or a backslash.
fn is_page(page: &str) -> bool {
    let Some(rest) = page.strip_prefix("https://") else { return false };
    if page.chars().count() > MOST_HOMEPAGE || page.chars().any(|ch| ch.is_control() || ch.is_whitespace() || graphemes::is_unseen(ch) || ch == '\\') {
        return false;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let (name, port) = host.split_once(':').unwrap_or((host, ""));
    !name.is_empty()
        && !name.starts_with(['.', '-'])
        && name.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-'))
        && port.chars().all(|ch| ch.is_ascii_digit())
}

/// A text to show of a row: one line (a gap of any kind is one space), no control sign and no sign that takes no room or turns the line round (the
/// two that join letters, which a script and an emoji need, stay), cut whole and with no space at its end.
fn text_of(map: &Map<String, Value>, key: &str, most: usize) -> String {
    let Some(text) = map.get(key).and_then(Value::as_str) else { return String::new() };
    let mut out = String::new();
    let mut gap = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            gap = true;
        } else if !ch.is_control() && (!graphemes::is_unseen(ch) || matches!(ch, '\u{200c}' | '\u{200d}')) {
            if gap && !out.is_empty() {
                out.push(' ');
            }
            gap = false;
            out.push(ch);
        }
        // The text of a hostile file is read as far as the cut and not past it.
        if out.len() > most * 8 {
            break;
        }
    }
    graphemes::head(&out, most).trim_end().to_string()
}

impl Row {
    /// The name that the form of an agent of your own takes for this row: the registry's name with what the form refuses taken out (a sign that is
    /// no letter or digit and not one of ` - _ . ( ) +` is a space, two dashes are one), cut at the most the form takes; the id when the name has
    /// no letter left.
    pub fn form_name(&self) -> String {
        [&self.name, &self.id]
            .into_iter()
            .map(|text| form_safe(text))
            .find(|name| catalogue::check_name(name).is_ok())
            .unwrap_or_else(|| tr!("Registry agent").to_string())
    }
}

fn form_safe(text: &str) -> String {
    let spaced: String = text.chars().map(|ch| if ch.is_alphanumeric() || " -_.()+".contains(ch) { ch } else { ' ' }).collect();
    let mut name = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    while name.contains("--") {
        name = name.replace("--", "-");
    }
    graphemes::head(&name, MOST_FORM_NAME).trim_end().to_string()
}

/// Whether two commands start the same agent: the same words, except that the version a package word names is not looked at (the first word after
/// the program that does not begin with a dash, for `npx` and `uvx`: the card of an agent pins one version and the registry names the newest).
pub fn same_command(a: &[String], b: &[String]) -> bool {
    if a.is_empty() || a.len() != b.len() || a[0] != b[0] {
        return false;
    }
    let package = |words: &[String]| matches!(words[0].as_str(), "npx" | "uvx").then(|| words.iter().skip(1).position(|word| !word.starts_with('-')).map(|at| at + 1)).flatten();
    let (at_a, at_b) = (package(a), package(b));
    a.iter().zip(b).enumerate().all(|(at, (left, right))| {
        if Some(at) == at_a && Some(at) == at_b {
            crate::vendors::npm_spec::split(left).0 == crate::vendors::npm_spec::split(right).0
        } else {
            left == right
        }
    })
}
