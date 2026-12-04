//! The edit of a JSON file by its text: ONE value set, ONE member taken out, or ONE element of a list taken out or put back, and every other byte of the file where it was: the
//! order of the keys, the indentation, the spaces round a colon, the line ends and whatever else the agent wrote there. The file is not parsed and printed again (`serde_json` would
//! print it with spaces of its own); this finds where in the text the value is and changes that part alone.
//!
//! JSON is read as the agents read it, strictly: a comment, a trailing comma or a single quote makes the text no JSON, and a text that is not is not edited. A key that stands twice
//! in an object on the way is a fault of its own (`Fault::Twice`): the agent reads the last of them, an editor shows both, and which is meant is not Cursio's to guess.
//!
//! Every edit is checked before it is given back: the new text is read as JSON again and has to be the old document with that one change made on its tree, so a scanner that went
//! wrong ends in `Fault::Reformats` and never in a file. Nothing here reads or writes a file: it is text in and text out (`write.rs` is the one that touches the disk, and `rules.rs`
//! reads a list of rules with `elements`).

use serde_json::{Map, Value};

/// How deep a document may go before it is no settings file: a bomb of brackets must end in a fault, and never in the end of the stack.
const DEEPEST: usize = 64;

/// Why a text was not edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    /// The text is not JSON; this is the byte where it stopped being one.
    Invalid(usize),
    /// A key that stands twice in an object on the path.
    Twice,
    /// A list, an object or a value of another kind where one value, or an object, was needed.
    NotOneValue,
    /// The edit would have changed more than the one value, or what was made did not read back as what was meant.
    Reformats,
}

/// Bytes `start..end` of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    start: usize,
    end: usize,
}

/// What stands in the text: a value that is one (a string, a number, `true`, `false`, `null`), an object with its members, a list with its elements; each with where it is.
#[derive(Debug)]
enum Node {
    Scalar(Span),
    Object(Span, Vec<Member>),
    Array(Span, Vec<Node>),
}

impl Node {
    fn span(&self) -> Span {
        match self {
            Node::Scalar(span) | Node::Object(span, _) | Node::Array(span, _) => *span,
        }
    }
}

/// One member of an object: its name as it reads (escapes undone), where the name stands with its quotes, and its value.
#[derive(Debug)]
struct Member {
    key: String,
    at: Span,
    value: Node,
}

impl Member {
    /// The member from its name to the end of its value.
    fn span(&self) -> Span {
        Span { start: self.at.start, end: self.value.span().end }
    }
}

// ---- reading -------------------------------------------------------------------------------------------------------------------------

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn skip(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn bad<T>(&self) -> Result<T, Fault> {
        Err(Fault::Invalid(self.at))
    }

    fn value(&mut self, depth: usize) -> Result<Node, Fault> {
        if depth > DEEPEST {
            return self.bad();
        }
        self.skip();
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => self.array(depth),
            Some(b'"') => self.string().map(Node::Scalar),
            Some(_) => self.literal(),
            None => self.bad(),
        }
    }

    /// A string that begins at the cursor, with its quotes. What is inside is read by `serde_json`, so an escape that is none, or half of a pair of surrogates, is no JSON.
    fn string(&mut self) -> Result<Span, Fault> {
        let start = self.at;
        self.at += 1;
        loop {
            match self.peek() {
                None => return Err(Fault::Invalid(start)),
                Some(b'"') => {
                    self.at += 1;
                    break;
                }
                Some(b'\\') => self.at += 2,
                Some(byte) if byte < 0x20 => return self.bad(),
                Some(_) => self.at += 1,
            }
        }
        let span = Span { start, end: self.at };
        match serde_json::from_str::<String>(&self.text[span.start..span.end]) {
            Ok(_) => Ok(span),
            Err(_) => Err(Fault::Invalid(start)),
        }
    }

    /// A number, `true`, `false` or `null` that begins at the cursor.
    fn literal(&mut self) -> Result<Node, Fault> {
        let start = self.at;
        while let Some(byte) = self.peek() {
            if matches!(byte, b',' | b']' | b'}' | b' ' | b'\t' | b'\n' | b'\r') {
                break;
            }
            self.at += 1;
        }
        match serde_json::from_str::<Value>(&self.text[start..self.at]) {
            Ok(Value::Number(_) | Value::Bool(_) | Value::Null) => Ok(Node::Scalar(Span { start, end: self.at })),
            _ => Err(Fault::Invalid(start)),
        }
    }

    fn object(&mut self, depth: usize) -> Result<Node, Fault> {
        let start = self.at;
        self.at += 1;
        let mut members = Vec::new();
        self.skip();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Node::Object(Span { start, end: self.at }, members));
        }
        loop {
            self.skip();
            if self.peek() != Some(b'"') {
                return self.bad();
            }
            let at = self.string()?;
            let key: String = serde_json::from_str(&self.text[at.start..at.end]).map_err(|_| Fault::Invalid(at.start))?;
            self.skip();
            if self.peek() != Some(b':') {
                return self.bad();
            }
            self.at += 1;
            let value = self.value(depth + 1)?;
            members.push(Member { key, at, value });
            self.skip();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    break;
                }
                _ => return self.bad(),
            }
        }
        Ok(Node::Object(Span { start, end: self.at }, members))
    }

    fn array(&mut self, depth: usize) -> Result<Node, Fault> {
        let start = self.at;
        self.at += 1;
        let mut items = Vec::new();
        self.skip();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Node::Array(Span { start, end: self.at }, items));
        }
        loop {
            items.push(self.value(depth + 1)?);
            self.skip();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    break;
                }
                _ => return self.bad(),
            }
        }
        Ok(Node::Array(Span { start, end: self.at }, items))
    }
}

