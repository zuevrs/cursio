//! What a program written in JavaScript says that `serde_json` will not read: a string that was cut between the two halves of a letter that UTF-16 writes in two
//! (`text.slice(0, n)` over an emoji, a tool's output cut at a number of characters) is written by `JSON.stringify` as one half alone, `"\ud83d"`. That is whole JSON to
//! JavaScript and an error here, so a line that held one was no message at all: an answer to a prompt that said so was never heard, and the Thread stayed at work. Each
//! half that has no other beside it is read as the replacement character and nothing else of the line is changed. A line that parses is never touched: it is only
//! mended after it failed, and a pair that is whole (`"\ud83d\ude00"`) stays a letter.

use serde_json::Value;

/// The value of a line of JSON: as `serde_json` reads it, and where it refuses the line, as it reads it with each half of a pair of surrogates that stands alone taken for
/// the replacement character (`mended`). A line that is no JSON for any other reason is none.
pub(crate) fn value_of(line: &str) -> Option<Value> {
    match serde_json::from_str::<Value>(line) {
        Ok(value) => Some(value),
        Err(_) => serde_json::from_str::<Value>(&mended(line)?).ok(),
    }
}

/// `line` with each escape of a half that has no other half written as `\ufffd`; none where the line has no such escape (so that a line that is no JSON is not read twice).
pub(crate) fn mended(line: &str) -> Option<String> {
    let bytes = line.as_bytes();
    let mut out: Option<String> = None;
    let (mut done, mut at) = (0, 0);
    while let Some(found) = bytes[at..].iter().position(|byte| *byte == b'\\') {
        let slash = at + found;
        // An escape is a backslash and the one letter after it: `\\` is a backslash that is a letter of the text, and the `u` after it is no beginning of one.
        match bytes.get(slash + 1) {
            Some(b'u') => match unit_at(bytes, slash + 2) {
                Some(0xD800..=0xDBFF) if trailing_follows(bytes, slash + 6) => at = slash + 12,
                Some(0xD800..=0xDFFF) => {
                    let out = out.get_or_insert_with(|| String::with_capacity(line.len()));
                    out.push_str(&line[done..slash]);
                    out.push_str("\\ufffd");
                    done = slash + 6;
                    at = slash + 6;
                }
                Some(_) => at = slash + 6,
                None => at = slash + 2,
            },
            Some(_) => at = slash + 2,
            None => break,
        }
    }
    let mut out = out?;
    out.push_str(&line[done..]);
    Some(out)
}

/// The number that four hex digits at `at` write, if they are four.
fn unit_at(bytes: &[u8], at: usize) -> Option<u16> {
    let digits = bytes.get(at..at + 4)?;
    digits.iter().try_fold(0_u16, |unit, digit| Some(unit << 4 | u16::from(char::from(*digit).to_digit(16)? as u8)))
}

/// Whether the escape of the second half of a pair begins at `at`.
fn trailing_follows(bytes: &[u8], at: usize) -> bool {
    bytes.get(at) == Some(&b'\\') && bytes.get(at + 1) == Some(&b'u') && matches!(unit_at(bytes, at + 2), Some(0xDC00..=0xDFFF))
}
