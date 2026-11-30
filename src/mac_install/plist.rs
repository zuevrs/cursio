//! The few words of an `Info.plist` that an update needs: the text of a string key. `bundle.sh` writes the file as XML (`<key>NAME</key><string>VALUE</string>`), so a small reader of that is
//! enough, and a file in the other form (a binary list, which starts with `bplist`) is none: an update that cannot read what the new app says it is does not go on.

/// The text of the string that follows `<key>NAME</key>`, when the key stands once and a `<string>` follows it (white space and comments between them are skipped). The five entities of XML are
/// read back. A key that stands twice, or is followed by anything else (a number, a list, a dictionary), has no answer: a list that says one thing twice says none.
pub fn string_of(text: &str, key: &str) -> Option<String> {
    let marker = format!("<key>{}</key>", escaped(key));
    let mut found = text.match_indices(&marker);
    let (at, _) = found.next()?;
    if found.next().is_some() {
        return None;
    }
    let after = &text[at + marker.len()..];
    let after = skip_blank(after);
    if after.starts_with("<string/>") {
        return Some(String::new());
    }
    let body = after.strip_prefix("<string>")?;
    let end = body.find("</string>")?;
    unescaped(&body[..end])
}

/// The text with the white space and the comments (`<!-- ... -->`) at its start taken off.
fn skip_blank(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        match text.strip_prefix("<!--") {
            Some(rest) => match rest.find("-->") {
                Some(end) => text = &rest[end + 3..],
                None => return "",
            },
            None => return text,
        }
    }
}

/// A key as it is written in the file: the three characters that XML will not have bare are written as entities.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// The text of a string as the file wrote it, with the entities read back. A `&` that starts none of the five (or has no `;`) makes it no answer: it is not a text that an app wrote.
fn unescaped(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let end = tail.find(';')?;
        out.push(match &tail[1..end] {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => return None,
        });
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}
