//! The search behind the palette: what a query is (a prefix that narrows it to one kind of thing, and the words), how
//! candidates are scored and put in order, how many rows each kind gets, and what was picked lately. Nothing here draws
//! or knows a window: it works on text, so that it can be tried on fifty thousand files. It is the engine's (a program that has no window searches the
//! plugin catalogues with it), and the palette says it again as `palette::goto`.

// The same keys on the other layout (`ыкс` is `src`): the second form of a query that the three rankers below look for as well as the query as it was typed. Its table of the Russian layout is
// the one the key code reads too (`layout::english_key`).
pub(crate) mod layout;

// ---- the kinds of thing, and the prefixes that narrow to them ----------------------------------------------------

/// What a row is. The order is the one the groups stand in when nothing says which is better: the order the palette always
/// had, with the new kinds after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Agent,
    Command,
    Computer,
    Setup,
    Tab,
    /// A pane of a tab that has several, when the palette is set to list them (`palette_panes`): found by what the words mean of it, as a tab is.
    Pane,
    Project,
    Session,
    File,
    History,
    /// A message of a Thread that says the words: the one search looks in what was said, after everything else.
    Words,
}

impl Kind {
    /// The heading of the group its rows come under.
    pub fn heading(self) -> &'static str {
        match self {
            Kind::Agent => tr!("Agents"),
            Kind::Command => tr!("Commands"),
            Kind::Computer => tr!("Computers"),
            Kind::Setup => tr!("Setup"),
            Kind::Tab => tr!("Tabs"),
            Kind::Pane => tr!("Panes"),
            Kind::Project => tr!("Projects"),
            Kind::Session => tr!("Sessions"),
            Kind::File => tr!("Files"),
            Kind::History => tr!("History"),
            Kind::Words => tr!("In Threads"),
        }
    }

    /// What the rows of the kind are called by in scripts (`palette-tab-0`).
    pub fn slug(self) -> &'static str {
        match self {
            Kind::Agent => "agent",
            Kind::Command => "command",
            Kind::Computer => "computer",
            Kind::Setup => "setup",
            Kind::Tab => "tab",
            Kind::Pane => "pane",
            Kind::Project => "project",
            Kind::Session => "session",
            Kind::File => "file",
            Kind::History => "history",
            Kind::Words => "words",
        }
    }

    /// The prefix that narrows to the kind.
    pub fn narrow(self) -> Narrow {
        match self {
            Kind::Command | Kind::Computer | Kind::Setup => Narrow::Commands,
            Kind::Agent | Kind::Session => Narrow::Agents,
            Kind::Tab | Kind::Pane | Kind::Project => Narrow::Tabs,
            Kind::File => Narrow::Files,
            Kind::History => Narrow::History,
            Kind::Words => Narrow::Words,
        }
    }
}

/// The groups of the list when nothing is typed, after what was picked lately: what is at hand first, then the groups as they
/// always were. Files and the history are not listed: they are too many, and are looked for.
pub const EMPTY_ORDER: [Kind; 7] =
    [Kind::Tab, Kind::Session, Kind::Agent, Kind::Command, Kind::Computer, Kind::Setup, Kind::Project];

/// How many rows a group gets, by what is asked of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Words are typed and the groups share the room: the best three, and how many more there are.
    Typed,
    /// Nothing is typed: what suits it.
    Empty,
}

/// The most rows of a narrowed list.
pub const NARROWED_MOST: usize = 200;

pub fn most_rows(kind: Kind, how: How) -> usize {
    match how {
        // The words of the Threads come under the rest, with more room than a group of the rest: what was said is what a person is looking
        // for here, and one row of a Thread is little to go by.
        How::Typed if kind == Kind::Words => 8,
        How::Typed => 3,
        How::Empty => match kind {
            Kind::Tab => 4,
            Kind::Session => 3,
            _ => usize::MAX,
        },
    }
}

/// What the row that stands for the rest of a group says: `5 more files`.
///
/// One whole sentence for each kind, as a counted noun: a language that bends the noun by the count (Russian has three forms) cannot be given
/// `5 more` and a noun to put after it.
pub fn more_title(kind: Kind, count: usize) -> String {
    match kind {
        Kind::Agent => tr_n!(count, "{n} more agent", "{n} more agents"),
        Kind::Command => tr_n!(count, "{n} more command", "{n} more commands"),
        Kind::Computer => tr_n!(count, "{n} more computer", "{n} more computers"),
        Kind::Setup => tr_n!(count, "{n} more setup item", "{n} more setup items"),
        Kind::Tab => tr_n!(count, "{n} more tab", "{n} more tabs"),
        Kind::Pane => tr_n!(count, "{n} more pane", "{n} more panes"),
        Kind::Project => tr_n!(count, "{n} more project", "{n} more projects"),
        Kind::Session => tr_n!(count, "{n} more session", "{n} more sessions"),
        Kind::File => tr_n!(count, "{n} more file", "{n} more files"),
        Kind::History => tr_n!(count, "{n} more history line", "{n} more history lines"),
        Kind::Words => tr_n!(count, "{n} more Thread", "{n} more Threads"),
    }
}

/// The groups of a typed query in the order they are shown: the one that has the best match first; of two that are as good, the
/// one that is first among the kinds.
pub fn order_groups(tops: &mut [(Kind, i32)]) {
    tops.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
}

/// What a query is narrowed to by its first character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Narrow {
    All,
    /// `>`: what can be done: commands, setup, computers.
    Commands,
    /// `@`: agents to start and sessions to go back to.
    Agents,
    /// `#`: tabs, and the projects they are in.
    Tabs,
    /// `/`: the files of the project.
    Files,
    /// `!`: the commands that were run in the shell.
    History,
    /// `?`: what the prefixes are.
    Help,
    /// `"`: the words that were said in the Threads, and nothing else.
    Words,
    /// `set ` and a space: the switches of the Terminal and Notifications pages as `Enable X` and `Disable X`, and nothing else. It is not
    /// a prefix character (no chip, no row in the help), since a person types the word.
    Settings,
    /// `%`: the lines that say the words in the TEXT of the files of the project (`text_find`, his A994), file by file, and nothing else. The
    /// files are looked through where they are, on this computer or on the Computer the pane is on, when the words rest for a moment.
    Text,
    /// `=`: the tasks that assistants gave to other agents, and what the Threads of those tasks said back (`task_find`): by their words, and by `@assistant` and `#project` typed with them, and nothing else.
    /// Built for the tests until the window is given a door to the tasks (`Sources::tasks`).
    #[cfg(test)] // task seam
    Tasks,
}

impl Narrow {
    /// The ones that are typed before words, in the order the help lists them.
    #[cfg(not(test))] // task seam
    pub const PREFIXED: [Narrow; 7] =
        [Narrow::Commands, Narrow::Agents, Narrow::Tabs, Narrow::Files, Narrow::History, Narrow::Words, Narrow::Text];
    /// The ones that are typed before words, in the order the help lists them; the tasks of assistants (`=`) come last.
    #[cfg(test)] // task seam
    pub const PREFIXED: [Narrow; 8] =
        [Narrow::Commands, Narrow::Agents, Narrow::Tabs, Narrow::Files, Narrow::History, Narrow::Words, Narrow::Text, Narrow::Tasks];

    /// The narrowings that Command-] and Command-[ walk over, in the order of the chips (`has_chip`): the whole list, then each prefix that shows one. The ones that show none (the words of the Threads and
    /// the text of the files) and the two that are not typed as a prefix (`set ` and the help) are not on the ring: a key from one of them goes to the whole list.
    pub const FILTERS: [Narrow; 6] = [Narrow::All, Narrow::Commands, Narrow::Agents, Narrow::Tabs, Narrow::Files, Narrow::History];

    /// The narrowing that comes after this one on the ring (`forward`), or before it; the whole list when this one is not on the ring.
    pub fn next_filter(self, forward: bool) -> Narrow {
        let Some(at) = Narrow::FILTERS.iter().position(|filter| *filter == self) else {
            return Narrow::All;
        };
        let size = Narrow::FILTERS.len();
        Narrow::FILTERS[(at + if forward { 1 } else { size - 1 }) % size]
    }

    /// Whether the prefix has a chip under the field before anything is typed. The words of the Threads and the text of the files have none:
    /// nothing of them is shown before a person types, a chip more would not fit the narrowest card, and the help (`?`) says the prefix.
    pub fn has_chip(self) -> bool {
        #[cfg(test)] // task seam
        if self == Narrow::Tasks {
            return false;
        }
        !matches!(self, Narrow::Words | Narrow::Text)
    }

    /// The chips under the field, in the order they are drawn: each prefix that has one, and the help last. Control and a number picks the chip that stands there (`Palette::chip_by_number`).
    pub fn chips() -> impl Iterator<Item = Narrow> {
        Narrow::PREFIXED.into_iter().filter(|narrow| narrow.has_chip()).chain([Narrow::Help])
    }

    pub fn prefix(self) -> Option<char> {
        match self {
            Narrow::Commands => Some('>'),
            Narrow::Agents => Some('@'),
            Narrow::Tabs => Some('#'),
            Narrow::Files => Some('/'),
            Narrow::History => Some('!'),
            Narrow::Words => Some('"'),
            Narrow::Text => Some('%'),
            #[cfg(test)] // task seam
            Narrow::Tasks => Some('='),
            Narrow::All | Narrow::Help | Narrow::Settings => None,
        }
    }

    /// Whether a row of this kind is looked in.
    pub fn wants(self, kind: Kind) -> bool {
        match self {
            Narrow::All => true,
            Narrow::Help => false,
            other => kind.narrow() == other,
        }
    }