/// The text as one tree, for a document whose root is an object (a settings file is nothing else).
fn parse(text: &str) -> Result<Node, Fault> {
    let mut reader = Reader { text, at: 0 };
    let root = reader.value(0)?;
    reader.skip();
    if reader.at != text.len() {
        return reader.bad();
    }
    match root {
        Node::Object(..) => Ok(root),
        _ => Err(Fault::NotOneValue),
    }
}

// ---- finding -------------------------------------------------------------------------------------------------------------------------

/// The member called `name`: none, one, or a fault where it stands twice.
fn find(members: &[Member], name: &str) -> Result<Option<usize>, Fault> {
    let mut found = None;
    for (at, member) in members.iter().enumerate() {
        if member.key == name {
            if found.is_some() {
                return Err(Fault::Twice);
            }
            found = Some(at);
        }
    }
    Ok(found)
}

/// An object with its place in the text and its members; a value of any other kind is not one.
fn object_of(node: &Node) -> Result<(Span, &[Member]), Fault> {
    match node {
        Node::Object(span, members) => Ok((*span, members)),
        _ => Err(Fault::NotOneValue),
    }
}

/// Where a walk down the names of a path ended.
enum Walk<'a> {
    /// Every name was there: the object that holds the last name, and the objects above it from the root, each with the member that leads on.
    Reached { chain: Vec<(Span, &'a [Member], usize)>, holder: (Span, &'a [Member]) },
    /// The name at `at` is not there, in the object `holder`.
    Missing { at: usize, holder: (Span, &'a [Member]) },
}

fn walk<'a>(root: &'a Node, names: &[&str]) -> Result<Walk<'a>, Fault> {
    let mut holder = object_of(root)?;
    let mut chain = Vec::new();
    for (at, name) in names.iter().enumerate() {
        match find(holder.1, name)? {
            Some(index) => {
                chain.push((holder.0, holder.1, index));
                holder = object_of(&holder.1[index].value)?;
            }
            None => return Ok(Walk::Missing { at, holder }),
        }
    }
    Ok(Walk::Reached { chain, holder })
}

// ---- laying out ----------------------------------------------------------------------------------------------------------------------

/// How the document lays out what a new member or element is put among: the blanks before it, the colon between a name and its value, and the indent of the lines.
struct Style {
    pretty: bool,
    unit: String,
    before: String,
    gap: String,
    indent: String,
    closing: String,
}

/// The blanks that stand right before `at`.
fn blanks_before(text: &str, at: usize) -> &str {
    let start = text[..at].trim_end_matches([' ', '\t', '\n', '\r']).len();
    &text[start..at]
}

/// The indent that the line holding byte `at` begins with.
fn indent_of_line(text: &str, at: usize) -> String {
    let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
    text[start..].chars().take_while(|ch| *ch == ' ' || *ch == '\t').collect()
}

/// One step of indent in the document: the indent of its first indented line (the first member of the root), and two spaces where it has none.
fn unit_of(text: &str) -> String {
    for line in text.lines().skip(1) {
        let indent: String = line.chars().take_while(|ch| *ch == ' ' || *ch == '\t').collect();
        if !indent.is_empty() && line.len() > indent.len() {
            return indent;
        }
    }
    "  ".to_string()
}

