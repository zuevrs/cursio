//! A reader of the document that `xml` writes, for the tests that ask what a person is shown. What a toast shows is what the system's reader makes of the document, and not what its writer
//! meant: a reader of XML 1.0 (`XmlDocument`, which the system loads a toast with, is one) gives every line end of a text as one `\n`, gives a tab or a line end that stands in the value of an
//! attribute as a space, and gives a letter that a reference names as that letter. A test that looks for a piece of the document in the string says nothing of that. This reads the document
//! back by those rules, so that a test is about the words that come out and not the ones that went in.
//!
//! It reads the one shape that `xml` writes: the elements and the attributes of a toast and no others, one root, a text only inside `<text>`, and values in quotes. It refuses what a reader refuses:
//! a letter that a document may not hold (the `Char` of the specification, taken from its numbers and not from what `clean` takes out), an `&` that is not one of the five names or the number of
//! a letter that is allowed, a `<` in a value, `]]>` in a text, a tag that is not closed or that closes what is not open.

/// What a reader makes of a toast: what a person is shown.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    /// The lines of text, in order: the title, and the body when there is one.
    pub(super) texts: Vec<String>,
    /// The buttons, in order, each as its label (`content`) and its id (`arguments`).
    pub(super) actions: Vec<(String, String)>,
    /// What the sound says of itself (`silent`), when the document has one.
    pub(super) silent: Option<String>,
}

/// Whether XML 1.0 lets a document hold `letter`: from the numbers of the specification (the production `Char`).
fn is_char(letter: char) -> bool {
    matches!(u32::from(letter), 0x9 | 0xa | 0xd | 0x20..=0xd7ff | 0xe000..=0xfffd | 0x10000..=0x10ffff)
}

/// The letter that `&name;` stands for: one of the five names, or the number of a letter that a document may hold.
fn reference(name: &str) -> Result<char, String> {
    let named = match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => None,
    };
    if let Some(letter) = named {
        return Ok(letter);
    }
    let (digits, radix) = match (name.strip_prefix("#x"), name.strip_prefix('#')) {
        (Some(digits), _) => (digits, 16),
        (None, Some(digits)) => (digits, 10),
        (None, None) => return Err(format!("`&{name};` is not one of the five names")),
    };
    if digits.is_empty() || !digits.chars().all(|digit| digit.is_digit(radix)) {
        return Err(format!("`&{name};` has no number in it"));
    }
    let letter = u32::from_str_radix(digits, radix).ok().and_then(char::from_u32);
    letter.filter(|letter| is_char(*letter)).ok_or_else(|| format!("`&{name};` is not a letter that a document may hold"))
}

/// `raw`, the text of an element or the value of an attribute (`in_value`), as a reader gives it: a reference is the letter that it stands for, each line end that is not a reference
/// is one `\n` (a `\r\n` is one, a lone `\r` is one), and in a value a tab or a line end that is not a reference is a space.
fn decode(raw: &str, in_value: bool) -> Result<String, String> {
    if !in_value && raw.contains("]]>") {
        return Err("`]]>` in a text".to_string());
    }
    let ends = raw.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(ends.len());
    let mut rest = ends.as_str();
    while let Some(letter) = rest.chars().next() {
        rest = &rest[letter.len_utf8()..];
        match letter {
            '&' => {
                let end = rest.find(';').ok_or("an `&` that no `;` ends")?;
                out.push(reference(&rest[..end])?);
                rest = &rest[end + 1..];
            }
            '<' => return Err("a `<` in a value".to_string()),
            '\t' | '\n' if in_value => out.push(' '),
            _ => out.push(letter),
        }
    }
    Ok(out)
}

/// Where the tag that `text` begins with (a `<`) ends: at the first `>` that is not inside the quotes of a value.
fn tag_end(text: &str) -> Result<usize, String> {
    let mut quote = None;
    for (at, letter) in text.char_indices().skip(1) {
        match (quote, letter) {
            (None, '>') => return Ok(at),
            (None, '"' | '\'') => quote = Some(letter),
            (Some(open), _) if open == letter => quote = None,
            (Some(_), '<') => return Err("a `<` in a value".to_string()),
            _ => {}
        }
    }
    Err("a tag that is not closed".to_string())
}