    /// The word on the chip in the field.
    pub fn name(self) -> &'static str {
        match self {
            Narrow::All => "",
            Narrow::Commands => tr!("Commands"),
            Narrow::Agents => tr!("Agents and sessions"),
            Narrow::Tabs => tr!("Tabs"),
            Narrow::Files => tr!("Files"),
            Narrow::History => tr!("History"),
            Narrow::Words => tr!("Words in Threads"),
            Narrow::Text => tr!("Text in files"),
            #[cfg(test)] // task seam
            Narrow::Tasks => crate::task_find::words::name(),
            Narrow::Settings => tr!("Settings"),
            Narrow::Help => tr!("Prefixes"),
        }
    }

    /// What the rows and the chip are called by in scripts (`palette-more-files`).
    pub fn slug(self) -> &'static str {
        match self {
            Narrow::All => "all",
            Narrow::Commands => "commands",
            Narrow::Agents => "agents",
            Narrow::Tabs => "tabs",
            Narrow::Files => "files",
            Narrow::History => "history",
            Narrow::Words => "words",
            Narrow::Text => "text",
            #[cfg(test)] // task seam
            Narrow::Tasks => "tasks",
            Narrow::Settings => "settings",
            Narrow::Help => "help",
        }
    }

    /// What the help says it is for.
    pub fn about(self) -> &'static str {
        match self {
            Narrow::Commands => tr!("commands, setup, computers"),
            Narrow::Agents => tr!("start agents, resume sessions"),
            Narrow::Tabs => tr!("tabs and their projects"),
            Narrow::Files => tr!("files of this project"),
            Narrow::History => tr!("commands you ran"),
            Narrow::Words => tr!("words said in Threads"),
            Narrow::Text => tr!("lines in this project's files"),
            #[cfg(test)] // task seam
            Narrow::Tasks => crate::task_find::words::about(),
            Narrow::Settings => tr!("settings to turn on or off"),
            Narrow::All | Narrow::Help => "",
        }
    }
}

/// A query cut into what narrows it and what is looked for: `/card` is the files, for `card`. Only the first character can narrow,
/// and only when it is one of the prefixes; `?` alone asks what they are.
pub fn split(query: &str) -> (Narrow, &str) {
    let query = query.trim_start();
    if let Some(rest) = after_set(query) {
        return (Narrow::Settings, rest);
    }
    let mut chars = query.chars();
    let narrow = match chars.next() {
        Some('>') => Narrow::Commands,
        Some('@') => Narrow::Agents,
        Some('#') => Narrow::Tabs,
        Some('/') => Narrow::Files,
        Some('!') => Narrow::History,
        Some('"') => Narrow::Words,
        Some('%') => Narrow::Text,
        #[cfg(test)] // task seam
        Some('=') => Narrow::Tasks,
        Some('?') if chars.as_str().trim().is_empty() => return (Narrow::Help, ""),
        _ => return (Narrow::All, query),
    };
    (narrow, chars.as_str().trim_start())
}

/// The query that Command-] (`forward`) or Command-[ asks for: the words of `query` kept, under the next narrowing of the ring (`Narrow::next_filter`), with its prefix written in front. A narrowing that
/// cannot be said with these words, because they begin with a prefix of their own and the query would be taken for another narrowing, is passed over for the next one.
pub fn stepped_query(query: &str, forward: bool) -> String {
    let (mut narrow, words) = split(query);
    for _ in 0..Narrow::FILTERS.len() {
        narrow = narrow.next_filter(forward);
        let said = format!("{}{words}", narrow.prefix().map(String::from).unwrap_or_default());
        if split(&said).0 == narrow {
            return said;
        }
    }
    query.to_string()
}

/// What follows `set` and a blank at the start of a query: the words of a setting (`set bell`). `set` alone, or inside a longer word
/// (`settings`), narrows nothing.
fn after_set(query: &str) -> Option<&str> {
    let (word, rest) = (query.get(..3)?, query.get(3..)?);
    (word.eq_ignore_ascii_case("set") && rest.starts_with(char::is_whitespace)).then(|| rest.trim_start())
}

// ---- scoring -----------------------------------------------------------------------------------------------------

/// A query made ready to be held up against many texts: its letters, lower-cased, without the spaces. The texts that are plain ASCII
/// (nearly every path and command) are scored without allocating; any other goes by the old `fuzzy`.
pub struct Wanted {
    query: String,
    letters: Vec<char>,
    ascii: Option<Vec<u8>>,
    /// The words of a query that has several (at most `MOST_WORDS`), each held up on its own (`holds_each_word`); none for a query of one word, and none for a pasted sentence.
    words: Vec<Wanted>,
}

/// How many words a query may have to be looked for word by word: a sentence that was pasted is looked for as it stands.
const MOST_WORDS: usize = 8;

impl Wanted {
    pub fn new(query: &str) -> Wanted {
        // In the one form (`fold::form`): a letter and its mark, typed, are the letter that is one character in a name, and the other way about.
        let query = crate::fold::form(query);
        let letters: Vec<char> = query.chars().filter(|ch| !ch.is_whitespace()).map(lower).collect();
        let ascii = letters.iter().all(char::is_ascii).then(|| letters.iter().map(|ch| *ch as u8).collect());
        let words = if (2..=MOST_WORDS).contains(&query.split_whitespace().count()) { query.split_whitespace().map(Wanted::new).collect() } else { Vec::new() };
        Wanted { query: query.into_owned(), letters, ascii, words }
    }

    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    /// A query of several words that no field holds whole is looked for word by word, as Rex Beta's search takes its terms: every word is the title's (a name, a
    /// word or a run of its letters; the English name too, `key`, as `Look::of` reads it) or a word of the keywords or of the second line, in any order
    /// (`tab new` is `New tab`). Such a row is listed after every row that a field holds the query whole (`Look::words`), unless the words are all whole
    /// words of the TITLE (`title_words`), which stands above a title that only has the letters strewn through its words.
    fn holds_each_word(&self, cand: &Cand, key: &str) -> bool {
        !self.words.is_empty()
            && self.words.iter().all(|word| {
                let meant = |text: &str| title_match(word, text).is_some_and(|(_, intended)| intended);
                meant(cand.title)
                    || (!key.is_empty() && meant(key))
                    || loose(&word.query, cand.keywords).is_some()
                    || loose(&word.query, cand.detail).is_some()
            })
    }

    /// How many words of the title are left over when every word of a query of several words is a whole word of the title of its own, in any order
    /// (`tab new` against `New tab` leaves none, `fold projects` against `Fold other projects` leaves one); none when a word of the query is no word
    /// that is left (`tab` is not `tabs`). The words of a title are cut at everything that is no letter or digit, as `loose` cuts the quiet fields.
    fn title_words(&self, title: &str) -> Option<usize> {
        if self.words.is_empty() {
            return None;
        }
        let title = crate::fold::lower(title);
        let mut left: Vec<&str> = title.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
        for word in &self.words {
            let wanted = crate::fold::lower(&word.query);
            let at = left.iter().position(|each| **each == *wanted)?;
            left.remove(at);
        }
        Some(left.len())
    }

    /// The query is one word of three letters or more (`changes`): not words typed with a space between them, and not the one or two letters
    /// that stand for the first letters of a title (`nt` is `New tab`), which are never taken for a word.
    pub(crate) fn is_a_word(&self) -> bool {
        self.letters.len() >= 3 && !self.query.trim().contains(char::is_whitespace)
    }

    /// How the letters stand in a text that has them all in order (`Run`): read as `score` reads the text, a letter and its small form alike.
    fn run_in(&self, text: &str) -> Run {
        let text: Vec<char> = crate::fold::form(text).chars().map(lower).collect();
        let mut inside = false;
        for start in 0..text.len() {
            if !text[start..].starts_with(&self.letters) {
                continue;
            }
            if start == 0 || boundary(text[start - 1]) {
                return Run::Word { at: start, of: text.len() };
            }
            inside = true;
        }
        if inside {
            Run::Inside
        } else {
            Run::Spread
        }
    }

    /// How well the letters fit the text, as `fuzzy` scores it, and whether the match reads as intended (see `firm`); none when they
    /// are not in the text in order.
    pub fn score(&self, text: &str) -> Option<(i32, bool)> {
        if self.letters.is_empty() {
            return Some((0, true));
        }
        if text.is_ascii() {
            return match &self.ascii {
                Some(want) => score_ascii(want, text.as_bytes()),
                // A letter that is no ASCII letter even when it is made small is in no text that is ASCII, whatever the other letters are: the whole of a long list of names (a project of
                // fifty thousand files typed into in Russian) is passed over by the one look at each name, and not by taking each name apart.
                None => None,
            };
        }
        // The text in the one form too, and `firm` reads it as it is: a letter that was two characters is one, and no mark stands for a boundary.
        let text = crate::fold::form(text);
        let (score, positions) = fuzzy_folded(&self.query, &text)?;
        Some((score, firm(&text, &positions)))
    }

    /// The text is the letters, and nothing else (but spaces, and capitals).
    fn is_exactly(&self, text: &str) -> bool {
        crate::fold::form(text).chars().filter(|ch| !ch.is_whitespace()).map(lower).eq(self.letters.iter().copied())
    }

    /// The text begins with the letters (not counting spaces).
    pub(crate) fn is_begun_by(&self, text: &str) -> bool {
        let mut letters = self.letters.iter();
        let text = crate::fold::form(text);
        let mut chars = text.chars().filter(|ch| !ch.is_whitespace()).map(lower);
        letters.all(|letter| chars.next() == Some(*letter))
    }
}

/// What the length of a text costs a match in it: a tenth of its letters (`score_ascii` here, `fuzzy_folded` for the rest, which takes the same).
fn length_cost(letters: usize) -> i32 {
    (letters as i32) / 10
}

/// `fuzzy` and `firm` for a query and a text that are both ASCII, in one pass that keeps no list of places: for each place the first
/// letter could be, each next letter at its earliest; the best of them by score.
fn score_ascii(want: &[u8], text: &[u8]) -> Option<(i32, bool)> {
    let (n, m) = (text.len(), want.len());
    if n < m {
        return None;
    }
    let boundary = |byte: u8| !byte.is_ascii_alphanumeric();
    let mut best: Option<(i32, bool)> = None;
    for start in 0..n {
        if text[start].to_ascii_lowercase() != want[0] {
            continue;
        }
        let mut score = 2;
        let starts_word = start == 0 || boundary(text[start - 1]);
        score += if start == 0 {
            9
        } else if starts_word {
            7
        } else {
            0
        };
        let (mut intended, mut run, mut at, mut complete) = (starts_word, true, start, true);
        for &letter in &want[1..] {
            let from = at + 1;
            let Some(offset) = text.get(from..).and_then(|rest| rest.iter().position(|byte| byte.to_ascii_lowercase() == letter)) else {
                complete = false;
                break;
            };
            let place = from + offset;
            score += 2;
            let after_boundary = boundary(text[place - 1]);
            if after_boundary {
                score += 7;
            }
            if place == at + 1 {
                score += 6;
            } else {
                score -= ((place - at - 1) as i32).min(4);
                run = false;
            }
            if !after_boundary && place != at + 1 {
                intended = false;
            }
            at = place;
        }
        if !complete {
            // Later starts only have less text left.
            break;
        }
        if start == 0 {
            score += 4;
        }
        // A shorter text that matches is the more likely meaning.
        score -= length_cost(n);
        let firm = (run && m >= 3) || intended;
        if best.is_none_or(|(top, _)| score > top) {
            best = Some((score, firm));
        }
    }
    best
}

