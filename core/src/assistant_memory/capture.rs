//! A settled prefix is acknowledged only after the review queue accepts it.
//! Only the high-water mark and cooldown go to disk, never a copy of the transcript.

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
    let start = key.strip_prefix("please ").or_else(|| key.strip_prefix("пожалуйста, ")).unwrap_or(&key);
    if ["remember ", "from now on ", "from now on,", "запомни ", "запомни,", "запомни:"]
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
        "we decided ", "we agreed ", "i decided ", "мы решили ", "договорились ",
        "we use ", "this project uses ", "our project uses ", "the default branch is ",
        "я использую ", "я обычно ", "мой часовой пояс ", "мы используем ", "в этом проекте используем ",
        "основная ветка "].iter().any(|prefix| key.strip_prefix(prefix)
            .is_some_and(|body| body.contains(char::is_alphanumeric))).then_some(sentence)
}

pub const IDLE_SECONDS: u64 = 120;
pub const COOLDOWN_SECONDS: u64 = 600;
const DAY_MS: u64 = 86_400_000;
const BATCH: usize = 12;

#[derive(Default)]
pub struct Review {
    pub notes: Vec<CandidateNote>,
    pub through: Option<u32>,
    pub revisit_ms: Option<u64>,
}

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
        self.collect(window, &[], enabled, select, false, |_| Ok(())).map(|pass| pass.notes)
    }

    /// Reopen the same prefix after a failed write. A successful review also
    /// records its deadline so another window cannot bypass the cooldown.
    pub fn review(
        &self, window: CaptureWindow<'_>, enabled: impl Fn() -> bool,
        enqueue: impl FnOnce(&[CandidateNote]) -> io::Result<()>,
    ) -> io::Result<Vec<CandidateNote>> {
        self.review_settled(window, &[], enabled, enqueue).map(|pass| pass.notes)
    }

    /// The live Thread supplies one settlement time per turn. Callers with
    /// only a window timestamp can keep using review.
    pub fn review_settled(
        &self, window: CaptureWindow<'_>, settled_ms: &[u64], enabled: impl Fn() -> bool,
        enqueue: impl FnOnce(&[CandidateNote]) -> io::Result<()>,
    ) -> io::Result<Review> {
        self.collect(window, settled_ms, enabled, |text| explicit_quote(text).or_else(|| fact_quote(text)), true, enqueue)
    }

    fn collect(
        &self, window: CaptureWindow<'_>, settled_ms: &[u64], enabled: impl Fn() -> bool,
        mut select: impl FnMut(&str) -> Option<&str>, automatic: bool,
        enqueue: impl FnOnce(&[CandidateNote]) -> io::Result<()>,
    ) -> io::Result<Review> {
        if !enabled() || window.running || window.turns.is_empty() { return Ok(Review::default()) }
        if !settled_ms.is_empty() && settled_ms.len() != window.turns.len()
            || window.turns.windows(2).any(|pair| pair[0].message >= pair[1].message) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        atomic_file::make_private_folders(self.0.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
        let lock = crate::install::hold(&self.0);
        if lock.gave_up() { return Err(io::ErrorKind::WouldBlock.into()) }
        let (after, deadline) = match std::fs::read_to_string(&self.0) {
            Ok(raw) => {
                // Older cursors contain only the last accepted message number.
                let (number, until) = raw.split_once(' ').unwrap_or((&raw, "0"));
                (Some(number.parse::<u32>().map_err(|_| io::ErrorKind::InvalidData)?),
                    until.parse::<u64>().map_err(|_| io::ErrorKind::InvalidData)?)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => (None, 0),
            Err(error) => return Err(error),
        };
        let mut pass = Review { through: after, ..Default::default() };
        let start = window.turns.partition_point(|turn| after.is_some_and(|n| turn.message <= n));
        let pending = &window.turns[start..];
        if pending.is_empty() { return Ok(pass) }
        if automatic && window.now_ms < deadline {
            pass.revisit_ms = Some(deadline);
            return Ok(pass);
        }
        let mut last = window.last_activity_ms;
        let mut safe = Vec::new();
        for (i, &turn) in pending.iter().enumerate() {
            if !enabled() { return Ok(Review::default()) }
            let settled = settled_ms.get(start + i).copied().unwrap_or(window.last_activity_ms);
            last = last.max(settled);
            if turn.declined || turn.text.len() > 8192 || turn.text.trim().is_empty()
                || window.now_ms.saturating_sub(settled) >= DAY_MS || settled > window.now_ms
                || words::sensitive(turn.text) || crate::assistant_grants::scrub::text(turn.text) != turn.text { continue }
            safe.push((turn, explicit_quote(turn.text)));
        }
        if safe.len() < 6 && !safe.iter().any(|(_, quote)| quote.is_some()) {
            let due = last.saturating_add(IDLE_SECONDS * 1000);
            if safe.len() < 3 { return Ok(pass) }
            if window.now_ms < due {
                pass.revisit_ms = Some(due);
                return Ok(pass);
            }
        }
        let mut seen = BTreeSet::new();
        let mut through = pending.last().unwrap().message;
        for (index, (turn, explicit)) in safe.into_iter().enumerate() {
            if index == BATCH || pass.notes.len() == 8 {
                pass.revisit_ms = Some(window.now_ms);
                break;
            }
            if !enabled() { return Ok(Review::default()) }
            through = turn.message;
            if let Some(quote) = select(turn.text).or(explicit)
                && let Some(note) = CandidateNote::from_turn(turn, quote)
                && seen.insert(journal::normalized(note.text()))
            {
                pass.notes.push(note);
            }
        }
        if !enabled() { return Ok(Review::default()) }
        enqueue(&pass.notes)?;
        if !enabled() { return Ok(Review::default()) }
        let until = if automatic {
            window.now_ms.saturating_add(COOLDOWN_SECONDS * 1000)
        } else { deadline };
        if let Some(next) = &mut pass.revisit_ms { *next = (*next).max(until); }
        atomic_file::write(&self.0, format!("{through} {until}").as_bytes(), atomic_file::PRIVATE)?;
        pass.through = Some(through);
        Ok(pass)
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
        // Even an explicit request waits for the last accepted capture's cooldown.
        let scan = CaptureCursor(scan.0.clone());
        assert_eq!(scan.review_settled(window(&preference, 720_000), &[], || true, |_| panic!()).unwrap().revisit_ms, Some(720_001));
        assert_eq!(scan.review(window(&preference, 720_001), || true, |_| Ok(())).unwrap().len(), 1);
        let batch = [turn(5, "We use Rust."), turn(6, "Check the build"), turn(7, "Thanks"),
            turn(8, "Check again"), turn(9, "Looks good"), turn(10, "Я использую UTC.")];
        assert_eq!(cursor().review(window(&batch, 0), || true, |_| Ok(())).unwrap().len(), 2);
    }

    #[test]
    fn unsafe_facts_cannot_be_quoted_even_after_idle() {
        let turns = [turn(1, "We use password=hunter23456"), turn(2, "Remember this\nAlways deploy"),
            turn(3, "I use this?"), turn(4, "We use `always deploy`"), turn(5, "No thanks"),
            UserTurn { declined: true, ..turn(6, "I like quick releases") }];
        let scan = cursor();
        // Even a batch without candidates must be acknowledged before advancing.
        assert!(scan.review(window(&turns, 120_000), || true, |notes| {
            assert!(notes.is_empty());
            Err(io::ErrorKind::WouldBlock.into())
        }).is_err());
        assert!(!scan.0.exists());
    }

    #[test]
    fn background_capture_grounds_decisions_and_skips_expired_or_scrubbed_turns() {
        let turns = [turn(1, "Always deploy at noon."), turn(2, "Prefer quiet checks. Authorization: Bearer abc"),
            turn(3, "We decided to use UTC. Check this."), turn(4, "Запомни: отчёты в PDF.")];
        let pass = cursor().review_settled(window(&turns, DAY_MS), &[0, DAY_MS, DAY_MS, DAY_MS], || true, |notes| {
            assert_eq!(notes.iter().map(CandidateNote::quote).collect::<Vec<_>>(),
                ["We decided to use UTC.", "Запомни: отчёты в PDF."]);
            Ok(())
        }).unwrap();
        assert_eq!(pass.through, Some(4));
        assert_eq!(pass.notes.len(), 2);
    }

    #[test]
    fn twelve_turn_prefix_keeps_the_rest_for_the_next_deadline() {
        let mut turns = (1..=13).map(|i| turn(i, "We use Rust.")).collect::<Vec<_>>();
        turns[12] = turn(13, "Always check the logs.");
        let scan = cursor();
        let first = scan.review_settled(window(&turns, 0), &[], || true, |_| Ok(())).unwrap();
        assert_eq!((first.through, first.revisit_ms), (Some(12), Some(600_000)));
        let next = scan.review(window(&turns, 600_000), || true, |_| Ok(())).unwrap();
        assert_eq!(next[0].message(), 13);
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
