//! Finding words in the conversation (Command-F in a chat): what an item says that a person can look for, which items say the words that
//! were asked for, and which of them is the one that is looked at as the arrow keys go through them. There is no window here: the chat
//! holds a `Find`, asks it, and shows what it says, so that all of it is tested by calling it.

use crate::acp::Detail;
use crate::chat::{Item, Rows, RowsMark};
use crate::chat_msgs;
use crate::find_kit::{Matcher, Options, Switch};
use super::code_blocks::{Site, answer_sites};
use super::hidden_calls::{HideCalls, hides_call, hides_thoughts};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How the row of an item stands to the find: it is the match that is looked at, or one of the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Current,
    Other,
}

#[derive(Clone, Debug)]
struct CachedSaidPlain {
    len: usize,
    hash: u64,
    plain: Arc<str>,
}

/// What an item said of the words at the last pass over the conversation, and the signature (`item_sig`) that it had then: an item that has the same signature now says the same, and is not read again
/// when the conversation grows under an open bar (`Find::refresh`).
#[derive(Clone, Copy, Debug)]
struct Verdict {
    sig: u64,
    says: bool,
    /// How many places it says the words in, when it says them.
    places: Places,
}

/// How many places an item says the words in, as the window lights them: an answer is lit word by word, so each of its places counts (`n`). Every other row, and an answer whose words cannot be told
/// apart one by one (it is very long, or the words are only where the window draws no words, such as the address of a link), is lit as a whole row and is one place (`by_row`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Places {
    n: usize,
    by_row: bool,
}

impl Places {
    const ROW: Places = Places { n: 1, by_row: true };
    const NONE: Places = Places { n: 0, by_row: true };
}

/// How the words of an answer are lit while it is among the rows that say them: place by place. `strong` is the place that is looked at, counted from the first place of the answer, when the
/// answer is the item that is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    pub strong: Option<usize>,
}

/// The longest answer, in bytes, whose places are counted one by one: a longer one is lit as a row, so that the reading of it stays as cheap as the reading of its words.
const MOST_COUNTED: usize = 256 * 1024;

/// How many bytes of the words of answers are kept for counting while the bar is open (`Find::said_sites`): past it the ones kept are let go and made again where they are asked for.
const MOST_SITE_BYTES: usize = 24 * 1024 * 1024;

/// How many bytes of texts made small are kept while the bar is open (`Find::folded`): past it the ones kept are let go and made again where they are asked for.
const MOST_FOLDED_BYTES: usize = 32 * 1024 * 1024;

/// The signature of an item that the pass left out (`Find::leaves_out`): no real signature is this one.
const LEFT_OUT: u64 = 0;

/// The find of a chat: whether its bar is open, what is looked for, the items that say it and the one that is looked at.
#[derive(Debug, Default)]
pub struct Find {
    open: bool,
    /// What is looked for, as it was typed. It stays when the bar is shut, for the next time the bar opens.
    query: String,
    /// How the words are read: the three switches of the bar, which are the Terminal's too (`find_kit`). They stay as the words stay.
    options: Options,
    /// The words made ready for the texts that are asked (it is made again when the words or the switches are another).
    matcher: Matcher,
    /// The items that say it, by their place among the items, oldest first. None while the bar is shut or nothing is asked.
    matches: Vec<usize>,
    /// How many places each of `matches` says the words in (`Places`), by the same index.
    counts: Vec<Places>,
    /// Where the places of each of `matches` begin among the places of all of them: the sum of the counts before it.
    before: Vec<usize>,
    /// How many places the rows say the words in, all together.
    total: usize,
    /// The match that is looked at: its place in `matches` (0 while there are none).
    current: usize,
    /// Which of the places of that match is looked at (0 for a row that is lit as a whole).
    inner: usize,
    /// The steps of the plan's card over the field that say the words, by their place among the steps, as the card was drawn (`plan_lights`): the walk goes on to them after the last row. None while
    /// the bar is shut, asks nothing, or the card is not drawn.
    plan: Vec<usize>,
    /// The step of that card that the walk is on (one of `plan`), when it is on one: no row is the one that is looked at then.
    on_plan: Option<usize>,
    /// Cached plain words of `Item::Said` items by index while the bar is open, so keystrokes do not re-parse Markdown.
    said_plain: Vec<Option<CachedSaidPlain>>,
    /// Deduplicated `plain_of` results by `(len, hash)` while the bar is open.
    said_by_hash: HashMap<(usize, u64), Arc<str>>,
    /// The texts of an answer in which the window lights the words one by one (`Site`), by the answer's length and hash, while the bar is open: typing on counts the places again without reading the
    /// answer's Markdown again. `said_site_bytes` is how much they hold.
    said_sites: HashMap<(usize, u64), Arc<[Site]>>,
    said_site_bytes: usize,
    /// The words of items that are not plain ASCII, made small and in the one form (`fold::lower`), by the length and hash of the words as they are, while the bar is open: each letter that is typed
    /// looks in them again, and making them costs more than looking. `folded_bytes` is how much they hold.
    folded: HashMap<(usize, u64), Arc<str>>,
    folded_bytes: usize,
    /// Lowercased needle (the words as typed where capitals count) and item bounds of the last search pass, used to narrow from `matches` when a
    /// new query extends the previous one, read the same way (`last_options`).
    last_needle: String,
    last_options: Options,
    last_items_len: usize,
    last_first_sig: Option<u64>,
    last_tail_sig: Option<u64>,
    /// Whether what the agent thought is left out of what is looked for: a Thread that does not show its thoughts has no row to light.
    skip_thoughts: bool,
    /// Which calls the Thread leaves out of its rows (`Hide calls`): a call without a row cannot be lit, so it is not looked in, and `answers` leaves the thoughts out too.
    skip_calls: HideCalls,
    /// How many of the first items were told again from a session (`ChatLog::history`): the turns that the permissions are paired in are cut by it as the rows are (`PermissionPairs::of_told`).
    history: usize,
    /// What each item said at the last pass that read them all, by their place among the items: for the words, the switches and the other facts that pass was made under, and for no others (they are let go of
    /// where those change). Empty after a pass that narrowed from the matches of shorter words, which did not read them all.
    verdicts: Vec<Verdict>,
    /// The rows that `verdicts` were made of, when a pass over the rows of a Thread made them (`refresh_rows`): the verdicts of the rows before the first one that was changed since are the ones
    /// that those rows would say now, and are not asked for again by reading the row. None where the pass did not say which rows it was made of.
    verdicts_of: Option<RowsMark>,
    /// What the pass that goes on knows of its rows: the rows that it is made over and how many of the first ones are as the verdicts saw them (`refresh_rows`). Both are only for the length of that pass.
    pass_rows: Option<RowsMark>,
    pass_held: usize,
    /// How much of the items one turn of a pass reads before it leaves the rest for the next (`Budget`).
    budget: Budget,
    /// The pass that was left for the next turn: it holds what it has read of the items and where it stopped, and while it is there the bar knows of no match (`is_pending`).
    pass: Option<Pass>,
    /// The rows as the window last saw them, for a pass that is left to find out later which of them were changed in between (`see_rows`).
    seen: Option<RowsMark>,
    /// How long the last pass took, from the words that were asked to the last row that was read (`took`): none while a pass is on.
    took: Option<Duration>,
    /// The steps of the walk that were asked for while the words were still being read (Enter, the arrows, Command-G): one forward counts one, one back counts minus one. They are taken when the
    /// matches are known, from the place that the walk stands on then, so that a press that came a moment too soon is not lost (`step`).
    owed: i32,
}

/// How much of the items one turn of a pass reads. A pass over a Thread of a hundred thousand rows reads them all in the time of many frames, and the window is not to be held up that long by one letter that
/// is typed: it reads for as long as a frame can spare, and the rest is read in the turns that follow, between the frames and the keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Budget {
    /// The pass is made whole, in one go.
    #[default]
    Whole,
    /// A turn reads items for as long as this.
    Time(Duration),
    /// A turn reads this many items: what a test uses, which counts and never times.
    #[cfg(test)]
    Items(usize),
}

impl Budget {
    /// What the window gives a turn: ten milliseconds, which is more than half of a frame and leaves the other half for the frame. The tests of the window have the whole pass in one go, as it always was: a
    /// debug build reads a long Thread slower than the time, and what a test says would stand on how fast the machine is.
    pub fn in_a_frame() -> Budget {
        if cfg!(test) { Budget::Whole } else { Budget::Time(Duration::from_millis(10)) }
    }
}

/// What one turn of a pass has read, and what it may.
struct Slice {
    budget: Budget,
    begun: Instant,
    read: usize,
}

impl Slice {
    fn of(budget: Budget) -> Slice {
        Slice { budget, begun: Instant::now(), read: 0 }
    }

