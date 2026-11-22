//! A block of a YAML file that Cursio owns, between two marker lines.
//!
//! Hermes keeps its settings in one `config.yaml` that is the person's own (130 KB of their keys and comments on the real one that was
//! seen), and everything in it that is not Cursio's must come back byte for byte. There is no YAML library in Cursio and none is added: the
//! text is handled by its lines. A block is the WHOLE of one top-level key (`hooks:` with everything under it, `mcp_servers:` with its
//! servers) written between two comment lines, so that Cursio can find what it wrote, replace it and take it out again without having
//! read what the rest of the file says. For the same reason a file that has an ACTIVE line of that key of its own is refused in words:
//! a person's `hooks:` cannot be added to without moving their lines, and a second `hooks:` makes Hermes read one of the two.
//!
//! What goes back byte for byte: a file that ends in a line end gets the block after its last line, a file that ends with none gets a line
//! end and then a block that has none at its end (so that a block at the very end of a file with no final line end is how `take` tells
//! the line end was Cursio's), lines that end in CRLF get CRLF, and a link at the file is written through (that is `install::change`'s).

/// One block: the top-level key it holds and the words in its two marker lines.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block {
    /// The key at the top of the file that the block holds (`hooks`, `mcp_servers`).
    pub key: &'static str,
    /// What the marker lines call it (`hooks`, `MCP servers`); it is what a person reads of the block.
    pub name: &'static str,
}

impl Block {
    pub(crate) const fn new(key: &'static str, name: &'static str) -> Block {
        Block { key, name }
    }

    /// The opening line. A line is the opening of the block when it STARTS with `opens`: what follows it is a sentence for a person.
    fn opening(&self, uninstall: &str) -> String {
        format!("{} Cursio keeps the lines down to the closing mark; `{uninstall}` takes them out", self.opens())
    }

    fn opens(&self) -> String {
        format!("# >>> Cursio {} >>>", self.name)
    }

    fn closing(&self) -> String {
        format!("# <<< Cursio {} <<<", self.name)
    }
}

/// A line of a text: where it starts, where it ends (after its line end), and what is in it without the line end.
struct Line<'a> {
    start: usize,
    end: usize,
    body: &'a str,
}

fn lines(text: &str) -> Vec<Line<'_>> {
    let mut found = Vec::new();
    let mut start = 0;
    for piece in text.split_inclusive('\n') {
        let end = start + piece.len();
        found.push(Line { start, end, body: piece.trim_end_matches(['\n', '\r']) });
        start = end;
    }
    found
}

