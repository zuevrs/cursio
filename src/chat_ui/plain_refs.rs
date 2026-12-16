//! The plain words `owner/repo#12` of a message as a chip (`fix180_thread_quality` t4, b499). A link to an issue or a pull request becomes a chip once GitHub has
//! answered for it (`issue_chip::Chips` takes a link node of the Markdown), but words that are no link are text, and the Markdown library's plugin cannot cut text
//! in two to put an object in the middle of it. So the words go to the library with each plain reference that GitHub has answered for written as the link it
//! stands for (`[owner/repo#12](https://github.com/owner/repo/issues/12)`): what the link becomes is the chip that it already is, and a reference that nobody has
//! answered for is left as it was written, so with no answer at all the words are the very ones that were said.
//!
//! What a plain reference is gets decided in two steps. `candidates` reads the words for the shape (an owner of letters, digits and hyphens, a slash, a
//! repository, `#`, a number, and nothing of a longer word, a path, an address or a version number touching either end); the Markdown's own tree then says
//! which of them stand in plain text, and not in code, in a link's own words, in a picture's or in a definition. Both the asking (`refs_at`, for the links that
//! the Thread tells the window of) and the drawing (`given`) take that one decision.

use super::issue_chip::{self, Ref};
use crate::graphemes;
use gpui_kit::SharedString;
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::panic::AssertUnwindSafe;

/// The most digits of a number: the same bound as the addresses have (`issue_chip::ref_of_url`).
const MOST_DIGITS: usize = 9;

/// The longest name of an owner or a repository that is believed (the addresses' own bound).
const MOST_NAME: usize = 100;

/// The longest words that are read for references at all: a few pieces of the Thread (`pieces`). The Markdown library takes a time that grows with the square of the lines, of the
/// brackets and of the quotations that words hold, and the words are read in the window's own thread, so an answer of a megabyte is not read again for a chip.
const MOST_READ: usize = 8 * super::code_blocks::MOST_PIECE;

/// The most marks that open a container (`>`, a bullet, a number) that a line may begin with: a person nests a few quotations and items, and the library takes a time that grows with the
/// cube of them, so words with a line that begins with more are not read.
const MOST_MARKS: usize = 24;

/// How many answers of `shared` are kept: the words of the rows on the screen, a few more than a window shows.
const MOST_KEPT: usize = 64;

fn is_owner_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

fn is_repo_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
}

/// The marks that open and close emphasis. Inside a word (`snake_case_owner/repo#1`, `owner/repo#1*x`) they are no emphasis, but the link that a reference is written as has a bracket
/// where a letter or a digit stood, and a mark that touches a bracket may pair with the marks round it: so a reference does not begin or end next to a mark that a letter or a digit
/// is on the other side of.
const EMPHASIS: [char; 3] = ['*', '_', '~'];

/// Whether a reference may begin right after `before`: at the start, after a blank, or after a mark that opens (a bracket, a quote, emphasis, but not a mark of emphasis that
/// stands inside a word). Anything else is the end of a longer word, a path, an address or an e-mail's name.
fn starts_here(before: &str) -> bool {
    match before.chars().next_back() {
        None => true,
        Some(last) if last.is_whitespace() => true,
        Some('*' | '_' | '~') => !before.trim_end_matches(EMPHASIS).ends_with(char::is_alphanumeric),
        Some(last) => matches!(last, '(' | '[' | '{' | '"' | '\'' | '\u{201c}' | '\u{2018}' | '\u{ab}'),
    }
}

/// Whether a reference may end right before `after`: at the end, before a blank or a mark that closes or a stop that ends a sentence. Not before a
/// letter or a digit (the number goes on), a mark that goes on in an address or a path (`/`, `-`, `_`, `#`, `@`), a stop that a word goes on after
/// (`#12.5`, `#12.rs`), or a mark of emphasis that a letter or a digit follows (`#12*x`).
fn ends_here(after: &str) -> bool {
    let mut chars = after.chars();
    match chars.next() {
        None => true,
        Some('.') => chars.next().is_none_or(|next| !next.is_alphanumeric() && next != '_'),
        Some('*' | '~') => !after.trim_start_matches(EMPHASIS).starts_with(char::is_alphanumeric),
        Some(next) => !(next.is_alphanumeric() || matches!(next, '/' | '-' | '_' | '#' | '@' | '\\')),
    }
}