/// The attributes of a tag, each as its name and its value as a reader gives it; `text` is what stands in the tag after the name of the element.
fn values_of(mut text: &str) -> Result<Vec<(&str, String)>, String> {
    let mut values: Vec<(&str, String)> = Vec::new();
    while !text.trim().is_empty() {
        if !text.starts_with(char::is_whitespace) {
            return Err(format!("no white space before `{text}`"));
        }
        let (name, after) = text.trim_start().split_once('=').ok_or("an attribute with no value")?;
        let (name, after) = (name.trim_end(), after.trim_start());
        let quote = after.chars().next().filter(|letter| matches!(letter, '"' | '\'')).ok_or("a value that is not in quotes")?;
        let close = after[1..].find(quote).ok_or("a value that is not closed")?;
        if values.iter().any(|(known, _)| *known == name) {
            return Err(format!("`{name}` twice in one tag"));
        }
        values.push((name, decode(&after[1..=close], true)?));
        text = &after[close + 2..];
    }
    Ok(values)
}

/// What a reader makes of `doc`, or why it refuses it.
pub(super) fn read_back(doc: &str) -> Result<Seen, String> {
    if let Some(letter) = doc.chars().find(|letter| !is_char(*letter)) {
        return Err(format!("{letter:?} is not a letter that a document may hold"));
    }
    let mut seen = Seen::default();
    let mut open: Vec<&str> = Vec::new();
    let mut roots = 0;
    let mut rest = doc;
    while !rest.is_empty() {
        let (text, tags) = rest.split_at(rest.find('<').unwrap_or(rest.len()));
        if !text.is_empty() {
            if open.last() != Some(&"text") {
                return Err(format!("{text:?} is a text that is not in a `<text>`"));
            }
            let line = seen.texts.last_mut().ok_or("a text with no line to put it in")?;
            line.push_str(&decode(text, false)?);
        }
        if tags.is_empty() {
            break;
        }
        let end = tag_end(tags)?;
        let tag = &tags[1..end];
        rest = &tags[end + 1..];
        if let Some(name) = tag.strip_prefix('/') {
            if open.pop() != Some(name.trim_end()) {
                return Err(format!("`</{name}>` ends what is not open"));
            }
            continue;
        }
        let (tag, empty) = tag.strip_suffix('/').map_or((tag, false), |tag| (tag, true));
        let (name, attributes) = tag.split_at(tag.find(char::is_whitespace).unwrap_or(tag.len()));
        let values = values_of(attributes)?;
        let allowed: &[&str] = match name {
            "toast" | "visual" | "actions" | "text" => &[],
            "binding" => &["template"],
            "action" => &["content", "arguments"],
            "audio" => &["silent"],
            _ => return Err(format!("`<{name}>` is no element of a toast")),
        };
        if let Some((stray, _)) = values.iter().find(|(known, _)| !allowed.contains(known)) {
            return Err(format!("`{stray}` is no attribute of `<{name}>`"));
        }
        if open.last() == Some(&"text") {
            return Err(format!("`<{name}>` inside a `<text>`"));
        }
        if open.is_empty() {
            roots += 1;
            if name != "toast" || roots > 1 {
                return Err(format!("`<{name}>` is not the one root of the document, `<toast>`"));
            }
        }
        let value = |wanted: &str| values.iter().find(|(known, _)| *known == wanted).map(|(_, value)| value.clone());
        match name {
            "text" => seen.texts.push(String::new()),
            "action" => {
                let content = value("content").ok_or("an action with no `content`")?;
                let arguments = value("arguments").ok_or("an action with no `arguments`")?;
                seen.actions.push((content, arguments));
            }
            "audio" => seen.silent = value("silent"),
            _ => {}
        }
        if !empty {
            open.push(name);
        }
    }
    if !open.is_empty() || roots != 1 {
        return Err(format!("the document ends with {open:?} still open and {roots} root(s)"));
    }
    Ok(seen)
}

