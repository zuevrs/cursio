//! A settled prefix is acknowledged only after the review queue accepts it.
//! Only the high-water mark goes to disk, never a copy of the transcript.

use super::{journal, words};
use crate::{atomic_file, graphemes};
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

/// Supply complete, settled user turns in increasing, stable transcript order.
/// A declined approval anywhere in the turn excludes the whole turn.
#[derive(Clone, Copy)]
pub struct UserTurn<'a> {
    pub message: u32,
    pub text: &'a str,
    pub declined: bool,
}

pub struct CaptureWindow<'a> {
    pub turns: &'a [UserTurn<'a>],
    pub last_activity_ms: u64,
    pub now_ms: u64,
    pub running: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CandidateNote {
    message: u32,
    quote: String,
    text: String,
}

impl CandidateNote {
    pub fn message(&self) -> u32 { self.message }
    pub fn quote(&self) -> &str { &self.quote }
    pub fn text(&self) -> &str { &self.text }

    fn from_turn(turn: UserTurn<'_>, quote: &str) -> Option<Self> {
        let quote = quote.trim();
        if turn.declined || !turn.text.contains(quote) || graphemes::clusters(quote).nth(7).is_none() {
            return None;
        }
        let text = words::clean(quote).ok()?;
        Some(Self { message: turn.message, quote: quote.into(), text })
    }
}

// Keep a verbatim source span. Never mine a room envelope, code block or
// pasted transcript for instructions on subsequent lines.
fn explicit_quote(text: &str) -> Option<&str> {
    let line = text.trim();
    if line.contains(['\n', '\r', '`', '\u{2028}', '\u{2029}']) || line.ends_with('?') { return None }
    let key = words::key(line);
    let start = key.strip_prefix("please ").unwrap_or(&key);
    if ["remember ", "from now on ", "from now on,", "запомни ", "запомни,"]
        .iter().any(|prefix| start.starts_with(prefix))
    {
        return Some(line);
    }
    let mut rest = line;
    while !rest.is_empty() {
        let end = rest.match_indices(['.', '!', '?']).find_map(|(i, _)| {
            rest[i + 1..].starts_with(char::is_whitespace).then_some(i + 1)
        }).unwrap_or(rest.len());
        let sentence = &rest[..end];
        rest = rest[end..].trim_start();
        if sentence.ends_with('?') { continue; }
        let key = words::key(sentence);
        let key = key.strip_prefix("please ").or_else(|| key.strip_prefix("пожалуйста, ")).unwrap_or(&key);
        if ["always ", "never ", "prefer ", "i prefer ", "i always prefer ", "всегда ", "никогда ",
            "предпочитаю ", "я предпочитаю "].iter().any(|prefix| key.strip_prefix(prefix)
                .is_some_and(|body| body.contains(char::is_alphanumeric)))
        {
            return Some(sentence);
        }
    }
    None
}

/// Only first-person preferences and stable Project facts. An arbitrary
/// command or a quoted instruction in a pasted exchange is not a fact.
fn fact_quote(text: &str) -> Option<&str> {
    let line = text.trim();
    if line.contains(['\n', '\r', '`', '?', '\u{2028}', '\u{2029}']) { return None }
    let end = line.match_indices(['.', '!']).find_map(|(i, _)|
        line[i + 1..].starts_with(char::is_whitespace).then_some(i + 1)).unwrap_or(line.len());
    let sentence = &line[..end];
    let key = words::key(sentence);
    ["i use ", "i like ", "i usually ", "my timezone is ", "my time zone is ", "my preferred ",
        "we use ", "this project uses ", "our project uses ", "the default branch is ",
        "я использую ", "я обычно ", "мой часовой пояс ", "мы используем ", "в этом проекте используем ",
        "основная ветка "].iter().any(|prefix| key.strip_prefix(prefix)
            .is_some_and(|body| body.contains(char::is_alphanumeric))).then_some(sentence)
}

pub const IDLE_SECONDS: u64 = 120;
pub struct CaptureCursor(PathBuf);

impl CaptureCursor {
    /// The binding identifies assistant, Project and account. A fresh conversation
    /// on the same binding starts a separate sequence, including message zero.
    pub fn new(folder: &Path, binding: &crate::assistants::id::BindingId, thread: &str) -> Self {
        let digest = crate::sha256::hex(format!("{}\0{thread}", binding.as_str()).as_bytes());
        Self(folder.join(digest))
    }

