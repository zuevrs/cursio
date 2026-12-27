//! The words that only the windows hold and a restart would drop, named one by one with the words as they stood (the card of the update, `workspace::update_window`).
//!
//! Text that was changed in a file and not saved, review comments that no prompt has taken, the words of a spoken call that were not sent and the words that a dictation kept are held by the window
//! that has them and nothing else, and the quit that a restart ends in asks nothing. The person's yes to the question about them is for those words as they were read: a draft that came after it,
//! words that were written over at the same count, or a draft of another window (the window of an agent that was taken out of this one) are not covered by it, and the restart goes no further
//! until it is asked about again. A draft that was confirmed and stands as it was is no new risk, and neither is one that went away. Each draft is told by its kind, its window and a key of its
//! own, and carries the revision of its words, so that what stood at the yes and what stands right before the app exits are compared draft by draft and never by how many there are.

use std::collections::BTreeMap;

/// What kind of words a draft holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// The text of a file that was changed and not saved.
    Text,
    /// A review comment that no prompt has taken (one that was handed over and written over since counts again).
    Comment,
    /// The words of a spoken call that were not sent.
    Call,
    /// The words that a dictation kept for the person to put in.
    Kept,
}

/// The window that the restart began in. A window of an agent that was taken out of it is told by a number of its own.
pub const HERE: u64 = 0;

/// One draft: its kind, the window that holds it, what tells it from the other drafts of that window (the path of a file, the file and line of a comment, the pane of some words), and the
/// revision of its words.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Draft {
    pub kind: Kind,
    pub window: u64,
    pub key: String,
    pub revision: u64,
}

impl Draft {
    /// The draft that `key` tells in `window`, holding `words`.
    pub fn new(kind: Kind, window: u64, key: impl Into<String>, words: &str) -> Draft {
        Draft { kind, window, key: key.into(), revision: revision_of(words) }
    }
}