    /// Whether the turn has read what it was given, asked before each item: a turn reads one at least, so that a pass always goes on, and the clock is looked at once in four items.
    fn used_up(&self) -> bool {
        match self.budget {
            Budget::Whole => false,
            #[cfg(test)]
            Budget::Items(most) => self.read >= most.max(1),
            Budget::Time(span) => self.read > 0 && self.read % 4 == 0 && self.begun.elapsed() >= span,
        }
    }
}

/// A pass over the items that was left for the next turn: the words it looks for, what it has read so far, and what stood before it, which stands again where the pass is let go of (`Find::look`).
#[derive(Debug)]
struct Pass {
    needle: String,
    matcher: Matcher,
    pairs: super::govern::PermissionPairs,
    /// The item that was looked at when the pass began: it stays the one while it still says the words.
    was: Option<usize>,
    /// The rows that the verdicts are of, once the pass is over (`Find::verdicts_of`), and the rows as they were when the pass last looked at them: which of the rows that it has read were changed since.
    mark: Option<RowsMark>,
    seen: Option<RowsMark>,
    /// The matches and their places as they were found before the pass: it is what longer words narrow from, and it is shown again if the pass is let go of.
    prior_matches: Vec<usize>,
    prior_counts: Vec<Places>,
    /// When the words were asked (`Find::took`).
    began: Instant,
    kind: Reading,
}

/// How a pass reads the items.
#[derive(Debug)]
enum Reading {
    /// Every item, in order: the one at `at` is next. `before` is what the pass before it said of them, which is taken where `held` of the first rows are as they were then.
    All { before: Vec<Verdict>, verdicts: Vec<Verdict>, next: Vec<usize>, counts: Vec<Places>, at: usize, held: usize },
    /// The items that said the shorter words, from the one at `from` of them on, as far as `unchanged_end`, and then the items from `tail` on, which came after the pass before it.
    Narrowed { from: usize, unchanged_end: usize, next: Vec<usize>, counts: Vec<Places>, tail: usize },
}

impl Find {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// How the words are read now (the bar shows the switches lit by it, and keeps them for the next time it opens).
    pub fn options(&self) -> Options {
        self.options
    }

    /// The words made ready: the text of a part of an answer or a line of a card is asked whether it says them.
    pub fn matcher(&self) -> &Matcher {
        &self.matcher
    }

    /// Whether the words of a line that is no item of the conversation (a step of the plan in the card over the field) say what the bar looks for: never while the bar is shut or asks nothing.
    pub fn lights(&self, text: &str) -> bool {
        self.open && !blank(&self.query) && self.matcher.says(text)
    }

    /// The steps of the plan's card over the field that say the words, by their place among the steps, as the card is drawn (it is drawn while the agent works and the plan's own row is out of
    /// sight, and an open card stays while the bar lights its steps, `ChatView::plan_strip`): the walk of the bar goes on to them after the last row, and the count counts them. A bar that is shut,
    /// or asks nothing, has no stop. A step that was the one looked at and is not lit
    /// now (other words, the card gone) lets the walk go back to its row. Where no row says the words the first step that does is the one that is looked at, as the first row is where there are rows.
    pub fn plan_lights(&mut self, lit: Vec<usize>) {
        let lit = if self.open && !blank(&self.query) { lit } else { Vec::new() };
        if self.on_plan.is_some_and(|step| !lit.contains(&step)) {
            self.on_plan = None;
        }
        // While the rows are still being read no row is known to say the words, so no step is the first place either.
        if self.on_plan.is_none() && self.matches.is_empty() && self.pass.is_none() {
            self.on_plan = lit.first().copied();
        }
        self.plan = lit;
    }

    /// The step of the plan's card that the walk is on, by its place among the steps: the card rings it, and no row is the one that is looked at.
    pub fn on_plan(&self) -> Option<usize> {
        self.on_plan
    }

    /// Something is asked and it is a pattern that does not parse: nothing is looked for, and the bar says so.
    pub fn pattern_is_invalid(&self) -> bool {
        !blank(&self.query) && self.matcher.is_invalid()
    }

    /// A switch is turned the other way, and the matches are looked for again from the first item, for what was narrowed from the last pass was
    /// looked for the other way. The match that was looked at stays the one that is looked at while it still says the words.
    pub fn turn(&mut self, switch: Switch, items: &[Item]) {
        self.options = switch.flipped(self.options);
        self.matcher = Matcher::new(&self.query, self.options);
        self.forget_passes();
        if self.open {
            self.look(items);
        }
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.matches.len()
    }

    /// How many places the rows say the words in, all together: what the count says before the steps of the plan's card.
    #[cfg(test)]
    pub fn places(&self) -> usize {
        self.total
    }

    /// Which of the places of the match that is looked at is the one that the walk is on.
    #[cfg(test)]
    pub fn inner_place(&self) -> usize {
        self.inner
    }

    /// The bar opens: what was asked last is looked for again, as the conversation is now.
    pub fn open(&mut self, items: &[Item]) {
        self.open = true;
        self.look(items);
    }

    /// Whether the thoughts of the agent are looked in (they are, unless the Thread does not show them). Said otherwise than it was, the
    /// matches are looked for again from the first item: what was narrowed from the last pass would keep or lack the thoughts.
    pub fn leave_out_thoughts(&mut self, left_out: bool, items: &[Item]) {
        if self.skip_thoughts == left_out {
            return;
        }
        self.skip_thoughts = left_out;
        self.forget_passes();
        if self.open {
            self.look(items);
        }
    }

    /// Which calls are looked in (all of them, unless the Thread leaves some out of its rows). Said otherwise than it was, the matches are looked for again from the first
    /// item, as `leave_out_thoughts` does.
    pub fn leave_out_calls(&mut self, hide: HideCalls, items: &[Item]) {
        if self.skip_calls == hide {
            return;
        }
        self.skip_calls = hide;
        self.forget_passes();
        if self.open {
            self.look(items);
        }
    }

    /// How many of the first items were told again from a session. The permissions that the rows hide are the ones that the rows pair with their calls, and the rows pair them by turns, which
    /// that number cuts (`PermissionPairs::of_told`): said otherwise than it was, the matches are looked for again from the first item, as `leave_out_thoughts` does.
    pub fn told_again(&mut self, history: usize, items: &[Item]) {
        if self.history == history {
            return;
        }
        self.history = history;
        self.forget_passes();
        if self.open {
            self.look(items);
        }
    }

    /// The bar shuts: nothing is lit any more, and the words stay for the next time.
    pub fn close(&mut self) {
        self.open = false;
        self.matches.clear();
        self.matches.shrink_to_fit();
        self.counts = Vec::new();
        self.before = Vec::new();
        self.total = 0;
        self.current = 0;
        self.inner = 0;
        self.plan.clear();
        self.on_plan = None;
        self.said_plain.clear();
        self.said_plain.shrink_to_fit();
        self.said_by_hash.clear();
        self.said_by_hash.shrink_to_fit();
        self.said_sites = HashMap::new();
        self.said_site_bytes = 0;
        self.folded = HashMap::new();
        self.folded_bytes = 0;
        self.pass = None;
        self.owed = 0;
        self.seen = None;
        self.last_needle.clear();
        self.verdicts = Vec::new();
        self.verdicts_of = None;
        self.last_items_len = 0;
        self.last_first_sig = None;
        self.last_tail_sig = None;
    }

    /// What the last pass read is no ground for the next: the words, the switches or what is left out are not what they were.
    fn forget_passes(&mut self) {
        self.last_needle.clear();
        self.verdicts.clear();
        self.verdicts_of = None;
    }

    /// What is looked for is another. The match that was looked at stays the one that is looked at while it still says the words, so that
    /// the row does not jump away as the words are typed on; when it does not, it is the next one after it.
    pub fn ask(&mut self, items: &[Item], query: &str) {
        self.query = query.to_string();
        self.matcher = Matcher::new(&self.query, self.options);
        self.verdicts.clear();
        self.verdicts_of = None;
        self.look(items);
    }

    /// The conversation grew or changed under the bar: the matches are looked for again, and the one that is looked at stays on its item. Nothing is narrowed from the last pass: a call that ends
    /// after a later one has begun, a question that is answered, or a call that a later one pairs with changes an item in the middle of the list while the first and the last are as they were,
    /// and a pass that trusted its matches would keep the old verdict of that item (a word in the output that came late was never found). Each item is looked at again, and read again where it is
    /// not what it was: its signature is another (`item_sig`), or it is one whose verdict stands on the items round it (a question, `Verdict`). So a chunk of an answer that is being said costs the
    /// reading of that answer and a look at the others, and not the reading of a conversation of twenty thousand rows (b6031: a hundred milliseconds for each chunk).
    #[cfg(test)]
    pub fn refresh(&mut self, items: &[Item]) {
        if self.open {
            self.last_needle.clear();
            self.look(items);
        }
    }

