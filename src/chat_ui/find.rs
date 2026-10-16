//! Finding words in the conversation (Command-F in a chat): what an item says that a person can look for, which items say the words that
//! were asked for, and which of them is the one that is looked at as the arrow keys go through them. There is no window here: the chat
//! holds a `Find`, asks it, and shows what it says, so that all of it is tested by calling it.

use crate::acp::Detail;
use crate::chat::Item;
use crate::chat_msgs;

/// How the row of an item stands to the find: it is the match that is looked at, or one of the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Current,
    Other,
}

/// The find of a chat: whether its bar is open, what is looked for, the items that say it and the one that is looked at.
#[derive(Debug, Default)]
pub struct Find {
    open: bool,
    /// What is looked for, as it was typed. It stays when the bar is shut, for the next time the bar opens.
    query: String,
    /// The items that say it, by their place among the items, oldest first. None while the bar is shut or nothing is asked.
    matches: Vec<usize>,
    /// The match that is looked at: its place in `matches` (0 while there are none).
    current: usize,
}

impl Find {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.matches.len()
    }

    /// The bar opens: what was asked last is looked for again, as the conversation is now.
    pub fn open(&mut self, items: &[Item]) {
        self.open = true;
        self.look(items);
    }

    /// The bar shuts: nothing is lit any more, and the words stay for the next time.
    pub fn close(&mut self) {
        self.open = false;
        self.matches.clear();
        self.current = 0;
    }

    /// What is looked for is another. The match that was looked at stays the one that is looked at while it still says the words, so that
    /// the row does not jump away as the words are typed on; when it does not, it is the next one after it.
    pub fn ask(&mut self, items: &[Item], query: &str) {
        self.query = query.to_string();
        self.look(items);
    }

    /// The conversation grew or changed under the bar: the matches are looked for again, and the one that is looked at stays on its item.
    pub fn refresh(&mut self, items: &[Item]) {
        if self.open {
            self.look(items);
        }
    }

    fn look(&mut self, items: &[Item]) {
        let was = self.item();
        self.matches = matches(items, &self.query);
        self.current = keep(&self.matches, was);
    }

    /// The arrow keys: the next match, toward newer rows (`forward`), or the one before it, toward older; at an end it goes round to the
    /// other. Whether there was a match to go to.
    pub fn step(&mut self, forward: bool) -> bool {
        let count = self.matches.len();
        if count == 0 {
            return false;
        }
        self.current = if forward { (self.current + 1) % count } else { (self.current + count - 1) % count };
        true
    }

    /// The item of the match that is looked at.
    pub fn item(&self) -> Option<usize> {
        self.matches.get(self.current).copied()
    }

    /// How the row of the item at `ix` stands to the find: none when the item does not say what is looked for.
    pub fn hit(&self, ix: usize) -> Option<Hit> {
        self.matches.binary_search(&ix).ok()?;
        Some(if self.item() == Some(ix) { Hit::Current } else { Hit::Other })
    }

    /// Something is asked and no item says it.
    pub fn nothing_found(&self) -> bool {
        !blank(&self.query) && self.matches.is_empty()
    }

    /// What the count says: `2 of 5`; `No matches` when something is asked and nothing says it; nothing while nothing is asked.
    pub fn label(&self) -> String {
        if blank(&self.query) {
            String::new()
        } else if self.matches.is_empty() {
            "No matches".to_string()
        } else {
            format!("{} of {}", self.current + 1, self.matches.len())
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
pub fn matches(items: &[Item], query: &str) -> Vec<usize> {
    if blank(query) {
        return Vec::new();
    }
    let needle = query.to_lowercase();
    items.iter().enumerate().filter(|(_, item)| words(item).to_lowercase().contains(&needle)).map(|(at, _)| at).collect()
}

/// What an item says that can be looked for, as one text: what a person said (and the names of the files that went along), what the agent
/// said as it is seen (its Markdown without the marks), a thought, a tool's title with what it was given and what it printed, the steps
/// of a plan, a question with what it offers, a note. How a turn ended and the line under it are not said in words of anyone's.
fn words(item: &Item) -> String {
    let mut out = String::new();
    match item {
        // A message that waits for its turn has no row to look at: the line over the field is where it is, and is not part of the search.
        Item::User { queued: true, .. } => {}
        Item::User { text, files, .. } => {
            out.push_str(text);
            for file in files {
                line(&mut out, file.rsplit('/').next().unwrap_or(file));
            }
        }
        Item::Said(text) => out = chat_msgs::plain_of(text),
        Item::Thought(text) | Item::Note { text, .. } | Item::Undone { words: text, .. } => out.push_str(text),
        Item::Tool(tool) => {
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
        Item::Footer { .. } | Item::Checkpoint { .. } => {}
    }
    out
}

/// The line of a tool's details that has words in it (a count of lines left out, or an exit code, has none).
fn printed(detail: &Detail) -> Option<&str> {
    match detail {
        Detail::Output(text) | Detail::File(text) | Detail::Added(text) | Detail::Removed(text) | Detail::Same(text) => Some(text),
        Detail::Skip(_) | Detail::More(_) | Detail::Left(_) | Detail::Exit(_) => None,
    }
}

fn line(out: &mut String, text: &str) {
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(text);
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
            Item::Ask(Ask {
                id: 1,
                what: AskKind::Permission,
                title: "Edit src/parser.rs".into(),
                details: vec![Detail::Added("    if input.is_empty() { return; }".into())],
                offers: vec!["Allow".into(), "Reject".into()],
                shape: Default::default(),
                answer: None,
            }), // 7
            Item::Note { text: "not sent: reconnecting".into(), bad: true }, // 8
        ]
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
}