/// The revision of some words: the same words are the same revision wherever they are held, and any other words are another (FNV-1a, so that it does not change from one run to another).
pub fn revision_of(words: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in words.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Every draft that a restart would drop at some moment, each counted as many times as it stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drafts(BTreeMap<Draft, usize>);

impl Drafts {
    /// One more draft stands.
    pub fn add(&mut self, draft: Draft) {
        *self.0.entry(draft).or_insert(0) += 1;
    }

    /// Whether a draft stands here that `confirmed` does not cover: one that came after the yes, one whose words were written over (another revision, whatever the count), one of another window, or one more
    /// of a draft that was there. A draft that stands as it was confirmed is no news, and neither is one that went away since: less of what the person said yes to is less to lose.
    pub fn is_new_since(&self, confirmed: &Drafts) -> bool {
        self.0.iter().any(|(draft, count)| *count > confirmed.0.get(draft).copied().unwrap_or(0))
    }

    /// The drafts of one `kind` among them, as many times as each stands: what a yes to the question about that kind is compared with, since that question never named the others.
    pub fn of(&self, kind: Kind) -> Drafts {
        Drafts(self.0.iter().filter(|(draft, _)| draft.kind == kind).map(|(draft, count)| (draft.clone(), *count)).collect())
    }
}

/// A pane is only a second address. Recheck it before touching the queue,
/// receipts or timers, just as the editor checks it before saving words.
/// An assistant with a session already restores exclusively by session.
pub(crate) fn message_keys(
    keys: &mut Vec<String>,
    session: Option<&str>,
    assistant: bool,
    mut permits: impl FnMut(&str, Option<&str>) -> bool,
) {
    let named = session.filter(|name| !name.is_empty());
    keys.retain(|key| {
        if !key.starts_with("chat-pane:") {
            return true;
        }
        if assistant && named.is_some() {
            return false;
        }
        permits(key, named)
    });
}

/// Two windows can be given the same alias. Check all claims before the
/// first replacement, then read every alias after the last write (which
/// can also prune earlier files). Include empty fields to catch resurrection.
pub(crate) fn checkpoint<T: Eq>(
    fields: &[(Vec<String>, T)],
    mut save: impl FnMut(&[String], &T) -> std::io::Result<()>,
    mut matches: impl FnMut(&str, &T) -> std::io::Result<bool>,
) -> std::io::Result<()> {
    use std::io::ErrorKind;
    let mut claims = BTreeMap::new();
    for (keys, field) in fields {
        for key in keys.iter().filter(|key| !key.is_empty()) {
            if claims.insert(key, field).is_some_and(|prior| prior != field) {
                return Err(ErrorKind::NotConnected.into());
            }
        }
    }
    for (keys, field) in fields {
        save(keys, field)?;
    }
    for (key, field) in claims {
        if !matches(key, field)? {
            return Err(ErrorKind::InvalidData.into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window of an agent that was taken out of the first.
    const OTHER: u64 = 17;

    #[test]
    fn recycled_pane_cannot_replace_the_queue_or_clear_an_uncertain_attempt() {
        let session = String::from("chat-session:lab:second");
        let pane = String::from("chat-pane:lab:9:owner:44");
        let mut keys = vec![session.clone(), pane.clone()];
        let permit = |key: &str, id: Option<&str>| key == pane && id == Some("first");
        message_keys(&mut keys, Some("second"), false, permit);
        assert_eq!(keys, [session.clone()]);
        for id in [None, Some(""), Some("first "), Some("FIRST")] {
            let mut recycled = vec![pane.clone()];
            message_keys(&mut recycled, id, false, permit);
            assert!(recycled.is_empty());
        }
        let mut back = vec![pane.clone()];
        message_keys(&mut back, Some("first"), false, permit);
        assert_eq!(back, [pane.clone()]);
        let mut assistant = vec![session.clone(), pane];
        message_keys(&mut assistant, Some("second"), true, |_, _| panic!("unrelated pane"));
        assert_eq!(assistant, [session]);
    }

    #[test]
    fn detached_fields_conflicting_only_in_attachments_cannot_overwrite_one_another() {
        let left = (vec!["session".into(), "left".into()], ("queued", vec!["a.png"]));
        let right = (vec!["right".into(), "session".into()], ("queued", vec!["b.png"]));
        let fields = [left, right];
        let error = checkpoint(&fields, |_, _| panic!("wrote before checking ownership"), |_, _| Ok(true)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotConnected);
    }

    #[test]
    fn restart_rechecks_earlier_aliases_after_eviction_and_retry() {
        use std::cell::RefCell;
        use std::io::ErrorKind;
        let fields = [
            (vec!["session".into(), "pane".into()], "queued reply"),
            (vec!["other".into()], "second reply"),
        ];
        let disk = RefCell::new(BTreeMap::new());
        let save = |fail, prune| checkpoint(&fields, |keys, draft| {
            let mut disk = disk.borrow_mut();
            if keys[0] == "other" {
                if fail { return Err(ErrorKind::Interrupted.into()) }
                if prune { disk.remove("pane"); }
            }
            for key in keys {
                disk.insert(key.clone(), *draft);
            }
            Ok(())
        }, |key, draft| Ok(disk.borrow().get(key) == Some(draft)));
        assert_eq!(save(true, false).unwrap_err().kind(), ErrorKind::Interrupted);
        assert_eq!(save(false, true).unwrap_err().kind(), ErrorKind::InvalidData);
        save(false, false).unwrap();
        let before = disk.borrow().clone();
        save(false, false).unwrap();
        assert_eq!(*disk.borrow(), before);
    }

    fn text(path: &str, words: &str) -> Draft {
        Draft::new(Kind::Text, HERE, path, words)
    }

    fn comment(key: &str, words: &str) -> Draft {
        Draft::new(Kind::Comment, HERE, key, words)
    }

    fn drafts(list: impl IntoIterator<Item = Draft>) -> Drafts {
        let mut out = Drafts::default();
        for draft in list {
            out.add(draft);
        }
        out
    }

    #[test]
    fn drafts_that_stand_as_they_were_confirmed_are_no_news_in_whatever_order_they_are_met() {
        let confirmed = drafts([comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?"), text("/p/notes.md", "hello")]);
        assert!(!confirmed.clone().is_new_since(&confirmed), "the same set");
        let again = drafts([text("/p/notes.md", "hello"), comment("b.rs fn y", "why?"), comment("a.rs let x", "rename it")]);
        assert!(!again.is_new_since(&confirmed), "met in another order");
    }

    #[test]
    fn a_draft_that_came_after_the_confirmation_is_news() {
        let confirmed = drafts([comment("a.rs let x", "rename it")]);
        let more = drafts([comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?")]);
        assert!(more.is_new_since(&confirmed), "a comment on another line");
        let a_text = drafts([comment("a.rs let x", "rename it"), text("/p/notes.md", "hello")]);
        assert!(a_text.is_new_since(&confirmed), "a text, which the yes of comments never named");
    }

    #[test]
    fn words_written_over_at_the_same_count_are_news() {
        let confirmed = drafts([comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?")]);
        let written_over = drafts([comment("a.rs let x", "rename it to count"), comment("b.rs fn y", "why?")]);
        assert_eq!(written_over.0.values().sum::<usize>(), confirmed.0.values().sum::<usize>(), "as many as there were");
        assert!(written_over.is_new_since(&confirmed), "one of them says something else now");
        let text_written_over = drafts([text("/p/notes.md", "hello world")]);
        assert!(text_written_over.is_new_since(&drafts([text("/p/notes.md", "hello")])), "and so does a text");
    }

    #[test]
    fn a_draft_of_another_window_is_news_and_is_not_the_same_draft_as_one_of_this_window() {
        let confirmed = drafts([comment("a.rs let x", "rename it")]);
        let in_another = drafts([comment("a.rs let x", "rename it"), Draft::new(Kind::Comment, OTHER, "a.rs let x", "rename it")]);
        assert!(in_another.is_new_since(&confirmed), "the same words in a window of an agent are held by that window and end with it");
        let only_there = drafts([Draft::new(Kind::Comment, OTHER, "a.rs let x", "rename it")]);
        assert!(only_there.is_new_since(&confirmed), "and one that is only there is not the one that was confirmed here");
        let both = drafts([comment("a.rs let x", "rename it"), Draft::new(Kind::Comment, OTHER, "a.rs let x", "rename it")]);
        assert!(!both.is_new_since(&both.clone()), "one that was confirmed there stands as it was");
    }

    #[test]
    fn drafts_that_went_away_since_the_confirmation_are_no_news() {
        let confirmed = drafts([comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?"), text("/p/notes.md", "hello")]);
        let fewer = drafts([comment("b.rs fn y", "why?")]);
        assert!(!fewer.is_new_since(&confirmed), "a text that was saved and a comment that was put on a prompt");
        assert!(!Drafts::default().is_new_since(&confirmed), "nothing stands");
    }

    #[test]
    fn one_more_of_the_same_draft_is_news_where_one_was_confirmed() {
        let confirmed = drafts([comment("a.rs let x", "rename it")]);
        let twice = drafts([comment("a.rs let x", "rename it"), comment("a.rs let x", "rename it")]);
        assert!(twice.is_new_since(&confirmed), "the same words said again are words that nobody read");
        assert!(!confirmed.is_new_since(&twice), "and one fewer is not");
    }

    #[test]
    fn the_drafts_of_one_kind_are_taken_from_the_rest_and_a_yes_to_them_is_for_them_alone() {
        let call = Draft::new(Kind::Call, HERE, "Codex/61", "fix it");
        let all = drafts([comment("a.rs let x", "rename it"), comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?"), text("/p/notes.md", "hello"), call.clone()]);
        let comments = all.of(Kind::Comment);
        assert_eq!(comments, drafts([comment("a.rs let x", "rename it"), comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?")]), "only the comments, each as many times as it stands");
        assert_eq!(all.of(Kind::Call), drafts([call]), "and only the call");
        assert_eq!(all.of(Kind::Kept), Drafts::default(), "none of a kind that does not stand");
        assert!(!all.of(Kind::Comment).is_new_since(&comments), "the comments stand as they were said yes to, whatever else came since");
        let more = drafts([comment("a.rs let x", "rename it"), comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?"), comment("c.rs fn z", "and this?")]);
        assert!(more.of(Kind::Comment).is_new_since(&comments), "a comment that came after the yes is news to it");
        let written_over = drafts([comment("a.rs let x", "rename it to count"), comment("a.rs let x", "rename it"), comment("b.rs fn y", "why?")]);
        assert!(written_over.of(Kind::Comment).is_new_since(&comments), "and so are words that were written over, at the same count");
    }

    #[test]
    fn with_nothing_confirmed_any_draft_is_news_and_no_draft_is_not() {
        let nothing = Drafts::default();
        assert!(!nothing.is_new_since(&Drafts::default()), "nothing stands and nothing was confirmed");
        for draft in [text("/p/notes.md", ""), comment("a.rs let x", "rename it"), Draft::new(Kind::Call, HERE, "Codex/61", "fix it"), Draft::new(Kind::Kept, HERE, "/61", "run the tests")] {
            assert!(drafts([draft.clone()]).is_new_since(&nothing), "{draft:?} came after a yes that named none");
        }
    }

    #[test]
    fn a_revision_follows_the_words_and_nothing_else() {
        assert_eq!(revision_of("fix the parser"), revision_of("fix the parser"), "the same words are the same revision");
        assert_ne!(revision_of("fix the parser"), revision_of("fix the parser."), "one more mark is another");
        assert_ne!(revision_of("fix the parser"), revision_of("Fix the parser"), "so is a capital");
        assert_ne!(revision_of(""), revision_of(" "), "and a space where nothing was");
        assert_eq!(Draft::new(Kind::Text, HERE, "/a", "words").revision, Draft::new(Kind::Comment, OTHER, "/b", "words").revision, "it is of the words, not of where they are held");
        assert_ne!(Draft::new(Kind::Text, HERE, "/a", "words"), Draft::new(Kind::Comment, HERE, "/a", "words"), "a draft is told by its kind too");
    }
}