    /// `refresh` for the rows of a Thread: they say which of them were changed since the last pass over them (`Rows::first_changed_since`), so the ones before the first change are not read again
    /// to see that they are what they were. An answer that is written chunk by chunk in a Thread of a day changes its own row and the rows that come after it, and the find that stays open looks
    /// at those, where it looked at the signature of every row of the Thread for each chunk.
    pub fn refresh_rows(&mut self, rows: &Rows) {
        if !self.open {
            return;
        }
        // A pass that was left for the next turn goes on over the rows as they are, from the first one that was changed since it looked at them: that is what its next turn does (`go_on_rows`), and a
        // turn made here for each chunk of an answer would only be one more between two frames.
        if self.pass.is_some() {
            return;
        }
        self.last_needle.clear();
        self.pass_held = self.verdicts_of.map_or(0, |of| rows.first_changed_since(of));
        self.pass_rows = Some(rows.mark());
        self.look(rows);
        self.pass_rows = None;
        self.pass_held = 0;
    }

    fn look(&mut self, items: &[Item]) {
        // The steps that were asked for while the words were read were for matches that are not found now: the words, the switches or what is left out are another.
        self.owed = 0;
        self.look_again(items);
    }

    /// `look` for the same words over the rows as they are now (`go_on`): the steps that wait for the matches are still wanted.
    fn look_again(&mut self, items: &[Item]) {
        // A pass that was left for later (`Budget`) is for words or rows that are not these: what it read is let go of, and what the pass before it found stands again, for the words that narrow from it.
        // The row that was looked at stays the one while the words are typed on, also when the walk is on a step of the card for the time being, and so does it through the passes that were left.
        let was = match self.pass.take() {
            Some(left) => {
                self.matches = left.prior_matches;
                self.counts = left.prior_counts;
                left.was
            }
            None => self.matches.get(self.current).copied(),
        };
        if items.len() < self.said_plain.len() {
            self.said_plain.truncate(items.len());
        }
        let first_sig = items.first().map(quick_item_sig);
        let tail_sig = items.last().map(quick_item_sig);
        if blank(&self.query) {
            self.took = None;
            self.matches.clear();
            self.counts.clear();
            self.before.clear();
            self.total = 0;
            self.current = 0;
            self.inner = 0;
            self.plan.clear();
            self.on_plan = None;
            self.last_needle.clear();
            self.last_items_len = items.len();
            self.last_first_sig = first_sig;
            self.last_tail_sig = tail_sig;
            return;
        }
        let needle = if self.options.case { self.query.clone() } else { crate::fold::lower(&self.query) };
        let matcher = self.matcher.clone();
        let pairs = super::govern::PermissionPairs::of_told(items, self.history);
        // Longer words narrow the matches of the shorter ones where a text that has the longer has the shorter too: read the same way, and neither
        // as a whole word (`cats` is a whole word where `cat` is not) nor as a pattern.
        let can_narrow = !self.last_needle.is_empty()
            && self.last_options == self.options
            && !self.options.word
            && !self.options.regex
            && needle.contains(&self.last_needle)
            && items.len() >= self.last_items_len
            && first_sig == self.last_first_sig
            && self.last_items_len > 0
            && items.get(self.last_items_len - 1).map(quick_item_sig) == self.last_tail_sig;
        let prior_matches = std::mem::take(&mut self.matches);
        let prior_counts = std::mem::take(&mut self.counts);
        let kind = if can_narrow {
            let unchanged_end = self.last_items_len;
            let mut next = Vec::with_capacity(prior_matches.len());
            let mut counts = Vec::with_capacity(prior_matches.len());
            // With the same words the items that said them stand as they were, up to where the last pass ended; with longer ones each of them is counted again (`read_narrowed`).
            let from = if needle == self.last_needle {
                let kept = prior_matches.iter().take_while(|&&at| at < unchanged_end).count();
                next.extend_from_slice(&prior_matches[..kept]);
                counts.extend_from_slice(&prior_counts[..kept]);
                prior_matches.len()
            } else {
                0
            };
            Reading::Narrowed { from, unchanged_end, next, counts, tail: unchanged_end }
        } else {
            let before = std::mem::take(&mut self.verdicts);
            Reading::All { before, verdicts: Vec::with_capacity(items.len()), next: Vec::new(), counts: Vec::new(), at: 0, held: self.pass_held }
        };
        self.took = None;
        let pass = Pass { needle, matcher, pairs, was, mark: self.pass_rows, seen: self.pass_rows.or(self.seen), prior_matches, prior_counts, began: Instant::now(), kind };
        self.work(items, pass);
    }

    /// A turn of a pass: items are read until the turn has used what it is given (`Budget`), and the pass is over then, or it is left for the next turn (`go_on`).
    fn work(&mut self, items: &[Item], mut pass: Pass) -> bool {
        let mut slice = Slice::of(self.budget);
        let over = match pass.kind {
            Reading::All { .. } => self.read_all(items, &mut pass, &mut slice),
            Reading::Narrowed { .. } => self.read_narrowed(items, &mut pass, &mut slice),
        };
        if over {
            self.finish(items, pass);
        } else {
            // What was found before is not what is found for these words: none of it is shown while the pass is left, and the walk has nowhere to go.
            self.before.clear();
            self.total = 0;
            self.current = 0;
            self.pass = Some(pass);
        }
        over
    }

    /// Every item is read, in order, from where the pass was: what it says of the words, and how many places.
    fn read_all(&mut self, items: &[Item], pass: &mut Pass, slice: &mut Slice) -> bool {
        let Pass { kind: Reading::All { before, verdicts, next, counts, at, held }, pairs, matcher, .. } = pass else { return true };
        if *at > items.len() {
            *at = items.len();
            verdicts.truncate(*at);
            let kept = next.partition_point(|&place| place < *at);
            next.truncate(kept);
            counts.truncate(kept);
        }
        self.pass_held = *held;
        let over = loop {
            if *at >= items.len() {
                break true;
            }
            if slice.used_up() {
                break false;
            }
            let verdict = self.read(*at, &items[*at], items, pairs, matcher, before.get(*at));
            if verdict.says {
                next.push(*at);
                counts.push(verdict.places);
            }
            verdicts.push(verdict);
            *at += 1;
            slice.read += 1;
        };
        self.pass_held = 0;
        over
    }

    /// The items that said the shorter words are read again, each of them counted for the longer ones, and then the items that came after the last pass.
    fn read_narrowed(&mut self, items: &[Item], pass: &mut Pass, slice: &mut Slice) -> bool {
        let Pass { kind: Reading::Narrowed { from, unchanged_end, next, counts, tail }, prior_matches, pairs, matcher, .. } = pass else { return true };
        while *from < prior_matches.len() {
            let at = prior_matches[*from];
            if at >= *unchanged_end {
                *from = prior_matches.len();
                break;
            }
            if slice.used_up() {
                return false;
            }
            // Longer words are said in fewer places: each item that still says them is counted again.
            if let Some(places) = self.item_places(at, &items[at], items, pairs, matcher) {
                next.push(at);
                counts.push(places);
            }
            *from += 1;
            slice.read += 1;
        }
        while *tail < items.len() {
            if slice.used_up() {
                return false;
            }
            if let Some(places) = self.item_places(*tail, &items[*tail], items, pairs, matcher) {
                next.push(*tail);
                counts.push(places);
            }
            *tail += 1;
            slice.read += 1;
        }
        true
    }

    /// The pass has read every item: what it found is what the bar says, and the item that was looked at stays the one while it still says the words.
    fn finish(&mut self, items: &[Item], pass: Pass) {
        let Pass { needle, was, mark, began, kind, .. } = pass;
        self.took = Some(began.elapsed());
        match kind {
            Reading::All { verdicts, next, counts, .. } => {
                self.matches = next;
                self.counts = counts;
                self.verdicts = verdicts;
                self.verdicts_of = mark;
            }
            Reading::Narrowed { next, counts, .. } => {
                self.matches = next;
                self.counts = counts;
                // This pass did not read every item: what it knows of the others is only that they did not say the shorter words.
                self.verdicts.clear();
                self.verdicts_of = None;
            }
        }
        self.last_needle = needle;
        self.last_options = self.options;
        self.last_items_len = items.len();
        self.last_first_sig = items.first().map(quick_item_sig);
        self.last_tail_sig = items.last().map(quick_item_sig);
        self.current = keep(&self.matches, was);
        self.settle(was);
        self.take_owed_steps();
    }

    /// The steps that were asked for while the words were read are taken now, one after the other from the place that the walk stands on: as many as were asked, round the places (a whole round of them
    /// leaves the walk where it was).
    fn take_owed_steps(&mut self) {
        let owed = std::mem::take(&mut self.owed);
        let places = self.total + self.plan.len();
        if owed == 0 || places == 0 {
            return;
        }
        for _ in 0..owed.unsigned_abs() as usize % places {
            self.step(owed > 0);
        }
    }

