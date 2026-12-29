//! What of a reply is read aloud: the words, and not the code, the tables, the logs, the links and the marks of Markdown.
//!
//! What is left out stays on the screen, where the person can look at it; the conversation says that something was (`LeftOut`) and is silent about
//! what it was.

/// A reply, ready to be said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speakable {
    /// The words to say: plain sentences, each ending in a mark that gives the voice its pause. Empty where nothing can be read.
    pub text: String,
    /// The reply was longer than was asked for and its end is on the screen only.
    pub cut: bool,
    pub left_out: LeftOut,
    /// The whole of the reply, where `text` is only what follows a first phrase that was said before the turn was over: what the strip shows of the reply while the rest of it is said.
    pub shown: Option<String>,
    /// The host's short answer to a button press, even when held for later playback.
    pub press_result: bool,
}

/// What was not read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    pub code: bool,
    pub table: bool,
    pub log: bool,
}

impl LeftOut {
    pub fn any(self) -> bool {
        self.code || self.table || self.log
    }
}

/// `reply` as it is said aloud, at most `most` characters of it (cut at the end of a sentence where one is near enough).
pub fn speakable(reply: &str, most: usize) -> Speakable {
    let reply = undoubled(reply);
    let mut left_out = LeftOut::default();
    let mut segments: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;

    for line in reply.lines() {
        let line = line.trim_end();
        let bare = line.trim_start();
        if let Some((mark, size)) = fence {
            left_out.code = true;
            if closes_fence(bare, mark, size) {
                fence = None;
            }
            continue;
        }
        if let Some(opened) = opens_fence(bare) {
            fence = Some(opened);
            left_out.code = true;
            continue;
        }
        if bare.is_empty() || is_rule(bare) {
            continue;
        }
        if is_table_row(bare) {
            left_out.table = true;
            continue;
        }
        if is_log_line(bare) {
            left_out.log = true;
            continue;
        }
        let words = plain(bare);
        if words.is_empty() {
            continue;
        }
        // Milena can pronounce both guillemets around a button name as backslashes.
        // Leave the displayed reply alone and remove the marks before counting spoken words.
        let words = words.replace(['\u{ab}', '\u{bb}'], "");
        if !words.trim().is_empty() {
            segments.push(with_stop(words));
        }
    }

    let whole = segments.join(" ");
    let (text, cut) = cut_to(&whole, most);
    Speakable { text, cut, left_out, shown: None, press_result: false }
}

/// A live stream may end on raw punctuation. Never count the period
/// synthesized by with_stop for an unfinished line as an endpoint.
pub(super) fn completed(partial: &str, most: usize) -> Option<String> {
    let reply = speakable(partial, most);
    let spoken = &reply.text;
    let bare = partial.trim_end();
    let closed = !reply.cut && bare.ends_with(['.', '!', '?']) && spoken.ends_with(['.', '!', '?'])
        && !bare.ends_with("..") && !reply.left_out.any()
        && !(spoken.ends_with('.') && is_abbreviation(spoken.split_whitespace().last()?))
        && !bare.strip_suffix('.').is_some_and(|s| s.ends_with(char::is_numeric) && !partial.ends_with(char::is_whitespace));
    if closed {
        return Some(reply.text);
    }
    let end = *sentence_ends(spoken).last()?;
    Some(spoken[..end].to_owned())
}

/// How many characters the first phrase of a reply that is still told has at the least: a bare "Sure." or a heading is no phrase to say alone, and the sentence after it goes with it.
const MIN_PHRASE: usize = 24;
/// How many characters the first phrase and the sentence after it have between them at the least before the phrase is said ahead of the end of the turn: what an agent says before it calls
/// a tool is a line or two, and an answer so short is read as quickly when it is over.
const MIN_LEAD: usize = 100;
/// The most of a reply that is looked at for its first phrase: more than is ever kept of one (`reply::MOST_KEPT`).
const MOST_LOOKED_AT: usize = 64 * 1024;

/// The first whole phrase of a reply that is still being told (`partial`, as far as it has come), as it is said aloud, once it is certain that it stands: it is a sentence that has ended with
/// the sentence after it ended as well and a third begun, so that nothing that is still to come, and no mark of Markdown that is still open, can change it. None until then, and for good
/// where the reply is short (`MIN_LEAD`). What is said of it is a prefix of what `speakable` makes of the reply once it is told in full, and the rest is what follows it.
pub fn first_phrase(partial: &str) -> Option<String> {
    let spoken = speakable(partial, MOST_LOOKED_AT).text;
    let ends = sentence_ends(&spoken);
    let upto = |end: usize| spoken[..end].chars().count();
    let take = ends.iter().position(|end| upto(*end) >= MIN_PHRASE)?;
    let lead = *ends.get(take + 1)?;
    (upto(lead) >= MIN_LEAD).then(|| spoken[..ends[take]].trim_end().to_string())
}

#[derive(serde::Deserialize)]
struct ClickVocabulary { completed: Vec<String>, confirmation: Vec<String>, description: Vec<String>, commentary: Vec<String> }
static CLICK_WORDS: std::sync::LazyLock<Option<ClickVocabulary>> = std::sync::LazyLock::new(|| toml::from_str(include_str!("click_reply.toml")).ok());