fn style_of(text: &str, root: &Node, holder: Span, members: &[Member]) -> Style {
    let unit = unit_of(text);
    if let Some(last) = members.last() {
        let before = blanks_before(text, last.at.start).to_string();
        let gap = text[last.at.end..last.value.span().start].to_string();
        let indent = before.rsplit('\n').next().unwrap_or_default().to_string();
        return Style { pretty: before.contains('\n'), unit, before, gap, indent, closing: String::new() };
    }
    // An object with nothing in it takes the colon of the document's first member, and lays its member on a line of its own where the document has lines.
    let gap = match root {
        Node::Object(_, first) => first.first().map(|member| text[member.at.end..member.value.span().start].to_string()),
        _ => None,
    }
    .unwrap_or_else(|| ": ".to_string());
    let pretty = text.contains('\n') || text.trim() == &text[holder.start..holder.end];
    if !pretty {
        return Style { pretty, unit, before: String::new(), gap, indent: String::new(), closing: String::new() };
    }
    let line = indent_of_line(text, holder.start);
    let indent = format!("{line}{unit}");
    Style { pretty, unit, before: format!("\n{indent}"), gap, indent, closing: format!("\n{line}") }
}

/// `text` as a JSON string, with its quotes.
pub(super) fn json_string(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_string())
}

/// The value of a member that is made for a path: an object in an object down to the last name, which holds `value`.
fn build(names: &[&str], value: &str, style: &Style, indent: &str) -> String {
    let Some((name, rest)) = names.split_first() else { return value.to_string() };
    let deeper = format!("{indent}{}", style.unit);
    let inner = build(rest, value, style, &deeper);
    if style.pretty {
        format!("{{\n{deeper}{}{}{inner}\n{indent}}}", json_string(name), style.gap)
    } else {
        format!("{{{}{}{inner}}}", json_string(name), style.gap)
    }
}

/// `text` with a member `key` put at the end of the object `holder`, its value made by `make` once the layout is known.
fn insert_member(text: &str, root: &Node, holder: (Span, &[Member]), key: &str, make: impl FnOnce(&Style) -> String) -> String {
    let style = style_of(text, root, holder.0, holder.1);
    let member = format!("{}{}{}", json_string(key), style.gap, make(&style));
    match holder.1.last() {
        Some(last) => {
            let at = last.value.span().end;
            format!("{},{}{member}{}", &text[..at], style.before, &text[at..])
        }
        None => format!("{}{}{member}{}{}", &text[..holder.0.start + 1], style.before, style.closing, &text[holder.0.end - 1..]),
    }
}

/// What goes when item `at` of `items` is taken out of the object or list whose brackets are `holder`: the item with the comma after it and the blanks up to the next, or the comma
/// before it and the blanks up to it where it is the last, or everything between the brackets where it is the only one. The blanks before it stay, so that what follows stands where it stood.
fn cut(holder: Span, items: &[Span], at: usize) -> Span {
    if let Some(next) = items.get(at + 1) {
        Span { start: items[at].start, end: next.start }
    } else if at > 0 {
        Span { start: items[at - 1].end, end: items[at].end }
    } else {
        Span { start: holder.start + 1, end: holder.end - 1 }
    }
}

fn without(text: &str, gone: Span) -> String {
    format!("{}{}", &text[..gone.start], &text[gone.end..])
}

// ---- the check -----------------------------------------------------------------------------------------------------------------------

/// `new`, when it reads as the old text's document with the one change that `edit` makes on its tree, and a fault when it does not.
fn checked(old: &str, new: String, edit: impl FnOnce(&mut Value)) -> Result<String, Fault> {
    let mut expected: Value = serde_json::from_str(old).map_err(|_| Fault::Reformats)?;
    edit(&mut expected);
    let got: Value = serde_json::from_str(&new).map_err(|_| Fault::Reformats)?;
    if got == expected { Ok(new) } else { Err(Fault::Reformats) }
}

fn tree_set(root: &mut Value, path: &[&str], value: Value) {
    let Some((leaf, parents)) = path.split_last() else { return };
    let mut node = root;
    for name in parents {
        let Value::Object(map) = node else { return };
        node = map.entry(name.to_string()).or_insert_with(|| Value::Object(Map::new()));
    }
    if let Value::Object(map) = node {
        map.insert(leaf.to_string(), value);
    }
}