    /// Whether a pass was left for the next turn: the matches are not known yet, and the bar says nothing of them.
    pub fn is_pending(&self) -> bool {
        self.pass.is_some()
    }

    /// How long the last pass took, from the words that were asked to the last row that was read: what a script that waits for the find reads (`ChatView::find_took_line`).
    pub fn took(&self) -> Option<Duration> {
        self.took
    }

    /// How much one turn of a pass may read: the window sets what a frame can spare (`Budget::Time`), and the tests count (`Budget::Items`).
    pub fn set_budget(&mut self, budget: Budget) {
        self.budget = budget;
    }

    /// The rows that the next pass is made over, as they are now: a pass that is left for a later turn finds out by them which of its rows were changed in between (`go_on_rows`).
    pub fn see_rows(&mut self, rows: &Rows) {
        self.seen = Some(rows.mark());
    }

    /// The next turn of a pass that was left, over the rows as they are now: what was read of the rows that were changed since is read again, and the rest goes on from where it was. Whether the pass is over.
    pub fn go_on_rows(&mut self, rows: &Rows) -> bool {
        let changed = match &self.pass {
            None => return true,
            Some(pass) => pass.seen.map_or(0, |seen| rows.first_changed_since(seen)),
        };
        self.go_on(rows, changed, Some(rows.mark()))
    }

    /// `go_on_rows` for items that are told where they were changed (`changed` is the first that was, `usize::MAX` where none was and 0 where it is not known).
    fn go_on(&mut self, items: &[Item], changed: usize, seen: Option<RowsMark>) -> bool {
        let Some(mut pass) = self.pass.take() else { return true };
        if changed != usize::MAX {
            // The matches of shorter words are the ground of a narrowed pass, and a change in the rows is a change in what they were: the words are looked for in every row, as a refresh does.
            if matches!(pass.kind, Reading::Narrowed { .. }) {
                self.pass = Some(pass);
                self.last_needle.clear();
                self.seen = seen;
                self.look_again(items);
                return self.pass.is_none();
            }
            pass.pairs = super::govern::PermissionPairs::of_told(items, self.history);
            pass.seen = seen;
            if pass.mark.is_some() {
                pass.mark = seen;
            }
            let hides = self.skip_calls != HideCalls::Nothing;
            let Pass { kind: Reading::All { before, verdicts, next, counts, at, held }, pairs, matcher, .. } = &mut pass else { unreachable!("a narrowed pass was restarted") };
            if changed < *at {
                *at = changed;
            }
            *at = (*at).min(items.len());
            verdicts.truncate(*at);
            // What the pass before it knew of rows is not ground for rows that have changed since: they are read, not taken from it.
            before.clear();
            *held = 0;
            // What a question says stands on the rows round it, and so does whether a call is left out when the Thread leaves some out (a permission that is paired with it, and answered): of the rows that were
            // read already those are read again, as a pass that reads every row reads them.
            for (ix, verdict) in verdicts.iter_mut().enumerate() {
                let item = &items[ix];
                let again = match item {
                    Item::Ask(_) => true,
                    Item::Tool(_) => hides && (verdict.sig == LEFT_OUT) != self.leaves_out(ix, item, items, pairs),
                    _ => false,
                };
                if again {
                    *verdict = self.read(ix, item, items, pairs, matcher, None);
                }
            }
            next.clear();
            counts.clear();
            for (ix, verdict) in verdicts.iter().enumerate() {
                if verdict.says {
                    next.push(ix);
                    counts.push(verdict.places);
                }
            }
        }
        self.work(items, pass)
    }

    /// The sums that the places are walked by, and where the walk is inside its item: the place stays where it was while the item that was looked at still says the words (and has that many places),
    /// and is the first place of the item that comes after it otherwise.
    fn settle(&mut self, was: Option<usize>) {
        self.before.clear();
        let mut sum = 0;
        for places in &self.counts {
            self.before.push(sum);
            sum += places.n;
        }
        self.total = sum;
        let same = was.is_some() && self.matches.get(self.current).copied() == was;
        self.inner = match self.counts.get(self.current) {
            Some(places) if same => self.inner.min(places.n.saturating_sub(1)),
            _ => 0,
        };
    }

    fn said_plain_at(&mut self, at: usize, text: &str) -> Arc<str> {
        let len = text.len();
        let hash = quick_str_hash(text);
        if self.said_plain.len() <= at {
            self.said_plain.resize(at + 1, None);
        }
        if self.said_plain[at].as_ref().is_none_or(|c| c.len != len || c.hash != hash) {
            let plain = self
                .said_by_hash
                .entry((len, hash))
                .or_insert_with(|| Arc::from(plain_of_said(text)))
                .clone();
            self.said_plain[at] = Some(CachedSaidPlain { len, hash, plain });
        }
        self.said_plain[at].as_ref().unwrap().plain.clone()
    }

    /// Whether `text` says the words (`Matcher::says`), with the text made small and in the one form kept for the next letter that is typed: only a text that is not plain ASCII is made so.
    fn says_in(&mut self, text: &str, matcher: &Matcher) -> bool {
        matcher.says_with(text, || self.folded_text(text))
    }

    /// `text` made small and in the one form (`fold::lower`), made once while the bar is open for the texts that have the same length and hash.
    fn folded_text(&mut self, text: &str) -> Arc<str> {
        let key = (text.len(), quick_str_hash(text));
        if let Some(folded) = self.folded.get(&key) {
            return folded.clone();
        }
        let folded: Arc<str> = Arc::from(crate::fold::lower(text));
        if self.folded_bytes > MOST_FOLDED_BYTES {
            self.folded.clear();
            self.folded_bytes = 0;
        }
        self.folded_bytes += folded.len();
        self.folded.insert(key, folded.clone());
        folded
    }

    /// What the item at `at` says of the words, as it was said by the pass before (`before`) when it is the same item: its signature is the one that it had then, and what it says does not stand on the
    /// items round it. An item that the Thread does not show is left out before that is asked, each time: whether it is shown stands on the items round it.
    fn read(&mut self, at: usize, item: &Item, items: &[Item], pairs: &super::govern::PermissionPairs, matcher: &Matcher, before: Option<&Verdict>) -> Verdict {
        if self.leaves_out(at, item, items, pairs) {
            return Verdict { sig: LEFT_OUT, says: false, places: Places::NONE };
        }
        // A row before the first that was changed is what the verdict saw: it has no signature to be looked at again (an item that was left out then has none, and is read).
        if let Some(before) = before
            && at < self.pass_held
            && before.sig != LEFT_OUT
            && !matches!(item, Item::Ask(_))
        {
            return *before;
        }
        let sig = item_sig(item);
        match before {
            // A question says what its answer and the call near it say, and a permission that the rows hide says nothing: its verdict stands on the items round it.
            Some(before) if before.sig == sig && !matches!(item, Item::Ask(_)) => *before,
            _ => {
                let says = self.content_says(at, item, items, pairs, matcher);
                Verdict { sig, says, places: if says { self.places_of(item, matcher) } else { Places::NONE } }
            }
        }
    }

    /// Whether the Thread leaves the item out of its rows, so that it is not looked in: it stands on the items round it, and on what the Thread hides.
    fn leaves_out(&self, at: usize, item: &Item, items: &[Item], pairs: &super::govern::PermissionPairs) -> bool {
        // The first message of a Thread that went on with another agent is a card of the window's, not words of the person's.
        if matches!(item, Item::User { .. }) && super::carried::is_card(items, at) {
            return true;
        }
        if (self.skip_thoughts || hides_thoughts(self.skip_calls)) && matches!(item, Item::Thought(_)) {
            return true;
        }
        hides_call(self.skip_calls, items, at, pairs)
    }

    fn item_matches(
        &mut self,
        at: usize,
        item: &Item,
        items: &[Item],
        pairs: &super::govern::PermissionPairs,
        matcher: &Matcher,
    ) -> bool {
        !self.leaves_out(at, item, items, pairs) && self.content_says(at, item, items, pairs, matcher)
    }

    /// How many places the item says the words in, or none where it does not say them.
    fn item_places(&mut self, at: usize, item: &Item, items: &[Item], pairs: &super::govern::PermissionPairs, matcher: &Matcher) -> Option<Places> {
        self.item_matches(at, item, items, pairs, matcher).then(|| self.places_of(item, matcher))
    }

    /// How many places an item that says the words says them in: an answer in every place that the window lights in it, any other row as the one row that is lit as a whole.
    fn places_of(&mut self, item: &Item, matcher: &Matcher) -> Places {
        match item {
            Item::Said(text) if !self.query.contains('\n') => self.said_places(text, matcher),
            _ => Places::ROW,
        }
    }