/// The places where `owner/repo#12` stands in `text`, each with what it names, as the words are written (a reference does not say whether it is an issue
/// or a pull request: `pull` is false). Where it stands in Markdown is not asked here.
fn candidates(text: &str) -> Vec<(Range<usize>, Ref)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(found) = text[from..].find('#') {
        let hash = from + found;
        from = hash + 1;
        let digits = bytes[hash + 1..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let end = hash + 1 + digits;
        // A mark that joins the last digit (an accent, a joiner, a keycap) is a part of it: the link would tear the cluster in two.
        if digits == 0 || digits > MOST_DIGITS || !ends_here(&text[end..]) || !graphemes::is_edge(text, end) {
            continue;
        }
        let mut repo_at = hash;
        while repo_at > 0 && is_repo_byte(bytes[repo_at - 1]) {
            repo_at -= 1;
        }
        if repo_at == hash || repo_at == 0 || bytes[repo_at - 1] != b'/' {
            continue;
        }
        let slash = repo_at - 1;
        let mut owner_at = slash;
        while owner_at > 0 && is_owner_byte(bytes[owner_at - 1]) {
            owner_at -= 1;
        }
        if owner_at == slash || !starts_here(&text[..owner_at]) {
            continue;
        }
        let (owner, repo) = (&text[owner_at..slash], &text[repo_at..hash]);
        if owner.len() > MOST_NAME || repo.len() > MOST_NAME || owner.starts_with('-') || repo.starts_with(['-', '.']) {
            continue;
        }
        let Some(number) = text[hash + 1..end].parse::<u64>().ok().filter(|number| *number > 0) else { continue };
        out.push((owner_at..end, Ref { owner: owner.to_string(), repo: repo.to_string(), number, pull: false }));
    }
    out
}

/// Where the plain text of some words stands, to be asked whether a stretch of them is in it. A list that each stretch was looked for in, from its start, made a
/// message that names a thousand references a million looks (and the library's tree, which gives the places, says them in no order): they are kept by where each
/// begins, with how far the ones up to it reach, so that a stretch is looked for by halving.
#[derive(Default)]
struct Places {
    /// Where each place begins, in order.
    starts: Vec<usize>,
    /// For each of them, the furthest end of it and of every one before it.
    reach: Vec<usize>,
}

impl Places {
    fn of(mut places: Vec<Range<usize>>) -> Places {
        places.sort_by_key(|place| place.start);
        let mut furthest = 0;
        let reach = places
            .iter()
            .map(|place| {
                furthest = furthest.max(place.end);
                furthest
            })
            .collect();
        Places { starts: places.iter().map(|place| place.start).collect(), reach }
    }

    /// Whether `at` is inside one place: one that begins at or before it and ends at or after it.
    fn hold(&self, at: &Range<usize>) -> bool {
        let before = self.starts.partition_point(|start| *start <= at.start);
        before > 0 && at.end <= self.reach[before - 1]
    }
}

