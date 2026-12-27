//! A Thread opened at a message that the one search found by the words said in it (find anything), or at the N-th message of the person that a link names
//! (`cursio://thread?...&message=N`, b3634: `show_message`, the same wait and the same light). The window opens the Thread as it opens
//! any session and tells it what was looked for (`show_hit`); the Thread waits until its messages are all there (the list is not drawn
//! while a session is asked for: `hides_the_list`, and the room shows `Loading`; the rows of a preview are only the last of them, so it
//! waits for the replay to take their place too), finds the message that the search meant, takes the list
//! to it and lights it as the find lights what it is on, and puts the light out after a moment.

use super::*;
use crate::session_index::Words;
use thread_refs::passages::{self, Place};

/// How long the message that was found stays lit. It is a way of saying where it is, and then the list is as the person finds it.
const HOLD: Duration = Duration::from_millis(2_500);

/// What the Thread was asked to show, and what is lit for it.
#[derive(Default)]
pub(super) struct Seek {
    /// The words, and how many of the messages that say them come before the one that was meant (the oldest first): waiting for the Thread
    /// to have all its messages.
    wanted: Option<(Words, usize)>,
    /// How the message that was meant begins and which of the messages that begin so and say the words it is, where the search knows it: what tells a phrase that was said again and again from itself.
    exact: Option<(u64, usize)>,
    /// The person's N-th message (from 1) that a link named, waiting in the same way for the Thread to have all its messages (`show_message`).
    message: Option<usize>,
    decision: Option<crate::workspace::assistant_proposal::Destination>,
    /// How many times a hand had moved the list when that message was asked for: a reader who takes the list in his hand while the Thread is still being read keeps it, and the jump that comes late is let go of (`hit_seek`).
    hand: u32,
    /// The item that is lit, and the first word that was looked for (the part of a long answer that holds it is the part that is lit).
    lit: Option<usize>,
    word: String,
    /// How many of the parts of that answer that say the word come before the one that is meant: a paragraph that was said twice is told apart by it (`show_passage`).
    nth: usize,
    /// The wait that puts the light out; dropped with the light.
    hold: Option<gpui_kit::Task<()>>,
    /// The passage that the chip of a quote named, by its anchor, and what the quote called the Thread: waiting in the same way for the Thread to have all its messages (`show_passage`).
    passage: Option<(Box<PassageAnchor>, String)>,
}

/// The item that a hit is: the `nth` (from 0, the oldest first) of the messages of the person and of the agent that say all the words. A
/// Thread that has fewer of them than the index counted (a message that was told in two) gives the last, and one that has none gives none.
pub(super) fn item_of_hit(items: &[Item], words: &Words, nth: usize) -> Option<usize> {
    let mut said = items.iter().enumerate().filter_map(|(ix, item)| match item {
        Item::User { text, queued: false, .. } | Item::Said(text) if words.say(text) => Some(ix),
        _ => None,
    });
    let first = said.next()?;
    if nth == 0 {
        return Some(first);
    }
    let mut last = first;
    for (seen, ix) in said.enumerate() {
        last = ix;
        if seen + 1 == nth {
            break;
        }
    }
    Some(last)
}

/// The item that a hit is, told apart by how its message begins (`anchor_of`, the first words of it) and by which of the messages that begin so and say the words it is (`occurrence`, from 0, the oldest
/// first): a phrase that was said again and again is the one that was found, and not the one that the count of the messages that say the words happens to point at. A Thread that has no message that begins
/// so (the Thread draws what it was told in another way) is asked by the count (`item_of_hit`).
pub(super) fn item_of_exact_hit(items: &[Item], words: &Words, nth: usize, exact: Option<(u64, usize)>) -> Option<usize> {
    if let Some((anchor, occurrence)) = exact {
        let mut same = items.iter().enumerate().filter_map(|(ix, item)| match item {
            Item::User { text, queued: false, .. } | Item::Said(text) if words.say(text) && crate::session_index::anchor_of(text) == anchor => Some(ix),
            _ => None,
        });
        if let Some(ix) = same.nth(occurrence) {
            return Some(ix);
        }
    }
    item_of_hit(items, words, nth)
}