/// What a title that is matched as intended is worth over any other kind of match, and the little that is added to a title that is
/// all the query, or begins with it.
const FIRM: i32 = 200;
const EXACT: i32 = 50;
const BEGUN: i32 = 25;

/// What a title is worth when every word of a query of several words is a whole word of it, in any order (`Wanted::title_words`): under a title that the
/// query follows as it was typed (`FIRM` and over), above the keywords (110 at most) and above any title that only has the letters strewn through it
/// (80 at most). Each word of the title that the query does not have is a point less, so that `New tab` stands above `New tab in a window` for `tab new`.
const WORDS_TITLE: i32 = FIRM - 1;
const WORDS_TITLE_SPAN: usize = 60;

/// Where a title stands that has the letters of a query of several words in the order typed but only as the beginnings of its words (`tab` in `tabs`,
/// `new` in `newest`), when some other title has every word whole (`rank_with`): under all of those (`WORDS_TITLE` less its span), the best of them first and
/// each next one a point lower, and above the keywords.
const STREWN_WORDS_TOP: i32 = WORDS_TITLE - WORDS_TITLE_SPAN as i32 - 1;
const STREWN_WORDS_SPAN: usize = 20;

/// How a title scores: as intended (a name, a word, a run of letters), well above any other; letters strewn through it, never above
/// a better kind of match (the words of the second line, the keywords). And whether it was read as intended, which `rank_reaching`
/// asks of it for a query that is one word.
fn title_match(wanted: &Wanted, title: &str) -> Option<(i32, bool)> {
    let (score, intended) = wanted.score(title)?;
    Some((as_title(wanted, title, score, intended), intended))
}

/// What the `score` of the letters in `title` is worth as the score of a title (`title_match`), once it is known whether they were read as intended.
fn as_title(wanted: &Wanted, title: &str, score: i32, intended: bool) -> i32 {
    if intended {
        FIRM + score + if wanted.is_exactly(title) { EXACT } else if wanted.is_begun_by(title) { BEGUN } else { 0 }
    } else {
        score.clamp(1, 80)
    }
}

/// `as_title` for the name of a file, where the name without its extension counts as the whole name: `card` is all of `card.rs`, as it is all of a title that is `Card`.
fn as_file_name(wanted: &Wanted, name: &str, score: i32, intended: bool) -> i32 {
    let as_it_is = as_title(wanted, name, score, intended);
    let stem = name.rfind('.').filter(|&dot| dot > 0).map(|dot| &name[..dot]);
    if intended && stem.is_some_and(|stem| wanted.is_exactly(stem)) { as_it_is.max(FIRM + score + EXACT) } else { as_it_is }
}

fn title_score(wanted: &Wanted, title: &str) -> Option<i32> {
    title_match(wanted, title).map(|(score, _)| score)
}

/// How the letters of a query that has them all in order stand in a title that was read as intended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Run {
    /// All together from the first letter of a word of the title: `chang` in `Show changes`. `at` is where that word begins in the title and `of`
    /// how long the title is, both in letters as `score` counts them.
    Word { at: usize, of: usize },
    /// All together, but from inside a word: `hange` in `Change`.
    Inside,
    /// With other letters between them: the first letters of several words (`gst` for `Git Status`), or the letters of one word and then
    /// of another (`changes` for `Change interface style`: `Change`, then the `s` of `style`).
    Spread,
}

// ---- ranking -----------------------------------------------------------------------------------------------------

/// What the ranker is given of one candidate: its title, a quieter second line, and other words it can be found by.
#[derive(Clone, Copy)]
pub struct Cand<'a> {
    pub title: &'a str,
    pub detail: &'a str,
    pub keywords: &'a str,
}

/// A candidate that matched: its place in the list it was given in, how well, and whether it was the title that matched (and so
/// whose letters are shown).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub at: usize,
    pub score: i32,
    pub in_title: bool,
}

/// The best of what matched, in order, and how many matched in all.
#[derive(Debug, Default)]
pub struct Ranked {
    pub total: usize,
    pub best: Vec<Match>,
}

/// The candidates that match the query, the best `most` of them first. A title that the query follows closely comes first (all of
/// it, then the beginning of it, then the beginnings of its words), then a word of the keywords or of the second line that the query
/// begins, and last a title in which the letters are only scattered. One exception, for a query that is one word of three letters or
/// more and is a word of some row (of its title, its keywords or its second line): a title that only spells it across several words
/// comes after the rows that have it (`rank_reaching`). Of two that are as good the one that comes first in the list
/// comes first: the lists are newest first, which makes it a tie by recency. With nothing to look for all of them match, in the
/// order given.
pub fn rank<'a>(query: &str, cands: impl Iterator<Item = Cand<'a>> + Clone, most: usize) -> Ranked {
    rank_reaching(query, cands, most, Reach::Any)
}

/// `rank_reaching` for rows that have a second title: each candidate comes with the title the code wrote for it in English, which is what a row
/// that the window shows in another language is also found by (`palette::search_words::english_title`). The query is held up to both, as a
/// title is, and the better of the two is the title's score; a row that has no second title, or whose shown title is the English one, gives
/// `""` and is ranked as it was. With the window in English nothing is given and the order is the old one to the point.
pub fn rank_keyed<'a, 'k>(query: &str, cands: impl Iterator<Item = (Cand<'a>, &'k str)> + Clone, most: usize, reach: Reach) -> Ranked {
    rank_with(query, cands, most, reach, Lead::Counts)
}

/// A candidate with no second title.
fn unkeyed(cand: Cand<'_>) -> (Cand<'_>, &'static str) {
    (cand, "")
}

/// `rank` for the rows of a table that has an order of its own: the switches of the settings page (`set sound`). A title that has the word
/// is ranked by its words, and what comes BEFORE the word costs nothing (b596): `Enable working sound`, `Enable needs you sound`,
/// `Enable error sound` and `Enable done sound` are as good for `sound`, so they stand as the page has them; by the length of the whole title
/// the two that are shorter came first, and a switch that was turned on (`Disable ...`, a letter more) moved. What comes AFTER the word still
/// costs, so `Sound` stands above `Sound check`. The lists of the palette that are not a table keep the length (`rank`): a shorter title is
/// the likelier meaning there, and which of two commands is first in the table of commands says nothing.
pub fn rank_table<'a>(query: &str, cands: impl Iterator<Item = Cand<'a>> + Clone, most: usize) -> Ranked {
    rank_with(query, cands.map(unkeyed), most, Reach::Any, Lead::Free)
}

/// Whether the length of what comes before the word that was typed is a cost to a title that has it (`rank_table`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lead {
    /// The whole length of the title counts, as `score` takes it.
    Counts,
    /// Only what follows the word counts.
    Free,
}

/// How far from what was meant a match may be and still be listed (`build96`, t8; Tern 0.9.8 "skips panes that match only scattered letters").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Every candidate that has the letters in order: what the lists always were, and what a list narrowed to its kind has.
    Any,
    /// Only what the query MEANS: a title that it follows as a name, a word or a run of letters, or a word of the keywords or of the second line.
    /// A title that has the letters only strewn through it is not listed.
    Meant,
}

/// The lowest score of a match that is more than letters strewn through a title: a strewn title is worth 80 at most (`title_score`), and the
/// words of the second line and of the keywords 90 and over.
const MEANT_FROM: i32 = 90;

/// Where the title that has the letters of a word only across several words is put, when a row has the word (`rank_reaching`): the best of
/// them just under what the second line gives (100), each next one a point lower, down to `MEANT_FROM`, so that a list of what is meant
/// still has them and the keywords stay above them.
const SPREAD_TOP: i32 = 99;
const SPREAD_SPAN: usize = (SPREAD_TOP - MEANT_FROM) as usize;

/// What one candidate is to a query, before the rows are set against each other.
struct Look {
    /// How its title scores, as `title_match` says.
    title: Option<i32>,
    /// How the letters stand in the title, where it was read as intended and the query is one word.
    run: Option<Run>,
    keywords: Option<i32>,
    detail: Option<i32>,
    /// No field holds the query whole, but every word of it is somewhere in the row (`Wanted::holds_each_word`): the weakest match there is, listed
    /// after every row that has the query as typed, even one whose title only has its letters strewn.
    words: bool,
    /// Every word of the query is a whole word of the title, in any order (`Wanted::title_words`): what such a title is worth (`WORDS_TITLE`).
    title_words: Option<i32>,
    /// The title was read as intended for a query of several words, and not because it is the query or begins with it, nor because it has every word whole:
    /// the letters are in it in the order typed as the beginnings of its words, which is no more than strewn (`STREWN_WORDS_TOP`).
    strewn_words: bool,
}

impl Look {
    fn of(wanted: &Wanted, query: &str, cand: &Cand, key: &str) -> Look {
        let shown = title_match(wanted, cand.title);
        // The title in English, held up to the query as the shown one is, and the better of the two stands for the title: a person who types
        // English on a window that speaks another language finds the row by the name the code gave it.
        let said = if key.is_empty() || key == cand.title { None } else { title_match(wanted, key) };
        let (title, text) = match (shown, said) {
            (Some(shown), Some(said)) if said.0 > shown.0 => (Some(said), key),
            (None, Some(said)) => (Some(said), key),
            (shown, _) => (shown, cand.title),
        };
        let run = match title {
            Some((_, true)) if wanted.is_a_word() => Some(wanted.run_in(text)),
            _ => None,
        };
        // The shown title and the English one, as for the letters: the one that has the words with fewer left over.
        let title_words = [Some(cand.title), (!key.is_empty()).then_some(key)]
            .into_iter()
            .flatten()
            .filter_map(|text| wanted.title_words(text))
            .min()
            .map(|left| WORDS_TITLE - left.min(WORDS_TITLE_SPAN) as i32);
        let strewn_words = !wanted.words.is_empty()
            && title_words.is_none()
            && title.is_some_and(|(_, intended)| intended)
            && !wanted.is_exactly(text)
            && !wanted.is_begun_by(text);
        let mut look = Look {
            title: title.map(|(score, _)| score),
            run,
            keywords: if cand.keywords.is_empty() { None } else { loose(query, cand.keywords) },
            detail: if cand.detail.is_empty() { None } else { loose(query, cand.detail) },
            words: false,
            title_words,
            strewn_words,
        };
        look.words = look.title.is_none() && look.keywords.is_none() && look.detail.is_none() && wanted.holds_each_word(cand, key);
        look
    }