/// Whether a byte ends a mark of a list or ends the line: a blank, a line end, or the end of the words.
fn is_blank_or_end(byte: Option<&u8>) -> bool {
    byte.is_none_or(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
}

/// How many bytes the mark of a numbered item takes at the head of `rest`: `12.` or `3)`, of one to nine digits, with a blank or the end after it. None where `rest` does not begin with one.
fn number_mark(rest: &[u8]) -> usize {
    let digits = rest.iter().take(10).take_while(|byte| byte.is_ascii_digit()).count();
    match rest.get(digits) {
        Some(b'.' | b')') if (1..=9).contains(&digits) && is_blank_or_end(rest.get(digits + 1)) => digits + 1,
        _ => 0,
    }
}

/// Whether a line of `words` begins with more than `MOST_MARKS` marks that open a container: `>` for a quotation, a bullet (`-`, `+`, `*`) or a number (`1.`, `2)`) for an item, each of
/// them inside the one before. A line ends at `\n`, at `\r\n` and at a lone `\r`, as Markdown reads them. The words are gone through once, so a line costs its own length.
fn too_nested(words: &str) -> bool {
    let bytes = words.as_bytes();
    let mut line = 0;
    while line < bytes.len() {
        let mut at = line;
        let mut marks = 0;
        loop {
            while matches!(bytes.get(at), Some(b' ' | b'\t')) {
                at += 1;
            }
            let size = match bytes.get(at) {
                Some(b'>') => 1,
                Some(b'-' | b'+' | b'*') if is_blank_or_end(bytes.get(at + 1)) => 1,
                Some(b'0'..=b'9') => number_mark(&bytes[at..]),
                _ => 0,
            };
            if size == 0 {
                break;
            }
            marks += 1;
            if marks > MOST_MARKS {
                return true;
            }
            at += size;
        }
        let Some(end) = bytes[at..].iter().position(|byte| matches!(byte, b'\n' | b'\r')) else { break };
        line = at + end + 1;
        if bytes[at + end] == b'\r' && bytes.get(line) == Some(&b'\n') {
            line += 1;
        }
    }
    false
}

/// The places of one piece of words that are plain text, by the library's tree. The offsets are those of the piece. A piece that the library panics on (`library_safe`) has none.
fn plain_in(markdown: &str) -> Vec<Range<usize>> {
    let mut options = ParseOptions::gfm();
    options.constructs.math_text = true;
    options.constructs.math_flow = true;
    let Ok(Ok(tree)) = crate::window_log::catch_quietly(AssertUnwindSafe(|| to_mdast(markdown, &options))) else { return Vec::new() };
    let mut places = Vec::new();
    let mut open = vec![&tree];
    while let Some(node) = open.pop() {
        match node {
            Node::Text(text) => places.extend(text.position.as_ref().map(|at| at.start.offset..at.end.offset)),
            Node::Link(_) | Node::LinkReference(_) | Node::Image(_) | Node::ImageReference(_) | Node::Definition(_) => {}
            other => open.extend(other.children().into_iter().flatten()),
        }
    }
    places
}

/// The places of `markdown` that are plain text: the words that the library draws as words, not code, not a link's own words (a chip inside a link is a
/// link inside a link), not a picture's, not a definition. The offsets are those of the source. The words are read a piece at a time, cut where the Thread cuts them for its views
/// (`pieces`), and a piece with a line that opens too many containers (`too_nested`) is not read: it has no place, and words longer than `MOST_READ` have none at all, so what is read
/// costs the window a few pieces' share of the library's time and never more.
fn plain_places(markdown: &str) -> Places {
    if markdown.len() > MOST_READ {
        return Places::default();
    }
    let mut places = Vec::new();
    let mut base = 0;
    for piece in super::code_blocks::pieces(markdown) {
        if !too_nested(piece) {
            places.extend(plain_in(piece).into_iter().map(|at| base + at.start..base + at.end));
        }
        base += piece.len();
    }
    Places::of(places)
}

/// The candidates of `markdown` that stand in plain text.
fn in_plain_text(markdown: &str) -> Vec<(Range<usize>, Ref)> {
    if markdown.len() > MOST_READ {
        return Vec::new();
    }
    let found = candidates(markdown);
    if found.is_empty() {
        return found;
    }
    let places = plain_places(markdown);
    found.into_iter().filter(|(at, _)| places.hold(at)).collect()
}

/// The plain references of `markdown`, each with where it begins, for the links that a Thread tells the window of (`issue_chip::refs_in`).
pub(super) fn refs_at(markdown: &str) -> Vec<(usize, Ref)> {
    in_plain_text(markdown).into_iter().map(|(at, each)| (at.start, each)).collect()
}

/// The address that a plain reference stands for: the pull request's where GitHub said that it is one, the issue's else (GitHub takes either for either).
fn address_of(each: &Ref, pull: bool) -> String {
    Ref { pull, ..each.clone() }.address()
}

/// `words` with each plain reference that GitHub has answered for written as the link it stands for; the very words (borrowed) where there is none, which is
/// every time before the first answer. The link's words are the reference as it was written, and what it opens is the page of the answer's kind.
pub(super) fn given(words: &str) -> Cow<'_, str> {
    if !issue_chip::any() || !words.contains('#') {
        return Cow::Borrowed(words);
    }
    let answered: Vec<(Range<usize>, Ref, bool)> =
        candidates(words).into_iter().filter_map(|(at, each)| issue_chip::known(&each).map(|known| (at, each, known.pull))).collect();
    if answered.is_empty() {
        return Cow::Borrowed(words);
    }
    let places = plain_places(words);
    let mut made = String::with_capacity(words.len() + 64 * answered.len());
    let mut done = 0;
    for (at, each, pull) in answered {
        if at.start < done || !places.hold(&at) {
            continue;
        }
        made.push_str(&words[done..at.start]);
        made.push('[');
        made.push_str(&words[at.clone()].replace('_', "\\_"));
        made.push_str("](");
        made.push_str(&address_of(&each, pull));
        made.push(')');
        done = at.end;
    }
    if done == 0 {
        return Cow::Borrowed(words);
    }
    made.push_str(&words[done..]);
    Cow::Owned(made)
}