/// The first words of a paragraph as the Thread draws them, for the part of a long answer that holds a passage to be told by: the first line without the marks of Markdown that begin it
/// or stand in it, and its first six words.
fn lead_words(paragraph: &str) -> String {
    let line = paragraph.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    let line = line.trim_start_matches(|mark: char| matches!(mark, '#' | '>' | '-' | '*' | '+' | ' ') || mark.is_ascii_digit() || mark == '.');
    let plain: String = line.chars().filter(|mark| !matches!(mark, '*' | '_' | '`' | '~')).collect();
    plain.split_whitespace().take(6).collect::<Vec<_>>().join(" ")
}

/// The item that the person's `number`-th message is (from 1, the oldest first), as the keys that walk between the messages count them (`PromptIndex`). None where the Thread has fewer: a link to
/// a message that is not there leaves the Thread where it is, and does not take the person to another.
pub(super) fn item_of_message(prompts: &prompt_index::PromptIndex, number: usize) -> Option<usize> {
    prompts.all().get(number.checked_sub(1)?).map(|prompt| prompt.item)
}

impl ChatView {
    /// Shows the message that the one search meant, as soon as the Thread has its messages (at once when it has them).
    pub(crate) fn show_hit(&mut self, words: Words, nth: usize, cx: &mut Context<Self>) {
        self.show_exact_hit_of(words, nth, None, cx);
    }

    /// `show_hit` for a message that the search can tell from the others that say the same words: it begins as `anchor` says and is the `occurrence`-th (from 0) of those that begin so and say them.
    pub(crate) fn show_exact_hit(&mut self, words: Words, nth: usize, anchor: u64, occurrence: usize, cx: &mut Context<Self>) {
        self.show_exact_hit_of(words, nth, Some((anchor, occurrence)), cx);
    }

    fn show_exact_hit_of(&mut self, words: Words, nth: usize, exact: Option<(u64, usize)>, cx: &mut Context<Self>) {
        self.seek.word = words.list().first().map(|word| word.to_string()).unwrap_or_default();
        self.seek.nth = 0;
        self.seek.decision = None;
        self.seek.wanted = Some((words, nth));
        self.seek.exact = exact;
        self.seek.message = None;
        self.seek.lit = None;
        self.seek.hold = None;
        self.hit_seek(cx);
    }

    /// Shows the person's `number`-th message (from 1) that a link named, as soon as the Thread has its messages (at once when it has them): the list goes to it and it is lit, as a hit is.
    pub(crate) fn show_message(&mut self, number: usize, cx: &mut Context<Self>) {
        self.seek.word.clear();
        self.seek.nth = 0;
        self.seek.wanted = None;
        self.seek.decision = None;
        self.seek.message = Some(number);
        self.seek.hand = self.list.read(cx).hand().0;
        self.seek.lit = None;
        self.seek.hold = None;
        self.hit_seek(cx);
    }

    /// `show_message` for a link that was pressed in the Thread that is read: where the list stands is kept for Back (`remember_place`), once, when the list is taken to the message or may yet be (a Thread that still
    /// has its messages to come). A message that is not there moves nothing, and leaves Back to the window's own. A reader who is up in the rows of a preview is not promised a place: the whole Thread
    /// that comes in their stead numbers its items otherwise, so the item that stood at the top would be another one (a reader at the end is put there again whatever comes).
    pub(crate) fn show_message_keeping_place(&mut self, number: usize, cx: &mut Context<Self>) {
        let previewing = self.terminal.read(cx).chat().is_none_or(|log| log.previewing());
        let goes = self.states.read(cx).hides_the_list(cx) || previewing || item_of_message(&self.prompts(cx), number).is_some();
        if goes && !(previewing && self.list.read(cx).is_scrolled_up()) {
            self.remember_place(None, cx);
        }
        self.show_message(number, cx);
    }