    /// The row has the word that was typed: as a word of its title, or as a word of its own words (its keywords, its second line).
    fn has_word(&self) -> bool {
        matches!(self.run, Some(Run::Word { .. })) || self.keywords == Some(10) || self.detail == Some(10)
    }

    /// The title's score where the length of what comes BEFORE the word that was typed is no cost (b596, `rank_table`). `score` takes a tenth of
    /// the whole title's length off, and for a title that is chosen by its word that made the lead-in decide: for `sound` the cell `Enable error
    /// sound` (18 letters) stood above `Enable working sound` (20), and the cell that was switched on, `Disable ...`, a letter longer, moved. What
    /// comes after the word still costs, so `Sound` stands above `Sound check`.
    fn by_its_word(&self, score: i32) -> i32 {
        match self.run {
            Some(Run::Word { at, of }) => score + length_cost(of) - length_cost(of - at),
            _ => score,
        }
    }
}

/// `rank` for how far a match may reach. It is the one ranking: the scores are found as they always were and the cut of what is only strewn
/// is made on them, so what is listed stands in the same order whatever the reach.
///
/// One thing is read across the rows (`changes`, b692): a title that has the letters of a word across several of its words (`Change`, then
/// the `s` of `style`) is read as intended, and above every row that has the word only in its keywords. Where some row HAS the word (in its
/// title, its keywords or its second line) such a title is put below the rows that have it, in `SPREAD_TOP` and under, in the order its
/// score gave it. Where no row has the word (`gst` is `Git Status` and nothing's word) nothing is moved, and a query of one or two letters
/// is never taken for a word: `nt` is `New tab`.
pub fn rank_reaching<'a>(query: &str, cands: impl Iterator<Item = Cand<'a>> + Clone, most: usize, reach: Reach) -> Ranked {
    rank_with(query, cands.map(unkeyed), most, reach, Lead::Counts)
}

/// The one ranking, with how far a match may reach and whether the lead-in of a title that has the word is a cost: the query as it was typed, and then the same keys on the other layout
/// (`other_form`), whose matches that the typed form did not find stand under all of the typed form's (`with_other`).
fn rank_with<'a, 'k>(query: &str, cands: impl Iterator<Item = (Cand<'a>, &'k str)> + Clone, most: usize, reach: Reach, lead: Lead) -> Ranked {
    let typed = scan(query, cands.clone(), reach, lead);
    match other_form(query, typed.is_empty()) {
        Some(other) => {
            // What the other layout's form finds is only what it MEANS: a name, a word, a run of letters. The same letters strewn through a long title are no reason to list a row that the
            // person did not ask for in either layout.
            let found = scan(&other.text, cands, Reach::Meant, lead);
            with_other(typed, found, most)
        }
        None => top(typed, most),
    }
}

/// The matches of one form of a query, in the order of the candidates and not cut: with nothing to look for every candidate matches.
fn scan<'a, 'k>(query: &str, cands: impl Iterator<Item = (Cand<'a>, &'k str)>, reach: Reach, lead: Lead) -> Vec<Match> {
    let wanted = Wanted::new(query);
    if wanted.is_empty() {
        return cands.enumerate().map(|(at, _)| Match { at, score: 0, in_title: false }).collect();
    }
    let looks: Vec<Look> = cands.map(|(cand, key)| Look::of(&wanted, query, &cand, key)).collect();
    let mut lowered: Vec<Option<i32>> = vec![None; looks.len()];
    if looks.iter().any(Look::has_word) {
        let mut spread: Vec<usize> = (0..looks.len()).filter(|&at| looks[at].run == Some(Run::Spread)).collect();
        spread.sort_by(|&a, &b| looks[b].title.cmp(&looks[a].title).then(a.cmp(&b)));
        for (place, at) in spread.into_iter().enumerate() {
            lowered[at] = Some(SPREAD_TOP - place.min(SPREAD_SPAN) as i32);
        }
    }
    // A query of several words, when some title has every one of them whole, in any order (`tab new` is `New tab`): a title that has them only as the beginnings
    // of its words (`Recently used tabs, newest first`) is letters strewn through its words, and stands below those titles, as it stood among its own.
    if looks.iter().any(|look| look.title_words.is_some()) {
        let mut strewn: Vec<usize> = (0..looks.len()).filter(|&at| looks[at].strewn_words).collect();
        strewn.sort_by(|&a, &b| looks[b].title.cmp(&looks[a].title).then(a.cmp(&b)));
        for (place, at) in strewn.into_iter().enumerate() {
            lowered[at] = Some(STREWN_WORDS_TOP - place.min(STREWN_WORDS_SPAN) as i32);
        }
    }
    let mut scored = Vec::new();
    for (at, look) in looks.iter().enumerate() {
        let by_its_word = |score: i32| if lead == Lead::Free { look.by_its_word(score) } else { score };
        let mut best = look.title.map(|score| (lowered[at].unwrap_or_else(|| by_its_word(score)), true));
        // The words typed in another order than the title's stand above a title that has only the letters, and under one that the query follows.
        if let Some(score) = look.title_words
            && best.is_none_or(|(top, _)| score > top)
        {
            best = Some((score, true));
        }
        let mut consider = |score: i32| {
            if best.is_none_or(|(top, _)| score > top) {
                best = Some((score, false));
            }
        };
        if let Some(score) = look.keywords {
            consider(100 + score);
        }
        if let Some(score) = look.detail {
            consider(90 + score);
        }
        if look.words && best.is_none() {
            best = Some((0, false));
        }
        if let Some((score, in_title)) = best
            && (reach == Reach::Any || score >= MEANT_FROM)
        {
            scored.push(Match { at, score, in_title });
        }
    }
    scored
}

/// The query as it reads on the other layout (`ыкс` is `src`, `ghbdtn` is `привет`), for what draws the letters that were found (`palette::title_marks`) where the typed form is not in the title.
pub(crate) fn other_layout(query: &str) -> Option<String> {
    layout::other(query).map(|other| other.text)
}

/// The same keys on the other layout as a second form to look for (`layout::other`). A query typed with the Russian layout has it always, for most of the names a person looks for are written
/// in English; an English query has it only where nothing at all matches as typed, so that an English query that finds anything finds what it always found, in the order it always had.
fn other_form(query: &str, nothing_found: bool) -> Option<layout::Other> {
    layout::other(query).filter(|other| other.typed_russian || nothing_found)
}

/// The matches of the typed form, and under all of them those that only the other layout's form found, each part in its own order (`top`). Every candidate is counted once.
fn with_other(typed: Vec<Match>, found: Vec<Match>, most: usize) -> Ranked {
    let held: std::collections::HashSet<usize> = typed.iter().map(|one| one.at).collect();
    let only: Vec<Match> = found.into_iter().filter(|one| !held.contains(&one.at)).collect();
    let mut ranked = top(typed, most);
    if only.is_empty() {
        return ranked;
    }
    let more = top(only, most.saturating_sub(ranked.best.len()));
    ranked.total += more.total;
    ranked.best.extend(more.best);
    ranked
}

/// Files, by their paths from the root of the project. The name is what is looked in first: letters that run through the name are
/// what is meant, above letters that are only found along the folders and the name together (`wsc` is `src/workspace/card.rs`).
pub fn rank_paths(query: &str, paths: &[String], most: usize) -> Ranked {
    if paths.len() < 64 {
        return rank_paths_step(query, paths, most, &mut None);
    }
    LAST_PATHS.with(|cell| {
        let mut guard = cell.borrow_mut();
        let ptr = paths.as_ptr() as usize;
        let len = paths.len();
        let first = paths.first().map(String::as_str).unwrap_or("");
        let last = paths.last().map(String::as_str).unwrap_or("");
        let same_slice = guard
            .as_ref()
            .is_some_and(|cached| cached.ptr == ptr && cached.len == len && cached.first == first && cached.last == last);
        if !same_slice {
            *guard = Some(CachedPaths {
                ptr,
                len,
                first: first.to_string(),
                last: last.to_string(),
                prev: None,
                prev_other: None,
            });
        }
        let cached = guard.as_mut().expect("cached paths initialized");
        rank_paths_both(query, paths, most, &mut cached.prev, &mut cached.prev_other)
    })
}

struct CachedPaths {
    ptr: usize,
    len: usize,
    first: String,
    last: String,
    prev: Option<(Vec<char>, Vec<usize>)>,
    /// The same as `prev` for the other layout's form of the query (`rank_paths_both`).
    prev_other: Option<(Vec<char>, Vec<usize>)>,
}

thread_local! {
    static LAST_PATHS: std::cell::RefCell<Option<CachedPaths>> = const { std::cell::RefCell::new(None) };
}

fn score_path(wanted: &Wanted, at: usize, path: &str) -> Option<Match> {
    if wanted.is_empty() {
        return Some(Match { at, score: 0, in_title: true });
    }
    // What cannot be found in the whole path cannot be found in its end.
    let (whole, intended) = wanted.score(path)?;
    let name = &path[path.rfind('/').map_or(0, |slash| slash + 1)..];
    // A file in the root is its own name, and is scored as one as a file in a folder is: by the letters alone it stood a hundred points under the same name one folder down.
    let by_name = if name.len() == path.len() { Some((whole, intended)) } else { wanted.score(name) };
    let by_name_score = by_name.map_or(i32::MIN, |(score, intended)| as_file_name(wanted, name, score, intended));
    let by_path = if intended { FIRM - 50 + whole } else { whole.clamp(1, 60) };
    // Of two names that score alike the one in the shallower place is the likelier meaning, as a shorter title is (`length_cost`): each folder on the way costs a point.
    let depth = path.bytes().filter(|&byte| byte == b'/').count().min(MOST_DEPTH) as i32;
    Some(Match { at, score: by_name_score.max(by_path) - depth, in_title: by_name_score >= by_path })
}