thread_local! {
    /// What `shared` made of words for an answer's `generation` (none: nothing to change). A string that is the same allocation at the next frame is
    /// not read again by the library, and a rewrite is a new one each time unless it is kept.
    static KEPT: RefCell<HashMap<(SharedString, u64), Option<SharedString>>> = RefCell::new(HashMap::new());
}

/// `given` for words that are held as a `SharedString`: the very string where nothing is changed, and the same new one at every frame until another answer comes.
pub(super) fn shared(words: SharedString) -> SharedString {
    if !issue_chip::any() || !words.contains('#') {
        return words;
    }
    let key = (words.clone(), issue_chip::generation());
    let kept = KEPT.with(|kept| kept.borrow().get(&key).cloned());
    let made = kept.unwrap_or_else(|| {
        let made = match given(&words) {
            Cow::Borrowed(_) => None,
            Cow::Owned(text) => Some(SharedString::from(text)),
        };
        KEPT.with(|kept| {
            let mut kept = kept.borrow_mut();
            if kept.len() >= MOST_KEPT {
                kept.clear();
            }
            kept.insert(key, made.clone());
        });
        made
    });
    made.unwrap_or(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::issue_chip::{Known, Standing};

    /// Records an answer of GitHub for `owner/repo#number` and gives the reference. Each test has an owner of its own: the cache is the process's.
    fn answered(owner: &str, repo: &str, number: u64, pull: bool) -> Ref {
        let each = Ref { owner: owner.into(), repo: repo.into(), number, pull };
        issue_chip::remember(&each, Known { pull, title: "A title".into(), standing: Standing::Open });
        each
    }

    /// The link that a plain reference is written as.
    fn link(text: &str, owner: &str, repo: &str, word: &str, number: u64) -> String {
        format!("[{text}](https://github.com/{owner}/{repo}/{word}/{number})")
    }

    #[test]
    fn a_plain_reference_that_github_answered_is_written_as_the_link_it_stands_for() {
        answered("plain-a", "widgets", 12, false);
        let said = given("Fixed plain-a/widgets#12 today.");
        assert_eq!(said, format!("Fixed {} today.", link("plain-a/widgets#12", "plain-a", "widgets", "issues", 12)));
    }

    #[test]
    fn a_pull_request_is_a_link_to_its_own_page() {
        answered("plain-b", "widgets", 7, true);
        let said = given("Merged plain-b/widgets#7.");
        assert_eq!(said, format!("Merged {}.", link("plain-b/widgets#7", "plain-b", "widgets", "pull", 7)));
    }

    #[test]
    fn the_words_keep_the_case_they_were_written_in_and_an_underscore_is_escaped() {
        answered("plain-c", "my_repo", 3, false);
        let said = given("see Plain-C/My_Repo#3!");
        assert_eq!(said, "see [Plain-C/My\\_Repo#3](https://github.com/Plain-C/My_Repo/issues/3)!");
    }

    #[test]
    fn a_reference_that_nobody_answered_for_is_left_exactly_as_it_was_written() {
        let words = "See plain-d/widgets#12 and plain-d/widgets#13.";
        let said = given(words);
        assert!(matches!(said, Cow::Borrowed(_)), "the very words, not a copy: {said:?}");
        assert_eq!(said, words);
    }

    #[test]
    fn the_same_words_in_code_in_a_link_or_in_an_address_are_no_reference() {
        answered("plain-e", "widgets", 5, false);
        for words in [
            "Run `x plain-e/widgets#5` now",
            "```\nplain-e/widgets#5\n```",
            "    plain-e/widgets#5",
            "[the fix](https://example.com/plain-e/widgets#5)",
            "[plain-e/widgets#5](https://example.com/x)",
            "https://github.com/plain-e/widgets#5",
            "a/plain-e/widgets#5",
            "x.plain-e/widgets#5",
            "me@plain-e/widgets#5",
            "plain-e/widgets#5x",
            "plain-e/widgets#5/files",
            "plain-e/widgets#5.2",
            "plain-e/widgets#05a",
            "xplain-e/widgets#5",
            "plain-e/widgets#5_",
            "\u{e9}plain-e/widgets#5",
            "plain-e/widgets#5\u{e9}",
        ] {
            assert_eq!(given(words), words, "left alone: {words:?}");
        }
    }

    #[test]
    fn a_reference_ends_where_a_sentence_or_a_bracket_does_and_stands_in_emphasis_and_lists() {
        answered("plain-f", "widgets", 9, false);
        let one = link("plain-f/widgets#9", "plain-f", "widgets", "issues", 9);
        for (words, want) in [
            ("Fixed plain-f/widgets#9.", format!("Fixed {one}.")),
            ("(plain-f/widgets#9)", format!("({one})")),
            ("**plain-f/widgets#9**", format!("**{one}**")),
            ("- plain-f/widgets#9, then more", format!("- {one}, then more")),
            ("plain-f/widgets#9: done", format!("{one}: done")),
            ("\"plain-f/widgets#9\"", format!("\"{one}\"")),
            ("plain-f/widgets#9\nplain-f/widgets#9", format!("{one}\n{one}")),
        ] {
            assert_eq!(given(words), want, "{words:?}");
        }
    }

    #[test]
    fn the_places_asked_for_are_the_plain_ones_in_the_order_they_stand_and_none_from_code_or_a_link() {
        let words = "plain-g/a#1 and `plain-g/b#2` and plain-g/a#1 again, plain-g/c#3 and [plain-g/d#4](https://x.example/y)";
        let found: Vec<(usize, String)> = refs_at(words).into_iter().map(|(at, each)| (at, each.key())).collect();
        let second = words.rfind("plain-g/a#1").unwrap();
        let third = words.find("plain-g/c#3").unwrap();
        assert_eq!(found, [(0, "plain-g/a#1".to_string()), (second, "plain-g/a#1".to_string()), (third, "plain-g/c#3".to_string())]);
    }

    #[test]
    fn words_that_are_changed_are_the_same_string_at_every_frame_and_words_that_are_not_are_the_very_string() {
        answered("plain-h", "widgets", 2, false);
        let words = SharedString::from("Fixed plain-h/widgets#2 now.");
        let (first, again) = (shared(words.clone()), shared(words.clone()));
        assert_ne!(first.as_ref(), words.as_ref(), "the answered reference is a link");
        assert_eq!(first.as_ptr(), again.as_ptr(), "the same allocation, so that the library does not read it again");
        let plain = SharedString::from("Nothing # to see/here#1x");
        assert_eq!(shared(plain.clone()).as_ptr(), plain.as_ptr(), "words with nothing to change are given back whole");
    }

    #[test]
    fn hostile_words_are_read_in_bounded_time_and_leave_the_text_whole() {
        answered("plain-i", "widgets", 1, false);
        let began = std::time::Instant::now();
        let many = "plain-i/widgets#1 ".repeat(5_000);
        let said = given(&many);
        assert_eq!(said.matches("](https://github.com/plain-i/widgets/issues/1)").count(), 5_000, "every one of them");
        for words in [
            "#".repeat(100_000),
            "a/b#".repeat(25_000),
            "/#1".repeat(30_000),
            format!("plain-i/widgets#{}", "9".repeat(40)),
            "plain-i/widgets#0".to_string(),
            format!("{}#1", "o".repeat(200)),
            "\u{202e}plain-i/\u{0}#1".to_string(),
            "plain-i/-#1 plain-i/.#1 -plain-i/widgets#1".to_string(),
        ] {
            assert_eq!(given(&words), words.as_str(), "left alone");
        }
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(20)), "bounded: {:?}", began.elapsed());
    }

    /// A reference is placed where plain text holds it, however many places of plain text stand before it: those in emphasis, in a list and in a paragraph of their
    /// own are found, and those in code or in the words of a link are not.
    #[test]
    fn a_reference_is_placed_only_in_plain_text_among_any_number_of_places() {
        let words = "- plain-k/a#1\n- *plain-k/b#2* and `plain-k/c#3`\n- plain-k/d#4 [plain-k/e#5](https://x.example/y) plain-k/f#6\n\nplain-k/g#7";
        let found: Vec<String> = refs_at(words).into_iter().map(|(_, each)| each.key()).collect();
        assert_eq!(found, ["plain-k/a#1", "plain-k/b#2", "plain-k/d#4", "plain-k/f#6", "plain-k/g#7"]);
    }

    /// The places of plain text are asked of once for each reference that the words name, and words that name as many as they have places (a list of references, a
    /// line to each) ask as many times: each ask is a look by halving, not a walk of the places that came before it.
    #[test]
    fn the_places_of_plain_text_are_asked_in_a_time_that_grows_with_their_number() {
        crate::testkit::scale::fixed("plain_refs/places_asked", 4_000)
            .grow(|n| {
                // As the library's tree gives them (the last of a list first), and the stretches that are asked after them in the order that they stand.
                let places: Vec<Range<usize>> = (0..n).rev().map(|k| 4 * k..4 * k + 3).collect();
                let asked: Vec<Range<usize>> = (0..n).map(|k| 4 * k + 1..4 * k + 3).collect();
                move || {
                    let held = Places::of(places);
                    asked.iter().filter(|at| held.hold(at)).count()
                }
            })
            .assert_linear();
    }

    /// A stretch is in the places when one place begins at or before it and ends at or after it, whatever order the places are given in and however they overlap, and in
    /// none of them when it is not so: the places that are not touched, the ones that end short of it, and the ones that begin after it.
    #[test]
    fn a_stretch_is_in_the_places_when_one_place_holds_the_whole_of_it() {
        let places = Places::of(vec![30..40, 0..10, 12..14, 20..26, 8..15]);
        for (at, held) in [
            (0..10, true),
            (2..5, true),
            (10..10, true),
            (8..15, true),
            (9..14, true),
            (10..15, true),
            (11..16, false),
            (14..22, false),
            (16..18, false),
            (26..30, false),
            (30..40, true),
            (35..41, false),
            (40..40, true),
            (41..42, false),
        ] {
            assert_eq!(places.hold(&at), held, "{at:?}");
        }
        assert!(!Places::default().hold(&(0..0)), "no place holds nothing");
        assert!(!Places::of(std::iter::once(5..9).collect()).hold(&(0..2)), "a place that begins after it does not");
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod boundary_tests;