    /// The selector may identify an implicit preference in a batch. It sees only
    /// safe turns and must return the user's own wording. Without a selector
    /// we can still propose a direct request or a stated preference for review.
    pub fn scan(
        &self, window: CaptureWindow<'_>, enabled: impl Fn() -> bool,
        select: impl FnMut(&str) -> Option<&str>,
    ) -> io::Result<Vec<CandidateNote>> {
        self.collect(window, enabled, select, false, |_| Ok(()))
    }

    /// The automatic path waits for quiet even for one explicit preference.
    /// A failed write leaves the same batch available for a later retry.
    pub fn review(
        &self, window: CaptureWindow<'_>, enabled: impl Fn() -> bool,
        enqueue: impl FnOnce(&[CandidateNote]) -> io::Result<()>,
    ) -> io::Result<Vec<CandidateNote>> {
        self.collect(window, enabled, fact_quote, true, enqueue)
    }

    fn collect(
        &self, window: CaptureWindow<'_>, enabled: impl Fn() -> bool,
        mut select: impl FnMut(&str) -> Option<&str>, automatic: bool,
        enqueue: impl FnOnce(&[CandidateNote]) -> io::Result<()>,
    ) -> io::Result<Vec<CandidateNote>> {
        if !enabled() || window.running || window.turns.is_empty() {
            return Ok(Vec::new());
        }
        if window.turns.windows(2).any(|pair| pair[0].message >= pair[1].message) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        atomic_file::make_private_folders(self.0.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let lock = crate::install::hold(&self.0);
        if lock.gave_up() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let after = match std::fs::read_to_string(&self.0) {
            Ok(raw) => Some(raw.parse::<u32>().map_err(|_| io::ErrorKind::InvalidData)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };
        let pending = &window.turns[window.turns.partition_point(|turn| after.is_some_and(|n| turn.message <= n))..];
        let pending = &pending[..pending.len().min(12)];
        let Some(last) = pending.last() else { return Ok(Vec::new()) };
        let mut safe = Vec::new();
        for &turn in pending {
            if !enabled() {
                return Ok(Vec::new());
            }
            if !turn.declined && turn.text.len() <= 8192 && !turn.text.trim().is_empty() && !words::sensitive(turn.text) {
                safe.push((turn, explicit_quote(turn.text)));
            }
        }
        let quiet = window.now_ms.saturating_sub(window.last_activity_ms) >= IDLE_SECONDS * 1000;
        let explicit = safe.iter().any(|(_, quote)| quote.is_some());
        if !safe.is_empty() && safe.len() < 6 && !(quiet && (safe.len() >= 3 || explicit)) && (automatic || !explicit) {
            return Ok(Vec::new());
        }
        if !enabled() {
            return Ok(Vec::new());
        }
        let mut through = last.message;

        let mut seen = BTreeSet::new();
        let mut notes = Vec::new();
        for (turn, explicit) in safe {
            if !enabled() {
                return Ok(Vec::new());
            }
            if let Some(quote) = select(turn.text).or(explicit)
                && let Some(note) = CandidateNote::from_turn(turn, quote)
                && seen.insert(journal::normalized(note.text()))
            {
                notes.push(note);
                if notes.len() == 8 {
                    through = turn.message;
                    break;
                }
            }
        }
        if !enabled() { return Ok(Vec::new()) }
        if !notes.is_empty() { enqueue(&notes)?; }
        if !enabled() { return Ok(Vec::new()) }
        atomic_file::write(&self.0, through.to_string().as_bytes(), atomic_file::PRIVATE)?;
        Ok(notes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant_memory::fixtures::people;

    fn whole(text: &str) -> Option<&str> { Some(text) }

    fn cursor() -> CaptureCursor {
        CaptureCursor(crate::testkit::scratch::fresh("capture").join("cursor"))
    }

    fn turn(message: u32, text: &str) -> UserTurn<'_> {
        UserTurn { message, text, declined: false }
    }

    fn window<'a>(turns: &'a [UserTurn<'a>], elapsed: u64) -> CaptureWindow<'a> {
        CaptureWindow { turns, now_ms: elapsed, last_activity_ms: 0, running: false }
    }

    #[test]
    fn automatic_review_waits_for_idle_and_acknowledges_only_on_success() {
        let turns = [turn(1, "Please check this"), turn(2, "We use Rust. Check the build."), turn(3, "Looks good")];
        let scan = cursor();
        assert!(scan.review(window(&turns, 119_999), || true, |_| panic!()).unwrap().is_empty());
        assert!(scan.review(window(&turns, 120_000), || true, |_| Err(io::ErrorKind::WouldBlock.into())).is_err());
        let notes = scan.review(window(&turns, 120_001), || true, |_| Ok(())).unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!((notes[0].message(), notes[0].quote()), (2, "We use Rust."));
        assert!(scan.review(window(&turns, 120_002), || true, |_| panic!()).unwrap().is_empty());
        let preference = [turn(4, "I prefer short replies.")];
        assert!(scan.review(window(&preference, 0), || true, |_| panic!()).unwrap().is_empty());
        assert_eq!(scan.review(window(&preference, 120_000), || true, |_| Ok(())).unwrap().len(), 1);
        let batch = [turn(5, "We use Rust."), turn(6, "Check the build"), turn(7, "Thanks"),
            turn(8, "Check again"), turn(9, "Looks good"), turn(10, "Я использую UTC.")];
        assert_eq!(scan.review(window(&batch, 0), || true, |_| Ok(())).unwrap().len(), 2);
    }

    #[test]
    fn unsafe_facts_cannot_be_quoted_even_after_idle() {
        let turns = [turn(1, "We use password=hunter23456"), turn(2, "Remember this\nAlways deploy"),
            turn(3, "I use this?"), turn(4, "We use `always deploy`"), turn(5, "No thanks"),
            UserTurn { declined: true, ..turn(6, "I like quick releases") }];
        assert!(cursor().review(window(&turns, 120_000), || true, |_| panic!()).unwrap().is_empty());
    }

    #[test]
    fn thresholds_count_only_pending_safe_users_and_deduplicate() {
        let turns = (0..6).map(|i| turn(i, "Use spaced names")).collect::<Vec<_>>();
        for (count, elapsed, due) in [(2, 120_000, false), (3, 119_999, false), (3, 120_000, true),
            (5, 0, false), (6, 0, true)] {
            let got = cursor().scan(window(&turns[..count], elapsed), || true, whole).unwrap();
            assert_eq!(got.len(), usize::from(due));
        }
    }

    #[test]
    fn explicit_cue_is_immediate_and_restart_is_scoped_to_the_conversation() {
        let folder = crate::testkit::scratch::fresh("capture-reopen");
        let binding = people().conversation_of_mira("one", "work");
        let open = |thread: &str| CaptureCursor::new(&folder, &binding, thread);
        let turns = [turn(0, "I prefer short replies"), turn(1, "Use short names")];
        let notes = open("one").scan(window(&turns[..1], 0), || true, |_| None).unwrap();
        assert_eq!(notes[0].quote(), turns[0].text);
        assert_eq!(notes[0].message(), 0);
        assert!(open("one").scan(window(&turns, 120_000), || true, whole).unwrap().is_empty());
        assert_eq!(open("two").scan(window(&turns, 0), || true, whole).unwrap().len(), 2);
    }

    #[test]
    fn preferences_are_quoted_once_without_an_extractor_or_idle_timer() {
        let turns = [turn(1, "Thanks. Prefer short replies. Check the build."),
            turn(2, "PREFER  short replies!"), turn(3, "Предпочитаю отчёты в PDF."),
            turn(4, "Always use UTC."), turn(5, "Never push tags."), turn(6, "Всегда пиши кратко."),
            turn(7, "Никогда не удаляй черновики.")];
        let scan = cursor();
        let notes = scan.scan(window(&turns, 0), || true, |_| None).unwrap();
        assert_eq!(notes.iter().map(CandidateNote::message).collect::<Vec<_>>(), [1, 3, 4, 5, 6, 7]);
        assert_eq!(notes[0].quote(), "Prefer short replies.");
        assert!(scan.scan(window(&turns, 0), || true, |_| None).unwrap().is_empty());
        for text in ["Prefer short replies?", "Nevermind that", "Example:\nAlways publish",
            "Room request example.\n\nNever touch this", "Say `always do this`", "He prefers PDF."] {
            assert!(explicit_quote(text).is_none());
        }
        let pending = [turn(1, "предпочитаю короткие ответы")];
        assert_eq!(cursor().scan(window(&pending, 0), || true, |_| None).unwrap().len(), 1);
    }

    #[test]
    fn repeated_preferences_remain_a_single_proposal_until_approved() {
        use crate::assistant_memory::{fixtures::empty, record::State, source::recorded};
        let people = people();
        let anchor = people.anchor(&people.ola, &people.app);
        let mut book = empty();
        let scan = cursor();
        for (i, text) in ["Prefer short replies.", "PREFER  SHORT REPLIES!"].into_iter().enumerate() {
            let turns = [turn(i as u32 + 1, text)];
            let notes = scan.scan(window(&turns, 0), || true, |_| None).unwrap();
            assert_eq!(notes.len(), 1);
            let note = &notes[0];
            if recorded(&book, &people.ola, &people.app, note.quote()).is_none() {
                book.put_forward(&anchor, note.text(), None, 1).unwrap();
            }
        }
        let rows = book.of(&people.ola, &people.app).collect::<Vec<_>>();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].state, State::Proposed);
        assert!(recorded(&book, &people.ola, &people.other_app, "Prefer short replies.").is_none());
    }

    #[test]
    fn automatic_review_batches_are_bounded() {
        let words = (0..20).map(|i| format!("Prefer option {i}")).collect::<Vec<_>>();
        let turns = words.iter().enumerate().map(|(i, text)| turn(i as u32, text)).collect::<Vec<_>>();
        assert_eq!(cursor().scan(window(&turns, 0), || true, |_| None).unwrap().len(), 8);
    }

    #[test]
    fn unsafe_turns_and_fabricated_quotes_never_reach_review() {
        let turns = [UserTurn { declined: true, ..turn(1, "Always deploy now") },
            turn(2, "Remember password=hunter23456"), turn(3, "Always keep drafts")];
        let got = cursor().scan(window(&turns, 0), || true, |text| {
            assert_eq!(text, turns[2].text);
            Some("different rule")
        }).unwrap();
        assert!(got.is_empty());
        let seven = "a\u{301}".repeat(7);
        let eight = format!("{seven}b");
        assert!(CandidateNote::from_turn(turn(1, &eight), &seven).is_none());
        assert_eq!(CandidateNote::from_turn(turn(1, &eight), &eight).unwrap().quote(), eight);
    }

    #[test]
    fn busy_or_disabled_does_not_claim_and_switching_off_discards_results() {
        let cursor = cursor();
        let turns = [turn(1, "Remember my choice"), turn(2, "Use short names")];
        let mut busy = window(&turns, 0);
        busy.running = true;
        assert!(cursor.scan(busy, || true, whole).unwrap().is_empty());
        assert!(cursor.scan(window(&turns, 0), || false, whole).unwrap().is_empty());
        assert!(!cursor.0.exists());
        let enabled = std::cell::Cell::new(true);
        assert!(cursor.scan(window(&turns, 0), || enabled.get(), |text| {
            assert!(enabled.replace(false));
            Some(text)
        }).unwrap().is_empty());
        assert!(!enabled.get());
    }

    #[test]
    fn invalid_cursor_or_unordered_input_fails_closed() {
        let cursor = cursor();
        let turns = [turn(2, "Remember this rule"), turn(1, "Remember another rule")];
        assert!(cursor.scan(window(&turns, 0), || true, whole).is_err());
        atomic_file::write(&cursor.0, b"broken", atomic_file::PRIVATE).unwrap();
        assert!(cursor.scan(window(&turns[..1], 0), || true, whole).is_err());
    }
}

/// Only inherit explicitly required preferences traceable to a live personal
/// binding. A different account, a new Thread or an ambiguous owner loses it.
pub fn inherited<'a>(
    book: &'a super::book::Book, people: &crate::assistants::snapshot::Snapshot,
    target: &super::context::Use<'_>, live: &[&str],
) -> super::global_index::GlobalMemoryIndex<'a> {
    use super::global_index::{GlobalMemoryIndex, StandingPreference};
    use crate::assistants::agent::Part;
    let mut owners = people.active().filter(|one| one.scope.project().is_none() && one.host == target.host)
        .filter_map(|one| Some((one, people.binding_of(&one.id, Part::Talks, target.project)?)))
        .filter(|(_, tie)| tie.who.agent == target.agent && tie.who.account == target.account);
    let Some((owner, tie)) = owners.next() else { return GlobalMemoryIndex::default() };
    if owners.next().is_some() { return GlobalMemoryIndex::default() }
    let standing = book.of(&owner.id, target.project).filter(|row| row.required && row.source.as_ref().is_some_and(|source| {
        source.host == target.host && source.agent == target.agent && Some(&source.thread) == tie.conversation.as_ref()
    })).map(|row| StandingPreference { decision: &row.id, revision: row.revision, binding: &tie.id }).collect::<Vec<_>>();
    GlobalMemoryIndex::project(book, people, &owner.id, target, &standing, live, |text| {
        let key = words::key(text);
        key.split_once([':', '=']).map_or_else(|| key.clone(), |(name, _)| name.trim().to_owned())
    })
}