/// How many folders on the way to a file cost it a point of its place in the list (`score_path`): deeper than this the tree is no likelier less meant.
const MOST_DEPTH: usize = 8;

/// Ranks `paths` for `query`, narrowing from the candidate indices in `prev` when `query` only grew
/// (its non-space lowercased letters extend the previous query's letters).
pub fn rank_paths_step(
    query: &str,
    paths: &[String],
    most: usize,
    prev: &mut Option<(Vec<char>, Vec<usize>)>,
) -> Ranked {
    rank_paths_both(query, paths, most, prev, &mut None)
}

/// `rank_paths_step` for the query as it was typed and, under it, the same keys on the other layout (`other_form`): `prev_other` is what `prev` is for that second form.
fn rank_paths_both(
    query: &str,
    paths: &[String],
    most: usize,
    prev: &mut Option<(Vec<char>, Vec<usize>)>,
    prev_other: &mut Option<(Vec<char>, Vec<usize>)>,
) -> Ranked {
    let typed = scan_paths(query, paths, prev);
    let Some(other) = other_form(query, typed.is_empty()) else {
        return top(typed, most);
    };
    // Only what the other form MEANS is listed (a name, a word, a run of letters: `MEANT_FROM`), but every match of it narrows the next one, as it does the typed form's.
    let found = scan_paths(&other.text, paths, prev_other).into_iter().filter(|one| one.score >= MEANT_FROM).collect();
    with_other(typed, found, most)
}

/// The matches of one form of a query in the paths, in their order and not cut; `prev` is what narrows the next form of it when the query only grew.
fn scan_paths(query: &str, paths: &[String], prev: &mut Option<(Vec<char>, Vec<usize>)>) -> Vec<Match> {
    // The paths are the project's, with `/` between the names; a query typed on Windows with `\` between them is read as it is there.
    let wanted = Wanted::new(&crate::os_paths::with_slashes(query));
    if wanted.is_empty() {
        *prev = None;
        return (0..paths.len()).map(|at| Match { at, score: 0, in_title: true }).collect();
    }
    let can_narrow = prev.as_ref().is_some_and(|(prev_letters, _)| {
        !prev_letters.is_empty()
            && wanted.letters.len() > prev_letters.len()
            && wanted.letters.starts_with(prev_letters)
    });
    let mut scored = Vec::new();
    if can_narrow {
        if let Some((_, candidates)) = prev.as_ref() {
            for &at in candidates {
                if let Some(path) = paths.get(at)
                    && let Some(m) = score_path(&wanted, at, path)
                {
                    scored.push(m);
                }
            }
        }
    } else {
        for (at, path) in paths.iter().enumerate() {
            if let Some(m) = score_path(&wanted, at, path) {
                scored.push(m);
            }
        }
    }
    let matched: Vec<usize> = scored.iter().map(|m| m.at).collect();
    *prev = Some((wanted.letters, matched));
    scored
}

/// The commands that were run, newest first: the line is the title.
pub fn rank_lines(query: &str, lines: &[String], most: usize) -> Ranked {
    let typed = scan_lines(query, lines);
    match other_form(query, typed.is_empty()) {
        Some(other) => {
            let found = scan_lines(&other.text, lines).into_iter().filter(|one| one.score >= MEANT_FROM).collect();
            with_other(typed, found, most)
        }
        None => top(typed, most),
    }
}

/// The lines that one form of a query matches, in their order and not cut.
fn scan_lines(query: &str, lines: &[String]) -> Vec<Match> {
    let wanted = Wanted::new(query);
    let mut scored = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if wanted.is_empty() {
            scored.push(Match { at, score: 0, in_title: true });
        } else if let Some(score) = title_score(&wanted, line) {
            scored.push(Match { at, score, in_title: true });
        }
    }
    scored
}

/// The best `most` of what matched, in order: better first, and of two as good the earlier.
fn top(mut scored: Vec<Match>, most: usize) -> Ranked {
    let total = scored.len();
    let order = |a: &Match, b: &Match| b.score.cmp(&a.score).then(a.at.cmp(&b.at));
    if most < total {
        if most == 0 {
            scored.clear();
        } else {
            scored.select_nth_unstable_by(most - 1, order);
            scored.truncate(most);
        }
    }
    scored.sort_by(order);
    Ranked { total, best: scored }
}

// ---- what was picked lately --------------------------------------------------------------------------------------

/// What was picked in the palette lately, by key (see `Choice::key`): the latest first, each once, and not many.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recent {
    keys: Vec<String>,
}

/// What a command was remembered by before the window's words changed (a command is remembered by its title: Chat is Thread, Schedule is
/// Automation, the task command has its dots now and "End All Sessions" ends panes): a pick under the old title is the pick of the command
/// that has the new one, so that what was picked lately is still there after the change. The capitals of a title are no part of what it
/// says: titles were Title Case until the sentence-case sweep of 2026-10-20 (`Rename Tab` is `Rename tab`), and `current` finds a command by
/// its words in any case, so that table has no row for that.
pub(crate) const RENAMED: &[(&str, &str)] = &[
    ("cmd:New Chat", "cmd:New Thread"), // words-allow: The key that the one search kept a pick of this command by before its title changed (a command is kept by its title): it is read to find the pick again, never shown
    ("cmd:New Chat with...", "cmd:New Thread with\u{2026}"), // words-allow: The key that the one search kept a pick of this command by before its title changed (a command is kept by its title): it is read to find the pick again, never shown
    ("cmd:Add a Chat Agent...", "cmd:Add an agent\u{2026}"), // words-allow: The key that the one search kept a pick of this command by before its title changed (a command is kept by its title): it is read to find the pick again, never shown
    ("cmd:Run a Schedule...", "cmd:Run an automation\u{2026}"), // words-allow: The key that the one search kept a pick of this command by before its title changed (a command is kept by its title): it is read to find the pick again, never shown
    ("cmd:Show Schedule Runs", "cmd:Show automation runs"), // words-allow: The key that the one search kept a pick of this command by before its title changed (a command is kept by its title): it is read to find the pick again, never shown
    ("cmd:Quit and End All Sessions", "cmd:Quit and end all panes"),
    ("cmd:New task", "cmd:New task\u{2026}"),
    // The four switches that a title now says the state of (build104, t2): a pick under the old `Toggle` is a pick of the same command.
    ("cmd:Toggle translucent window", "cmd:Interface style: Glass"),
    ("cmd:Toggle compact rows", "cmd:Use compact rows"),
    ("cmd:Toggle prompt bar", "cmd:Enable prompt bar"),
    ("cmd:Toggle secure keyboard entry", "cmd:Enable secure keyboard entry"),
];

/// The renames that came after that table, as text (`renamed.tsv`: the old key, a tab, the key of today; a line that begins with `#` says why). They are a file and not more rows above
/// because they are keys that nobody reads in the window, and the count of the window's English outside `tr!` (`words_test`) would take each of them for a text of the window.
const RENAMED_LATER: &str = include_str!("renamed.tsv");

/// Every rename, the table above first and then the file.
pub(crate) fn renamed() -> impl Iterator<Item = (&'static str, &'static str)> {
    RENAMED.iter().copied().chain(RENAMED_LATER.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).filter_map(|line| line.split_once('\t')))
}

/// A title as a kept pick is held against the titles of today: in lower case, with the three dots as the one ellipsis mark and `colour` as
/// `color`. The titles changed in both ways, and a pick that was kept under the words as they were is the same command.
fn spelled(title: &str) -> String {
    title.to_ascii_lowercase().replace("...", "\u{2026}").replace("colour", "color")
}

/// The key that a kept key stands for now: the one the table of renames says, and then, for a command, the one of `titles` (the commands'
/// titles of today, which only the window knows) that has the same words in the capitals and the spelling of today.
fn current(key: &str, titles: &[&str]) -> String {
    let named = renamed().find(|(old, _)| *old == key).map_or(key, |(_, new)| new);
    let Some(words) = named.strip_prefix("cmd:") else {
        return named.to_string();
    };
    let words = spelled(words);
    match titles.iter().find(|now| spelled(now) == words) {
        Some(now) => format!("cmd:{now}"),
        None => named.to_string(),
    }
}

impl Recent {
    /// The most that are kept.
    pub const MOST: usize = 24;

    /// What the layout that was kept had: cleaned, as it may have been edited by hand, and with the keys that were renamed said anew.
    /// `titles` are the titles of the commands as they are now: a command is kept by its title, and one that was kept in other capitals
    /// is the command that has these.
    pub fn new(saved: &[String], titles: &[&str]) -> Recent {
        let mut recent = Recent::default();
        for key in saved.iter().rev() {
            recent.touch(&current(key, titles));
        }
        recent
    }

    /// The latest first.
    pub fn list(&self) -> &[String] {
        &self.keys
    }

    /// This was picked now: it is the first, wherever it was. Whether anything changed.
    pub fn touch(&mut self, key: &str) -> bool {
        if key.trim().is_empty() || self.keys.first().is_some_and(|first| first == key) {
            return false;
        }
        self.keys.retain(|kept| kept != key);
        self.keys.insert(0, key.to_string());
        self.keys.truncate(Self::MOST);
        true
    }
}

// ---- the match of letters: where a word begins, how well they follow, the quiet fields -------------------------------

/// Whether a match reads as intended: every letter either begins a word or
/// follows the one before it, or the query is a whole piece of the title.
fn firm(title: &str, matched: &[usize]) -> bool {
    let chars: Vec<char> = title.chars().collect();
    let run = matched.windows(2).all(|pair| pair[1] == pair[0] + 1);
    if run && matched.len() >= 3 {
        return true;
    }
    matched.iter().enumerate().all(|(at, &place)| {
        place == 0
            || boundary(chars[place - 1])
            || (at > 0 && matched[at - 1] + 1 == place)
    })
}