/// The line end that a text uses: CRLF when its first line ends so, else LF.
fn eol_of(text: &str) -> &'static str {
    match text.find('\n') {
        Some(at) if text[..at].ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// Whether `body` (a line, no line end) is a line of the top-level key `key` with its value after it or under it: the key at the very first column, bare or in
/// quotes, then a colon that a space, a tab or the end of the line follows. A line that is indented, a comment and a sequence item are not.
pub(crate) fn is_key_line(body: &str, key: &str) -> bool {
    let after = if let Some(rest) = body.strip_prefix('"') {
        rest.strip_prefix(key).and_then(|rest| rest.strip_prefix('"'))
    } else if let Some(rest) = body.strip_prefix('\'') {
        rest.strip_prefix(key).and_then(|rest| rest.strip_prefix('\''))
    } else {
        body.strip_prefix(key)
    };
    let Some(after) = after else { return false };
    let Some(after) = after.trim_start_matches([' ', '\t']).strip_prefix(':') else { return false };
    after.is_empty() || after.starts_with([' ', '\t'])
}

/// Where the block is in the text, as the byte span from the first column of its opening line to the end of its closing line (with that line's end): none when the text has
/// neither mark, and an error in words when it has one without the other, in the wrong order or more than once (what Cursio cannot tell is its own, it does not touch).
fn span_of(all: &[Line<'_>], block: &Block) -> Result<Option<(usize, usize)>, String> {
    let (opens, closes) = (block.opens(), block.closing());
    let mut opening = Vec::new();
    let mut closing = Vec::new();
    for (at, line) in all.iter().enumerate() {
        if line.body.starts_with(&opens) {
            opening.push(at);
        } else if line.body.trim_end() == closes {
            closing.push(at);
        }
    }
    match (opening.as_slice(), closing.as_slice()) {
        ([], []) => Ok(None),
        ([first], [last]) if first < last => Ok(Some((all[*first].start, all[*last].end))),
        _ => Err(format!(
            "has the marks of Cursio's {} lines more than once, or one without the other, so nothing was written; take the marks and the lines between them out by hand, or put the file back from its copy",
            block.name
        )),
    }
}

/// The lines of the text that are the block's key and are not inside the block: the numbers (from 1) of lines that a person wrote.
fn own_lines_of_the_key(all: &[Line<'_>], block: &Block, span: Option<(usize, usize)>) -> Vec<usize> {
    all.iter()
        .enumerate()
        .filter(|(_, line)| span.is_none_or(|(start, end)| line.start < start || line.start >= end))
        .filter(|(_, line)| is_key_line(line.body, block.key))
        .map(|(at, _)| at + 1)
        .collect()
}

/// What is said of a file that has a line of the block's key already, written by a person.
fn own_key_words(block: &Block, at: usize) -> String {
    format!(
        "has a `{key}:` of its own (line {at}), and Cursio never changes a line of yours, so nothing was written; put what Cursio would add into yours by hand, or take that one out and say it again",
        key = block.key
    )
}

/// A file that is one flow mapping (`{...}`), one flow list or a list of dashes has no top-level keys to look at, and a block would not be part of it.
fn refuse_flow(all: &[Line<'_>], block: &Block) -> Result<(), String> {
    let first = all.iter().map(|line| line.body.trim()).find(|body| !body.is_empty() && !body.starts_with('#') && *body != "---");
    match first {
        Some(body) if body.starts_with(['{', '[']) || body == "-" || body.starts_with("- ") => Err(format!(
            "is written as one {} and not as lines of keys, so Cursio's {} cannot be added to it; nothing was written",
            if body.starts_with('{') { "mapping in braces" } else { "list" },
            block.name
        )),
        _ => Ok(()),
    }
}

/// The text with the block in it and the block's lines as `body` (the key and all under it, no mark, no line end at the end), or none when the text has just that block already.
/// `uninstall` is the command that takes it out again, said in the opening line. An error in words when a line of the key is the person's, or the marks are not in order.
pub(crate) fn put(text: Option<&str>, block: &Block, body: &[String], uninstall: &str) -> Result<Option<String>, String> {
    let text = text.unwrap_or("");
    let all = lines(text);
    let span = span_of(&all, block)?;
    if let Some(at) = own_lines_of_the_key(&all, block, span).first() {
        return Err(own_key_words(block, *at));
    }
    if span.is_none() {
        refuse_flow(&all, block)?;
    }
    let eol = match span {
        Some((start, end)) => eol_of(&text[start..end]),
        None => eol_of(text),
    };
    let mut made = vec![block.opening(uninstall)];
    made.extend(body.iter().cloned());
    made.push(block.closing());
    let made = made.join(eol);
    Ok(match span {
        Some((start, end)) => {
            let new = if text[start..end].ends_with('\n') { format!("{made}{eol}") } else { made };
            (text[start..end] != new).then(|| format!("{}{new}{}", &text[..start], &text[end..]))
        }
        None if text.is_empty() || text.ends_with('\n') => Some(format!("{text}{made}{eol}")),
        // The last line of the file has no line end: Cursio's is what ends it, and the block has none, which is how `take` knows.
        None => Some(format!("{text}{eol}{made}")),
    })
}

/// The text without the block, or none when it has none. What `put` added is gone and nothing else: a file that had no final line end has none again.
pub(crate) fn take(text: Option<&str>, block: &Block) -> Result<Option<String>, String> {
    let Some(text) = text else { return Ok(None) };
    let all = lines(text);
    let Some((start, end)) = span_of(&all, block)? else { return Ok(None) };
    let mut before = &text[..start];
    let after = &text[end..];
    if after.is_empty() && !text[start..end].ends_with('\n') {
        before = before.strip_suffix("\r\n").or_else(|| before.strip_suffix('\n')).unwrap_or(before);
    }
    Ok(Some(format!("{before}{after}")))
}

/// What the text has of the block: the lines in it (as the text has them, no line ends, no marks), none when it has no block. A line of the key outside the block is told too (its
/// number), because Hermes reads one `hooks:` of two and a status that says "installed" would be wrong.
pub(crate) struct Seen {
    pub body: Option<Vec<String>>,
    pub own_line: Option<usize>,
}

pub(crate) fn seen(text: Option<&str>, block: &Block) -> Result<Seen, String> {
    let text = text.unwrap_or("");
    let all = lines(text);
    let span = span_of(&all, block)?;
    let own_line = own_lines_of_the_key(&all, block, span).first().copied();
    let body = span.map(|(start, end)| {
        let inside: Vec<&Line<'_>> = all.iter().filter(|line| line.start >= start && line.end <= end).collect();
        // Without the opening and the closing line.
        inside.iter().skip(1).take(inside.len().saturating_sub(2)).map(|line| line.body.to_string()).collect()
    });
    Ok(Seen { body, own_line })
}

/// The names of the entries under the top-level key `key`, read from the lines: the keys of the first level below it (`servers:` of `mcp_servers:`), in the order they are
/// written, quotes taken off. None when the file has no active line of the key. An error in words for what the lines do not allow to be read: the key's value written on
/// its own line (`key: {...}` with something in it, `key: [a]`), a name that is not a plain key, a tab where the level of a line should be.
pub(crate) fn names_under(text: &str, key: &str) -> Result<Option<Vec<String>>, String> {
    let all = lines(text);
    let Some(top) = all.iter().position(|line| is_key_line(line.body, key)) else { return Ok(None) };
    let head = all[top].body.trim_end();
    let value = head[head.find(':').map_or(head.len(), |at| at + 1)..].trim();
    let value = if value.starts_with('#') { "" } else { value.split(" #").next().unwrap_or("").trim() };
    if !value.is_empty() && !matches!(value, "{}" | "~" | "null" | "Null" | "NULL") {
        return Err(format!("has `{key}` written on one line (`{key}: {}`), which Cursio does not read; its servers are not counted", crate::graphemes::head(value, 24)));
    }
    let mut names: Vec<String> = Vec::new();
    let mut level: Option<usize> = None;
    for line in &all[top + 1..] {
        let body = line.body;
        let trimmed = body.trim_start_matches(' ');
        if body.trim().is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('\t') {
            return Err(format!("has a tab in the lines of `{key}`, which YAML does not allow and Cursio does not read"));
        }
        let indent = body.len() - trimmed.len();
        if indent == 0 {
            // The next key at the top: the block of this one is over. (A document mark or a list item at the first column ends it too.)
            break;
        }
        let at = *level.get_or_insert(indent);
        if indent != at {
            continue;
        }
        let Some(name) = key_of(trimmed) else {
            return Err(format!("has a line under `{key}` that Cursio cannot read as a name and a colon: {}", crate::graphemes::head(trimmed, 30)));
        };
        names.push(name);
    }
    Ok(Some(names))
}

/// The key that a line of a mapping starts with: bare, or in single or double quotes, up to its colon; none for what is no key.
fn key_of(trimmed: &str) -> Option<String> {
    let (name, rest) = if let Some(rest) = trimmed.strip_prefix('"') {
        let close = rest.find('"')?;
        (rest[..close].to_string(), &rest[close + 1..])
    } else if let Some(rest) = trimmed.strip_prefix('\'') {
        let close = rest.find('\'')?;
        (rest[..close].to_string(), &rest[close + 1..])
    } else {
        let colon = trimmed.find(':')?;
        (trimmed[..colon].trim_end().to_string(), &trimmed[colon..])
    };
    let rest = rest.trim_start_matches([' ', '\t']).strip_prefix(':')?;
    (!name.is_empty() && !name.starts_with(['-', '?', '&', '*', '!', '|', '>', '%', '@', '`']) && (rest.is_empty() || rest.starts_with([' ', '\t']))).then_some(name)
}

/// A string as a YAML scalar in double quotes: the backslash, the quote and the characters that a line cannot hold are escaped.
pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}