    /// The places of an answer, counted in the texts that its views draw (`Site`): a word that is only where no view lights it (the address of a link, a line that is behind the way to more) leaves the
    /// answer to be lit as a whole row.
    fn said_places(&mut self, text: &str, matcher: &Matcher) -> Places {
        if text.len() > MOST_COUNTED {
            return Places::ROW;
        }
        let key = (text.len(), quick_str_hash(text));
        let sites = match self.said_sites.get(&key) {
            Some(sites) => sites.clone(),
            None => {
                let sites = answer_sites(text);
                if self.said_site_bytes > MOST_SITE_BYTES {
                    self.said_sites.clear();
                    self.said_site_bytes = 0;
                }
                self.said_site_bytes += sites.iter().map(|site| site.words.len()).sum::<usize>();
                self.said_sites.insert(key, sites.clone());
                sites
            }
        };
        match sites.iter().map(|site| site.count(matcher)).sum::<usize>() {
            0 => Places::ROW,
            n => Places { n, by_row: false },
        }
    }

    /// Whether the words of an item say what is looked for: every word of it is read.
    fn content_says(
        &mut self,
        at: usize,
        item: &Item,
        items: &[Item],
        pairs: &super::govern::PermissionPairs,
        matcher: &Matcher,
    ) -> bool {
        #[cfg(test)]
        READS.with(|reads| reads.set(reads.get() + 1));
        if let Item::Said(text) = item {
            let plain = self.said_plain_at(at, text);
            return self.says_in(&plain, matcher);
        }
        if self.query.contains('\n') {
            return matcher.says(&words_at(items, at, item, pairs));
        }
        match item {
            Item::User { queued: true, .. } => false,
            Item::Footer { .. } | Item::Checkpoint { .. } | Item::Git(_) | Item::Help(_) => {
                let words = card_words(item);
                !words.is_empty() && matcher.says(&words)
            }
            Item::User { text, files, .. } => {
                // A prompt that another agent sent has its mark in front of its words (`control::tagged`): the row says the words, and the head over them says who sent it. The mark is not shown.
                let sender = crate::control::untagged(text);
                self.says_in(sender.as_ref().map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words), matcher)
                    || sender.as_ref().is_some_and(|sender| matcher.says(&super::rows::sender_name(sender)))
                    || files.iter().any(|file| matcher.says(crate::os_paths::last_part(file)))
            }
            Item::Said(_) => unreachable!(),
            // The part of the line of a call's end that says where its words begin is no words of it (`call_note::shown`).
            Item::Note { text, .. } => self.says_in(crate::chat::call_note::shown(text), matcher),
            Item::Thought(text) | Item::Undone { words: text, .. } => self.says_in(text, matcher),
            Item::Report { name, state, said, .. } => matcher.says(&report_words(name, *state, said)),
            Item::Failure(failure) => matcher.says(&super::notes::failure_words(failure)),
            Item::Tool(tool) => {
                matcher.says(&tool.title)
                    || tool.purpose.as_deref().is_some_and(|purpose| matcher.says(purpose))
                    || tool.args.as_deref().is_some_and(|args| matcher.says(args))
                    || tool
                        .details
                        .iter()
                        .chain(&tool.whole)
                        .filter_map(printed)
                        .any(|text| matcher.says(text))
            }
            Item::Plan(steps) => steps.iter().any(|step| matcher.says(&step.what)),
            Item::Ask(ask) => {
                if pairs.permission_hidden(items, at) {
                    return false;
                }
                // What the line that is left of an answered ask says: one place says it (`ask_card::answered_find_words`), the Thread's line and this.
                let answered = ask.answer.as_ref().map(|answer| {
                    let kind = pairs.call_near(items, at, &ask.title).map_or("", |tool| tool.kind.as_str());
                    super::ask_card::answered_find_words(ask, answer, kind)
                });
                matcher.says(&ask.title)
                    || answered.as_deref().is_some_and(|s| !s.is_empty() && matcher.says(s))
                    || ask.offers.iter().any(|offer| matcher.says(offer))
                    || ask
                        .details
                        .iter()
                        .filter_map(printed)
                        .any(|text| matcher.says(text))
            }
        }
    }

    /// The arrow keys, Enter and Command-G: the next place of the walk, toward newer rows (`forward`), or the one before it, toward older. The places are the rows that say the words, oldest first,
    /// and after the last of them the steps of the plan's card that say them (`plan_lights`); at an end the walk goes round to the other. Whether there was a place to go to. While the rows are still being read
    /// (`is_pending`) no place is known: the step is kept and taken when they are all read, so that an Enter that comes a moment too soon is not lost.
    pub fn step(&mut self, forward: bool) -> bool {
        if self.pass.is_some() {
            // The places are not known yet: the step is kept, and taken when the last row is read (`take_owed_steps`).
            self.owed = self.owed.saturating_add(if forward { 1 } else { -1 });
            return true;
        }
        let rows = self.total;
        let total = rows + self.plan.len();
        if total == 0 {
            return false;
        }
        let here = match self.plan_place() {
            Some(place) => Some(rows + place),
            None if rows > 0 => Some(self.place().min(rows - 1)),
            None => None,
        };
        let next = match here {
            Some(here) if forward => (here + 1) % total,
            Some(here) => (here + total - 1) % total,
            None if forward => 0,
            None => total - 1,
        };
        if next < rows {
            self.go_to(next);
            self.on_plan = None;
        } else {
            self.on_plan = Some(self.plan[next - rows]);
        }
        true
    }

    /// The place that the walk is on among the places of all the rows that say the words, from the first: an answer has a place for each time it says them, any other row one.
    fn place(&self) -> usize {
        self.before.get(self.current).copied().unwrap_or(0) + self.inner
    }

    /// The walk goes to the place `place` among the places of the rows: the item that has it is the one that is looked at, and the place is its own `inner`.
    fn go_to(&mut self, place: usize) {
        let at = self.before.partition_point(|&start| start <= place).saturating_sub(1);
        self.current = at;
        self.inner = place.saturating_sub(self.before.get(at).copied().unwrap_or(0));
    }

    /// Where the step that the walk is on stands among the lit steps of the card: none when the walk is on a row.
    fn plan_place(&self) -> Option<usize> {
        let step = self.on_plan?;
        self.plan.iter().position(|&lit| lit == step)
    }

    /// The item of the match that is looked at: none while the walk is on a step of the plan's card, which has the look then.
    pub fn item(&self) -> Option<usize> {
        if self.on_plan.is_some() {
            return None;
        }
        self.matches.get(self.current).copied()
    }

    /// How the row of the item at `ix` stands to the find: none when the item does not say what is looked for.
    pub fn hit(&self, ix: usize) -> Option<Hit> {
        self.matches.binary_search(&ix).ok()?;
        Some(if self.item() == Some(ix) { Hit::Current } else { Hit::Other })
    }

    /// How the row of the item at `ix` is lit as a whole (a wash, and a ring where it is the one looked at): only a row whose words cannot be lit one by one is. An answer that has its words lit
    /// (`words_of`) has no wash and no ring.
    pub fn row_hit(&self, ix: usize) -> Option<Hit> {
        let at = self.matches.binary_search(&ix).ok()?;
        if !self.counts.get(at)?.by_row {
            return None;
        }
        self.hit(ix)
    }

    /// How the words of the answer at `ix` are lit, when they are lit one by one: none for a row that is lit as a whole (`row_hit`), while the bar is shut, or while it asks for words of more than a
    /// line (those are looked for in the whole of an item, and have no places to light).
    pub fn words_of(&self, ix: usize) -> Option<Words> {
        if !self.open || blank(&self.query) || self.query.contains('\n') || self.matcher.is_invalid() {
            return None;
        }
        let at = self.matches.binary_search(&ix).ok()?;
        if self.counts.get(at)?.by_row {
            return None;
        }
        Some(Words { strong: (self.item() == Some(ix)).then_some(self.inner) })
    }

    /// What the words and the way they are read are, as one number: a view that was lit by the same, with the same place looked at, has its lights already.
    pub fn light_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        (&self.query, self.options.case, self.options.word, self.options.regex).hash(&mut hasher);
        hasher.finish()
    }

    /// Whether the match that is looked at is the call `tool` at `ix`, and its words are only in the lines that the card does not show at rest.
    /// A card shows what the call is called, what it was given and its first `shown` lines; the Find reads the rest of what it printed too, so
    /// a match can be counted and lit and have nothing in it that can be seen until the card is opened to all of its lines. A match that the
    /// card shows is no reason to open it further. A word of more than one line is no word of any one line, so it is never deep.
    pub fn is_deep(&self, ix: usize, tool: &crate::chat::Tool, shown: usize) -> bool {
        if self.item() != Some(ix) {
            return false;
        }
        if self.query.contains('\n') || blank(&self.query) {
            return false;
        }
        let matcher = &self.matcher;
        let at_rest = matcher.says(&tool.title)
            || tool.purpose.as_deref().is_some_and(|purpose| matcher.says(purpose))
            || tool.args.as_deref().is_some_and(|args| matcher.says(args))
            || tool.details.iter().take(shown).filter_map(printed).any(|text| matcher.says(text));
        !at_rest
    }

    /// Something is asked and neither an item nor a step of the plan's card says it.
    pub fn nothing_found(&self) -> bool {
        !blank(&self.query) && self.pass.is_none() && self.matches.is_empty() && self.plan.is_empty()
    }

    /// What the count says: `2 of 5`; `No matches` when something is asked and nothing says it; `Invalid pattern` where the words are a pattern that does not parse
    /// (the bar of a terminal says it in the same words); nothing while nothing is asked.
    pub fn label(&self) -> String {
        if blank(&self.query) {
            String::new()
        } else if self.pattern_is_invalid() {
            tr!("Invalid pattern").to_string()
        } else if self.pass.is_some() {
            // The rows are still being read: no count is known, and no count is better than a wrong one.
            String::new()
        } else if self.matches.is_empty() && self.plan.is_empty() {
            tr!("No matches").to_string()
        } else {
            // The places of the rows are the first places (an answer has one for each time it says the words) and the steps of the card the last.
            let place = match self.plan_place() {
                Some(place) => self.total + place + 1,
                None if self.matches.is_empty() => 0,
                None => self.place() + 1,
            };
            tr_f!("{} of {}", place, self.total + self.plan.len())
        }
    }
}