pub(super) fn repeats_click(lower: &str, title: &str) -> bool {
    CLICK_WORDS.as_ref().is_some_and(|words| words.completed.iter().any(|prefix| lower.strip_prefix(prefix).is_some_and(|label| {
        label.trim_matches(['«', '»', '“', '”', '"', '\'', '`']) == title
    })))
}

/// After a completed tool call, a short streamed confirmation need not wait for a
/// second full sentence. The final reply still supplies any qualification or warning.
pub(super) fn click_lead(partial: &str) -> Option<String> {
    let words = CLICK_WORDS.as_ref()?;
    let spoken = speakable(partial, MOST_LOOKED_AT).text;
    let end = *sentence_ends(&spoken).first()?;
    let lead = spoken[..end].trim();
    let lower = lead.to_lowercase();
    (lead.ends_with('.') && lead.split_whitespace().count() <= 12
        && words.confirmation.iter().any(|prefix| lower.starts_with(prefix))
        && (!lower.starts_with("наш") || lower.contains(" и нажал"))).then(|| lead.to_owned())
}

/// Keep the full reply in the transcript. Speak a short confirmation only if the rest is
/// commentary about the click, without a warning, question or another required step.
pub(super) fn brief_click(reply: &mut Speakable) {
    // A finished reply has no streaming minimum. A click can be confirmed in a few words.
    if reply.cut || reply.left_out.any() { return }

    let Some(words) = CLICK_WORDS.as_ref() else { return };
    let Some(end) = sentence_ends(&reply.text).into_iter().chain(reply.text.match_indices([',', '—', ';']).map(|(i, _)| i))
        .filter(|&i| {
            let head = reply.text[..i].trim_end().to_lowercase();
            words.confirmation.iter().any(|s| head.starts_with(s) || head.contains(&format!(". {s}")))
                && !head.contains(['?', '!'])
                && words.description.iter().any(|s| reply.text[i..].trim_start_matches([',', '—', ';', ' ']).to_lowercase().starts_with(s))
        }).min() else { return };
    let mut first = reply.text[..end].trim_end().to_owned();
    let tail = reply.text[end..].trim_start_matches([',', '—', ';', ' ']).to_lowercase();
    // A colon introducing an observation is safe only when every word after
    // it still belongs to the existing closed vocabulary below.
    let colon = tail.split_once(':').is_some_and(|(lead, rest)| {
        rest.contains(':') || !words.description.iter().any(|d| d == lead)
            || !words.description.iter().any(|d| rest.trim_start().starts_with(d))
    });
    if colon || tail.contains(['?', '!']) || tail.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).any(|w| !words.commentary.iter().any(|s| s == w))
    { return }
    if !first.ends_with('.') { first.push('.') }
    reply.shown = Some(std::mem::replace(&mut reply.text, first));
}

/// Where each sentence of `spoken` ends that has words after it: just after its mark, and after the quote or the bracket that closes with it. The last sentence, which may still be told, has no end here.
pub(super) fn sentence_ends(spoken: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    for (at, mark) in spoken.char_indices() {
        if !matches!(mark, '.' | '!' | '?' | '\u{2026}') {
            continue;
        }
        let mark_end = at + mark.len_utf8();
        let after = spoken[mark_end..].trim_start_matches(['"', '\'', ')', ']', '\u{201d}', '\u{2019}']);
        // A number (`3.5`), a file (`main.rs`) and a mark with nothing after it yet are no end.
        if !after.starts_with(char::is_whitespace) || after.trim().is_empty() {
            continue;
        }
        let word = spoken[..mark_end].rsplit(char::is_whitespace).next().unwrap_or_default();
        if mark == '.' && (spoken[..at].ends_with("..") || is_abbreviation(word)) {
            continue;
        }
        ends.push(spoken.len() - after.len());
    }
    ends
}

/// Whether `word`, which ends in a dot, is a short form or an initial and no end of a sentence.
fn is_abbreviation(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '"', '\'', '[']).to_lowercase();
    matches!(word.as_str(), "e.g." | "i.e." | "etc." | "vs." | "mr." | "mrs." | "ms." | "dr." | "no." | "cf." | "fig." | "approx.")
        || (word.chars().count() == 2 && word.chars().next().is_some_and(char::is_alphabetic))
}

/// A reply that an adapter told twice in a row (the same message again, after it was streamed) is read once.
fn undoubled(reply: &str) -> &str {
    let trimmed = reply.trim();
    if trimmed.len() < 2 {
        return trimmed;
    }
    let mid = trimmed.len() / 2;
    for at in [mid, mid + 1, mid.saturating_sub(1)] {
        if !trimmed.is_char_boundary(at) || at == 0 {
            continue;
        }
        let (first, second) = trimmed.split_at(at);
        let (first, second) = (first.trim(), second.trim());
        if !first.is_empty() && first == second {
            return first;
        }
    }
    trimmed
}

/// The opening of a fenced block of code: the mark and how many of it.
pub(crate) fn opens_fence(line: &str) -> Option<(char, usize)> {
    let mark = line.chars().next().filter(|mark| matches!(mark, '`' | '~'))?;
    let size = line.chars().take_while(|c| *c == mark).count();
    (size >= 3).then_some((mark, size))
}

