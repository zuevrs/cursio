//! A reader of the HTML that omp's `ask` tool writes into a `form` request: a page of text with tags in it, made into a tree of nodes in the way a browser reads a
//! page (a tag that was not closed is closed by the next one that cannot stand in it, an entity is the letter it names), and no more than that. There is no HTML crate
//! in Cursio and the model here is small, so this is the whole of it: it keeps the elements, their attributes and the text, and drops the rest (comments, doctype).
//!
//! The text comes from an agent, so it is read as hostile: whatever it is, the reading ends, takes time in proportion to its length and never panics. Where a page is
//! too large (`MOST_NODES`) or nests too deep (`MOST_DEPTH`) the rest is left out, which is how a person's eyes would give up on it too.

/// How many nodes of a page are read. A form of a hundred questions has a few thousand; the rest of a page that has more is left out.
const MOST_NODES: usize = 50_000;
/// How deep elements nest. An element that begins below this is read as if it had no content, so that the tree that every later step walks is never deeper.
const MOST_DEPTH: usize = 200;
/// How many attributes of one element are kept.
const MOST_ATTRS: usize = 64;

/// Elements that have no end and no content.
const VOID: &[&str] = &["area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "img", "input", "keygen", "link", "meta", "param", "source", "track", "wbr"];
/// Elements whose content is text up to their own end tag, with no tags in it.
const RAW: &[&str] = &["script", "style", "textarea", "title", "iframe", "xmp", "noembed", "noframes"];
/// Of those, the ones in which an entity is still the letter it names.
const RAW_WITH_ENTITIES: &[&str] = &["textarea", "title"];
/// What stands in the head of a page; any other element ends it.
const IN_HEAD: &[&str] = &["base", "basefont", "bgsound", "head", "html", "link", "meta", "noscript", "script", "style", "template", "title"];
/// Elements that begin with a closed paragraph: a paragraph that is open is ended by them.
const ENDS_PARAGRAPH: &[&str] = &[
    "address", "article", "aside", "blockquote", "center", "details", "dialog", "dir", "div", "dl", "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5",
    "h6", "header", "hgroup", "hr", "li", "dd", "dt", "main", "menu", "nav", "ol", "p", "pre", "section", "summary", "ul",
];
/// Elements that an end tag, or a search for a paragraph, does not reach through.
const BOUNDARY: &[&str] = &["applet", "caption", "html", "marquee", "object", "table", "td", "template", "th"];

/// What a node is.
#[derive(Debug)]
pub(super) enum Kind {
    /// The page itself: the one node that has no parent.
    Root,
    Element { name: String, attrs: Vec<(String, String)> },
    Text(String),
}

#[derive(Debug)]
pub(super) struct Node {
    pub kind: Kind,
    pub parent: usize,
    pub children: Vec<usize>,
}

/// A page as a tree of nodes in a list: a node is its place, the first (0) is the page, and children come after their parents, in the order of the page.
#[derive(Debug)]
pub(super) struct Dom {
    pub nodes: Vec<Node>,
}

impl Dom {
    /// The tag name of an element, in lower case; nothing for a node that is not one.
    pub fn name(&self, node: usize) -> &str {
        match self.nodes.get(node).map(|node| &node.kind) {
            Some(Kind::Element { name, .. }) => name,
            _ => "",
        }
    }

    pub fn attr(&self, node: usize, key: &str) -> Option<&str> {
        match self.nodes.get(node).map(|node| &node.kind) {
            Some(Kind::Element { attrs, .. }) => attrs.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str()),
            _ => None,
        }
    }

    pub fn has_attr(&self, node: usize, key: &str) -> bool {
        self.attr(node, key).is_some()
    }

    pub fn children(&self, node: usize) -> &[usize] {
        self.nodes.get(node).map_or(&[], |node| node.children.as_slice())
    }

    /// The elements that are children of `node` with one of these names.
    pub fn child_elements(&self, node: usize, names: &[&str]) -> Vec<usize> {
        self.children(node).iter().copied().filter(|&child| names.contains(&self.name(child))).collect()
    }

    /// Everything below `node` (not `node`), elements and text, in the order of the page. It is walked with a list and not by calls of itself, so that no depth is too much.
    pub fn below(&self, node: usize) -> Vec<usize> {
        let mut found = Vec::new();
        let mut waiting: Vec<usize> = self.children(node).iter().rev().copied().collect();
        while let Some(next) = waiting.pop() {
            found.push(next);
            waiting.extend(self.children(next).iter().rev().copied());
        }
        found
    }

    /// The elements below `node` that have one of these names, in the order of the page (what `querySelectorAll("a, b")` finds).
    pub fn find(&self, node: usize, names: &[&str]) -> Vec<usize> {
        self.below(node).into_iter().filter(|&below| names.contains(&self.name(below))).collect()
    }

    /// Whether an element with one of these names is below `node`.
    pub fn has_below(&self, node: usize, names: &[&str]) -> bool {
        self.below(node).into_iter().any(|below| names.contains(&self.name(below)))
    }

    /// The text of everything below `node`, as `textContent` has it.
    pub fn text_of(&self, node: usize) -> String {
        let mut text = String::new();
        for below in self.below(node) {
            if let Some(Kind::Text(words)) = self.nodes.get(below).map(|node| &node.kind) {
                text.push_str(words);
            }
        }
        text
    }

    /// The nearest element, `node` itself first, up to the page, that has this name.
    pub fn closest(&self, node: usize, name: &str) -> Option<usize> {
        let mut at = node;
        // The tree is no deeper than the nodes in it; the count keeps a broken list from being walked for ever.
        for _ in 0..=self.nodes.len() {
            if self.name(at) == name {
                return Some(at);
            }
            if at == 0 {
                return None;
            }
            at = self.nodes.get(at)?.parent;
        }
        None
    }

    /// Whether `inner` is `outer` or stands below it.
    pub fn contains(&self, outer: usize, inner: usize) -> bool {
        let mut at = inner;
        for _ in 0..=self.nodes.len() {
            if at == outer {
                return true;
            }
            if at == 0 {
                return false;
            }
            match self.nodes.get(at) {
                Some(node) => at = node.parent,
                None => return false,
            }
        }
        false
    }
}