/// Where the match that was looked at is among `matches` now: the same item if it still says the words, else the first one after it (which
/// is where it would stand), else the last. With nothing looked at before it is the first.
fn keep(matches: &[usize], was: Option<usize>) -> usize {
    let Some(was) = was else { return 0 };
    matches.partition_point(|&at| at < was).min(matches.len().saturating_sub(1))
}

/// Words that are only blanks ask for nothing.
fn blank(query: &str) -> bool {
    query.trim().is_empty()
}

/// The items that say `query`, by their place, in order. Case does not matter: `error` finds `Error`, and `привет` finds `Привет`.
#[cfg(test)]
pub fn matches(items: &[Item], query: &str) -> Vec<usize> {
    if blank(query) {
        return Vec::new();
    }
    let mut find = Find::default();
    find.ask(items, query);
    find.matches
}

/// How many bytes at the start of a text and at its end a signature reads (`item_sig`): a text that is longer is known by its length and by these.
const SIGNATURE_READS: usize = 512;

fn sample(hasher: &mut DefaultHasher, text: &str) {
    text.len().hash(hasher);
    let bytes = text.as_bytes();
    if bytes.len() <= 2 * SIGNATURE_READS {
        bytes.hash(hasher);
    } else {
        bytes[..SIGNATURE_READS].hash(hasher);
        bytes[bytes.len() - SIGNATURE_READS..].hash(hasher);
    }
}

/// What an item is known by between two passes of the bar: its kind, and the words of it that a person looks for, each as a length with the start and the end of it. The cost of it does not grow with the
/// length of what was said, as the hash of all of it (`quick_item_sig`) does, and the words that an item gains while it is said or told again change it. A call is known by its first and last lines
/// of what it printed and by how many it printed. The verdict of a question is never kept (`Find::read`), so what it is known by is only its kind.
fn item_sig(item: &Item) -> u64 {
    #[cfg(test)]
    SIGS.with(|sigs| sigs.set(sigs.get() + 1));
    let mut hasher = DefaultHasher::new();
    match item {
        Item::User { text, queued, files } => {
            0u8.hash(&mut hasher);
            sample(&mut hasher, text);
            (*queued, files.len()).hash(&mut hasher);
            files.iter().for_each(|file| sample(&mut hasher, file));
        }
        Item::Said(text) => {
            1u8.hash(&mut hasher);
            sample(&mut hasher, text);
        }
        Item::Thought(text) => {
            2u8.hash(&mut hasher);
            sample(&mut hasher, text);
        }
        Item::Tool(tool) => {
            3u8.hash(&mut hasher);
            sample(&mut hasher, &tool.title);
            for words in [tool.purpose.as_deref(), tool.args.as_deref()] {
                words.is_some().hash(&mut hasher);
                if let Some(words) = words {
                    sample(&mut hasher, words);
                }
            }
            for lines in [&tool.details, &tool.whole] {
                lines.len().hash(&mut hasher);
                for detail in lines.iter().take(2).chain(lines.iter().rev().take(2)) {
                    if let Some(text) = printed(detail) {
                        sample(&mut hasher, text);
                    }
                }
            }
        }
        Item::Plan(steps) => {
            4u8.hash(&mut hasher);
            steps.len().hash(&mut hasher);
            steps.iter().for_each(|step| sample(&mut hasher, &step.what));
        }
        Item::Ask(ask) => (5u8, ask.id).hash(&mut hasher),
        Item::Note { text, bad } => {
            (7u8, *bad).hash(&mut hasher);
            sample(&mut hasher, text);
        }
        Item::Undone { words, .. } => {
            9u8.hash(&mut hasher);
            sample(&mut hasher, words);
        }
        Item::Report { name, state, said, .. } => {
            (10u8, *state as u8).hash(&mut hasher);
            sample(&mut hasher, name);
            sample(&mut hasher, said);
        }
        Item::Failure(failure) => {
            (11u8, failure.id.len(), failure.revision, failure.details.len(), failure.actions.len()).hash(&mut hasher);
            sample(&mut hasher, &failure.title);
        }
        // A line of git is changed where it stands (a pull request comes, a push is refused or goes on, the line of checks is hidden or shown), and what it says is what the row is known by.
        Item::Git(row) => (8u8, &**row).hash(&mut hasher),
        // The others are made once and never changed where they stand.
        Item::Footer { .. } | Item::Checkpoint { .. } | Item::Help(_) => 8u8.hash(&mut hasher),
    }
    // Never the signature of an item that was left out.
    hasher.finish() | 1
}