    /// Shows the passage that the chip of a quote named, as soon as the Thread has its messages (at once when it has them): the list goes to it and it is lit, as a hit is. Where the passage is
    /// not in the Thread (it was said there once and is not now, or what stood before it was changed), nothing is shown in its place and a note in the Thread says so.
    pub(crate) fn show_passage(&mut self, anchor: Box<PassageAnchor>, name: String, cx: &mut Context<Self>) {
        self.seek.word.clear();
        self.seek.nth = 0;
        self.seek.wanted = None;
        self.seek.message = None;
        self.seek.decision = None;
        self.seek.passage = Some((anchor, name));
        self.seek.lit = None;
        self.seek.hold = None;
        self.hit_seek(cx);
    }

    pub(crate) fn show_decision(&mut self, target: crate::workspace::assistant_proposal::Destination, cx: &mut Context<Self>) {
        self.seek = Seek {
            decision: Some(target),
            hand: self.list.read(cx).hand().0,
            ..Seek::default()
        };
        self.hit_seek(cx);
    }

    /// What the Thread does for a hit that it waits to show: nothing while the session is asked for or could not be had, and when its
    /// messages are there the list goes to the message and the message is lit.
    pub(super) fn hit_seek(&mut self, cx: &mut Context<Self>) {
        if (self.seek.wanted.is_none() && self.seek.message.is_none() && self.seek.passage.is_none() && self.seek.decision.is_none()) || self.states.read(cx).hides_the_list(cx) {
            return;
        }
        // The rows of a preview (`ChatLog::preview`) are the last of the conversation, not all of it, and the count of the messages that come
        // before the one meant is of the whole: the Thread waits for the replay to take their place, as it waits for the card of the load to go.
        if self.terminal.read(cx).chat().is_some_and(|log| log.previewing()) {
            return;
        }
        // A reader who took the list in his hand while the jump of a link waited keeps it: what he reads is where he put it, and the message is not taken from him by the replay that came late.
        if self.seek.message.is_some() && self.list.read(cx).hand().0 != self.seek.hand {
            self.seek.message = None;
        }
        let ix = if let Some(target) = self.seek.decision.take() {
            if self.list.read(cx).hand().0 != self.seek.hand {
                return;
            }
            let Some(log) = self.terminal.read(cx).chat() else {
                self.seek.decision = Some(target);
                return;
            };
            let Some(item) = target.item(log) else {
                self.terminal.update(cx, |terminal, cx| terminal.note(&tr!("The original reply is unavailable. Reopen Decisions and try again."), cx));
                return;
            };
            Some(item)
        } else if let Some((anchor, name)) = self.seek.passage.take() {
            let Some(log) = self.terminal.read(cx).chat() else {
                self.seek.passage = Some((anchor, name));
                return;
            };
            match passages::place_in(&log.items, &anchor) {
                Place::At { item, part, .. } => {
                    // An answer that is cut into rows is shown at the row that holds the first words of the passage: the one that says them for the n-th time where
                    // the paragraphs before it begin with the same words, so that the second of two paragraphs that are the same is not shown as the first.
                    let (word, nth) = match log.items.get(item) {
                        Some(Item::Said(text)) => {
                            let paragraphs = passages::paragraphs(text);
                            let word = paragraphs.get(part).map(|words| lead_words(words)).unwrap_or_default();
                            let before = &paragraphs[..part.min(paragraphs.len())];
                            let nth = if word.is_empty() { 0 } else { before.iter().filter(|earlier| lead_words(earlier) == word).count() };
                            (word, nth)
                        }
                        _ => (String::new(), 0),
                    };
                    self.seek.word = word;
                    self.seek.nth = nth;
                    Some(item)
                }
                gone => {
                    // A passage that was cited in this very Thread has no other Thread's name to say (`view_cite`).
                    let said = match (gone, name.is_empty()) {
                        (Place::Moved, true) => tr!("The cited passage is not where it was in this Thread, so nothing was shown in its place").to_string(),
                        (_, true) => tr!("The cited passage is not in this Thread any more, so nothing was shown in its place").to_string(),
                        (Place::Moved, false) => tr_f!("The passage quoted from {name} is not where it was in this Thread, so nothing was shown in its place", name = name),
                        (_, false) => tr_f!("The passage quoted from {name} is not in this Thread any more, so nothing was shown in its place", name = name),
                    };
                    self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
                    return;
                }
            }
        } else if let Some((words, nth)) = self.seek.wanted.take() {
            let exact = self.seek.exact.take();
            let Some(log) = self.terminal.read(cx).chat() else { return };
            item_of_exact_hit(&log.items, &words, nth, exact)
        } else {
            self.seek.message.take().and_then(|number| item_of_message(&self.prompts(cx), number))
        };
        let Some(ix) = ix else { return };
        self.seek.lit = Some(ix);
        self.reveal(ix, cx);
        // An answer that is cut into rows is shown at the row that holds the word, and not at the top of a long answer.
        let part = self.terminal.read(cx).chat().and_then(|log| match log.items.get(ix) {
            Some(Item::Said(text)) => ensure_split_said(&self.said_blocks, ix, text).map(|cached| nth_matching_part(&cached.blocks, &self.seek.word, self.seek.nth)),
            _ => None,
        });
        if let (Some(row), Some(part)) = (self.list_row_of(ix), part.filter(|part| *part > 0)) {
            self.list.update(cx, |list, cx| list.scroll_to_item(row + part, cx));
        }
        // The list stands with the message at its top edge; the frame that draws the message takes it down a third of the way
        // (`view_find::found_up`), where it is looked at at ease. A Thread that is too short to have anything above it is not moved.
        self.spans.borrow_mut().aim_at(ix);
        self.hit_hold(cx);
        cx.notify();
    }