/// Reads a page. It never fails: what is not markup is text, and what cannot be read is left out.
pub(super) fn parse(html: &str) -> Dom {
    let clean = html.replace("\r\n", "\n").replace('\r', "\n").replace('\0', "\u{fffd}");
    let src = clean.as_str();
    let mut build = Build { dom: Dom { nodes: vec![Node { kind: Kind::Root, parent: 0, children: Vec::new() }] }, open: Vec::new(), form_open: false };
    let mut at = 0;
    while at < src.len() {
        let Some(open) = src[at..].find('<').map(|found| at + found) else {
            build.text(&decode(&src[at..], false));
            break;
        };
        if open > at {
            build.text(&decode(&src[at..open], false));
        }
        at = read_markup(src, open, &mut build);
    }
    build.dom
}

/// The tree that is being made, and the elements that are open in it (the last is the one that content goes into).
struct Build {
    dom: Dom,
    open: Vec<usize>,
    /// A form is open: the `form` that comes inside it is left out, as a browser does.
    form_open: bool,
}

impl Build {
    fn current(&self) -> usize {
        self.open.last().copied().unwrap_or(0)
    }

    fn add(&mut self, kind: Kind) -> Option<usize> {
        if self.dom.nodes.len() >= MOST_NODES {
            return None;
        }
        let parent = self.current();
        let id = self.dom.nodes.len();
        self.dom.nodes.push(Node { kind, parent, children: Vec::new() });
        self.dom.nodes[parent].children.push(id);
        Some(id)
    }

    fn text(&mut self, words: &str) {
        if words.is_empty() {
            return;
        }
        let parent = self.current();
        if let Some(last) = self.dom.nodes[parent].children.last().copied()
            && let Kind::Text(have) = &mut self.dom.nodes[last].kind
        {
            have.push_str(words);
            return;
        }
        self.add(Kind::Text(words.to_string()));
    }

    /// Whether an element of this name is open with nothing of `BOUNDARY` between it and the end of the list.
    fn in_scope(&self, target: &str) -> bool {
        for &open in self.open.iter().rev() {
            let name = self.dom.name(open);
            if name == target {
                return true;
            }
            if BOUNDARY.contains(&name) || name == "button" {
                return false;
            }
        }
        false
    }

    /// Ends the nearest open element of this name, and what is open inside it.
    fn close_to(&mut self, target: &str) {
        if let Some(place) = self.open.iter().rposition(|&open| self.dom.name(open) == target) {
            self.open.truncate(place);
        }
    }