fn quick_str_hash(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn quick_item_sig(item: &Item) -> u64 {
    let mut hasher = DefaultHasher::new();
    match item {
        Item::User { text, queued, files } => (0u8, text.len(), *queued, files.len()).hash(&mut hasher),
        Item::Said(text) => (1u8, text.len(), quick_str_hash(text)).hash(&mut hasher),
        // A thought changed to others of the same length is another thought: the find looks for its words again.
        Item::Thought(text) => (2u8, text.len(), quick_str_hash(text)).hash(&mut hasher),
        // The agent says what a call is for while it runs (`Event::Assigned`): nothing else of the row changes then, so the words are part of what the call is known by.
        Item::Tool(tool) => (3u8, tool.id.len(), tool.title.len(), tool.details.len(), tool.whole.len(), tool.purpose.as_deref().map(|purpose| (purpose.len(), quick_str_hash(purpose)))).hash(&mut hasher),
        Item::Plan(steps) => (4u8, steps.len()).hash(&mut hasher),
        Item::Ask(ask) => (
            5u8,
            ask.id,
            ask.title.len(),
            ask.offers.len(),
            ask.details.len(),
            ask.answer.as_ref().map(|a| (a.ok, a.label.as_deref().unwrap_or("").len())),
        )
            .hash(&mut hasher),
        Item::Footer { how, words, secs } => (6u8, *how as u8, words.len(), *secs).hash(&mut hasher),
        // A note that the window keeps (`ChatLog::note_setting`) is changed in place for the same length of words, so it is known by its words.
        Item::Note { text, bad } => (7u8, text.len(), quick_str_hash(text), *bad).hash(&mut hasher),
        Item::Checkpoint { turn, files, .. } => (8u8, *turn, *files).hash(&mut hasher),
        Item::Undone { turn, again, words, .. } => (9u8, *turn, *again, words.len()).hash(&mut hasher),
        Item::Report { pane, name, state, said, .. } => (10u8, *pane, name.len(), *state as u8, said.len(), quick_str_hash(said)).hash(&mut hasher),
        Item::Failure(failure) => (11u8, failure.id.len(), failure.revision, failure.title.len(), quick_str_hash(&failure.title), failure.details.len(), failure.actions.len()).hash(&mut hasher),
        Item::Git(row) => (11u8, &**row).hash(&mut hasher),
        Item::Help(card) => (12u8, &**card).hash(&mut hasher),
    }
    hasher.finish()
}

/// What a row of a helper's report says: its name and then what the row says after it, all of what the helper said (`manager::report_after_name`),
/// for the chevron of the row unfolds it and a word of it is found.
fn report_words(name: &str, state: crate::wire::AgentState, said: &str) -> String {
    format!("{name}{}", crate::manager::report_after_name(state, Some(said)).unwrap_or_default())
}

fn words_at(items: &[Item], at: usize, item: &Item, pairs: &super::govern::PermissionPairs) -> String {
    if matches!(item, Item::Ask(_)) && pairs.permission_hidden(items, at) {
        return String::new();
    }
    let mut out = words(item);
    if let Item::Ask(ask) = item
        && let Some(answer) = &ask.answer
    {
        let kind = pairs.call_near(items, at, &ask.title).map_or("", |tool| tool.kind.as_str());
        let answered = super::ask_card::answered_find_words(ask, answer, kind);
        if !answered.is_empty() {
            line(&mut out, &answered);
        }
    }
    out
}

/// What the rows that are no one's message say in the words that they draw: why a turn failed and what stopped it (a turn that went well says nothing), what a turn did in git, the commands that
/// `/help` lists, and the line that says how many files a turn kept. One place says them, for the rows that match one line (`item_matches`) and for a search of several (`words`).
fn card_words(item: &Item) -> String {
    match item {
        Item::Footer { how, words, secs } => super::rows::footer_find_words(*how, words, *secs),
        Item::Git(row) => super::git_turn_card::find_words(row),
        Item::Help(card) => super::help_card::find_words(card),
        Item::Checkpoint { files, .. } => crate::chat_checkpoint::row_words(*files),
        _ => String::new(),
    }
}

/// What an item says that can be looked for, as one text: what a person said (and the names of the files that went along), what the agent
/// said as it is seen (its Markdown without the marks), a thought, a tool's title with what it was given and what it printed, the steps
/// of a plan, a question with what it offers, a note, and what the cards under a turn say (`card_words`). How a turn that went well ended says nothing.
fn words(item: &Item) -> String {
    let mut out = String::new();
    match item {
        // A message that waits for its turn has no row to look at: the line over the field is where it is, and is not part of the search.
        Item::User { queued: true, .. } => {}
        Item::User { text, files, .. } => {
            // The head that names the sender of a prompt another agent sent comes first, then its words, as the row shows them (`item_matches`).
            let sender = crate::control::untagged(text);
            if let Some(sender) = &sender {
                line(&mut out, &super::rows::sender_name(sender));
            }
            line(&mut out, sender.as_ref().map_or(crate::assistant_rooms::transcript::visible(text), |sender| sender.words));
            for file in files {
                line(&mut out, crate::os_paths::last_part(file));
            }
        }
        Item::Said(text) => out = plain_of_said(text),
        Item::Note { text, .. } => out.push_str(crate::chat::call_note::shown(text)),
        Item::Thought(text) | Item::Undone { words: text, .. } => out.push_str(text),
        Item::Report { name, state, said, .. } => out.push_str(&report_words(name, *state, said)),
        Item::Failure(failure) => out.push_str(&super::notes::failure_words(failure)),
        Item::Tool(tool) => {
            // The row says what the call is for in the place of the command, and the card that the row opens begins with the command: the words are read in that order.
            if let Some(purpose) = &tool.purpose {
                line(&mut out, purpose);
            }
            line(&mut out, &tool.title);
            if let Some(args) = &tool.args {
                line(&mut out, args);
            }
            for detail in tool.details.iter().chain(&tool.whole) {
                if let Some(text) = printed(detail) {
                    line(&mut out, text);
                }
            }
        }
        Item::Plan(steps) => {
            for step in steps {
                line(&mut out, &step.what);
            }
        }
        Item::Ask(ask) => {
            line(&mut out, &ask.title);
            for offer in &ask.offers {
                line(&mut out, offer);
            }
            for detail in &ask.details {
                if let Some(text) = printed(detail) {
                    line(&mut out, text);
                }
            }
        }
        Item::Footer { .. } | Item::Checkpoint { .. } | Item::Git(_) | Item::Help(_) => out = card_words(item),
    }
    out
}

/// The line of a tool's details that has words in it (a count of lines left out, or an exit code, has none).
fn printed(detail: &Detail) -> Option<&str> {
    match detail {
        Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => Some(text),
        Detail::Skip(_) | Detail::More(_) | Detail::Left(_) | Detail::Exit(_) | Detail::Cut { .. } | Detail::At(_) => None,
    }
}

fn line(out: &mut String, text: &str) {
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(text);
}

#[cfg(test)]
thread_local! {
    static PLAIN_OF_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many items were read in full (`Find::content_says`) since the last `take_reads`.
    static READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many items were given a signature (`item_sig`) since the last `take_sigs`.
    static SIGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many signatures were made since it was last asked.
#[cfg(test)]
pub(super) fn take_sigs() -> usize {
    SIGS.with(|sigs| sigs.replace(0))
}

/// How many items were read in full since it was last asked.
#[cfg(test)]
pub(super) fn take_reads() -> usize {
    READS.with(|reads| reads.replace(0))
}

fn plain_of_said(text: &str) -> String {
    #[cfg(test)]
    PLAIN_OF_CALLS.with(|c| c.set(c.get() + 1));
    chat_msgs::plain_of(text)
}

#[cfg(test)]
pub(super) fn take_plain_of_calls() -> usize {
    PLAIN_OF_CALLS.with(|c| c.replace(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{Ask, AskKind, Step, StepStatus, Tool, ToolState};

    fn user(text: &str) -> Item {
        Item::User { text: text.into(), queued: false, files: Vec::new() }
    }

    fn tool(title: &str, printed: &[&str]) -> Item {
        Item::Tool(Tool {
            id: "t".into(),
            title: title.into(),
            kind: "execute".into(),
            state: ToolState::Done,
            details: printed.iter().map(|text| Detail::Output(text.to_string())).collect(),
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        })
    }

    /// A conversation with something to find in every kind of item that has words.
    fn talk() -> Vec<Item> {
        vec![
            user("Why does the Parser fail?"),                      // 0
            Item::Thought("The tokenizer drops a newline".into()),  // 1
            tool("Run cargo test", &["running 3 tests", "test parser::empty ... FAILED"]), // 2
            Item::Said("The **parser** fails on `empty` input.\n\n```rust\nfn tokenizer() {}\n```".into()), // 3
            Item::Footer { how: crate::chat::How::Fine, words: "done".into(), secs: 4 }, // 4
            user("Fix it"),                                         // 5
            Item::Plan(vec![Step { what: "Handle the empty case".into(), status: StepStatus::Pending }]), // 6
            Item::Ask(Box::new(Ask {
                id: 1,
                what: AskKind::Permission,
                title: "Edit src/parser.rs".into(),
                details: vec![Detail::Added("    if input.is_empty() { return; }".into())],
                offers: vec!["Allow".into(), "Reject".into()],
                shape: Default::default(),
                answer: None,
            })), // 7
            Item::Note { text: "not sent: reconnecting".into(), bad: true }, // 8
        ]
    }

    #[test]
    fn a_thought_changed_to_others_of_the_same_length_is_looked_at_again_by_the_next_letter() {
        // The next letter narrows the matches of the last look where the first and the last item are as they were: a thought is as it was only with the same words.
        let mut find = Find::default();
        find.ask(&[Item::Thought("xyz uvw".into())], "abc");
        assert!(find.matches.is_empty());
        find.ask(&[Item::Thought("abc def".into())], "abc d");
        assert_eq!(find.matches, [0], "the words that came in the place of the old ones are found");
    }

    #[test]
    fn what_is_said_anywhere_in_the_conversation_is_found_by_the_item_that_says_it() {
        let items = talk();
        assert_eq!(matches(&items, "parser"), [0, 2, 3, 7], "a message, a tool's output, the agent's words, a question's title");
        assert_eq!(matches(&items, "tokenizer"), [1, 3], "a thought, and a line of code in a block");
        assert_eq!(matches(&items, "cargo test"), [2], "the title of a tool");
        assert_eq!(matches(&items, "FAILED"), [2], "what a tool printed");
        assert_eq!(matches(&items, "handle the"), [6], "a step of a plan");
        assert_eq!(matches(&items, "reject"), [7], "what a question offers");
        assert_eq!(matches(&items, "is_empty"), [7], "a line of the details of a question");
        assert_eq!(matches(&items, "reconnecting"), [8], "a note");
        assert_eq!(matches(&items, "zebra"), Vec::<usize>::new());
    }

    #[test]
    fn case_does_not_matter_and_the_marks_of_markdown_are_not_words() {
        let items = talk();
        assert_eq!(matches(&items, "PARSER FAILS"), [3], "the agent's words are matched as they are seen, `**parser** fails` is `parser fails`");
        assert_eq!(matches(&items, "why does the PARSER"), [0]);
        assert!(matches(&items, "**parser**").is_empty(), "the marks are not part of what is read");
        let russian = vec![user("Привет, мир"), user("пока")];
        assert_eq!(matches(&russian, "привет"), [0]);
        assert_eq!(matches(&russian, "ПОКА"), [1]);
    }

    #[test]
    fn nothing_is_found_for_words_that_are_blank_and_the_footer_of_a_turn_says_nothing() {
        let items = talk();
        assert!(matches(&items, "").is_empty());
        assert!(matches(&items, "   ").is_empty());
        assert!(matches(&items, "done").is_empty(), "how a turn ended is not in anyone's words");
        assert_eq!(matches(&items, "parser"), [0, 2, 3, 7]);
        assert_eq!(matches(&items, "parser "), [0, 3], "a space that is typed is part of the words: not `parser::empty` nor `parser.rs`");
    }

    #[test]
    fn a_message_that_waits_for_its_turn_is_not_found_since_it_has_no_row() {
        let items = vec![user("fix the parser"), Item::User { text: "then the parser docs".into(), queued: true, files: vec!["/tmp/parser.md".into()] }];
        assert_eq!(matches(&items, "parser"), [0]);
        assert_eq!(matches(&items, "docs"), Vec::<usize>::new());
        assert_eq!(matches(&items, "parser.md"), Vec::<usize>::new(), "nor the files that go along with it");
    }

    #[test]
    fn the_names_of_the_files_that_went_along_with_a_message_are_found_and_their_folders_are_not() {
        let with = Item::User { text: "see this".into(), queued: false, files: vec!["/home/me/proj/notes.md".into(), "/tmp/shot.png".into()] };
        assert_eq!(matches(std::slice::from_ref(&with), "notes.md"), [0]);
        assert_eq!(matches(std::slice::from_ref(&with), "shot"), [0]);
        assert!(matches(std::slice::from_ref(&with), "proj").is_empty());
    }

    #[test]
    fn the_arrows_go_through_the_matches_in_order_and_round_at_the_ends() {
        let items = talk();
        let mut find = Find::default();
        find.open(&items);
        find.ask(&items, "parser");
        assert_eq!((find.item(), find.label()), (Some(0), "1 of 4".to_string()), "it begins at the first match");
        assert!(find.step(true));
        assert_eq!((find.item(), find.label()), (Some(2), "2 of 4".to_string()));
        assert!(find.step(true) && find.step(true));
        assert_eq!((find.item(), find.label()), (Some(7), "4 of 4".to_string()));
        assert!(find.step(true));
        assert_eq!(find.item(), Some(0), "past the last it goes round to the first");
        assert!(find.step(false));
        assert_eq!(find.item(), Some(7), "and before the first it goes round to the last");
        assert!(find.step(false));
        assert_eq!(find.item(), Some(3));
    }

    #[test]
    fn the_rows_that_say_the_words_are_told_apart_from_the_one_that_is_looked_at() {
        let items = talk();
        let mut find = Find::default();
        find.open(&items);
        find.ask(&items, "parser");
        find.step(true);
        let hits: Vec<Option<Hit>> = (0..items.len()).map(|at| find.hit(at)).collect();
        assert_eq!(
            hits,
            [Some(Hit::Other), None, Some(Hit::Current), Some(Hit::Other), None, None, None, Some(Hit::Other), None]
        );
    }

    #[test]
    fn the_count_says_no_matches_only_when_something_is_asked_and_nothing_says_it() {
        let items = talk();
        let mut find = Find::default();
        find.open(&items);
        assert_eq!((find.label(), find.nothing_found()), (String::new(), false), "nothing is asked");
        find.ask(&items, "zebra");
        assert_eq!((find.label(), find.count(), find.item()), ("No matches".to_string(), 0, None));
        assert!(find.nothing_found());
        assert!(!find.step(true) && !find.step(false), "there is nowhere to go");
        find.ask(&items, "   ");
        assert_eq!((find.label(), find.nothing_found()), (String::new(), false), "blanks ask for nothing");
    }

    #[test]
    fn the_match_that_is_looked_at_stays_while_the_words_are_typed_on_and_moves_on_when_it_stops_saying_them() {
        let items = talk();
        let mut find = Find::default();
        find.open(&items);
        find.ask(&items, "pars");
        find.step(true); // item 2
        assert_eq!(find.item(), Some(2));
        find.ask(&items, "parser");
        assert_eq!(find.item(), Some(2), "it still says them");
        find.ask(&items, "parser::empty");
        assert_eq!(find.item(), Some(2), "and still");
        find.ask(&items, "parser fails");
        assert_eq!(find.item(), Some(3), "it does not say them now: the next one that does");
        find.ask(&items, "edit src");
        assert_eq!(find.item(), Some(7), "the next one again");
        find.ask(&items, "handle");
        assert_eq!(find.item(), Some(6), "none is after it: the last one, which is the nearest before");
        find.ask(&items, "why does");
        assert_eq!(find.item(), Some(0), "all are before it: the last of them, which is the only one");
    }

    #[test]
    fn what_the_agent_says_while_the_bar_is_open_is_found_and_the_match_stays_on_its_item() {
        let mut items = talk();
        let mut find = Find::default();
        find.open(&items);
        find.ask(&items, "parser");
        find.step(true);
        find.step(true); // item 3
        assert_eq!(find.item(), Some(3));
        // More is said, and it says the words; the one that is looked at is where it was, and the count grows.
        items.push(Item::Said("The parser is fixed.".into()));
        find.refresh(&items);
        assert_eq!((find.item(), find.label()), (Some(3), "3 of 5".to_string()));
        // Taken back to the middle of it: the item that is looked at is still there.
        items.truncate(4);
        find.refresh(&items);
        assert_eq!((find.item(), find.label()), (Some(3), "3 of 3".to_string()));
        // Taken back past it: what is left of the matches is the last of them.
        items.truncate(2);
        find.refresh(&items);
        assert_eq!((find.item(), find.label()), (Some(0), "1 of 1".to_string()));
    }

    #[test]
    fn a_shut_bar_lights_nothing_and_opens_again_on_what_was_asked_last() {
        let items = talk();
        let mut find = Find::default();
        find.open(&items);
        find.ask(&items, "tokenizer");
        assert_eq!(find.count(), 2);
        find.close();
        assert!(!find.is_open());
        assert_eq!((find.count(), find.hit(1), find.item()), (0, None, None));
        // The conversation changes while it is shut: nothing is looked for.
        let mut more = items.clone();
        more.push(user("tokenizer again"));
        find.refresh(&more);
        assert_eq!(find.count(), 0);
        find.open(&more);
        assert_eq!((find.query(), find.count(), find.label()), ("tokenizer", 3, "1 of 3".to_string()));
    }

    #[test]
    fn extending_a_query_narrows_from_previous_matches_without_reparsing_said_items() {
        let mut items = Vec::with_capacity(1000);
        for turn in 1..=200 {
            items.push(user(&format!("Turn {turn}: inspect module {turn} (needle_match_token_{turn})")));
            items.push(Item::Thought(format!("Checking call graph in module {turn}.")));
            items.push(tool(&format!("cargo test --lib mod_{turn}"), &["running 4 tests", "test smoke ... ok"]));
            items.push(tool(&format!("Edit src/mod_{turn}.rs"), &["+pub fn render_row() {}"]));
            if turn % 2 == 0 {
                items.push(Item::Said(format!("### Verification {turn}\n\nInline `code` and **bold** text. Needle token: `needle_match_token`.")));
            } else {
                items.push(Item::Said(format!("### Analysis {turn}\n\nHere is what the layout pass does on frame {turn} without the token.")));
            }
        }
        let mut find = Find::default();
        find.open(&items);
        let _ = take_plain_of_calls();

        find.ask(&items, "needle_match_token");
        let first_calls = take_plain_of_calls();
        assert_eq!(find.count(), 300);
        assert!(first_calls <= 200, "each Said item is parsed at most once on the first query: {first_calls}");

        // Extending the query narrows from the previous matches and never re-parses Said items.
        find.ask(&items, "needle_match_token_1");
        let second_calls = take_plain_of_calls();
        assert_eq!(second_calls, 0, "extending the query must not call plain_of again: {second_calls}");
        assert_eq!(find.count(), 111);

        // Narrowing further to a single item also does zero plain_of calls.
        find.ask(&items, "needle_match_token_199");
        assert_eq!(take_plain_of_calls(), 0);
        assert_eq!(find.matches, vec![(199 - 1) * 5]);

        // Backspacing to a broader query reuses cached plain text for Said items with zero plain_of calls.
        find.ask(&items, "needle_match_token");
        assert_eq!(take_plain_of_calls(), 0, "backspacing must reuse cached plain text");
        assert_eq!(find.count(), 300);
    }
}

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod note_words_tests;

#[cfg(test)]
mod purpose_words_tests;

#[cfg(test)]
mod plan_walk_tests;

#[cfg(test)]
mod stale_tests;
#[cfg(test)]
mod streaming_tests;
#[cfg(test)]
mod rows_marks_tests;
#[cfg(test)]
mod shapes_tests;
#[cfg(test)]
mod sender_tests;
#[cfg(test)]
mod closing_words_tests;
#[cfg(test)]
mod places_tests;
#[cfg(test)]
mod hit_cost_tests;
#[cfg(test)]
mod slices_tests;
#[cfg(test)]
mod arrivals_tests;