/// How the quieter fields (the keywords, the second line) are searched: the
/// query has to begin one of their words, or sit whole inside them. Letters
/// scattered through a long text would otherwise find too much.
fn loose(query: &str, text: &str) -> Option<i32> {
    let wanted: String = query.chars().filter(|ch| !ch.is_whitespace()).collect();
    if wanted.is_empty() {
        return Some(0);
    }
    // Both in the one form and the one case, whole (`fold::lower`, which is what a whole text is made small by: a sigma that ends a word is `ς` in the query and in the text, and the
    // dotted capital is an `i`): the quiet fields are searched as the titles are, so a spelling of a letter finds the other.
    let text = crate::fold::lower(text);
    let wanted = crate::fold::lower(&wanted);
    if text
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| word.starts_with(&wanted))
    {
        return Some(10);
    }
    (wanted.chars().count() >= 3 && text.contains(&wanted)).then_some(4)
}

/// One letter held up to another: the letter as the search compares it (`fold::letter`).
pub(crate) fn lower(ch: char) -> char {
    crate::fold::letter(ch)
}

/// A letter that ends a word for the search: anything that is not a letter or a digit (the palette's word marks take it too).
pub(crate) fn boundary(ch: char) -> bool {
    !ch.is_alphanumeric()
}

/// `fuzzy` for a query and a text that are in the one form already: the places are counted in the characters of the text as it stands.
pub(crate) fn fuzzy_folded(query: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    let wanted: Vec<char> = query
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .map(lower)
        .collect();
    if wanted.is_empty() {
        return Some((0, Vec::new()));
    }
    let chars: Vec<char> = text.chars().collect();
    let folded: Vec<char> = chars.iter().copied().map(lower).collect();
    if folded.len() < wanted.len() {
        return None;
    }

    let mut best: Option<(i32, Vec<usize>)> = None;
    for start in 0..folded.len() {
        if folded[start] != wanted[0] {
            continue;
        }
        // From this start, take each next letter at its earliest place.
        let mut positions = vec![start];
        let mut from = start + 1;
        let mut complete = true;
        for &letter in &wanted[1..] {
            match folded[from.min(folded.len())..].iter().position(|&ch| ch == letter) {
                Some(offset) => {
                    positions.push(from + offset);
                    from += offset + 1;
                }
                None => {
                    complete = false;
                    break;
                }
            }
        }
        if !complete {
            // Later starts only have less text left.
            break;
        }
        let mut score = 0;
        let mut previous: Option<usize> = None;
        for &at in &positions {
            score += 2;
            if at == 0 {
                score += 9;
            } else if boundary(chars[at - 1]) {
                score += 7;
            }
            if let Some(before) = previous {
                if at == before + 1 {
                    score += 6;
                } else {
                    score -= ((at - before - 1) as i32).min(4);
                }
            }
            previous = Some(at);
        }
        if positions[0] == 0 {
            score += 4;
        }
        // A shorter text that matches is the more likely meaning.
        score -= (chars.len() as i32) / 10;
        if best.as_ref().is_none_or(|(top, _)| score > *top) {
            best = Some((score, positions));
        }
    }
    best
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::mutate::thread_cpu_time;

    /// The titles of the commands that the two tests below are about, as the window gives them: this file knows no command.
    /// `Thread` has its capital (`fix6_thread_capital`).
    const TODAY: &[&str] = &["New Thread", "New Thread with\u{2026}", "Add an agent\u{2026}", "Archive task", "New tab", "Rename tab"];

    #[test]
    fn a_pick_under_an_old_title_is_the_pick_of_the_command_that_has_the_new_one_and_is_kept_once() {
        let saved: Vec<String> = ["cmd:New Chat", "history:ls", "cmd:New thread", "cmd:New Thread", "cmd:Archive Task", "cmd:New Tab"].map(String::from).to_vec();
        // Thread has its capital (fix6_thread_capital): both `cmd:New Chat` and `cmd:New thread` resolve to `cmd:New Thread`.
        assert_eq!(Recent::new(&saved, TODAY).list(), ["cmd:New Thread", "history:ls", "cmd:Archive task", "cmd:New tab"]);
        for old in ["cmd:New thread", "cmd:New Thread", "cmd:New Chat"] {
            assert_eq!(current(old, TODAY), "cmd:New Thread", "{old}");
        }
        assert_eq!(current("cmd:New thread with...", TODAY), "cmd:New Thread with\u{2026}");
        assert_eq!(current("cmd:Add a Thread agent...", TODAY), "cmd:Add an agent\u{2026}");
        assert_eq!(current("cmd:Add a Chat Agent...", TODAY), "cmd:Add an agent\u{2026}");
        // A key that is a title of today is left as it was, and so is one that looks like an old one.
        assert_eq!(current("cmd:New tab", TODAY), "cmd:New tab");
        assert_eq!(current("cmd:New Chats", TODAY), "cmd:New Chats");
    }

    #[test]
    fn a_pick_kept_in_other_capitals_is_the_pick_of_the_title_that_has_the_same_words() {
        // Every title was once Title Case, and what was picked lately was kept by it: the same words in any capitals are the same command.
        assert_eq!(current("cmd:Rename Tab", TODAY), "cmd:Rename tab");
        assert_eq!(current("cmd:RENAME TAB", TODAY), "cmd:Rename tab");
        assert_eq!(current("cmd:Rename tab", TODAY), "cmd:Rename tab");
        // What is no command's title is kept as it was, in its own capitals, and a key of another kind is never read as a title.
        assert_eq!(current("cmd:Nothing Like It", TODAY), "cmd:Nothing Like It");
        assert_eq!(current("history:Rename Tab", TODAY), "history:Rename Tab");
    }

    #[test]
    fn a_pick_kept_with_three_dots_or_the_old_spelling_of_a_colour_is_the_pick_of_the_title_that_has_the_one_mark_and_the_new_spelling() {
        let today = ["Change theme\u{2026}", "Use color file icons", "Rename tab"];
        assert_eq!(current("cmd:Change theme...", &today), "cmd:Change theme\u{2026}");
        assert_eq!(current("cmd:Change Theme...", &today), "cmd:Change theme\u{2026}");
        assert_eq!(current("cmd:Use colour file icons", &today), "cmd:Use color file icons");
        assert_eq!(current("cmd:Use Colour File Icons", &today), "cmd:Use color file icons");
        // Three dots in the middle of a title are not the mark and a title that is not there stays as it was.
        assert_eq!(current("cmd:Change...theme", &today), "cmd:Change...theme");
        assert_eq!(current("cmd:Use colour file icon", &today), "cmd:Use colour file icon");
    }

    fn titles(query: &str, all: &[&str]) -> Vec<String> {
        let ranked = rank(query, all.iter().map(|title| Cand { title, detail: "", keywords: "" }), usize::MAX);
        ranked.best.iter().map(|found| all[found.at].to_string()).collect()
    }

    #[test]
    fn a_prefix_narrows_and_the_rest_is_what_is_looked_for() {
        assert_eq!(split("card"), (Narrow::All, "card"));
        assert_eq!(split("> new tab"), (Narrow::Commands, "new tab"));
        assert_eq!(split(">new"), (Narrow::Commands, "new"));
        assert_eq!(split("@ claude"), (Narrow::Agents, "claude"));
        assert_eq!(split("#build"), (Narrow::Tabs, "build"));
        assert_eq!(split("/card.rs"), (Narrow::Files, "card.rs"));
        assert_eq!(split("!git st"), (Narrow::History, "git st"));
        assert_eq!(split("\"lockfile cache"), (Narrow::Words, "lockfile cache"));
        assert_eq!(split("%fn main"), (Narrow::Text, "fn main"));
        // Nothing after it is the whole list of its kind.
        assert_eq!(split("/"), (Narrow::Files, ""));
        assert_eq!(split("  !"), (Narrow::History, ""));
        // Spaces before it do not matter; only the first character counts.
        assert_eq!(split("  >x"), (Narrow::Commands, "x"));
        assert_eq!(split("a>b"), (Narrow::All, "a>b"));
        assert_eq!(split(""), (Narrow::All, ""));
        // `?` alone is the help; `?` before words is only a question mark.
        assert_eq!(split("?"), (Narrow::Help, ""));
        assert_eq!(split(" ? "), (Narrow::Help, ""));
        assert_eq!(split("?why"), (Narrow::All, "?why"));
        // Every prefix that is typed is the one that the kind says.
        for narrow in Narrow::PREFIXED {
            let typed = format!("{}x", narrow.prefix().unwrap());
            assert_eq!(split(&typed), (narrow, "x"));
        }
    }

    #[test]
    fn the_prefix_of_the_words_is_one_character_that_no_other_prefix_has_and_it_has_no_chip() {
        let marks: Vec<char> = Narrow::PREFIXED.iter().filter_map(|narrow| narrow.prefix()).collect();
        assert_eq!(marks.len(), Narrow::PREFIXED.len());
        let mut once = marks.clone();
        once.sort();
        once.dedup();
        assert_eq!(once.len(), marks.len(), "{marks:?}: two prefixes are one character");
        assert!(!marks.contains(&'?'), "`?` is the help");
        // Only the words of the Threads and the text of the files (b1620: `%`) are left out of the chips under the field: nothing of them is
        // shown before a person types, and a seventh chip does not fit the narrowest card.
        let chips: Vec<Narrow> = Narrow::PREFIXED.into_iter().filter(|narrow| narrow.has_chip()).collect();
        assert_eq!(chips, [Narrow::Commands, Narrow::Agents, Narrow::Tabs, Narrow::Files, Narrow::History]);
        // It says what it is for in the line that the help gives it.
        assert_eq!(Narrow::Words.name(), "Words in Threads");
        assert_eq!(Narrow::Words.slug(), "words");
        assert!(Narrow::Words.about().contains("Threads"));
        // It wants the words and nothing else.
        for kind in [Kind::Agent, Kind::Command, Kind::Session, Kind::File, Kind::History, Kind::Tab] {
            assert!(!Narrow::Words.wants(kind), "{kind:?}");
        }
        assert!(Narrow::Words.wants(Kind::Words));
    }

    #[test]
    fn the_prefix_of_the_text_in_files_is_a_percent_sign_that_has_no_chip_and_no_kind_of_row() {
        assert_eq!(Narrow::Text.prefix(), Some('%'));
        // Mended to the new fact: the tasks of assistants (`=`) stand after it in the help, so it is the last but one and no longer the last.
        assert_eq!(Narrow::PREFIXED[Narrow::PREFIXED.len() - 2], Narrow::Text, "the help lists it after the others, the tasks of assistants excepted");
        assert!(!Narrow::Text.has_chip());
        assert_eq!((Narrow::Text.name(), Narrow::Text.slug()), ("Text in files", "text"));
        assert!(Narrow::Text.about().contains("files"));
        // The lines of the files are rows of their own (`palette/text_look.rs`), found when the words rest: no kind of the list is one.
        for kind in [Kind::Agent, Kind::Command, Kind::Computer, Kind::Setup, Kind::Tab, Kind::Pane, Kind::Project, Kind::Session, Kind::File, Kind::History, Kind::Words] {
            assert!(!Narrow::Text.wants(kind), "{kind:?}");
        }
        assert_eq!(split("% two words"), (Narrow::Text, "two words"));
        assert_eq!(split("%"), (Narrow::Text, ""), "nothing after it is the prompt to type words");
        assert_eq!(split("100% sure"), (Narrow::All, "100% sure"), "only the first character narrows");
    }

    #[test]
    fn the_prefix_of_the_tasks_of_assistants_is_an_equals_sign_that_has_no_chip_and_no_kind_of_row() {
        assert_eq!(Narrow::Tasks.prefix(), Some('='));
        assert_eq!(Narrow::PREFIXED.last(), Some(&Narrow::Tasks), "the help lists it last");
        assert!(!Narrow::Tasks.has_chip() && !Narrow::chips().any(|narrow| narrow == Narrow::Tasks));
        assert_eq!(Narrow::Tasks.slug(), "tasks");
        assert!(!Narrow::Tasks.name().is_empty() && !Narrow::Tasks.about().is_empty());
        // The rows of a look through the tasks are rows of their own (`palette/task_look.rs`): no kind of the list is one.
        for kind in [Kind::Agent, Kind::Command, Kind::Computer, Kind::Setup, Kind::Tab, Kind::Pane, Kind::Project, Kind::Session, Kind::File, Kind::History, Kind::Words] {
            assert!(!Narrow::Tasks.wants(kind), "{kind:?}");
        }
        assert_eq!(split("=@helper deploy"), (Narrow::Tasks, "@helper deploy"));
        assert_eq!(split("  = deploy"), (Narrow::Tasks, "deploy"));
        assert_eq!(split("="), (Narrow::Tasks, ""), "nothing after it is the prompt to type words");
        assert_eq!(split("a=b"), (Narrow::All, "a=b"), "only the first character narrows");
        // It is not on the ring of Command-] and Command-[: a key from it goes to the whole list.
        assert_eq!(Narrow::Tasks.next_filter(true), Narrow::All);
    }

    #[test]
    fn each_prefix_is_a_set_of_kinds_and_every_kind_has_one() {
        let kinds = [
            Kind::Agent, Kind::Command, Kind::Computer, Kind::Setup, Kind::Tab, Kind::Pane, Kind::Project, Kind::Session, Kind::File, Kind::History,
            Kind::Words,
        ];
        for kind in kinds {
            // A kind is in the prefix it names, and in no other.
            let owners: Vec<Narrow> = Narrow::PREFIXED.into_iter().filter(|narrow| narrow.wants(kind)).collect();
            assert_eq!(owners, [kind.narrow()], "{kind:?}");
            assert!(Narrow::All.wants(kind) && !Narrow::Help.wants(kind));
        }
        assert!(Narrow::Agents.wants(Kind::Session) && Narrow::Tabs.wants(Kind::Project) && Narrow::Tabs.wants(Kind::Pane) && Narrow::Commands.wants(Kind::Setup));
    }

    #[test]
    fn exact_prefix_word_run_and_scatter_each_stand_above_the_next() {
        let all = ["Reopen", "Open Quickly", "Open", "Go Open", "Compose Nicely", "Opening"];
        let found = titles("open", &all);
        assert_eq!(found[0], "Open", "{found:?}");
        // The beginning of a title: the shorter first (a shorter text is the likelier meaning), then the word that begins.
        assert_eq!(&found[1..3], ["Opening", "Open Quickly"]);
        assert_eq!(found[3], "Go Open");
        // A run in the middle of a word is still a run, below the words and above letters strewn.
        assert_eq!(found[4], "Reopen");
        // The letters o, p, e, n in order are in "Compose Nicely" too: found, and after all the others.
        assert_eq!(found.len(), 6, "{found:?}");
        assert_eq!(found[5], "Compose Nicely");
        // Letters strewn only: found, but last.
        let strewn = titles("opn", &["Compose Nicely", "Open"]);
        assert_eq!(strewn, ["Open", "Compose Nicely"]);
    }

    #[test]
    fn case_does_not_matter_and_letters_of_other_alphabets_are_letters() {
        assert_eq!(titles("CLAUDE", &["claude code", "Cursor"]), ["claude code"]);
        assert_eq!(titles("claude", &["CLAUDE CODE"]), ["CLAUDE CODE"]);
        // Cyrillic: the same rules, and the same score as the old function gave.
        assert_eq!(titles("клод", &["Код", "Клод Код", "клод"]), ["клод", "Клод Код"]);
        assert_eq!(titles("КОД", &["Клод Код", "код"]), ["код", "Клод Код"]);
        // Accents are letters of their own: `e` does not find `é`, as before.
        assert!(titles("cafe", &["Café"]).is_empty());
        assert_eq!(titles("café", &["Cafe", "Café au lait"]), ["Café au lait"]);
        // A letter that lower-cases to ASCII (the Kelvin sign) is scored as the old function scored it.
        assert_eq!(titles("kelvin", &["\u{212a}elvin"]), ["\u{212a}elvin"]);
    }

    #[test]
    fn the_words_of_the_second_line_and_the_keywords_find_what_the_title_does_not() {
        let cands = [
            Cand { title: "Rename Tab", detail: "", keywords: "name title label" },
            Cand { title: "cursio", detail: "my-project", keywords: "go to switch tab 1" },
            Cand { title: "billing", detail: "", keywords: "" },
        ];
        let by = |query: &str| -> Vec<usize> { rank(query, cands.iter().copied(), usize::MAX).best.iter().map(|found| found.at).collect() };
        assert_eq!(by("label"), [0]);
        assert_eq!(by("project"), [1]);
        // A title beats the keywords: "tab" is in the title of the first and in the words of the second.
        assert_eq!(by("tab"), [0, 1]);
        assert!(by("zzz").is_empty());
        // Two letters scattered across a long second line do not find it.
        assert!(by("mj").is_empty());
        // Whether it was the title that matched is told, for the letters that are drawn.
        let ranked = rank("tab", cands.iter().copied(), usize::MAX);
        assert_eq!(ranked.best.iter().map(|found| found.in_title).collect::<Vec<_>>(), [true, false]);
    }

    #[test]
    fn of_two_that_are_as_good_the_one_that_comes_first_in_the_list_comes_first() {
        // The lists are newest first: this is a tie by recency.
        let all = ["git status", "git status", "git stash", "git status"];
        let ranked = rank("gst", all.iter().map(|title| Cand { title, detail: "", keywords: "" }), usize::MAX);
        let ats: Vec<usize> = ranked.best.iter().map(|found| found.at).collect();
        assert_eq!(ats, [2, 0, 1, 3], "a shorter text is the likelier meaning; equal ones keep the order given");
        // The same text, equal in every way, keeps the order given.
        let same = ["alpha", "alpha", "alpha"];
        let ranked = rank("alp", same.iter().map(|title| Cand { title, detail: "", keywords: "" }), 2);
        assert_eq!(ranked.best.iter().map(|found| found.at).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(ranked.total, 3);
    }

    #[test]
    fn nothing_to_look_for_is_all_of_them_in_the_order_given() {
        let all = ["b", "a", "c"];
        let ranked = rank("  ", all.iter().map(|title| Cand { title, detail: "", keywords: "" }), 2);
        assert_eq!((ranked.total, ranked.best.iter().map(|found| found.at).collect::<Vec<_>>()), (3, vec![0, 1]));
        assert_eq!(rank("x", std::iter::empty(), 5).total, 0);
        assert!(rank("a", all.iter().map(|title| Cand { title, detail: "", keywords: "" }), 0).best.is_empty());
    }

    /// What the old function (`fuzzy_folded` and `firm`, with places that are counted in chars) says of a query in a text, both in the one form as the
    /// window's `fuzzy` holds them before it looks: the score that `Wanted` is held up against.
    fn by_the_old_function(query: &str, text: &str) -> Option<(i32, bool)> {
        let (query, text) = (crate::fold::form(query), crate::fold::form(text));
        fuzzy_folded(&query, &text).map(|(score, positions)| (score, firm(&text, &positions)))
    }

    #[test]
    fn the_quick_score_is_the_score_of_the_old_function() {
        // Texts and queries made of what paths, titles and commands are made of; and a few that are not ASCII.
        let alphabet: Vec<char> = "abcdeAB_-. /xyz09".chars().collect();
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = move |most: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % most
        };
        let mut checked = 0;
        for _ in 0..4000 {
            let text: String = (0..1 + next(40)).map(|_| alphabet[next(alphabet.len())]).collect();
            let query: String = (0..1 + next(5)).map(|_| alphabet[next(alphabet.len())]).collect();
            let old = by_the_old_function(&query, &text);
            assert_eq!(Wanted::new(&query).score(&text), old, "query {query:?} in {text:?}");
            checked += old.is_some() as usize;
        }
        assert!(checked > 300, "the generator must find things to compare: {checked}");
        for (query, text) in [("клод", "Клод Код"), ("kel", "\u{212a}elvin"), ("é", "Café"), ("a b", "a-b"), ("", "x"), ("long query here", "x")] {
            let old = by_the_old_function(query, text);
            assert_eq!(Wanted::new(query).score(text), old, "query {query:?} in {text:?}");
        }
    }

    #[test]
    fn a_file_is_found_by_its_name_above_its_folders_and_by_letters_along_both() {
        let paths: Vec<String> = [
            "docs/card-design.md",
            "src/workspace/card.rs",
            "src/card/mod.rs",
            "src/cards.rs",
            "README.md",
            "src/workspace/files_panel.rs",
            "tests/cardinal.rs",
        ]
        .map(String::from)
        .to_vec();
        let found = |query: &str| -> Vec<&str> { rank_paths(query, &paths, usize::MAX).best.iter().map(|m| paths[m.at].as_str()).collect() };
        // The name, whole, is first; then the names that begin with it, the shorter path first.
        let by_card = found("card");
        assert_eq!(&by_card[..2], ["src/workspace/card.rs", "src/cards.rs"], "{by_card:?}");
        assert!(by_card.contains(&"src/card/mod.rs") && by_card.contains(&"docs/card-design.md"), "{by_card:?}");
        // A file name with its dot is the name.
        assert_eq!(found("card.rs")[0], "src/workspace/card.rs");
        // Letters along the folders and the name: `wsc` is src/workspace/card.rs, and nothing in the names only.
        assert_eq!(found("wsc")[0], "src/workspace/card.rs");
        assert!(!found("wsc").contains(&"README.md"));
        // A path as it is typed, with its slash.
        assert_eq!(found("workspace/card")[0], "src/workspace/card.rs");
        assert_eq!(found("readme"), ["README.md"]);
        assert!(found("zzzz").is_empty());
        // Whether it was the name that matched, for the letters that are shown in it.
        let ranked = rank_paths("card", &paths, 3);
        assert!(ranked.best[0].in_title);
        let folders = rank_paths("workspace/card", &paths, 1);
        assert!(!folders.best[0].in_title);
    }

    #[test]
    fn commands_that_were_run_are_found_newest_first_among_equals() {
        let lines: Vec<String> = ["cargo test", "git status", "cargo build --release", "git stash", "cargo test"].map(String::from).to_vec();
        let ats = |query: &str| -> Vec<usize> { rank_lines(query, &lines, usize::MAX).best.iter().map(|m| m.at).collect() };
        assert_eq!(ats("cargo test"), [0, 4]);
        // "git stash" is shorter than "git status", and a shorter text is the likelier meaning.
        assert_eq!(ats("gs")[..2], [3, 1]);
        assert_eq!(ats("cbr"), [2]);
        assert_eq!(ats("").len(), 5);
        // Three of the five have a c in them; only the best two are kept, and the count says how many there were.
        let few = rank_lines("c", &lines, 2);
        assert_eq!((few.total, few.best.len()), (3, 2));
    }

    #[test]
    fn a_group_gets_what_the_state_of_the_list_gives_it_and_says_how_many_more_there_are() {
        assert_eq!(most_rows(Kind::File, How::Typed), 3);
        assert_eq!(most_rows(Kind::Tab, How::Typed), 3);
        // Nothing typed: the tabs and sessions at hand are a few; the other lists were always whole.
        assert_eq!((most_rows(Kind::Tab, How::Empty), most_rows(Kind::Session, How::Empty)), (4, 3));
        assert_eq!(most_rows(Kind::Command, How::Empty), usize::MAX);
        assert_eq!(more_title(Kind::File, 124), "124 more files");
        assert_eq!(more_title(Kind::Session, 1), "1 more session");
        assert_eq!(more_title(Kind::History, 2), "2 more history lines");
        // The words of the Threads: eight rows, one for each Thread, and the rest as a line of Threads.
        assert_eq!((most_rows(Kind::Words, How::Typed), most_rows(Kind::Words, How::Empty)), (8, usize::MAX));
        assert_eq!((more_title(Kind::Words, 1), more_title(Kind::Words, 4)), ("1 more Thread".to_string(), "4 more Threads".to_string()));
        // The groups of a typed query: the best match first; of two as good, the kind that comes first.
        let mut tops = [(Kind::File, 230), (Kind::Tab, 260), (Kind::Agent, 230), (Kind::History, 40)];
        order_groups(&mut tops);
        assert_eq!(tops.map(|(kind, _)| kind), [Kind::Tab, Kind::Agent, Kind::File, Kind::History]);
        // Nothing typed lists what is at hand first, and not the files, which are looked for.
        assert_eq!(EMPTY_ORDER[..2], [Kind::Tab, Kind::Session]);
        assert!(!EMPTY_ORDER.contains(&Kind::File) && !EMPTY_ORDER.contains(&Kind::History));
        // Every kind that goes in a narrowed list comes back to its prefix by the row that stands for the rest.
        assert_eq!(Kind::File.narrow().prefix(), Some('/'));
        assert_eq!(Kind::Session.narrow().prefix(), Some('@'));
        assert_eq!(Kind::Words.narrow().prefix(), Some('"'));
    }

    #[test]
    fn what_was_picked_is_kept_newest_first_once_and_not_many() {
        let mut recent = Recent::default();
        assert!(recent.touch("cmd:New Tab"));
        assert!(recent.touch("file:/p/a.rs"));
        assert!(recent.touch("history:ls"));
        assert_eq!(recent.list(), ["history:ls", "file:/p/a.rs", "cmd:New Tab"]);
        // Picked again, it moves to the front and is not there twice; the one in front changes nothing.
        assert!(recent.touch("cmd:New Tab"));
        assert!(!recent.touch("cmd:New Tab"));
        assert_eq!(recent.list(), ["cmd:New Tab", "history:ls", "file:/p/a.rs"]);
        // Nothing, and spaces, are not kept.
        assert!(!recent.touch("") && !recent.touch("  "));
        // Not many: the oldest go.
        for n in 0..100 {
            recent.touch(&format!("file:/p/{n}"));
        }
        assert_eq!(recent.list().len(), Recent::MOST);
        assert_eq!(recent.list()[0], "file:/p/99");
        assert!(!recent.list().iter().any(|key| key == "cmd:New Tab"));
        // What a layout that was kept (or edited by hand) says is taken as it is, cleaned: the order stays, once each, not many.
        let saved: Vec<String> = ["a", "b", "", "a", "c"].iter().map(|key| key.to_string()).collect();
        assert_eq!(Recent::new(&saved, &[]).list(), ["a", "b", "c"].map(String::from));
        let many: Vec<String> = (0..60).map(|n| format!("k{n}")).collect();
        let kept = Recent::new(&many, &[]);
        assert_eq!(kept.list().len(), Recent::MOST);
        assert_eq!(kept.list()[0], "k0");
        // Saved and read again it is the same.
        assert_eq!(Recent::new(kept.list(), &[]), kept);
    }

    /// Paths as a project has them: crates, folders, files of a few words each.
    fn many_paths(count: usize) -> Vec<String> {
        let words = ["workspace", "card", "files", "panel", "session", "palette", "theme", "chat", "rail", "tabs", "sidebar", "thumb", "far"];
        let mut seed: u64 = 7;
        let mut next = move |most: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % most
        };
        let mut paths: Vec<String> = (0..count)
            .map(|n| {
                format!(
                    "crates/{}_{}/src/{}/{}_{}.rs",
                    words[next(words.len())],
                    next(40),
                    words[next(words.len())],
                    words[next(words.len())],
                    n
                )
            })
            .collect();
        paths.sort_unstable();
        paths
    }

    #[test]
    fn fifty_thousand_files_and_five_thousand_commands_are_searched_in_a_few_milliseconds() {
        let paths = many_paths(50_000);
        let small_paths = &paths[..5_000];
        let lines: Vec<String> = (0..5_000).map(|n| format!("cargo test --release --features offscreen palette_{n} && git status")).collect();
        let small_lines = &lines[..500];
        // Measure each 10x larger corpus against its 1/10th baseline in paired runs on the same thread. A linear scan over 10x
        // more items scales by ~10x regardless of opt-level, whereas a quadratic scan scales by ~100x. Both are read on the thread's own
        // CPU clock and not on the wall's: when the machine has more to run than cores (the gate's ten processes beside a build) the
        // short run fits in one slice of the scheduler and the long one is cut into many, so their wall times are no longer in the
        // ratio of their work (48.5x and 54.7x for a linear scan at a load of 45 on ten cores).
        let paired_ratio = |small_work: &dyn Fn() -> usize, full_work: &dyn Fn() -> usize| -> (std::time::Duration, f64, usize) {
            let mut fastest = std::time::Duration::MAX;
            let mut best_ratio = f64::INFINITY;
            let mut total = 0;
            for _ in 0..3 {
                let small_start = thread_cpu_time();
                let _ = std::hint::black_box(small_work());
                let small_took = thread_cpu_time().saturating_sub(small_start).max(std::time::Duration::from_nanos(1));

                let start = thread_cpu_time();
                total = full_work();
                let took = thread_cpu_time().saturating_sub(start);
                fastest = fastest.min(took);
                best_ratio = best_ratio.min(took.as_secs_f64() / small_took.as_secs_f64());
            }
            (fastest, best_ratio, total)
        };
        let mut report = String::new();
        for query in ["c", "wsc", "palette", "workspace/card_1", "zzzq"] {
            let (took, ratio, total) = paired_ratio(
                &|| rank_paths(query, small_paths, 3).total,
                &|| rank_paths(query, &paths, 3).total,
            );
            report.push_str(&format!("{query:?}: {total} files in {:.1} ms ({ratio:.1}x vs 5k); ", took.as_secs_f64() * 1000.0));
            assert!(
                ratio < 45.0,
                "{query:?} scaled by {ratio:.1}x from 5,000 to 50,000 files ({took:?}): expected linear (~10x), not quadratic (~100x)"
            );
        }
        for query in ["c", "git st", "cargo palette_49", "zzzq"] {
            let (took, ratio, total) = paired_ratio(
                &|| rank_lines(query, small_lines, 3).total,
                &|| rank_lines(query, &lines, 3).total,
            );
            report.push_str(&format!("{query:?}: {total} commands in {:.1} ms ({ratio:.1}x vs 500); ", took.as_secs_f64() * 1000.0));
            assert!(
                ratio < 45.0,
                "{query:?} scaled by {ratio:.1}x from 500 to 5,000 commands ({took:?}): expected linear (~10x), not quadratic (~100x)"
            );
        }
        eprintln!("goto search: {report}");
        // And it finds the right ones among them.
        let found = rank_paths("workspace_3/files", &paths, 3);
        assert!(found.total > 0 && found.best.len() <= 3);
        assert!(found.best.iter().all(|m| paths[m.at].contains("workspace_3")));
    }
}

#[cfg(test)]
mod rank_tests;

#[cfg(test)]
mod words_tests;

#[cfg(test)]
mod length_tests;

#[cfg(test)]
mod text_folding_windows_tests;

// A query of several words finds the row that has them all, in any order (`tab new` is `New tab`).
#[cfg(test)]
mod terms_tests;

#[cfg(test)]
mod path_order_tests;

#[cfg(test)]
mod ascii_tests;

// The same keys on the other layout: what a query finds that was typed with the Russian layout on, and what it does not do to an English one.
#[cfg(test)]
mod layout_tests;