/// Takes the value at `path` out, and every object that this leaves with nothing in it but the root.
fn tree_unset(root: &mut Value, path: &[&str]) {
    fn go(node: &mut Value, path: &[&str]) -> bool {
        let (Value::Object(map), Some((first, rest))) = (node, path.split_first()) else { return false };
        // The last name of the path is taken out; a name above it is taken out when what is below it has nothing left.
        if rest.is_empty() || map.get_mut(*first).is_some_and(|child| go(child, rest)) {
            map.remove(*first);
        }
        map.is_empty()
    }
    go(root, path);
}

fn tree_remove_element(root: &mut Value, path: &[&str], wanted: &str) {
    let mut node = root;
    for name in path {
        let Some(next) = node.get_mut(*name) else { return };
        node = next;
    }
    if let Value::Array(items) = node
        && let Some(at) = items.iter().position(|item| item.as_str() == Some(wanted))
    {
        items.remove(at);
    }
}

fn tree_insert_element(root: &mut Value, path: &[&str], at: usize, element: Value) {
    let Some((leaf, parents)) = path.split_last() else { return };
    let mut node = root;
    for name in parents {
        let Value::Object(map) = node else { return };
        node = map.entry(name.to_string()).or_insert_with(|| Value::Object(Map::new()));
    }
    let Value::Object(map) = node else { return };
    if let Value::Array(items) = map.entry(leaf.to_string()).or_insert_with(|| Value::Array(Vec::new())) {
        items.insert(at.min(items.len()), element);
    }
}

// ---- the edits -----------------------------------------------------------------------------------------------------------------------

/// Sets the value at `path` to `value`, which is JSON as it is to be written. Where the key is there as one value (a string, a number, a switch) it is replaced in the place it stands; where
/// it is not, it goes after the last member of its object, and the objects it needs are made, laid out as the document lays out its own. What comes back is the new text and the value that was there,
/// as the file spelled it. A key whose value is a list or an object is not replaced.
pub(super) fn set(text: &str, path: &[&str], value: &str) -> Result<(String, Option<String>), Fault> {
    let root = parse(text)?;
    let (leaf, parents) = path.split_last().ok_or(Fault::NotOneValue)?;
    let wanted: Value = serde_json::from_str(value).map_err(|_| Fault::Reformats)?;
    let (new, was) = match walk(&root, parents)? {
        Walk::Missing { at, holder } => {
            let mut names: Vec<&str> = parents[at + 1..].to_vec();
            names.push(leaf);
            (insert_member(text, &root, holder, parents[at], |style| build(&names, value, style, &style.indent)), None)
        }
        Walk::Reached { holder, .. } => match find(holder.1, leaf)? {
            Some(index) => match &holder.1[index].value {
                Node::Scalar(old) => (format!("{}{value}{}", &text[..old.start], &text[old.end..]), Some(text[old.start..old.end].to_string())),
                _ => return Err(Fault::NotOneValue),
            },
            None => (insert_member(text, &root, holder, leaf, |_| value.to_string()), None),
        },
    };
    Ok((checked(text, new, |tree| tree_set(tree, path, wanted))?, was))
}

/// Takes the member at `path` out. None where it is not there. What comes back is the new text and the value that was there as the file spelled it. An object that this leaves empty goes with
/// it (the one that was made for the key), up to the root, which stays.
pub(super) fn unset(text: &str, path: &[&str]) -> Result<Option<(String, String)>, Fault> {
    let root = parse(text)?;
    let (leaf, parents) = path.split_last().ok_or(Fault::NotOneValue)?;
    let Walk::Reached { chain, holder } = walk(&root, parents)? else { return Ok(None) };
    let Some(index) = find(holder.1, leaf)? else { return Ok(None) };
    let Node::Scalar(old) = &holder.1[index].value else { return Err(Fault::NotOneValue) };
    let was = text[old.start..old.end].to_string();
    let (mut from, mut members, mut at) = (holder.0, holder.1, index);
    for (span, above, lead) in chain.iter().rev() {
        if members.len() != 1 {
            break;
        }
        (from, members, at) = (*span, *above, *lead);
    }
    let spans: Vec<Span> = members.iter().map(Member::span).collect();
    let new = without(text, cut(from, &spans, at));
    Ok(Some((checked(text, new, |tree| tree_unset(tree, path))?, was)))
}