pub(crate) fn closes_fence(line: &str, mark: char, size: usize) -> bool {
    let count = line.chars().take_while(|c| *c == mark).count();
    count >= size && line[count * mark.len_utf8()..].trim().is_empty()
}

/// A line of marks that only divides: `---`, `***`, `=====`.
pub(crate) fn is_rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    let Some(first) = marks.next() else { return false };
    matches!(first, '-' | '*' | '_' | '=' | '~' | '#') && marks.clone().count() >= 2 && marks.all(|c| c == first)
}

pub(crate) fn is_table_row(line: &str) -> bool {
    if line.starts_with('|') {
        return true;
    }
    // A separator row of a table without the leading bar: `--- | ---`.
    line.contains('|') && line.chars().all(|c| matches!(c, '-' | ':' | '|' | ' ' | '+'))
}

/// Whether a line is the output of a program and no sentence: a timestamp, a bracketed level, a frame of a stack, a line of a diff, a prompt, a place in a file.
pub(crate) fn is_log_line(line: &str) -> bool {
    let first = line.split_whitespace().next().unwrap_or_default();
    if has_timestamp(line) || line.starts_with("$ ") || is_pc_prompt(line) || line.starts_with("@@ ") || line.starts_with("diff --git") {
        return true;
    }
    if line.starts_with("+++ ") || line.starts_with("--- ") || line.starts_with("Traceback (most recent call last)") {
        return true;
    }
    if line.starts_with("File \"") && line.contains(", line ") {
        return true;
    }
    if line.starts_with("at ") && line.ends_with(')') && ends_with_line_number(line.trim_end_matches(')')) {
        return true;
    }
    if is_frame(line) || is_location(line) || is_compiler_error(line) || is_numbered_frame(line) {
        return true;
    }
    if first.starts_with('[') && first.ends_with(']') && matches!(&first[1..first.len() - 1], "INFO" | "WARN" | "WARNING" | "ERROR" | "DEBUG" | "TRACE" | "FATAL") {
        return true;
    }
    if is_commit_line(first, line) || is_place(first) {
        return true;
    }
    if line.chars().any(|c| ('\u{2500}'..='\u{257f}').contains(&c)) {
        return true;
    }
    // What is mostly marks, digits and braces is data and not words.
    let marks: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 12 && (marks.iter().filter(|c| c.is_alphabetic()).count() as f32) < marks.len() as f32 * 0.5
}

/// Whether a line is the prompt of PowerShell or of cmd with what was typed at it, as `$ cargo test` is the prompt of a Mac: `PS C:\work> cargo test`, `C:\work>cargo test`. What stands between
/// the drive and the `>` is a folder: none of the marks that a name cannot have, no end of a sentence or of an arrow in it, so that a sentence or a line of `C:\a -> C:\b` that begins with a path is none.
fn is_pc_prompt(line: &str) -> bool {
    let path = line.strip_prefix("PS ").unwrap_or(line);
    let mut head = path.chars();
    let on_a_drive = head.next().is_some_and(|drive| drive.is_ascii_alphabetic()) && head.next() == Some(':') && head.next() == Some('\\');
    on_a_drive
        && path.find('>').is_some_and(|end| {
            let folder = &path[2..end];
            !folder.contains(['<', '"', '|', '?', '*', ':']) && !folder.contains(". ") && !folder.contains(", ") && !folder.ends_with([' ', '-', '='])
        })
}

/// MSVC and TypeScript put the line and column after a file name. A parenthesis in a sentence is not a location.
fn is_compiler_error(line: &str) -> bool {
    let Some((place, diagnostic)) = line.split_once("):") else { return false };
    let Some((file, position)) = place.rsplit_once('(') else { return false };
    let Some((row, column)) = position.split_once(',') else { return false };
    let Some((_, extension)) = file.rsplit_once('.') else { return false };
    let error = diagnostic.trim_start().strip_prefix("fatal ").unwrap_or(diagnostic.trim_start());
    !extension.is_empty() && extension.chars().all(|c| c.is_ascii_alphanumeric())
        && is_number(row.trim()) && is_number(column.trim())
        && (error == "error" || error.starts_with("error ") || error.starts_with("error:"))
}

/// A backtrace numbers its symbols. Keep ordinary numbered directions, even ones that mention a function.
fn is_numbered_frame(line: &str) -> bool {
    let Some((index, symbol)) = line.split_once(": ") else { return false };
    let symbol = symbol.trim_start();
    let symbol = match symbol.split_once(" - ") {
        Some((address, name)) if address.strip_prefix("0x").is_some_and(|hex| !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit())) => name,
        _ => symbol,
    };
    is_number(index) && symbol.contains("::") && !symbol.contains(char::is_whitespace) && !symbol.ends_with(['.', '?', '!'])
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// Whether `text` ends in `:12` or `:12:5`, a place in a file. The colon of a drive is no part of it: `C:\work\a.rs:12` is a place as `/work/a.rs:12` is.
fn ends_with_line_number(text: &str) -> bool {
    let text = without_drive_colons(text);
    let mut parts = text.rsplitn(3, ':');
    let last = parts.next().unwrap_or_default();
    let before = parts.next().unwrap_or_default();
    match parts.next() {
        Some(file) => !file.is_empty() && is_number(last) && is_number(before),
        None => is_number(last) && !before.is_empty(),
    }
}