    /// Ends the nearest open element that has one of the `targets`, unless one of the `stops` is met first.
    fn close_through(&mut self, targets: &[&str], stops: &[&str]) {
        for place in (0..self.open.len()).rev() {
            let name = self.dom.name(self.open[place]);
            if stops.contains(&name) {
                return;
            }
            if targets.contains(&name) {
                self.open.truncate(place);
                return;
            }
        }
    }

    /// What a new element ends before it is opened: the head of the page, a paragraph, the item of a list that is not finished, an option, a cell of a table.
    fn auto_close(&mut self, name: &str) {
        if !IN_HEAD.contains(&name) && self.open.iter().any(|&open| self.dom.name(open) == "head") {
            self.close_to("head");
        }
        if matches!(name, "input" | "textarea" | "select" | "keygen") && self.open.iter().any(|&open| self.dom.name(open) == "select") {
            self.close_to("select");
        }
        if ENDS_PARAGRAPH.contains(&name) && self.in_scope("p") {
            self.close_to("p");
        }
        match name {
            "li" => self.close_through(&["li"], &["ul", "ol", "menu", "table"]),
            "dt" | "dd" => self.close_through(&["dt", "dd"], &["dl", "table"]),
            "option" => {
                if self.dom.name(self.current()) == "option" {
                    self.open.pop();
                }
            }
            "optgroup" => {
                if self.dom.name(self.current()) == "option" {
                    self.open.pop();
                }
                if self.dom.name(self.current()) == "optgroup" {
                    self.open.pop();
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                if matches!(self.dom.name(self.current()), "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                    self.open.pop();
                }
            }
            "tr" => self.close_through(&["tr"], &["table"]),
            "td" | "th" => self.close_through(&["td", "th"], &["tr", "table"]),
            "thead" | "tbody" | "tfoot" => self.close_through(&["thead", "tbody", "tfoot"], &["table"]),
            _ => {}
        }
    }

    fn start_tag(&mut self, name: String, attrs: Vec<(String, String)>, self_closing: bool) {
        if name == "form" && self.form_open {
            return;
        }
        self.auto_close(&name);
        let ends = VOID.contains(&name.as_str()) || (self_closing && matches!(name.as_str(), "svg" | "math"));
        let is_form = name == "form";
        let Some(id) = self.add(Kind::Element { name, attrs }) else {
            return;
        };
        if is_form {
            self.form_open = true;
        }
        if !ends && self.open.len() < MOST_DEPTH {
            self.open.push(id);
        }
    }

    fn end_tag(&mut self, name: &str) {
        if VOID.contains(&name) {
            return;
        }
        match name {
            "form" => {
                self.form_open = false;
                self.close_to("form");
            }
            "p" => {
                if self.in_scope("p") {
                    self.close_to("p");
                }
            }
            "td" | "th" | "tr" | "tbody" | "thead" | "tfoot" | "caption" => self.close_through(&[name], &["table"]),
            "table" => self.close_to("table"),
            _ => {
                // The nearest element of this name that is open and not behind a boundary; an end tag that matches none is no end of anything.
                for place in (0..self.open.len()).rev() {
                    let have = self.dom.name(self.open[place]);
                    if have == name {
                        self.open.truncate(place);
                        return;
                    }
                    if BOUNDARY.contains(&have) {
                        return;
                    }
                }
            }
        }
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0c)
}

/// The place after the next `>` at or after `from`; the end of the page when there is none.
fn after_gt(src: &str, from: usize) -> usize {
    src.get(from..).and_then(|rest| rest.find('>')).map_or(src.len(), |found| from + found + 1)
}

/// The name of the tag that begins at `from`, in lower case, and the place where it ends.
fn tag_name(src: &str, from: usize) -> (String, usize) {
    let bytes = src.as_bytes();
    let mut at = from;
    while at < bytes.len() && !is_space(bytes[at]) && !matches!(bytes[at], b'/' | b'>') {
        at += 1;
    }
    (src[from..at].to_ascii_lowercase(), at)
}

/// Reads what begins with `<` at `open`, hands it to the tree, and gives the place where reading goes on.
fn read_markup(src: &str, open: usize, build: &mut Build) -> usize {
    let rest = &src[open..];
    if let Some(inside) = rest.strip_prefix("<!--") {
        // `<!-->` and `<!--->` end at once; any other comment ends at `-->`, and one that has no end takes the rest of the page.
        if rest.starts_with("<!-->") {
            return open + 5;
        }
        if rest.starts_with("<!--->") {
            return open + 6;
        }
        return inside.find("-->").map_or(src.len(), |found| open + 4 + found + 3);
    }
    if rest.starts_with("<!") || rest.starts_with("<?") {
        return after_gt(src, open);
    }
    if let Some(after) = rest.strip_prefix("</") {
        return match after.chars().next() {
            Some(first) if first.is_ascii_alphabetic() => {
                let (name, end) = tag_name(src, open + 2);
                build.end_tag(&name);
                after_gt(src, end)
            }
            Some('>') => open + 3,
            None => src.len(),
            Some(_) => after_gt(src, open),
        };
    }
    match rest[1..].chars().next() {
        Some(first) if first.is_ascii_alphabetic() => read_start_tag(src, open, build),
        // A `<` that begins no tag is a letter of the text.
        _ => {
            build.text("<");
            open + 1
        }
    }
}

fn read_start_tag(src: &str, open: usize, build: &mut Build) -> usize {
    let bytes = src.as_bytes();
    let (name, mut at) = tag_name(src, open + 1);
    let mut attrs: Vec<(String, String)> = Vec::new();
    let mut self_closing = false;
    loop {
        while at < bytes.len() && is_space(bytes[at]) {
            at += 1;
        }
        if at >= bytes.len() {
            // The page ends inside the tag: a tag that is not finished is no tag.
            return src.len();
        }
        match bytes[at] {
            b'>' => {
                at += 1;
                break;
            }
            b'/' => {
                if bytes.get(at + 1) == Some(&b'>') {
                    self_closing = true;
                    at += 2;
                    break;
                }
                at += 1;
                continue;
            }
            _ => {}
        }
        let key_from = at;
        if bytes[at] == b'=' {
            at += 1;
        }
        while at < bytes.len() && !is_space(bytes[at]) && !matches!(bytes[at], b'/' | b'>' | b'=') {
            at += 1;
        }
        let key = src[key_from..at].to_ascii_lowercase();
        while at < bytes.len() && is_space(bytes[at]) {
            at += 1;
        }
        let mut value = String::new();
        if bytes.get(at) == Some(&b'=') {
            at += 1;
            while at < bytes.len() && is_space(bytes[at]) {
                at += 1;
            }
            match bytes.get(at) {
                Some(&quote) if quote == b'"' || quote == b'\'' => {
                    let from = at + 1;
                    let end = src[from..].find(quote as char).map_or(src.len(), |found| from + found);
                    value = decode(&src[from..end], true);
                    at = (end + 1).min(src.len());
                }
                Some(_) => {
                    let from = at;
                    while at < bytes.len() && !is_space(bytes[at]) && bytes[at] != b'>' {
                        at += 1;
                    }
                    value = decode(&src[from..at], true);
                }
                None => {}
            }
        }
        if !key.is_empty() && attrs.len() < MOST_ATTRS && !attrs.iter().any(|(have, _)| *have == key) {
            attrs.push((key, value));
        }
    }
    let raw = !self_closing && RAW.contains(&name.as_str());
    build.start_tag(name.clone(), attrs, self_closing);
    if !raw {
        return at;
    }
    // The content of this element is text up to its own end tag.
    let (body_end, after) = find_end(src, at, &name);
    let body = &src[at..body_end];
    let body = if name == "textarea" { body.strip_prefix('\n').unwrap_or(body) } else { body };
    if RAW_WITH_ENTITIES.contains(&name.as_str()) {
        build.text(&decode(body, false));
    } else {
        build.text(body);
    }
    build.end_tag(&name);
    after
}

/// Where the content of a raw text element ends (the `<` of its end tag) and where the end tag does; both the end of the page where it has none.
fn find_end(src: &str, from: usize, name: &str) -> (usize, usize) {
    let bytes = src.as_bytes();
    let mut at = from;
    while let Some(found) = src.get(at..).and_then(|rest| rest.find("</")) {
        let open = at + found;
        let name_from = open + 2;
        let name_to = name_from + name.len();
        if let Some(candidate) = bytes.get(name_from..name_to)
            && candidate.eq_ignore_ascii_case(name.as_bytes())
            && bytes.get(name_to).is_none_or(|next| is_space(*next) || matches!(next, b'/' | b'>'))
        {
            return (open, after_gt(src, name_to));
        }
        at = open + 2;
    }
    (src.len(), src.len())
}

/// The letters of the entities that a browser reads without the `;`, and are read so in text.
const WITHOUT_SEMICOLON: &[&str] = &["amp", "lt", "gt", "quot", "nbsp", "copy", "reg"];

/// The entities that a form is written with; one that is not here stays as it was written.
const NAMED: &[(&str, &str)] = &[
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("nbsp", "\u{a0}"),
    ("copy", "\u{a9}"),
    ("reg", "\u{ae}"),
    ("trade", "\u{2122}"),
    ("hellip", "\u{2026}"),
    ("mdash", "\u{2014}"),
    ("ndash", "\u{2013}"),
    ("lsquo", "\u{2018}"),
    ("rsquo", "\u{2019}"),
    ("ldquo", "\u{201c}"),
    ("rdquo", "\u{201d}"),
    ("laquo", "\u{ab}"),
    ("raquo", "\u{bb}"),
    ("bull", "\u{2022}"),
    ("middot", "\u{b7}"),
    ("times", "\u{d7}"),
    ("divide", "\u{f7}"),
    ("euro", "\u{20ac}"),
    ("pound", "\u{a3}"),
    ("yen", "\u{a5}"),
    ("cent", "\u{a2}"),
    ("deg", "\u{b0}"),
    ("plusmn", "\u{b1}"),
    ("micro", "\u{b5}"),
    ("para", "\u{b6}"),
    ("sect", "\u{a7}"),
    ("larr", "\u{2190}"),
    ("rarr", "\u{2192}"),
    ("uarr", "\u{2191}"),
    ("darr", "\u{2193}"),
    ("check", "\u{2713}"),
    ("cross", "\u{2717}"),
    ("ne", "\u{2260}"),
    ("le", "\u{2264}"),
    ("ge", "\u{2265}"),
    ("infin", "\u{221e}"),
    ("frac12", "\u{bd}"),
    ("frac14", "\u{bc}"),
    ("frac34", "\u{be}"),
    ("ensp", "\u{2002}"),
    ("emsp", "\u{2003}"),
    ("thinsp", "\u{2009}"),
    ("zwj", "\u{200d}"),
    ("shy", "\u{ad}"),
];

/// The text with its entities read. `in_attr` is a value of an attribute, where a name with no `;` after it is no entity when letters or `=` follow it.
pub(super) fn decode(text: &str, in_attr: bool) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        match entity(after, in_attr) {
            Some((read, used)) => {
                out.push_str(&read);
                rest = &after[used..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The entity that begins `after` (what follows an `&`): what it is and how many bytes of `after` it takes.
fn entity(after: &str, in_attr: bool) -> Option<(String, usize)> {
    let bytes = after.as_bytes();
    if bytes.first() == Some(&b'#') {
        let hex = matches!(bytes.get(1), Some(b'x' | b'X'));
        let from = if hex { 2 } else { 1 };
        let radix: u32 = if hex { 16 } else { 10 };
        let mut number: u32 = 0;
        let mut end = from;
        while let Some(digit) = bytes.get(end).and_then(|byte| char::from(*byte).to_digit(radix)) {
            number = number.saturating_mul(radix).saturating_add(digit);
            end += 1;
        }
        if end == from {
            return None;
        }
        let used = if bytes.get(end) == Some(&b';') { end + 1 } else { end };
        let letter = if number == 0 { None } else { char::from_u32(number) };
        return Some((letter.unwrap_or('\u{fffd}').to_string(), used));
    }
    let length = bytes.iter().take_while(|byte| byte.is_ascii_alphanumeric()).count();
    if length == 0 {
        return None;
    }
    let name = &after[..length];
    if bytes.get(length) == Some(&b';') {
        return NAMED.iter().find(|(known, _)| *known == name).map(|(_, read)| ((*read).to_string(), length + 1));
    }
    // No `;`: the longest of the old entities that the name begins with.
    let known = WITHOUT_SEMICOLON.iter().filter(|known| name.starts_with(**known)).max_by_key(|known| known.len())?;
    if in_attr && (known.len() < length || bytes.get(length) == Some(&b'=')) {
        return None;
    }
    NAMED.iter().find(|(have, _)| have == known).map(|(_, read)| ((*read).to_string(), known.len()))
}