/// The list at `path`, and in it the first element that is a string reading as `wanted`: a number, an object or another list is never one, whatever it would read as. None where there is no such list
/// or no such element; a key that is there and is no list is a fault. The new text and the place the element had come back.
pub(super) fn remove_element(text: &str, path: &[&str], wanted: &str) -> Result<Option<(String, usize)>, Fault> {
    let root = parse(text)?;
    let (leaf, parents) = path.split_last().ok_or(Fault::NotOneValue)?;
    let Walk::Reached { holder, .. } = walk(&root, parents)? else { return Ok(None) };
    let Some(index) = find(holder.1, leaf)? else { return Ok(None) };
    let Node::Array(span, items) = &holder.1[index].value else { return Err(Fault::NotOneValue) };
    let reads_as = |node: &Node| match node {
        Node::Scalar(at) => matches!(serde_json::from_str::<Value>(&text[at.start..at.end]), Ok(Value::String(word)) if word == wanted),
        _ => false,
    };
    let Some(at) = items.iter().position(reads_as) else { return Ok(None) };
    let spans: Vec<Span> = items.iter().map(Node::span).collect();
    let new = without(text, cut(*span, &spans, at));
    Ok(Some((checked(text, new, |tree| tree_remove_element(tree, path, wanted))?, at)))
}

/// What stands between two elements of a list that is not empty: the blanks before the second where there are two (a first element may stand right after the bracket), else before the one.
fn between<'a>(text: &'a str, items: &[Node]) -> &'a str {
    items.get(1).or(items.first()).map_or("", |item| blanks_before(text, item.span().start))
}

/// Puts `element` (JSON as it is to be written) into the list at `path`, before the element that stands at `at` or at the end where there is none; a list that is not there is made, with its
/// objects, holding that element alone.
pub(super) fn insert_element(text: &str, path: &[&str], at: usize, element: &str) -> Result<String, Fault> {
    let root = parse(text)?;
    let (leaf, parents) = path.split_last().ok_or(Fault::NotOneValue)?;
    let wanted: Value = serde_json::from_str(element).map_err(|_| Fault::Reformats)?;
    let existing = match walk(&root, parents)? {
        Walk::Reached { holder, .. } => find(holder.1, leaf)?.map(|index| &holder.1[index].value),
        Walk::Missing { .. } => None,
    };
    let new = match existing {
        None => return set(text, path, &format!("[{element}]")).map(|(new, _)| new),
        Some(Node::Array(span, items)) => match items.last() {
            None if text.contains('\n') => {
                let line = indent_of_line(text, span.start);
                format!("{}\n{line}{}{element}\n{line}{}", &text[..span.start + 1], unit_of(text), &text[span.end - 1..])
            }
            None => format!("{}{element}{}", &text[..span.start + 1], &text[span.end - 1..]),
            Some(last) if at >= items.len() => {
                let end = last.span().end;
                format!("{},{}{element}{}", &text[..end], between(text, items), &text[end..])
            }
            Some(_) => {
                let start = items[at].span().start;
                format!("{}{element},{}{}", &text[..start], between(text, items), &text[start..])
            }
        },
        Some(_) => return Err(Fault::NotOneValue),
    };
    checked(text, new, |tree| tree_insert_element(tree, path, at, wanted))
}

/// One element of a list as a page shows it: a string as it reads, anything else (a number, an object, another list) as compact JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Element {
    pub(super) text: String,
    pub(super) is_string: bool,
}

/// The elements of the list at `path`, in the order of the file. None where there is no such list; a key that is there and is no list is a fault. It reads and never changes the text.
pub(super) fn elements(text: &str, path: &[&str]) -> Result<Option<Vec<Element>>, Fault> {
    let root = parse(text)?;
    let (leaf, parents) = path.split_last().ok_or(Fault::NotOneValue)?;
    let Walk::Reached { holder, .. } = walk(&root, parents)? else { return Ok(None) };
    let Some(index) = find(holder.1, leaf)? else { return Ok(None) };
    let Node::Array(_, items) = &holder.1[index].value else { return Err(Fault::NotOneValue) };
    Ok(Some(items.iter().map(|item| element_of(text, item)).collect()))
}

fn element_of(text: &str, node: &Node) -> Element {
    let span = node.span();
    let raw = &text[span.start..span.end];
    match serde_json::from_str::<Value>(raw) {
        Ok(Value::String(word)) => Element { text: word, is_string: true },
        Ok(other) => Element { text: other.to_string(), is_string: false },
        Err(_) => Element { text: raw.to_string(), is_string: false },
    }
}

/// The line (1-based) that byte `at` is on, for a fault that says where the text stopped being JSON; `at` may be inside a letter that is more than one byte.
pub(super) fn line_of(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    text[..at].bytes().filter(|byte| *byte == b'\n').count() + 1
}