/// `text` without the colon of every drive that is written in it (`C:\work\a.rs:12`, `file:///C:/work/a.rs:12`), so that the colons that are left are the ones of a place. A letter that ends a longer
/// word (the `e` of `file://`) is no drive.
fn without_drive_colons(text: &str) -> String {
    let bytes = text.as_bytes();
    text.char_indices()
        .filter(|&(at, mark)| !(mark == ':' && at > 0 && bytes[at - 1].is_ascii_alphabetic() && (at < 2 || !bytes[at - 2].is_ascii_alphanumeric()) && matches!(bytes.get(at + 1), Some(b'\\' | b'/'))))
        .map(|(_, mark)| mark)
        .collect()
}

fn has_timestamp(line: &str) -> bool {
    let b = line.as_bytes();
    let digit = |at: usize| b.get(at).is_some_and(u8::is_ascii_digit);
    let is = |at: usize, c: u8| b.get(at) == Some(&c);
    // 2026-12-16T07:01 or 2026-12-16 07:01
    if (0..4).all(digit) && is(4, b'-') && digit(5) && digit(6) && is(7, b'-') && digit(8) && digit(9) && (is(10, b'T') || is(10, b' ')) && digit(11) && digit(12) && is(13, b':') {
        return true;
    }
    // [07:01:02]
    is(0, b'[') && digit(1) && digit(2) && is(3, b':') && digit(4) && digit(5) && is(6, b':')
}

/// A line of `git log --oneline`: a short hash of lowercase hex with a digit in it, then words.
fn is_commit_line(first: &str, line: &str) -> bool {
    (7..=40).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
        && first.chars().any(|c| c.is_ascii_digit())
        && line.len() > first.len()
}

/// `src/main.rs:12:5:` at the head of a line: a compiler's or a linter's. So is `C:\work\main.rs:12:`, which a drive and a backslash write.
fn is_place(first: &str) -> bool {
    let place = first.trim_end_matches(':');
    ends_with_line_number(place) && (place.contains(['/', '\\']) || place.contains('.'))
}

/// A frame of a stack that no bracket holds: `at /work/app/index.js:10:5`, `at C:\work\app\index.js:10`, and the frame of .NET, `at App.Main(String[] args) in C:\work\app\Program.cs:line 15`. A place
/// and nothing else follows the `at`, so that `at src/main.rs:10 the loop ends.` and `at 10:30` are sentences.
fn is_frame(line: &str) -> bool {
    let Some(rest) = line.strip_prefix("at ").map(str::trim) else { return false };
    if let Some((head, number)) = rest.rsplit_once(":line ") {
        return is_number(number) && head.rsplit_once(" in ").is_some_and(|(_, file)| file.contains(['/', '\\', '.']));
    }
    is_a_place_alone(rest)
}

/// The place of a compiler's diagnostic on a line of its own: rustc's `--> src/main.rs:3:9` and `::: src/lib.rs:10:1`. As for a frame, nothing but the place follows the arrow, so that a line that
/// says what the arrow means is a sentence.
fn is_location(line: &str) -> bool {
    line.strip_prefix("--> ").or_else(|| line.strip_prefix("::: ")).is_some_and(|rest| is_a_place_alone(rest.trim()))
}

/// A place and nothing else: one word, or a path on a drive or on a share, which may have spaces in it (`C:\Program Files\app\main.rs:10`).
fn is_a_place_alone(text: &str) -> bool {
    let bytes = text.as_bytes();
    let on_a_drive = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    is_place(text) && (!text.contains(char::is_whitespace) || on_a_drive || text.starts_with("\\\\"))
}

/// The words of a line without the marks of Markdown.
pub(crate) fn plain(line: &str) -> String {
    let mut line = line;
    // A heading, a quote, a list item.
    line = line.trim_start_matches('#').trim_start();
    while let Some(rest) = line.strip_prefix('>') {
        line = rest.trim_start();
    }
    line = strip_bullet(line);
    let mut text = String::with_capacity(line.len());
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        match c {
            '!' if chars.get(at + 1) == Some(&'[') => {
                // A picture: nothing to say of it.
                match link_end(&chars, at + 1) {
                    Some((_, end)) => at = end,
                    None => at += 1,
                }
            }
            '[' => match link_end(&chars, at) {
                Some((label, end)) => {
                    let label: String = chars[label.0..label.1].iter().collect();
                    // A note's number (`[1]`, `[^2]`) is no word.
                    if !label.trim_start_matches('^').chars().all(|c| c.is_ascii_digit()) {
                        text.push_str(&label);
                    }
                    at = end;
                }
                None => at += 1,
            },
            '<' if chars.get(at + 1).is_some_and(|n| n.is_alphabetic() || *n == '/') => match chars[at..].iter().position(|c| *c == '>') {
                Some(close) => at += close + 1,
                None => {
                    text.push(c);
                    at += 1;
                }
            },
            '`' | '*' | '~' => at += 1,
            '_' => {
                let inside = at > 0 && chars[at - 1].is_alphanumeric() && chars.get(at + 1).is_some_and(|n| n.is_alphanumeric());
                if inside {
                    text.push(' ');
                }
                at += 1;
            }
            c if is_symbol(c) => at += 1,
            c => {
                text.push(c);
                at += 1;
            }
        }
    }
    text.split_whitespace().filter(|word| !is_link(word) && word.chars().count() <= 48).collect::<Vec<_>>().join(" ")
}