/// A document with `inside` where the lines of text are.
fn lines(inside: &str) -> String {
    format!(r#"<toast><visual><binding template="ToastGeneric">{inside}</binding></visual></toast>"#)
}

/// A document with `inside` where the buttons are.
fn buttons(inside: &str) -> String {
    format!("<toast><actions>{inside}</actions></toast>")
}

#[test]
fn the_letters_of_a_text_and_of_a_value_are_what_a_reader_gives_for_them() {
    let texts = |inside: &str| read_back(&lines(inside)).expect("a document that is well formed").texts;
    assert_eq!(texts("<text>a&amp;b&lt;c&gt;&quot;d&apos;e&#65;&#x42;</text>"), ["a&b<c>\"d'eAB"], "the five names and the numbers are the letters they stand for");
    assert_eq!(texts("<text>a\r\nb\rc\nd</text>"), ["a\nb\nc\nd"], "each line end of a text is one \\n");
    assert_eq!(texts("<text>a&#13;b&#10;c&#9;d</text>"), ["a\rb\nc\td"], "a reference is the letter itself, a return too");
    assert_eq!(texts("<text>a\tb</text><text>c  d </text>"), ["a\tb", "c  d "], "the blanks of a text are kept as they are");
    let label = |written: &str| {
        let doc = buttons(&format!(r#"<action content="{written}" arguments="x"/>"#));
        read_back(&doc).expect("a document that is well formed").actions.remove(0).0
    };
    assert_eq!(label("a\tb\nc\r\nd\re"), "a b c d e", "a tab or a line end in a value is a space, and a pair of line ends is one");
    assert_eq!(label("a&#9;b&#10;c&#13;d"), "a\tb\nc\rd", "and written as references they are what they say");
    assert_eq!(label("a  b &gt; c > d"), "a  b > c > d", "blanks are not folded, and a `>` in a value is a letter");
    let seen = read_back(r#"<toast><audio silent="true"/></toast>"#).expect("a document that is well formed");
    assert_eq!((seen.silent.as_deref(), seen.texts.len(), seen.actions.len()), (Some("true"), 0, 0));
}

#[test]
fn the_reader_refuses_what_a_reader_of_xml_refuses_and_reads_what_it_reads() {
    for (what, doc) in [
        ("a control", lines("<text>a\u{1}b</text>")),
        ("the form feed", lines("<text>a\u{c}b</text>")),
        ("the mark that ends the range", lines("<text>a\u{fffe}b</text>")),
        ("an ampersand of its own", lines("<text>a & b</text>")),
        ("a name that is none of the five", lines("<text>a&nbsp;b</text>")),
        ("a number of a control", lines("<text>a&#8;b</text>")),
        ("a number of a surrogate", lines("<text>a&#xD800;b</text>")),
        ("a number that is too big", lines("<text>a&#x110000;b</text>")),
        ("a number with no digits", lines("<text>a&#x;b</text>")),
        ("a reference that no semicolon ends", lines("<text>a&amp b</text>")),
        ("the end of a CDATA section in a text", lines("<text>a]]>b</text>")),
        ("a text that is not in a line of text", lines("<text>a</text>b")),
        ("a tag inside a line of text", lines("<text>a<b/>c</text>")),
        ("a tag that ends what is not open", lines("<text>a</text></text>")),
        ("a tag that is never closed", lines("<text>a</text>").replace("</toast>", "")),
        ("an element that a toast has not", lines("<text>a</text><image/>")),
        ("an attribute that an element has not", lines("<text launch=\"x\">a</text>")),
        ("a value with a `<` in it", buttons("<action content=\"a<b\" arguments=\"x\"/>")),
        ("a value that is not in quotes", buttons("<action content=a arguments=\"x\"/>")),
        ("two values with no space between them", buttons("<action content=\"a\"arguments=\"x\"/>")),
        ("a value that is given twice", buttons("<action content=\"a\" content=\"b\" arguments=\"x\"/>")),
        ("an action that has no id", buttons("<action content=\"a\"/>")),
        ("two roots", format!("{}{}", lines(""), lines(""))),
    ] {
        assert!(read_back(&doc).is_err(), "{what}: {doc:?} is not a document");
    }
    for (what, doc) in [
        ("the letters that are allowed next to those that are not", lines("<text>a\u{20}b\u{9}c\u{a}d\u{d}e</text>")),
        ("the letters at the ends of the ranges", lines("<text>\u{d7ff}\u{e000}\u{fffd}\u{10000}\u{10ffff}</text>")),
        ("an ampersand that is a name", lines("<text>a &amp; b</text>")),
        ("a number of a letter, in both bases", lines("<text>a&#x1F600;b&#128512;c</text>")),
        ("a `>` in a text", lines("<text>a > b</text>")),
        ("a `>` in a value", buttons("<action content=\"a>b\" arguments=\"x\"/>")),
        ("values in single quotes", buttons("<action content='a\"b' arguments='x'/>")),
        ("a line of text with nothing in it", lines("<text></text>")),
    ] {
        assert!(read_back(&doc).is_ok(), "{what}: {doc:?} is a document");
    }
}
