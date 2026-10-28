//! A Thread opened at a message that the one search found by the words said in it (find anything). The window opens the Thread as it opens
//! any session and tells it what was looked for (`show_hit`); the Thread waits until its messages are all there (the list is not drawn
//! while a session is asked for: `hides_the_list`, and the room shows `Loading`; the rows of a preview are only the last of them, so it
//! waits for the replay to take their place too), finds the message that the search meant, takes the list
//! to it and lights it as the find lights what it is on, and puts the light out after a moment.

use super::*;
use crate::session_index::Words;

/// How long the message that was found stays lit. It is a way of saying where it is, and then the list is as the person finds it.
const HOLD: Duration = Duration::from_millis(2_500);

/// What the Thread was asked to show, and what is lit for it.
#[derive(Default)]
pub(super) struct Seek {
    /// The words, and how many of the messages that say them come before the one that was meant (the oldest first): waiting for the Thread
    /// to have all its messages.
    wanted: Option<(Words, usize)>,
    /// The item that is lit, and the first word that was looked for (the part of a long answer that holds it is the part that is lit).
    lit: Option<usize>,
    word: String,
    /// The wait that puts the light out; dropped with the light.
    hold: Option<gpui_kit::Task<()>>,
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

impl ChatView {
    /// Shows the message that the one search meant, as soon as the Thread has its messages (at once when it has them).
    pub(crate) fn show_hit(&mut self, words: Words, nth: usize, cx: &mut Context<Self>) {
        self.seek.word = words.list().first().map(|word| word.to_string()).unwrap_or_default();
        self.seek.wanted = Some((words, nth));
        self.seek.lit = None;
        self.seek.hold = None;
        self.hit_seek(cx);
    }

    /// What the Thread does for a hit that it waits to show: nothing while the session is asked for or could not be had, and when its
    /// messages are there the list goes to the message and the message is lit.
    pub(super) fn hit_seek(&mut self, cx: &mut Context<Self>) {
        if self.seek.wanted.is_none() || self.states.read(cx).hides_the_list(cx) {
            return;
        }
        // The rows of a preview (`ChatLog::preview`) are the last of the conversation, not all of it, and the count of the messages that come
        // before the one meant is of the whole: the Thread waits for the replay to take their place, as it waits for the card of the load to go.
        if self.terminal.read(cx).chat().is_some_and(|log| log.previewing()) {
            return;
        }
        let Some((words, nth)) = self.seek.wanted.take() else { return };
        let Some(log) = self.terminal.read(cx).chat() else { return };
        let Some(ix) = item_of_hit(&log.items, &words, nth) else { return };
        self.seek.lit = Some(ix);
        self.reveal(ix, cx);
        // An answer that is cut into rows is shown at the row that holds the word, and not at the top of a long answer.
        let part = self.terminal.read(cx).chat().and_then(|log| match log.items.get(ix) {
            Some(Item::Said(text)) => ensure_split_said(&self.said_blocks, ix, text).map(|cached| first_matching_part(&cached.blocks, &self.seek.word)),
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
}