/// For the `[` at `open`: where its label is and where the whole link ends (after its `(...)`, or after the `]` where there is none).
fn link_end(chars: &[char], open: usize) -> Option<((usize, usize), usize)> {
    let close = open + 1 + chars[open + 1..].iter().position(|c| *c == ']')?;
    let label = (open + 1, close);
    if chars.get(close + 1) == Some(&'(')
        && let Some(end) = chars[close + 2..].iter().position(|c| *c == ')')
    {
        return Some((label, close + 2 + end + 1));
    }
    Some((label, close + 1))
}

pub(crate) fn strip_bullet(line: &str) -> &str {
    for bullet in ["- ", "* ", "+ ", "\u{2022} "] {
        if let Some(rest) = line.strip_prefix(bullet) {
            return rest.trim_start();
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&digits)
        && let Some(rest) = line[digits..].strip_prefix(['.', ')'])
        && rest.starts_with(' ')
    {
        return rest.trim_start();
    }
    line
}

fn is_link(word: &str) -> bool {
    let word = word.trim_start_matches(['(', '"', '\'']);
    word.starts_with("http://") || word.starts_with("https://") || word.starts_with("www.") || word.starts_with("file://")
}

/// Pictures and signs that a voice would spell out by name.
fn is_symbol(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE00..=0xFE0F | 0x200D | 0x2190..=0x21FF | 0x25A0..=0x25FF)
}

/// A sentence ends in a mark; a line that has none gets one, so that a heading and each item are said with a pause.
pub(crate) fn with_stop(mut words: String) -> String {
    if !words.ends_with(['.', '!', '?', '\u{2026}', ':', ';', ',']) {
        words.push('.');
    }
    words
}