    /// The light is put out after `HOLD` (it does not fade, so a person who asked for less motion has it go out too). A scripted run keeps
    /// it until another hit, so that a picture of it never depends on the time that a script took.
    fn hit_hold(&mut self, cx: &mut Context<Self>) {
        self.seek.hold = None;
        if std::env::var_os("CURSIO_SCRIPT").is_some() {
            return;
        }
        self.seek.hold = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            this.update(cx, |this, cx| {
                this.seek.lit = None;
                this.seek.hold = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// How the row of an item stands to the message that a search of words took the Thread to: it is lit as the match of the find is.
    pub(super) fn hit_light(&self, ix: usize) -> Option<find::Hit> {
        (self.seek.lit == Some(ix)).then_some(find::Hit::Current)
    }

    /// The word that the part of a long answer is chosen by, for the light of a hit (see `first_matching_part`).
    pub(super) fn hit_word(&self) -> &str {
        &self.seek.word
    }

    /// How many of the parts that say that word come before the one that is meant (`Seek::nth`).
    pub(super) fn hit_nth(&self) -> usize {
        self.seek.nth
    }

    /// The item that is lit as the place that a search, a link or a quote took the Thread to: what the tests of the window that holds the Thread ask of it.
    #[cfg(test)]
    pub(crate) fn lit_item(&self) -> Option<usize> {
        self.seek.lit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: false, files: Vec::new() }
    }

    fn words(query: &str) -> Words {
        Words::parse(query).unwrap()
    }

    #[test]
    fn the_message_that_a_link_names_is_the_nth_of_the_person_from_one_and_none_where_there_are_fewer() {
        let items = vec![user("first"), Item::Said("an answer".to_string()), user("second"), Item::Thought("a thought".to_string()), user("third")];
        let index = prompt_index::PromptIndex::made_of(&items, &[0, 2, 4], |_| None);
        assert_eq!(item_of_message(&index, 1), Some(0));
        assert_eq!(item_of_message(&index, 2), Some(2), "the answer between them is no message of the person");
        assert_eq!(item_of_message(&index, 3), Some(4));
        assert_eq!(item_of_message(&index, 4), None, "a Thread with fewer is left where it is");
        assert_eq!(item_of_message(&index, 0), None, "the first message is the number one");
    }

    #[test]
    fn the_message_that_a_hit_is_is_the_nth_that_says_all_the_words() {
        let items = vec![
            user("start with the lockfile"),
            Item::Said("the lockfile is old and the cache too".to_string()),
            Item::Thought("the lockfile cache".to_string()),
            Item::Said("nothing here".to_string()),
            user("the cache and the lockfile again"),
            Item::Said("lockfile cache done".to_string()),
        ];
        let both = words("lockfile cache");
        // The thought is not a message; the first that says both is the second item.
        assert_eq!(item_of_hit(&items, &both, 0), Some(1));
        assert_eq!(item_of_hit(&items, &both, 1), Some(4));
        assert_eq!(item_of_hit(&items, &both, 2), Some(5));
        // A Thread that has fewer than were counted gives the last one that it has.
        assert_eq!(item_of_hit(&items, &both, 9), Some(5));
        assert_eq!(item_of_hit(&items, &words("lockfile"), 0), Some(0));
        assert_eq!(item_of_hit(&items, &words("zebrafish"), 0), None);
        assert_eq!(item_of_hit(&[], &both, 0), None);
    }

    #[test]
    fn a_message_that_waits_in_the_queue_is_not_a_message_that_was_said() {
        let items = vec![Item::User { text: "the lockfile".to_string(), queued: true, files: Vec::new() }, Item::Said("the lockfile".to_string())];
        assert_eq!(item_of_hit(&items, &words("lockfile"), 0), Some(1));
    }

    #[test]
    fn the_words_are_found_as_the_index_finds_them_by_their_beginnings_and_without_accents() {
        let items = vec![Item::Said("Der Caf\u{e9} cachet is cached".to_string())];
        assert_eq!(item_of_hit(&items, &words("cach"), 0), Some(0));
        assert_eq!(item_of_hit(&items, &words("cafe"), 0), Some(0));
        assert_eq!(item_of_hit(&items, &words("CACHET"), 0), Some(0));
    }

    #[test]
    fn a_phrase_that_was_said_again_and_again_is_the_one_that_the_search_found_and_not_the_one_that_the_count_points_at() {
        let items = vec![
            user("continue the cache work"),
            Item::Said("which part?".to_string()),
            user("continue the cache work"),
            Item::Said("the cache work, then".to_string()),
            user("Continue the cache work"),
        ];
        let both = words("continue cache");
        let anchor = crate::session_index::anchor_of("continue the cache work");
        // The three begin alike: each is told by how many that begin so came before it.
        for (occurrence, item) in [0, 2, 4].into_iter().enumerate() {
            assert_eq!(item_of_exact_hit(&items, &both, 9, Some((anchor, occurrence))), Some(item), "the {occurrence}th that begins so");
        }
        // A message that says the words came before them in the Thread and that the count did not have: the count would point at the wrong one, and how it begins does not.
        let more = [vec![Item::Said("an old note: continue cache".to_string())], items.clone()].concat();
        assert_eq!(item_of_hit(&more, &both, 1), Some(1));
        assert_eq!(item_of_exact_hit(&more, &both, 1, Some((anchor, 1))), Some(3));
        // A Thread that has no message that begins so, or fewer of them than were counted, or a hit that was not told apart: the count decides, as it did.
        assert_eq!(item_of_exact_hit(&items, &both, 1, Some((anchor.wrapping_add(1), 0))), item_of_hit(&items, &both, 1));
        assert_eq!(item_of_exact_hit(&items, &both, 2, Some((anchor, 7))), item_of_hit(&items, &both, 2));
        assert_eq!(item_of_exact_hit(&items, &both, 2, None), item_of_hit(&items, &both, 2));
        assert_eq!(item_of_exact_hit(&[], &both, 0, Some((anchor, 0))), None);
    }
}