/// At most `most` characters, ending where a sentence does when one ends in the last third, else at a word.
fn cut_to(text: &str, most: usize) -> (String, bool) {
    let text = text.trim();
    if most == 0 {
        return (String::new(), !text.is_empty());
    }
    let head = crate::graphemes::head(text, most);
    if head.len() == text.len() {
        return (text.to_string(), false);
    }
    let floor = head.len() * 2 / 3;
    let sentence = head.char_indices().filter(|(at, c)| *at >= floor && matches!(c, '.' | '!' | '?' | '\u{2026}')).map(|(at, c)| at + c.len_utf8()).last();
    let end = match sentence {
        Some(end) => end,
        // After a word: the last place where a word ended, unless the whole of the head is one.
        None => head.rfind(char::is_whitespace).filter(|at| *at > 0).unwrap_or(head.len()),
    };
    (head[..end].trim_end().to_string(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(reply: &str) -> String {
        speakable(reply, 1600).text
    }

    #[test]
    fn compiler_errors_and_numbered_frames_leave_the_explanation_to_be_read() {
        for line in [
            r"C:\My App\main.cpp(10,5): error C2143: syntax error",
            "src/app.ts(10, 5): error TS2322: type mismatch",
            "  0: std::backtrace::Backtrace::capture",
            " 12: 0x7ffabc - app::run::h1234",
        ] {
            assert_eq!(said(&format!("Build failed.\r\n{line}\r\nTry again.")), "Build failed. Try again.");
        }
        for line in ["1: try app::run again", "2: start here", "At (10,5): error bounds improve.", "app.ts(10,5): useful context"] {
            assert!(!is_log_line(line), "{line}");
        }
    }

    #[test]
    fn spoken_button_names_do_not_sound_like_paths() {
        let label = "\u{410}\u{43b}\u{44c}\u{444}\u{430}";
        assert_eq!(said(&format!("Pressed \u{ab}{label}\u{bb}.")), format!("Pressed {label}."));
        assert_eq!(said("Open \u{ab}C:\\work\\notes\u{bb}."), "Open C:\\work\\notes.");
        assert_eq!(said("\u{ab}\u{bb}"), "");
    }

    #[test]
    fn plain_sentences_are_read_as_they_are() {
        assert_eq!(said("The build is green. Two tests were slow."), "The build is green. Two tests were slow.");
    }

    #[test]
    fn code_blocks_are_not_read_and_the_reply_says_that_some_was_left_out() {
        let reply = "Here is the fix:\n```rust\nfn main() {\n    println!(\"hi\");\n}\n```\nRun it again.";
        let out = speakable(reply, 1600);
        assert_eq!(out.text, "Here is the fix: Run it again.");
        assert!(out.left_out.code && !out.left_out.table && !out.left_out.log);
    }

    #[test]
    fn a_block_that_is_never_closed_takes_the_rest_of_the_reply() {
        let out = speakable("Done.\n~~~\nlet x = 1;\nlet y = 2;", 1600);
        assert_eq!(out.text, "Done.");
        assert!(out.left_out.code);
    }

    #[test]
    fn a_fence_closes_only_with_as_many_marks_as_opened_it() {
        let out = speakable("````\n```\nstill code\n```\n````\nAfter.", 1600);
        assert_eq!(out.text, "After.");
    }

    #[test]
    fn tables_and_logs_are_left_out() {
        let reply = "Results below.\n| name | ms |\n|---|---|\n| a | 3 |\n2026-12-16 07:01:02 started the worker\n[ERROR] failed to bind\nsrc/main.rs:12:5: unused variable\nThat is all.";
        let out = speakable(reply, 1600);
        assert_eq!(out.text, "Results below. That is all.");
        assert!(out.left_out.table && out.left_out.log);
    }

    #[test]
    fn stack_frames_and_diffs_and_commit_lists_are_logs() {
        let reply = "It crashed.\nat run (src/lib.rs:10:3)\n@@ -1,2 +1,3 @@\n3ff3542 Keep file bytes intact\nSee the trace.";
        assert_eq!(said(reply), "It crashed. See the trace.");
    }

    /// A frame of a stack that no bracket holds, the frame of .NET and the place of a compiler's diagnostic are no words, however a path is written: with a drive and backslashes, on a share, with
    /// slashes. A place that a drive writes ends in a line as one without a drive does.
    #[test]
    fn a_frame_without_brackets_and_the_place_of_a_diagnostic_are_logs_in_both_ways_of_writing_a_path() {
        for line in [
            "at C:\\work\\app\\index.js:10:5",
            "at C:\\work\\app\\index.js:10",
            "at C:/work/app/index.js:10:5",
            "at src\\index.js:10:5",
            "at .\\src\\index.js:10:5",
            "at \\\\srv\\share\\app\\index.js:10:5",
            "at C:\\Users\\Anna Smith\\app\\index.js:10:5",
            "at file:///C:/work/app/index.js:10:5",
            "at /work/app/index.js:10:5",
            "at /work/app/index.js:10",
            "at ./src/index.js:10",
            "at App.Program.Main(String[] args) in C:\\work\\app\\Program.cs:line 15",
            "at App.Program.Main(String[] args) in /work/app/Program.cs:line 15",
            "at run (C:\\work\\app\\lib.rs:10)",
            "at run (C:\\work\\app\\lib.rs:10:3)",
            "at run (src/lib.rs:10:3)",
            "--> src\\main.rs:3:9",
            "--> src/main.rs:3:9",
            "--> src/main.rs:3",
            "--> C:\\work\\app\\src\\main.rs:3:9",
            "--> \\\\?\\C:\\work\\app\\src\\main.rs:3",
            "--> \\\\srv\\share\\app\\src\\main.rs:3:9",
            "--> C:\\Users\\Anna Smith\\app\\src\\main.rs:3:9",
            "::: src\\lib.rs:10:1",
            "::: /work/app/src/lib.rs:10:1",
            "C:\\work\\app\\x.py:10: error: Incompatible types",
            "C:\\work\\app\\x.py:10:5: error: Incompatible types",
            "src\\x.py:10: error: Incompatible types",
            "/work/app/x.py:10: error: Incompatible types",
        ] {
            assert!(is_log_line(line), "{line:?}");
        }
    }

    /// A sentence or a line that only looks like a frame or a place is words, and is read with its path.
    #[test]
    fn a_sentence_that_only_looks_like_a_frame_or_a_place_is_still_a_sentence() {
        for line in [
            "The panic is at src/main.rs:3:9 in the parser.",
            "The panic is at C:\\work\\app\\src\\main.rs:3:9 in the parser.",
            "at src/main.rs:10 the loop ends.",
            "at C:\\work\\app\\index.js:10 the loop ends.",
            "at the end of src/main.rs:10",
            "at C:\\work\\app is where it lives.",
            "at C:\\work\\a.rs:10 and C:\\work\\b.rs:20",
            "at 10:30 the build ran.",
            "at 10:30",
            "at src/main.rs:10.",
            "at C:\\work\\app\\index.js:10, and then it stops.",
            "Look at C:\\work\\app\\index.js:10:5 for the bug.",
            "--> means the next step.",
            "--> src/main.rs is the file.",
            "--> the build is next",
            "C:\\work\\app is the folder.",
            "I fixed it in src/main.rs:12 and in C:\\work\\app\\src\\lib.rs:3.",
            "Then it ran in 3:09 minutes.",
            "in C:\\work\\app\\Program.cs:line 15 the loop ends.",
            "at the library in C:\\work\\app\\Program.cs the loop ends.",
            "http://localhost:3000 is running",
        ] {
            assert!(!is_log_line(line), "{line:?}");
        }
    }

    /// What is left of a reply once its frame and the place of its diagnostic are left out is read whole, with the paths of its sentences, the words of the compiler and the rest of the reply, the same on a PC as on a Mac.
    #[test]
    fn a_frame_and_the_place_of_a_diagnostic_are_left_out_of_a_reply_and_the_rest_of_it_is_read_with_its_paths() {
        let on_a_pc = "The panic is at src/main.rs:3:9, and the fix is in C:\\work\\app\\src\\lib.rs:3.\r\n    at C:\\work\\app\\index.js:10:5\r\nerror[E0308]: mismatched types\r\n --> src\\main.rs:3:9\r\nRun it again.";
        let on_a_mac = "The panic is at src/main.rs:3:9, and the fix is in /work/app/src/lib.rs:3.\n    at /work/app/index.js:10:5\nerror[E0308]: mismatched types\n --> src/main.rs:3:9\nRun it again.";
        for (reply, path) in [(on_a_pc, "C:\\work\\app\\src\\lib.rs:3"), (on_a_mac, "/work/app/src/lib.rs:3")] {
            let out = speakable(reply, 1600);
            assert!(out.text.starts_with(&format!("The panic is at src/main.rs:3:9, and the fix is in {path}. ")), "{:?}", out.text);
            assert!(out.text.contains("mismatched types") && out.text.ends_with(" Run it again."), "{:?}", out.text);
            assert!(!out.text.contains("index.js") && !out.text.contains("-->"), "{:?}", out.text);
            assert!(out.left_out.log && !out.left_out.code && !out.left_out.table, "{:?}", out.left_out);
        }
        let (pc, mac) = ("Fixed it.\r\n    at C:\\work\\app\\index.js:10:5\r\nAll good.", "Fixed it.\n    at /work/app/index.js:10:5\nAll good.");
        assert_eq!(said(pc), "Fixed it. All good.");
        assert_eq!(said(mac), "Fixed it. All good.");
    }

    /// What a PC prints at its prompt is a log and no words, whichever shell it is: the prompt of PowerShell and the one of cmd are left out as the one of a Mac is, with their lines ended by CR LF.
    #[test]
    fn the_prompt_of_powershell_and_of_cmd_is_a_log_as_the_prompt_of_a_mac_is() {
        let reply = "It builds.\r\nPS C:\\work\\app> cargo test\r\nC:\\Users\\anna\\work>cargo build\r\nD:\\Проекты\\app> dir\r\nPS C:\\Program Files\\App> .\\run.ps1\r\nC:\\>\r\n$ cargo test\r\nSee the trace.";
        let out = speakable(reply, 1600);
        assert_eq!(out.text, "It builds. See the trace.");
        assert!(out.left_out.log && !out.left_out.code && !out.left_out.table);
        assert_eq!(speakable(&reply.replace("\r\n", "\n"), 1600).text, out.text, "the same with the line ends of a Mac");
    }

    /// A sentence that begins with a drive or a path, or a line of two paths with an arrow, is no prompt and is read.
    #[test]
    fn a_sentence_or_a_line_that_begins_with_a_drive_or_a_path_is_not_a_prompt() {
        for line in [
            "C:\\work\\app is the folder, and 3 > 2.",
            "C:\\work\\app is the folder. It holds more than 2 > 1 file.",
            "C:\\old\\file.txt -> C:\\new\\file.txt",
            "C:\\old\\file.txt => C:\\new\\file.txt",
            "C:\\work\\app > is not a prompt",
            "PS stands for PowerShell, and C: is a drive.",
            "D: is full > 2 GB.",
            "C:\\work\\<name>\\app is a template.",
            "C:\\work\\app\\a|b> is no folder",
        ] {
            assert!(!is_log_line(line), "{line:?}");
        }
    }

    #[test]
    fn a_sentence_that_starts_with_the_word_error_is_still_a_sentence() {
        assert_eq!(said("Error handling is in place."), "Error handling is in place.");
        assert_eq!(said("Failed to connect, so I retried."), "Failed to connect, so I retried.");
    }

    #[test]
    fn marks_of_markdown_are_not_read() {
        assert_eq!(said("## Summary\n- **Fast** and _calm_\n- uses `cargo check`\n1. first\n2) second"), "Summary. Fast and calm. uses cargo check. first. second.");
    }

    #[test]
    fn links_say_their_label_and_pictures_and_notes_nothing() {
        assert_eq!(said("See [the guide](https://example.com/guide) now[1]. ![chart](chart.png) Done."), "See the guide now. Done.");
        assert_eq!(said("Open https://example.com/a/b/c?x=1 later."), "Open later.");
    }

    #[test]
    fn names_with_underscores_are_read_as_words() {
        assert_eq!(said("The snake_case name is read_file."), "The snake case name is read file.");
    }

    #[test]
    fn pictures_that_a_voice_would_spell_out_are_dropped() {
        assert_eq!(said("All done \u{2705} \u{1F680} ship it \u{2192} now"), "All done ship it now.");
    }

    #[test]
    fn a_reply_with_only_code_has_nothing_to_say() {
        let out = speakable("```\nls -la\n```", 1600);
        assert_eq!(out.text, "");
        assert!(out.left_out.code);
        assert_eq!(speakable("   \n  ", 1600).text, "");
    }

    #[test]
    fn a_message_that_an_adapter_told_twice_is_read_once() {
        assert_eq!(said("Fixed the race.Fixed the race."), "Fixed the race.");
        assert_eq!(said("All set. \n\nAll set."), "All set.");
        assert_eq!(said("Yes. No."), "Yes. No.", "two different halves are two sentences");
    }

    #[test]
    fn a_long_reply_is_cut_at_the_end_of_a_sentence() {
        let sentence = "This is a sentence of some length. ";
        let reply = sentence.repeat(50);
        let out = speakable(&reply, 200);
        assert!(out.cut);
        assert!(out.text.chars().count() <= 200);
        assert!(out.text.ends_with('.'), "cut at a sentence: {:?}", out.text);
        assert!(!speakable(&reply, 10_000).cut);
    }

    #[test]
    fn a_reply_with_no_sentence_end_near_is_cut_at_a_word() {
        let out = speakable(&"word ".repeat(100), 50);
        assert!(out.cut);
        assert!(out.text.chars().count() <= 50);
        assert!(out.text.ends_with("word") || out.text.ends_with("word."), "{:?}", out.text);
    }

    const TOLD: &str = "The parser dropped the last token of every line. I found it in the lexer, where the end of the line was never emitted. The fix is one change in the lexer, and the tests that failed now pass. Nothing else needed to change.";

    #[test]
    fn the_first_phrase_of_a_reply_that_is_still_told_stands_once_the_sentence_after_it_has_ended_and_a_third_has_begun() {
        let sentence = "The parser dropped the last token of every line.";
        // Too early: the first sentence has ended, and the second has not; then the second has, and nothing follows it yet.
        assert_eq!(first_phrase("The parser dropped the last token of every line. I found it in the lex"), None);
        assert_eq!(first_phrase("The parser dropped the last token of every line. I found it in the lexer, where the end of the line was never emitted."), None);
        // The third sentence begins: the phrase stands, and it is the same from then on, for every longer part of the reply that is told.
        let begun = "The parser dropped the last token of every line. I found it in the lexer, where the end of the line was never emitted. T";
        assert_eq!(first_phrase(begun).as_deref(), Some(sentence));
        for at in (begun.len()..=TOLD.len()).filter(|at| TOLD.is_char_boundary(*at)) {
            assert_eq!(first_phrase(&TOLD[..at]).as_deref(), Some(sentence), "told as far as {at}");
        }
        assert!(said(TOLD).starts_with(sentence), "and it is what the reply begins with once it is told in full");
    }

    #[test]
    fn a_short_message_has_no_first_phrase_and_a_bare_word_goes_with_the_sentence_after_it() {
        // What an agent says before it calls a tool: a line or two. And an answer that short is read as quickly when it is over.
        assert_eq!(first_phrase("I will look at the project first. Then I will read the lexer. And then"), None);
        assert_eq!(first_phrase("The build is green. Two tests were slow. Nothing else changed. Done."), None);
        // "Sure." is no phrase to say alone.
        let told = "Sure. The parser dropped the last token of every line. I found it in the lexer, where the end of the line was never emitted. The";
        assert_eq!(first_phrase(told).as_deref(), Some("Sure. The parser dropped the last token of every line."));
        // A heading is a sentence of its own, and a short one.
        let told = "## Summary\nThe parser dropped the last token of every line.\nI found it in the lexer, where the end of the line was never emitted.\nThe fix";
        assert_eq!(first_phrase(told).as_deref(), Some("Summary. The parser dropped the last token of every line."));
    }

    #[test]
    fn a_number_a_short_form_and_an_ellipsis_are_no_end_of_a_sentence_and_what_is_not_read_is_not_in_the_phrase() {
        let told = "Use e.g. a loop here, version 3.5 or later, so that the lexer emits the end of every line... and the parser sees it. The tests that failed now pass, all of them. Nothing";
        assert_eq!(first_phrase(told).as_deref(), Some("Use e.g. a loop here, version 3.5 or later, so that the lexer emits the end of every line... and the parser sees it."));
        let told = "Here is the change:\n```rust\nlet end = line.len();\n```\nIt makes the lexer emit the end of every line. The tests that failed now pass, all of them. Nothing else";
        assert_eq!(first_phrase(told).as_deref(), Some("Here is the change: It makes the lexer emit the end of every line."));
        let told = "See [the guide](https://example.com/guide) for **the whole** story of it, which is long. The tests that failed now pass, all of them. Nothing else needed to change. Then";
        assert_eq!(first_phrase(told).as_deref(), Some("See the guide for the whole story of it, which is long."));
    }

    #[test]
    fn a_phrase_that_stood_never_changes_as_the_rest_of_the_reply_is_told_with_marks_of_markdown_in_it() {
        let replies = [
            TOLD,
            "- The parser dropped the last token of every line.\n- I found it in the lexer, where the end of the line was never emitted.\n- The fix is one change, and the tests that failed now pass.\n- Nothing else needed to change.",
            "The `lexer` dropped the **last** token of every line, which is what [the issue](https://example.com/1) said. I found it where the end of the line was never emitted. The fix is one change, and the tests pass. 3.5 times faster.",
        ];
        for reply in replies {
            let mut stood: Option<String> = None;
            for at in (1..=reply.len()).filter(|at| reply.is_char_boundary(*at)) {
                let now = first_phrase(&reply[..at]);
                match (&stood, now) {
                    (Some(was), now) => assert_eq!(now.as_ref(), Some(was), "{reply:?}, as far as {at}"),
                    (None, now) => stood = now,
                }
            }
            let phrase = stood.expect("it stood before the end");
            assert!(said(reply).starts_with(&phrase), "{reply:?}: the reply, told in full, begins with what stood");
        }
    }

    #[test]
    fn a_line_of_json_is_data_and_no_words() {
        let out = speakable("The reply was:\n{\"id\":42,\"ok\":true,\"items\":[1,2,3]}\nThat worked.", 1600);
        assert_eq!(out.text, "The reply was: That worked.");
        assert!(out.left_out.log);
    }
}
