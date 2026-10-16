//! What a tab knows about itself, as data and as words, with no window and no system call in it: the branch its folder is
//! on and how dirty it is, the ports its programs listen on, the pull request of its branch, and the last thing its agent
//! said. Where each is found is elsewhere (`procinfo` for ports, `disk` for what git says, the window's `tab_facts` for
//! when to ask); here is what they are, how they are read out of what the system and git print, when a look is due, and
//! how they are put in words at three sizes: a chip (`fix-login ●3`), a line (`fix-login ●3 · :3000 · "Done"`) and a
//! card (one row for each).

use crate::wire::AgentState;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// ---- the facts ----------------------------------------------------------------------------------------------------

/// The branch a folder is on, and how it stands.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Branch {
    /// Its name; the first letters of the commit when `detached`.
    pub name: String,
    /// How many files differ from the last commit (changed, staged, unmerged or new to git).
    pub dirty: u32,
    pub ahead: u32,
    pub behind: u32,
    /// HEAD is on a commit and not on a branch.
    pub detached: bool,
    /// It is the branch the project's remote calls its own (`main`, mostly).
    pub is_default: bool,
}

/// How a pull request stands. Nothing builds one yet (see `Facts::pr`): the words are here for what will fill the slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum PrState {
    Open,
    Draft,
    Merged,
    Closed,
}

/// What a pull request's checks add up to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Checks {
    Passing,
    Failing,
    Pending,
    /// It has none.
    Absent,
    Unknown,
}

/// The pull request of a branch. A slot: nothing fills it yet (see `Facts::pr`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrFact {
    pub number: u32,
    pub state: PrState,
    pub checks: Checks,
}

/// The last word of an agent in the tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    /// The first sentence of it, with the markdown taken off (`first_sentence`).
    pub text: String,
    /// Who said it: the agent's name.
    pub who: String,
    /// When, in seconds since the epoch; none when that is not known.
    pub at: Option<u64>,
}

/// Everything a tab says of itself. A fact that is not known is `None` or empty, and is not shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub branch: Option<Branch>,
    /// What the programs of its panes listen on, sorted, once each.
    pub ports: Vec<u16>,
    /// Not filled by this build: `gitops::gh::pr_for_branch(root)` is what would, with the poll policy of `gitops`.
    pub pr: Option<PrFact>,
    pub last: Option<Last>,
    /// What the tab does or waits for just now, in words and in the tone of how it stands (`state_line`). Only a card has it, and the
    /// window fills it when the card opens: the sidebar's row says the same under the tab's name, so a line of facts never does.
    pub state: Option<(String, Tone)>,
}

impl Facts {
    pub fn is_empty(&self) -> bool {
        self.branch.is_none() && self.ports.is_empty() && self.pr.is_none() && self.last.is_none() && self.state.is_none()
    }

    /// What is left of it when only the facts in `shown` are wanted.
    pub fn only(&self, shown: Shown) -> Facts {
        Facts {
            branch: self.branch.clone().filter(|_| shown.branch),
            ports: if shown.ports { self.ports.clone() } else { Vec::new() },
            pr: self.pr.filter(|_| shown.pr),
            last: self.last.clone().filter(|_| shown.last),
            state: None,
        }
    }
}

// ---- which are shown ----------------------------------------------------------------------------------------------

/// One of the four.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Branch,
    Ports,
    Pr,
    Last,
}

impl Fact {
    pub const ALL: [Fact; 4] = [Fact::Branch, Fact::Ports, Fact::Pr, Fact::Last];

    /// The word the config has for it (`tab_facts = ["branch", "ports", "last"]`).
    pub fn word(self) -> &'static str {
        match self {
            Fact::Branch => "branch",
            Fact::Ports => "ports",
            Fact::Pr => "pr",
            Fact::Last => "last",
        }
    }
}

/// Which facts a place shows: the config's `tab_facts` for the sidebar. Without the key, the branch and the last
/// message: the two that say where the work is and where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Shown {
    pub branch: bool,
    pub ports: bool,
    pub pr: bool,
    pub last: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Shown { branch: true, ports: false, pr: false, last: true }
    }
}

impl TryFrom<Vec<String>> for Shown {
    type Error = String;

    /// The words of the config. A word that is none of the four is a mistake of the file, as a wrong word of any other
    /// setting is, and is said so.
    fn try_from(words: Vec<String>) -> Result<Self, String> {
        let mut shown = Shown::none();
        for word in &words {
            match Fact::ALL.into_iter().find(|fact| fact.word() == word.trim().to_ascii_lowercase()) {
                Some(fact) => shown = shown.with(fact, true),
                None => return Err(format!("tab_facts has \"{word}\", which is none of \"branch\", \"ports\", \"pr\", \"last\"")),
            }
        }
        Ok(shown)
    }
}

impl Shown {
    pub fn none() -> Shown {
        Shown { branch: false, ports: false, pr: false, last: false }
    }

    #[cfg(test)]
    pub fn all() -> Shown {
        Shown { branch: true, ports: true, pr: true, last: true }
    }

    pub fn has(self, fact: Fact) -> bool {
        match fact {
            Fact::Branch => self.branch,
            Fact::Ports => self.ports,
            Fact::Pr => self.pr,
            Fact::Last => self.last,
        }
    }

    pub fn with(mut self, fact: Fact, on: bool) -> Shown {
        match fact {
            Fact::Branch => self.branch = on,
            Fact::Ports => self.ports = on,
            Fact::Pr => self.pr = on,
            Fact::Last => self.last = on,
        }
        self
    }

    /// The words the file has for them, in the order of `Fact::ALL`.
    pub fn words(self) -> Vec<&'static str> {
        Fact::ALL.into_iter().filter(|fact| self.has(*fact)).map(Fact::word).collect()
    }
}

// ---- words --------------------------------------------------------------------------------------------------------

/// How a piece of a line is set: calm, the colour of the text's quiet, except the two that matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Calm,
    /// The dot of a branch that has changes.
    Dirty,
    /// A pull request whose checks fail, or an agent that stopped with an error.
    Failing,
    /// What waits for the person: the question an agent asks, in the colour of what can be acted on now.
    Waiting,
}

/// A part of a line, with how it is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub tone: Tone,
}

impl Piece {
    fn calm(text: impl Into<String>) -> Piece {
        Piece { text: text.into(), tone: Tone::Calm }
    }
}

/// The pieces as one string, for a probe and for a test.
pub fn plain(pieces: &[Piece]) -> String {
    pieces.iter().map(|piece| piece.text.as_str()).collect()
}

/// What stands between two facts of a line.
const SEP: &str = " \u{b7} ";
/// The dot before the number of changed files.
const DOT: &str = "\u{25cf}";
const ELLIPSIS: char = '\u{2026}';
/// The most ports a line names; the others are counted.
pub const PORTS_SHOWN: usize = 3;
/// The least room a last message is cut down to: with less, it is left out instead.
const LEAST_LAST: usize = 12;

/// `text` at most `most` characters long, cut at the end with a `…`.
pub fn cut_chars(text: &str, most: usize) -> String {
    let count = text.chars().count();
    if count <= most {
        return text.to_string();
    }
    if most == 0 {
        return String::new();
    }
    let mut cut: String = text.chars().take(most - 1).collect();
    cut.truncate(cut.trim_end().len());
    cut.push(ELLIPSIS);
    cut
}

/// `text` at most `most` characters long, cut in the middle with a `…`: the end of a branch name (`login-form`) is as
/// telling as its start (`feature/`), and a cut at the end loses that one.
pub fn cut_middle(text: &str, most: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= most {
        return text.to_string();
    }
    match most {
        0 => String::new(),
        1 => ELLIPSIS.to_string(),
        _ => {
            let keep = most - 1;
            let (head, tail) = (keep.div_ceil(2), keep / 2);
            let mut out: String = chars[..head].iter().collect();
            out.push(ELLIPSIS);
            out.extend(&chars[chars.len() - tail..]);
            out
        }
    }
}

/// The ports as a line names them: `:3000 :5173 :8080 +2`.
pub fn ports_text(ports: &[u16]) -> String {
    let mut sorted = ports.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut out: Vec<String> = sorted.iter().take(PORTS_SHOWN).map(|port| format!(":{port}")).collect();
    if sorted.len() > PORTS_SHOWN {
        out.push(format!("+{}", sorted.len() - PORTS_SHOWN));
    }
    out.join(" ")
}

/// The branch as a chip says it: `main`, `fix-login ●3`, `@a1b2c3d` on a commit. The name is cut in the middle so that
/// all of it fits `room` characters.
pub fn chip(branch: &Branch, room: usize) -> Vec<Piece> {
    let mark = if branch.detached { "@" } else { "" };
    // Three letters of the name are worth more than the count: when there is not room for both, the count goes.
    let dirty = (branch.dirty > 0)
        .then(|| format!("{DOT}{}", branch.dirty))
        .filter(|dirty| room > mark.chars().count() + 3 + dirty.chars().count());
    let spent = mark.chars().count() + dirty.as_ref().map_or(0, |dirty| dirty.chars().count() + 1);
    let name = cut_middle(&branch.name, room.saturating_sub(spent).max(3));
    let mut pieces = vec![Piece::calm(format!("{mark}{name}"))];
    if let Some(dirty) = dirty {
        pieces.push(Piece::calm(" "));
        pieces.push(Piece { text: dirty, tone: Tone::Dirty });
    }
    pieces
}

/// How far a branch is from its upstream: `↑2↓1`, nothing when it is level.
fn distance(branch: &Branch) -> String {
    let mut out = String::new();
    if branch.ahead > 0 {
        out.push_str(&format!("\u{2191}{}", branch.ahead));
    }
    if branch.behind > 0 {
        out.push_str(&format!("\u{2193}{}", branch.behind));
    }
    out
}

/// A pull request as a line says it: `#42`, `#42 draft`, `#42 merged`, and after it what its checks come to (`✓`,
/// `✗`, `…`); the `✗` is the one colour a pull request gets.
fn pr_pieces(pr: &PrFact) -> Vec<Piece> {
    let state = match pr.state {
        PrState::Open => "",
        PrState::Draft => " draft",
        PrState::Merged => " merged",
        PrState::Closed => " closed",
    };
    let mut pieces = vec![Piece::calm(format!("#{}{state}", pr.number))];
    match pr.checks {
        Checks::Passing => pieces.push(Piece::calm(" \u{2713}")),
        Checks::Failing => pieces.push(Piece { text: " \u{2717}".to_string(), tone: Tone::Failing }),
        Checks::Pending => pieces.push(Piece::calm(format!(" {ELLIPSIS}"))),
        Checks::Absent | Checks::Unknown => {}
    }
    pieces
}

fn length(pieces: &[Piece]) -> usize {
    pieces.iter().map(|piece| piece.text.chars().count()).sum()
}

/// The facts of a tab in one line that is at most `room` characters long, calm but for the dirty dot and a failing pull
/// request: `fix-login ●3 ↑1 · :3000 · "Done: tests pass"`. What has to give does so in an order: the last message is
/// cut, and left out when what is left of it is not worth a line; then the ports, then the pull request; the name of
/// the branch is cut in the middle last. Nothing known (or nothing wanted) is an empty line.
pub fn line(facts: &Facts, shown: Shown, room: usize) -> Vec<Piece> {
    let facts = facts.only(shown);
    let branch = |room: usize| -> Option<Vec<Piece>> {
        let branch = facts.branch.as_ref()?;
        let away = distance(branch);
        // A space and the arrows go after the name, which is cut for them.
        let spared = if away.is_empty() { 0 } else { away.chars().count() + 1 };
        let mut pieces = chip(branch, room.saturating_sub(spared));
        if !away.is_empty() {
            pieces.push(Piece::calm(format!(" {away}")));
        }
        Some(pieces)
    };
    let pr = facts.pr.as_ref().map(pr_pieces);
    let ports = (!facts.ports.is_empty()).then(|| vec![Piece::calm(ports_text(&facts.ports))]);
    let sep = SEP.chars().count();
    // What goes in, in the order it is said; each part with whether it is left out when the room runs short, last first.
    let fixed = |keep_ports: bool, keep_pr: bool| -> Vec<Vec<Piece>> {
        let mut parts: Vec<Vec<Piece>> = Vec::new();
        parts.extend(branch(room));
        if keep_pr {
            parts.extend(pr.clone());
        }
        if keep_ports {
            parts.extend(ports.clone());
        }
        parts
    };
    let used = |parts: &[Vec<Piece>]| parts.iter().map(|part| length(part)).sum::<usize>() + sep * parts.len().saturating_sub(1);
    let say = |parts: Vec<Vec<Piece>>| -> Vec<Piece> {
        let mut out = Vec::new();
        for (at, part) in parts.into_iter().enumerate() {
            if at > 0 {
                out.push(Piece::calm(SEP));
            }
            out.extend(part);
        }
        out
    };
    for (keep_ports, keep_pr) in [(true, true), (false, true), (false, false)] {
        let mut parts = fixed(keep_ports, keep_pr);
        let spent = used(&parts);
        if let Some(last) = &facts.last {
            let left = room.saturating_sub(spent + if parts.is_empty() { 0 } else { sep });
            // Two quotes go round it. A few words are worth the line when all of them fit; a cut one needs room for a dozen
            // characters to say something.
            let whole = last.text.chars().count() + 2 <= left;
            if left >= LEAST_LAST + 2 || whole || (spent == 0 && left >= 3) {
                parts.push(vec![Piece::calm(format!("\"{}\"", cut_chars(&last.text, left - 2)))]);
                return say(parts);
            }
        }
        if used(&parts) <= room && !parts.is_empty() {
            return say(parts);
        }
    }
    // Only the branch is left, cut to the room.
    match facts.branch.as_ref() {
        Some(branch) => chip(branch, room),
        None => Vec::new(),
    }
}

/// How long ago, in a word: `now`, `3m`, `2h`, `4d`.
pub fn ago(now: u64, at: u64) -> String {
    match now.saturating_sub(at) {
        0..=59 => "now".to_string(),
        secs @ 60..=3599 => format!("{}m", secs / 60),
        secs @ 3600..=86399 => format!("{}h", secs / 3600),
        secs => format!("{}d", secs / 86400),
    }
}

/// What a tab does or waits for, as the first line of its card: how it stands in the word every place has for it (`Needs you`,
/// `Working`, `Done`, `Failed`), then what it asks or does, and for what asks or works how long it has been so, once that is news.
/// `state` is how its agent stands (none is a tab with no agent, or an agent that has said nothing: no line); `said` is what the tab's
/// row says under its name when an agent is in it (`Needs you: Allow Bash(git push)?`, `Reading src/lib.rs`, `Failed: out of tokens`,
/// or no more than the word); `step` is the last step it took; `held` is for how many seconds it has stood so. What asks is in the
/// colour of what can be acted on now, and what failed in the colour of failing; what works and what is done are quiet, as they are
/// in the sidebar: a colour that is always there tells nothing.
pub fn state_line(state: Option<AgentState>, said: &str, step: Option<&str>, held: Option<u64>) -> Option<(String, Tone)> {
    let state = state?;
    let word = crate::activity::state_word(Some(state));
    let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
    // The row's words say more than the word when they begin with it (`Needs approval` is the word of a request to be allowed something).
    let said_more = |begin: &str| said.starts_with(begin).then(|| said.clone());
    let (text, tone, dated) = match state {
        AgentState::Waiting => (said_more("Needs").unwrap_or_else(|| word.to_string()), Tone::Waiting, true),
        AgentState::Working => {
            // What it does: the row's words when they say it (or what it was asked to do), else the last step it took.
            let doing = if said.is_empty() || said == word { step.map(str::to_string) } else { Some(said.clone()) };
            let text = match doing {
                Some(doing) if doing.starts_with(word) => doing,
                Some(doing) => format!("{word}: {doing}"),
                None => word.to_string(),
            };
            (text, Tone::Calm, true)
        }
        // Where it ended is dated by the `Last` row, which says when its last word was said.
        AgentState::Done => (said_more(word).unwrap_or_else(|| word.to_string()), Tone::Calm, false),
        AgentState::Error => (said_more(word).unwrap_or_else(|| word.to_string()), Tone::Failing, false),
    };
    let text = match held.filter(|_| dated).and_then(span) {
        Some(span) => format!("{text}{SEP}{span}"),
        None => text,
    };
    Some((text, tone))
}

/// How long, when it is news: nothing for less than a minute, then `3 min`, `2 h`, `4 d`.
fn span(secs: u64) -> Option<String> {
    match secs {
        0..=59 => None,
        60..=3599 => Some(format!("{} min", secs / 60)),
        3600..=86399 => Some(format!("{} h", secs / 3600)),
        _ => Some(format!("{} d", secs / 86400)),
    }
}

/// The label of the row that says how the tab stands: the card sets it as a line under the name, with no label beside it.
pub const STATE: &str = "State";

/// A row of the card of a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub label: &'static str,
    pub value: String,
    pub tone: Tone,
    /// The ports of the ports' row, each a link; empty for the others.
    pub links: Vec<u16>,
}

impl Row {
    /// It is the line of how the tab stands, which has the whole width of the card.
    pub fn is_state(&self) -> bool {
        self.label == STATE
    }
}

fn row(label: &'static str, value: impl Into<String>, tone: Tone) -> Row {
    Row { label, value: value.into(), tone, links: Vec::new() }
}

/// The card: what the tab does or waits for, then the last thing its agent said, whole and with who said it and when, and then a
/// row for each fact that says something, with what the line leaves out (every port, how far the branch is from its remote). The
/// branch is a row only when it is not the usual one (the project's default, with nothing changed in it says nothing), and the changes
/// only when there are some. The last sentence is not a row when the state has said it already (an agent that works says what it does
/// and that is also its last word), and a state in a colour of its own (a question to answer, a failure) is the one coloured line:
/// the changes are said calmly beside it, as the sidebar does for the dot of a branch. What a later fact adds goes at the end.
pub fn card(facts: &Facts, now: u64) -> Vec<Row> {
    let mut rows = Vec::new();
    let accent = facts.state.as_ref().is_some_and(|(_, tone)| *tone != Tone::Calm);
    let said_above = |text: &str| facts.state.as_ref().is_some_and(|(words, _)| !text.is_empty() && words.contains(text));
    if let Some((words, tone)) = &facts.state {
        rows.push(row(STATE, words.clone(), *tone));
    }
    if let Some(last) = facts.last.as_ref().filter(|last| !said_above(&last.text)) {
        let who = match (last.who.as_str(), last.at) {
            ("", None) => String::new(),
            ("", Some(at)) => format!(" ({})", ago(now, at)),
            (who, None) => format!(" ({who})"),
            (who, Some(at)) => format!(" ({who}, {})", ago(now, at)),
        };
        rows.push(row("Last", format!("\"{}\"{who}", last.text), Tone::Calm));
    }
    if let Some(branch) = &facts.branch {
        if branch.detached || !branch.is_default {
            let name = if branch.detached { format!("detached at {}", branch.name) } else { branch.name.clone() };
            rows.push(row("Branch", name, Tone::Calm));
        }
        if branch.dirty > 0 {
            let many = if branch.dirty == 1 { "file" } else { "files" };
            let tone = if accent { Tone::Calm } else { Tone::Dirty };
            rows.push(row("Changes", format!("{} {many} changed", branch.dirty), tone));
        }
        let (ahead, behind) = (branch.ahead, branch.behind);
        if ahead > 0 || behind > 0 {
            let words: Vec<String> =
                [(ahead, "ahead"), (behind, "behind")].into_iter().filter(|(n, _)| *n > 0).map(|(n, word)| format!("{n} {word}")).collect();
            rows.push(row("Remote", words.join(", "), Tone::Calm));
        }
    }
    if !facts.ports.is_empty() {
        let mut ports = facts.ports.clone();
        ports.sort_unstable();
        ports.dedup();
        let mut ports_row = row("Ports", ports.iter().map(|port| format!(":{port}")).collect::<Vec<_>>().join(" "), Tone::Calm);
        ports_row.links = ports;
        rows.push(ports_row);
    }
    if let Some(pr) = &facts.pr {
        let state = match pr.state {
            PrState::Open => "open",
            PrState::Draft => "draft",
            PrState::Merged => "merged",
            PrState::Closed => "closed",
        };
        let checks = match pr.checks {
            Checks::Passing => ", checks passing",
            Checks::Failing => ", checks failing",
            Checks::Pending => ", checks running",
            Checks::Absent | Checks::Unknown => "",
        };
        let tone = if pr.checks == Checks::Failing { Tone::Failing } else { Tone::Calm };
        rows.push(row("Pull request", format!("#{} {state}{checks}", pr.number), tone));
    }
    rows
}

// ---- the last message ---------------------------------------------------------------------------------------------

/// The most characters kept of a last message: a line holds what fits and a card a little more.
const LAST_MOST: usize = 200;

/// The first sentence of what an agent said, in Markdown, as plain text: the fenced code and the marks of the
/// formatting are left out (`**bold**`, `` `code` ``, `# Heading`, `- item`, `[a link](url)`), and the text is cut at the
/// first full stop that ends a sentence. An empty answer is `None`.
pub fn first_sentence(markdown: &str) -> Option<String> {
    let mut fenced = false;
    let mut text = String::new();
    for line in markdown.lines() {
        let line = line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced || line.is_empty() || line.chars().all(|c| matches!(c, '-' | '=' | '*' | '_' | '|' | ' ')) {
            continue;
        }
        let line = line.trim_start_matches(['#', '>', ' ']);
        let line = line
            .strip_prefix("- ")
            .or_else(|| line.strip_prefix("* "))
            .or_else(|| line.strip_prefix("+ "))
            .unwrap_or(line);
        let line = strip_numbering(line);
        let plain = strip_marks(line);
        let plain = plain.trim();
        if plain.is_empty() {
            continue;
        }
        text = plain.to_string();
        break;
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let first = end_of_sentence(&text).map_or(text.as_str(), |end| &text[..end]);
    let first = cut_chars(first.trim(), LAST_MOST);
    (!first.is_empty()).then_some(first)
}

/// `3. text` and `3) text` without their number.
fn strip_numbering(line: &str) -> &str {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits <= 3 {
        let rest = &line[digits..];
        if let Some(rest) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return rest;
        }
    }
    line
}

/// The text of a line of Markdown without its marks: links and images are their text, code is its code, and the
/// stars, underscores of emphasis and ticks are gone.
fn strip_marks(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            '`' | '*' | '~' => at += 1,
            '!' if chars.get(at + 1) == Some(&'[') => at += 1,
            '[' => {
                // `[text](url)`: the text.
                let close = chars[at..].iter().position(|c| *c == ']').map(|n| at + n);
                match close.filter(|close| chars.get(close + 1) == Some(&'(')) {
                    Some(close) => {
                        out.extend(&chars[at + 1..close]);
                        let end = chars[close..].iter().position(|c| *c == ')').map_or(chars.len(), |n| close + n + 1);
                        at = end;
                    }
                    None => {
                        out.push('[');
                        at += 1;
                    }
                }
            }
            // An underscore inside a word (`snake_case`) is part of it; one that stands alone is emphasis.
            '_' => {
                let inside = at > 0
                    && chars.get(at + 1).is_some_and(|next| next.is_alphanumeric())
                    && chars[at - 1].is_alphanumeric();
                if inside {
                    out.push('_');
                }
                at += 1;
            }
            c => {
                out.push(c);
                at += 1;
            }
        }
    }
    out
}

/// Where the first sentence of `text` ends (after its full stop): a `.`, `!` or `?` that is followed by a blank and by
/// a capital, a digit or a quote, or that ends the text. `e.g.` and `v1.2` and `main.rs` do not end one.
fn end_of_sentence(text: &str) -> Option<usize> {
    let bytes: Vec<(usize, char)> = text.char_indices().collect();
    for (n, (at, c)) in bytes.iter().enumerate() {
        if !matches!(c, '.' | '!' | '?') {
            continue;
        }
        let end = at + c.len_utf8();
        match bytes.get(n + 1) {
            None => return Some(end),
            Some((_, next)) if next.is_whitespace() => {
                let after = bytes[n + 1..].iter().map(|(_, c)| *c).find(|c| !c.is_whitespace());
                let word_before: String = text[..*at].rsplit(char::is_whitespace).next().unwrap_or("").to_string();
                let short = matches!(word_before.to_ascii_lowercase().as_str(), "e.g" | "i.e" | "vs" | "etc" | "approx" | "no");
                if *c == '.' && short {
                    continue;
                }
                if after.is_none_or(|a| a.is_uppercase() || a.is_ascii_digit() || matches!(a, '"' | '\'' | '`' | '(')) || *c != '.' {
                    return Some(end);
                }
            }
            Some(_) => {}
        }
    }
    None
}

// ---- reading what is on the disk and what git says ---------------------------------------------------------------

/// What a `.git/HEAD` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    /// On a commit: the first letters of it.
    Detached(String),
    /// A file that is none of the two (a ref of another kind, an empty file, a half-written one).
    Unknown,
}

/// The first letters of a commit that are shown.
const SHORT: usize = 7;

pub fn parse_head(text: &str) -> Head {
    let text = text.trim();
    if let Some(name) = text.strip_prefix("ref: refs/heads/") {
        return if name.trim().is_empty() { Head::Unknown } else { Head::Branch(name.trim().to_string()) };
    }
    // A commit: 40 hex digits (64 in a repository that keeps its objects by SHA-256).
    if matches!(text.len(), 40 | 64) && text.chars().all(|c| c.is_ascii_hexdigit()) {
        return Head::Detached(text[..SHORT].to_string());
    }
    Head::Unknown
}

/// Where the git folder is, when `.git` is a file (a linked worktree, or a submodule): `gitdir: ../.git/worktrees/x`,
/// said from the project's root.
pub fn gitdir_of(dot_git_file: &str, root: &Path) -> Option<PathBuf> {
    let target = Path::new(dot_git_file.trim().lines().next()?.strip_prefix("gitdir:")?.trim());
    (!target.as_os_str().is_empty()).then(|| if target.is_absolute() { target.to_path_buf() } else { root.join(target) })
}

/// The branch the remote calls its own, from the file `refs/remotes/origin/HEAD`: `ref: refs/remotes/origin/main`.
pub fn default_branch_of(origin_head: &str) -> Option<String> {
    let name = origin_head.trim().strip_prefix("ref: refs/remotes/")?;
    let name = name.split_once('/').map_or(name, |(_, branch)| branch);
    (!name.is_empty()).then(|| name.to_string())
}

/// Whether `name` is the project's default branch: the one its remote says, or without a remote that has said so, one
/// of the names that nearly every project has for it.
pub fn is_default_branch(name: &str, remote_says: Option<&str>) -> bool {
    match remote_says {
        Some(default) => default == name,
        None => matches!(name, "main" | "master" | "trunk"),
    }
}

/// What `git status --porcelain=v2 --branch` said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// `branch.head`: the branch, or none on a commit.
    pub branch: Option<String>,
    pub detached: bool,
    /// The commit HEAD is on (`branch.oid`), shortened; none in a repository with no commit yet.
    pub oid: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    /// Files that differ: changed, renamed, unmerged, untracked. Those git leaves out are not.
    pub dirty: u32,
}

pub fn parse_status_v2(said: &[u8]) -> Status {
    let text = String::from_utf8_lossy(said);
    let mut status = Status::default();
    for line in text.lines() {
        if let Some(header) = line.strip_prefix("# ") {
            let (key, value) = header.split_once(' ').unwrap_or((header, ""));
            match key {
                "branch.oid" if value != "(initial)" && value.len() >= SHORT => status.oid = Some(value[..SHORT].to_string()),
                "branch.head" if value == "(detached)" => status.detached = true,
                "branch.head" if !value.is_empty() => status.branch = Some(value.to_string()),
                "branch.upstream" if !value.is_empty() => status.upstream = Some(value.to_string()),
                "branch.ab" => {
                    // `+3 -1`
                    let number = |sign: char, word: Option<&str>| word.and_then(|w| w.strip_prefix(sign)).and_then(|n| n.parse().ok());
                    let mut words = value.split_whitespace();
                    status.ahead = number('+', words.next()).unwrap_or(0);
                    status.behind = number('-', words.next()).unwrap_or(0);
                }
                _ => {}
            }
        } else if matches!(line.as_bytes().first(), Some(b'1' | b'2' | b'u' | b'?')) && line.as_bytes().get(1) == Some(&b' ') {
            status.dirty += 1;
        }
    }
    status
}

/// The branch of a folder as the facts say it, from what its HEAD says and what git has said of it (`status` is none
/// until git has been asked: the name is then all there is, with no count).
pub fn branch_of(head: &Head, status: Option<&Status>, remote_says: Option<&str>) -> Option<Branch> {
    let (name, detached) = match head {
        Head::Branch(name) => (name.clone(), false),
        Head::Detached(short) => (short.clone(), true),
        Head::Unknown => return None,
    };
    let counts = status.map(|status| (status.dirty, status.ahead, status.behind));
    let (dirty, ahead, behind) = counts.unwrap_or((0, 0, 0));
    Some(Branch { is_default: !detached && is_default_branch(&name, remote_says), name, dirty, ahead, behind, detached })
}

// ---- reading what the system says of sockets -----------------------------------------------------------------------

/// How large the system's answer for a socket is (`struct socket_fdinfo` of `<sys/proc_info.h>`): a file's own part (24
/// bytes) and the socket's (`struct socket_info`, 768).
#[cfg(test)]
pub const SOCKET_FDINFO: usize = 792;
/// Where, in that answer, the kind of the socket is (`soi_kind`), and the part for TCP (`pri_tcp`) begins.
const SOI_KIND: usize = 24 + 232;
const PRI_TCP: usize = 24 + 240;
/// `SOCKINFO_TCP`, and the state of a socket that waits to be connected to (`TSI_S_LISTEN`).
const KIND_TCP: i32 = 2;
const TCP_LISTEN: i32 = 1;
/// In `pri_tcp`: `tcpsi_ini.insi_lport` (4 bytes in, after the foreign port), and `tcpsi_state` (after the 80 bytes of
/// `in_sockinfo`).
const LOCAL_PORT: usize = 4;
const TCP_STATE: usize = 80;

/// The port a socket listens on, from what the system answered for it (`proc_pidfdinfo` with `PROC_PIDFDSOCKETINFO`): none
/// when it is no TCP socket, or does not wait to be connected to, or the answer is cut short.
pub fn listening_port(info: &[u8]) -> Option<u16> {
    let word = |at: usize| -> Option<i32> { Some(i32::from_ne_bytes(info.get(at..at + 4)?.try_into().ok()?)) };
    if word(SOI_KIND)? != KIND_TCP || word(PRI_TCP + TCP_STATE)? != TCP_LISTEN {
        return None;
    }
    // The port is kept as the network says it, in the low half of an int.
    let port = u16::from_be((word(PRI_TCP + LOCAL_PORT)? & 0xffff) as u16);
    (port != 0).then_some(port)
}

/// Sorted, once each, none of 0, and no more than a pane could have a use for.
pub fn tidy_ports(ports: impl IntoIterator<Item = u16>) -> Vec<u16> {
    let mut ports: Vec<u16> = ports.into_iter().filter(|port| *port != 0).collect();
    ports.sort_unstable();
    ports.dedup();
    ports.truncate(32);
    ports
}

/// The sockets that wait to be connected to, from `/proc/net/tcp` or `tcp6` (Linux): their port, and the inode that a
/// process's `socket:[inode]` file names.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_proc_net_tcp(text: &str) -> Vec<(u16, u64)> {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            // `sl local_address rem_address st tx:rx tr:when retrnsmt uid timeout inode`
            if fields.get(3) != Some(&"0A") {
                return None;
            }
            let port = u16::from_str_radix(fields.get(1)?.rsplit(':').next()?, 16).ok()?;
            let inode = fields.get(9)?.parse().ok()?;
            Some((port, inode))
        })
        .collect()
}

/// The inode in what a link of `/proc/PID/fd` points at: `socket:[12345]`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn socket_inode(link: &str) -> Option<u64> {
    link.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok()
}

// ---- when to look --------------------------------------------------------------------------------------------------

/// The fastest that `git status` is asked about a folder: not within this of the last time, whatever was heard.
pub const STATUS_EVERY: Duration = Duration::from_secs(5);
/// How long what it said is taken to be so when nothing was heard to change (`HEAD` or the index written, an agent in the
/// folder saying something): for a folder that a tab in front is in, and for the folders of tabs behind. A file edited by
/// hand is only found by looking, and two dozen tabs are not worth a `git status` each every few seconds.
pub const STATUS_FRONT: Duration = Duration::from_secs(30);
pub const STATUS_QUIET: Duration = Duration::from_secs(180);
/// How long the ports found are taken to be so.
pub const PORTS_EVERY: Duration = Duration::from_secs(10);
/// For how long after a program in a pane changed it is looked at more often: a server takes a moment to listen.
pub const PORTS_SETTLE: Duration = Duration::from_secs(12);
/// How often, in that time.
pub const PORTS_SOON: Duration = Duration::from_secs(2);

/// Whether `git status` is to be asked about a folder: never while it is being asked (not twice at once for one folder),
/// never within `STATUS_EVERY` of the last time; then at once when something was heard to change (`changed`: another
/// branch, `HEAD` or the index written, an agent in it said something), and else only when the last time is old
/// (`STATUS_FRONT`, or `STATUS_QUIET` when no tab in front is in the folder).
pub fn status_due(last: Option<Instant>, asking: bool, changed: bool, front: bool, now: Instant) -> bool {
    if asking {
        return false;
    }
    let Some(at) = last else { return true };
    let since = now.saturating_duration_since(at);
    if since < STATUS_EVERY {
        return false;
    }
    changed || since >= if front { STATUS_FRONT } else { STATUS_QUIET }
}

/// Whether the ports of a pane are to be looked for: at once for what has not been looked at, and when the program in
/// the foreground changed since the last look (`changed_at`), a few times while that program starts up, and else
/// every `PORTS_EVERY`.
pub fn ports_due(last: Option<Instant>, changed_at: Option<Instant>, now: Instant) -> bool {
    let Some(last) = last else { return true };
    if changed_at.is_some_and(|changed| changed > last) {
        return true;
    }
    let since = now.saturating_duration_since(last);
    let settling = changed_at.is_some_and(|changed| now.saturating_duration_since(changed) < PORTS_SETTLE);
    since >= PORTS_EVERY || (settling && since >= PORTS_SOON)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(name: &str, dirty: u32) -> Branch {
        Branch { name: name.to_string(), dirty, ..Branch::default() }
    }

    fn facts(name: &str, dirty: u32, ports: &[u16], last: Option<&str>) -> Facts {
        Facts {
            branch: Some(branch(name, dirty)),
            ports: ports.to_vec(),
            pr: None,
            last: last.map(|text| Last { text: text.to_string(), who: "claude".to_string(), at: None }),
            state: None,
        }
    }

    #[test]
    fn a_chip_is_the_branch_and_the_count_of_what_changed() {
        assert_eq!(plain(&chip(&branch("main", 0), 20)), "main");
        assert_eq!(plain(&chip(&branch("fix-login", 3), 20)), "fix-login \u{25cf}3");
        let on_a_commit = Branch { name: "a1b2c3d".into(), detached: true, ..Branch::default() };
        assert_eq!(plain(&chip(&on_a_commit, 20)), "@a1b2c3d");
        // The dot is the one coloured part.
        let dirty = chip(&branch("fix-login", 3), 20);
        assert_eq!(dirty.iter().filter(|piece| piece.tone == Tone::Dirty).count(), 1);
        assert_eq!(dirty.last().unwrap().text, "\u{25cf}3");
    }

    #[test]
    fn a_long_branch_name_is_cut_in_the_middle_so_that_both_ends_are_read() {
        let long = "feature/PROJ-1234-improve-the-login-form-validation";
        let cut = plain(&chip(&branch(long, 0), 16));
        assert_eq!(cut.chars().count(), 16);
        assert!(cut.starts_with("feature/") && cut.ends_with("ation") && cut.contains('\u{2026}'), "{cut}");
        // With a count to keep room for, the name gives way to it.
        let with_count = plain(&chip(&branch(long, 12), 16));
        assert_eq!(with_count.chars().count(), 16);
        assert!(with_count.ends_with(" \u{25cf}12"), "{with_count}");
        // Never less than three characters of it, whatever the room.
        assert_eq!(plain(&chip(&branch(long, 0), 1)).chars().count(), 3);
    }

    #[test]
    fn text_is_cut_by_character_at_the_end_or_in_the_middle() {
        assert_eq!(cut_chars("short", 10), "short");
        assert_eq!(cut_chars("a longer sentence", 8), "a longe\u{2026}");
        assert_eq!(cut_chars("trailing blank here", 9), "trailing\u{2026}");
        assert_eq!(cut_chars("anything", 0), "");
        assert_eq!(cut_middle("abcdefghij", 6), "abc\u{2026}ij");
        assert_eq!(cut_middle("abcdefghij", 10), "abcdefghij");
        assert_eq!(cut_middle("abcdefghij", 1), "\u{2026}");
        assert_eq!(cut_middle("abcdefghij", 0), "");
    }

    #[test]
    fn ports_are_sorted_once_each_three_named_and_the_rest_counted() {
        assert_eq!(ports_text(&[]), "");
        assert_eq!(ports_text(&[3000]), ":3000");
        assert_eq!(ports_text(&[5173, 3000, 3000]), ":3000 :5173");
        assert_eq!(ports_text(&[8080, 3000, 5173]), ":3000 :5173 :8080");
        assert_eq!(ports_text(&[9000, 8080, 3000, 5173, 4000]), ":3000 :4000 :5173 +2");
        assert_eq!(tidy_ports([8080, 0, 3000, 8080]), vec![3000, 8080]);
        assert_eq!(tidy_ports(1..=100).len(), 32);
    }

    #[test]
    fn a_line_has_the_facts_that_are_wanted_in_the_order_they_matter() {
        let all = facts("fix-login", 3, &[3000], Some("Done: tests pass"));
        let wide = |shown| plain(&line(&all, shown, 80));
        assert_eq!(wide(Shown::all()), "fix-login \u{25cf}3 \u{b7} :3000 \u{b7} \"Done: tests pass\"");
        assert_eq!(wide(Shown::default()), "fix-login \u{25cf}3 \u{b7} \"Done: tests pass\"");
        assert_eq!(wide(Shown::none().with(Fact::Ports, true)), ":3000");
        assert_eq!(wide(Shown::none()), "");
        assert_eq!(plain(&line(&Facts::default(), Shown::all(), 80)), "");
        // How far the branch is from its remote follows its name.
        let apart = Facts { branch: Some(Branch { ahead: 2, behind: 1, ..branch("main", 0) }), ..Facts::default() };
        assert_eq!(plain(&line(&apart, Shown::default(), 40)), "main \u{2191}2\u{2193}1");
    }

    #[test]
    fn what_does_not_fit_gives_way_the_last_message_first() {
        let all = facts("fix-login", 3, &[3000, 5173], Some("Done: all of the tests pass now"));
        let full = plain(&line(&all, Shown::all(), 100));
        assert!(full.ends_with("\"Done: all of the tests pass now\""), "{full}");
        // Cut, with its quotes kept.
        let cut = plain(&line(&all, Shown::all(), 46));
        assert_eq!(cut, "fix-login \u{25cf}3 \u{b7} :3000 :5173 \u{b7} \"Done: all of t\u{2026}\"");
        assert_eq!(cut.chars().count(), 46);
        // Not worth a line (less than a dozen characters between its quotes): gone, and the rest stays.
        let none = plain(&line(&all, Shown::all(), 40));
        assert_eq!(none, "fix-login \u{25cf}3 \u{b7} :3000 :5173");
        let none = plain(&line(&all, Shown::all(), 30));
        assert_eq!(none, "fix-login \u{25cf}3 \u{b7} :3000 :5173");
        // A few words that fit whole are kept, though a dozen characters of room were not left.
        let short = facts("fix-login", 2, &[], Some("All set."));
        assert_eq!(plain(&line(&short, Shown::default(), 25)), "fix-login \u{25cf}2 \u{b7} \"All set.\"");
        assert_eq!(plain(&line(&short, Shown::default(), 24)), "fix-login \u{25cf}2", "one short of it: gone, not cut to a stub");
        // Then the ports.
        assert_eq!(plain(&line(&all, Shown::all(), 22)), "fix-login \u{25cf}3");
        // Last, the name, cut in the middle.
        let tight = plain(&line(&facts("feature/a-very-long-branch-name", 0, &[], None), Shown::all(), 12));
        assert_eq!(tight.chars().count(), 12);
        assert!(tight.starts_with("featur") && tight.ends_with("-name") && tight.contains('\u{2026}'), "{tight}");
        // Whatever the room, a line is never longer than it.
        for room in 0..60 {
            assert!(line(&all, Shown::all(), room).iter().map(|p| p.text.chars().count()).sum::<usize>() <= room.max(3), "{room}");
        }
    }

    #[test]
    fn a_failing_pull_request_is_the_one_colour_besides_the_dot() {
        let mut all = facts("fix-login", 0, &[], None);
        all.pr = Some(PrFact { number: 42, state: PrState::Open, checks: Checks::Failing });
        let pieces = line(&all, Shown::all(), 60);
        assert_eq!(plain(&pieces), "fix-login \u{b7} #42 \u{2717}");
        assert_eq!(pieces.iter().filter(|piece| piece.tone == Tone::Failing).count(), 1);
        for (state, checks, said) in [
            (PrState::Open, Checks::Passing, "#7 \u{2713}"),
            (PrState::Draft, Checks::Pending, "#7 draft \u{2026}"),
            (PrState::Merged, Checks::Absent, "#7 merged"),
            (PrState::Closed, Checks::Unknown, "#7 closed"),
        ] {
            all.pr = Some(PrFact { number: 7, state, checks });
            let said_line = plain(&line(&all, Shown::all(), 60));
            assert!(said_line.ends_with(said), "{said_line}");
            assert!(line(&all, Shown::all(), 60).iter().all(|piece| piece.tone == Tone::Calm));
        }
        // Not wanted, not shown, though it is there.
        assert_eq!(plain(&line(&all, Shown::default(), 60)), "fix-login");
    }

    #[test]
    fn the_card_has_every_fact_on_a_row_of_its_own_the_last_sentence_first() {
        let mut all = Facts {
            branch: Some(Branch { ahead: 2, behind: 1, ..branch("fix-login", 3) }),
            ports: vec![5173, 3000, 4000, 8080],
            pr: Some(PrFact { number: 42, state: PrState::Open, checks: Checks::Failing }),
            last: Some(Last { text: "Done: tests pass".into(), who: "claude".into(), at: Some(1_000) }),
            state: None,
        };
        let rows = card(&all, 1_000 + 190);
        let said: Vec<(&str, &str)> = rows.iter().map(|row| (row.label, row.value.as_str())).collect();
        assert_eq!(
            said,
            vec![
                ("Last", "\"Done: tests pass\" (claude, 3m)"),
                ("Branch", "fix-login"),
                ("Changes", "3 files changed"),
                ("Remote", "2 ahead, 1 behind"),
                ("Ports", ":3000 :4000 :5173 :8080"),
                ("Pull request", "#42 open, checks failing"),
            ]
        );
        // Every port is a link of its own, all of them, and the dot and the failure are the colours.
        assert_eq!(rows[4].links, vec![3000, 4000, 5173, 8080]);
        assert_eq!(rows.iter().filter(|row| row.tone != Tone::Calm).map(|row| row.label).collect::<Vec<_>>(), ["Changes", "Pull request"]);
        // One file is not "files"; a commit is said to be one; nothing known is no row.
        all.branch = Some(Branch { name: "a1b2c3d".into(), dirty: 1, detached: true, ..Branch::default() });
        let rows = card(&Facts { branch: all.branch.clone(), ..Facts::default() }, 0);
        assert_eq!((rows[0].value.as_str(), rows[1].value.as_str(), rows.len()), ("detached at a1b2c3d", "1 file changed", 2));
        assert!(card(&Facts::default(), 0).is_empty());
        // Who said it, and when, only as far as it is known.
        let said = |who: &str, at| card(&Facts { last: Some(Last { text: "ok".into(), who: who.into(), at }), ..Facts::default() }, 7_300)[0].value.clone();
        assert_eq!(said("", None), "\"ok\"");
        assert_eq!(said("codex", None), "\"ok\" (codex)");
        assert_eq!(said("", Some(100)), "\"ok\" (2h)");
    }

    #[test]
    fn the_card_of_a_waiting_tab_has_a_state_line_first_in_the_colour_of_waiting() {
        let waiting = state_line(Some(AgentState::Waiting), "Needs you: Edit src/main.rs", None, Some(20));
        assert_eq!(waiting, Some(("Needs you: Edit src/main.rs".to_string(), Tone::Waiting)));
        let found = Facts {
            state: waiting,
            last: Some(Last { text: "I will change the parser.".into(), who: "omp".into(), at: Some(100) }),
            branch: Some(Branch { is_default: true, ..branch("main", 3) }),
            ..Facts::default()
        };
        let rows = card(&found, 160);
        assert_eq!(rows.iter().map(|row| row.label).collect::<Vec<_>>(), [STATE, "Last", "Changes"]);
        assert!(rows[0].is_state() && !rows[1].is_state());
        assert_eq!((rows[0].value.as_str(), rows[0].tone), ("Needs you: Edit src/main.rs", Tone::Waiting));
        // The one coloured line of the card is the question: the changes are said calmly beside it, and in their own colour beside a
        // state that has none.
        assert_eq!(rows[2].tone, Tone::Calm);
        let working = Facts { state: state_line(Some(AgentState::Working), "Editing lib.rs", None, None), ..found.clone() };
        assert_eq!(card(&working, 160).iter().find(|row| row.label == "Changes").map(|row| row.tone), Some(Tone::Dirty));
        // Without it the card begins with what was said, as it did.
        let quiet = Facts { state: None, ..found };
        assert_eq!(card(&quiet, 160)[0].label, "Last");
    }

    #[test]
    fn the_last_sentence_is_not_a_second_row_when_the_state_has_said_it() {
        let labels = |found: &Facts| card(found, 160).iter().map(|row| row.label).collect::<Vec<_>>();
        let last = Last { text: "Running cargo test".into(), who: "claude".into(), at: Some(100) };
        let working = Facts { state: state_line(Some(AgentState::Working), "Running cargo test", None, None), last: Some(last.clone()), ..Facts::default() };
        assert_eq!(labels(&working), [STATE]);
        // What the state does not say stays: the sentence of a turn that is over, and any other sentence.
        let done = Facts { state: state_line(Some(AgentState::Done), "Done", None, None), last: Some(last.clone()), ..Facts::default() };
        assert_eq!(labels(&done), [STATE, "Last"]);
        let other = Facts { last: Some(Last { text: "I will run the tests.".into(), ..last }), ..working };
        assert_eq!(labels(&other), [STATE, "Last"]);
    }

    #[test]
    fn a_tab_says_how_it_stands_in_one_word_and_then_what_it_asks_or_does() {
        use AgentState::{Done, Error, Waiting, Working};
        let say = |state, said: &str, step: Option<&str>, held| state_line(state, said, step, held);
        let calm = |text: &str| Some((text.to_string(), Tone::Calm));
        // What asks: the words of the row, and how long it has waited once that is news (a minute).
        assert_eq!(say(Some(Waiting), "Needs you: Allow Bash(git push)?", None, Some(59)), Some(("Needs you: Allow Bash(git push)?".into(), Tone::Waiting)));
        assert_eq!(
            say(Some(Waiting), "Needs you: Allow Bash(git push)?", None, Some(240)),
            Some(("Needs you: Allow Bash(git push)? \u{b7} 4 min".into(), Tone::Waiting))
        );
        // A request to be allowed something has its word, and a shell that rang says nothing but that it wants the person.
        assert_eq!(say(Some(Waiting), "Needs approval: run cargo test", None, None), Some(("Needs approval: run cargo test".into(), Tone::Waiting)));
        assert_eq!(say(Some(Waiting), "", None, Some(7_300)), Some(("Needs you \u{b7} 2 h".into(), Tone::Waiting)));
        // What works: the word, then what it does: the words of the row when they say it, else its last step.
        assert_eq!(say(Some(Working), "Running cargo test", None, Some(125)), calm("Working: Running cargo test \u{b7} 2 min"));
        assert_eq!(say(Some(Working), "Working", Some("Edited lib.rs"), Some(9)), calm("Working: Edited lib.rs"));
        assert_eq!(say(Some(Working), "Fix the login form", Some("Edited lib.rs"), None), calm("Working: Fix the login form"));
        assert_eq!(say(Some(Working), "", None, None), calm("Working"));
        assert_eq!(say(Some(Working), "Working on the parser", None, None), calm("Working on the parser"));
        // What is done and what failed are not dated: the `Last` row says when it said it.
        assert_eq!(say(Some(Done), "Done \u{b7} explored 2 files", None, Some(9_000)), calm("Done \u{b7} explored 2 files"));
        assert_eq!(say(Some(Done), "claude said hello", None, Some(9_000)), calm("Done"));
        assert_eq!(say(Some(Error), "Failed: out of tokens", None, Some(9_000)), Some(("Failed: out of tokens".into(), Tone::Failing)));
        assert_eq!(say(Some(Error), "", None, None), Some(("Failed".into(), Tone::Failing)));
        // A plain shell, and an agent that has said nothing, have nothing to say: no line, whatever else is known.
        assert_eq!(say(None, "alpha", Some("Edited lib.rs"), Some(500)), None);
    }

    #[test]
    fn the_branch_is_a_row_only_when_it_says_something() {
        let rows = |branch: Branch| card(&Facts { branch: Some(branch), ..Facts::default() }, 0).into_iter().map(|row| (row.label, row.value)).collect::<Vec<_>>();
        let on_main = |dirty| Branch { is_default: true, ..branch("main", dirty) };
        // The default branch with nothing changed says nothing; with changes the rows say how many files, and not the name.
        assert!(rows(on_main(0)).is_empty());
        assert_eq!(rows(on_main(2)), [("Changes", "2 files changed".to_string())]);
        // Another branch says its name; so does a commit, and how far the branch is from its remote is a row of its own.
        assert_eq!(rows(branch("fix-login", 0)), [("Branch", "fix-login".to_string())]);
        assert_eq!(rows(Branch { behind: 3, ..on_main(0) }), [("Remote", "3 behind".to_string())]);
        assert_eq!(rows(Branch { name: "a1b2c3d".into(), detached: true, ..Branch::default() }), [("Branch", "detached at a1b2c3d".to_string())]);
    }

    #[test]
    fn the_words_of_the_config_say_which_facts_are_shown() {
        let words = |list: &[&str]| Shown::try_from(list.iter().map(|word| word.to_string()).collect::<Vec<_>>());
        assert_eq!(words(&["branch", "ports", "last"]).unwrap(), Shown { branch: true, ports: true, pr: false, last: true });
        assert_eq!(words(&[]).unwrap(), Shown::none());
        assert_eq!(words(&["PR", " Branch "]).unwrap().words(), ["branch", "pr"]);
        assert!(words(&["branch", "weather"]).unwrap_err().contains("weather"));
        assert_eq!(Shown::default().words(), ["branch", "last"]);
        assert_eq!(Shown::all().words(), ["branch", "ports", "pr", "last"]);
        assert!(Shown::none().words().is_empty());
        // Dropping a fact from the facts is what the setting does.
        let some = facts("main", 1, &[3000], Some("x")).only(Shown::default());
        assert_eq!((some.branch.is_some(), some.ports.len(), some.last.is_some()), (true, 0, true));
    }

    #[test]
    fn the_first_sentence_of_an_answer_is_plain_text() {
        let said = |markdown: &str| first_sentence(markdown).unwrap_or_default();
        assert_eq!(said("Done: tests pass"), "Done: tests pass");
        assert_eq!(said("All **12 tests** pass. I also fixed `parse.rs`."), "All 12 tests pass.");
        assert_eq!(said("## Summary\n\nFixed the login form. Then more."), "Summary");
        assert_eq!(said("```rust\nfn main() {}\n```\n\nIt compiles now."), "It compiles now.");
        assert_eq!(said("- Renamed [the parser](https://example.com/p) and its tests\n- more"), "Renamed the parser and its tests");
        assert_eq!(said("1. First fix the build\n2. Then the tests"), "First fix the build");
        assert_eq!(said("> quoted words"), "quoted words");
        // A full stop inside is not the end of a sentence.
        assert_eq!(said("Edited main.rs and v1.2 notes, e.g. the README. Next."), "Edited main.rs and v1.2 notes, e.g. the README.");
        assert_eq!(said("Which branch? Tell me."), "Which branch?");
        assert_eq!(said("snake_case and _emphasis_ stay readable"), "snake_case and emphasis stay readable");
        // Blanks are made single, and an empty answer is none.
        assert_eq!(said("  many \t blanks   here  "), "many blanks here");
        assert_eq!(first_sentence(""), None);
        assert_eq!(first_sentence("```\ncode only\n```"), None);
        assert_eq!(first_sentence("---\n***"), None);
        // And it is not longer than a card can hold.
        assert!(said(&"word ".repeat(200)).chars().count() <= 200);
    }

    #[test]
    fn a_head_file_says_a_branch_a_commit_or_nothing_we_know() {
        assert_eq!(parse_head("ref: refs/heads/main\n"), Head::Branch("main".into()));
        assert_eq!(parse_head("ref: refs/heads/feature/login-form"), Head::Branch("feature/login-form".into()));
        assert_eq!(parse_head("fe2b300ba5e7d7b78b8d2d0f0c1d3e0a9a1a2b3c\n"), Head::Detached("fe2b300".into()));
        let sha256 = "a".repeat(64);
        assert_eq!(parse_head(&sha256), Head::Detached("aaaaaaa".into()));
        assert_eq!(parse_head("ref: refs/heads/"), Head::Unknown);
        assert_eq!(parse_head("ref: refs/remotes/origin/main"), Head::Unknown);
        assert_eq!(parse_head(""), Head::Unknown);
        assert_eq!(parse_head("fe2b30"), Head::Unknown);
        assert_eq!(parse_head("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"), Head::Unknown);
    }

    #[test]
    fn a_worktree_says_where_its_git_folder_is_and_a_remote_which_branch_is_its_own() {
        let root = Path::new("/work/app");
        assert_eq!(gitdir_of("gitdir: /repo/.git/worktrees/app\n", root), Some(PathBuf::from("/repo/.git/worktrees/app")));
        assert_eq!(gitdir_of("gitdir: ../repo/.git/worktrees/app", root), Some(PathBuf::from("/work/app/../repo/.git/worktrees/app")));
        assert_eq!(gitdir_of("gitdir:", root), None);
        assert_eq!(gitdir_of("not a pointer", root), None);
        assert_eq!(gitdir_of("", root), None);
        assert_eq!(default_branch_of("ref: refs/remotes/origin/main\n").as_deref(), Some("main"));
        assert_eq!(default_branch_of("ref: refs/remotes/upstream/release/1.x").as_deref(), Some("release/1.x"));
        assert_eq!(default_branch_of("abc123"), None);
        assert!(is_default_branch("main", None) && is_default_branch("master", None) && !is_default_branch("fix", None));
        assert!(is_default_branch("develop", Some("develop")) && !is_default_branch("main", Some("develop")));
    }

    #[test]
    fn git_status_in_its_second_form_gives_the_branch_how_far_it_is_and_how_many_files_differ() {
        let said = b"# branch.oid 5f3a9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b\n# branch.head fix-login\n# branch.upstream origin/fix-login\n\
# branch.ab +2 -1\n1 .M N... 100644 100644 100644 aaa bbb src/a.rs\n1 M. N... 100644 100644 100644 aaa bbb src/b.rs\n\
2 R. N... 100644 100644 100644 aaa bbb R100 new.rs\told.rs\nu UU N... 100644 100644 100644 100644 a b c conflict.rs\n\
? notes.txt\n! target/\n";
        let status = parse_status_v2(said);
        assert_eq!(status.branch.as_deref(), Some("fix-login"));
        assert_eq!((status.ahead, status.behind, status.dirty), (2, 1, 5), "ignored files are not changes");
        assert_eq!(status.upstream.as_deref(), Some("origin/fix-login"));
        assert_eq!(status.oid.as_deref(), Some("5f3a9c0"));
        assert!(!status.detached);
        // On a commit: no branch, and no upstream either.
        let detached = parse_status_v2(b"# branch.oid 5f3a9c0d1e2f3a4b5c6d7e8f9a0b1c2d3e4f5a6b\n# branch.head (detached)\n");
        assert_eq!((detached.branch, detached.detached, detached.ahead, detached.dirty), (None, true, 0, 0));
        // A repository with nothing committed yet.
        let fresh = parse_status_v2(b"# branch.oid (initial)\n# branch.head main\n? a.txt\n");
        assert_eq!((fresh.oid, fresh.branch.as_deref(), fresh.dirty), (None, Some("main"), 1));
        // Nothing said, or something else, is nothing.
        assert_eq!(parse_status_v2(b""), Status::default());
        assert_eq!(parse_status_v2(b"fatal: not a git repository\n"), Status::default());
        // A line that only starts with the letter is not a change.
        assert_eq!(parse_status_v2(b"1x not a record\n? ok\n").dirty, 1);
    }

    #[test]
    fn the_branch_of_a_folder_is_its_head_with_what_git_said_when_it_was_asked() {
        let head = Head::Branch("main".into());
        let said = Status { dirty: 4, ahead: 1, behind: 2, ..Status::default() };
        assert_eq!(
            branch_of(&head, Some(&said), None),
            Some(Branch { name: "main".into(), dirty: 4, ahead: 1, behind: 2, detached: false, is_default: true })
        );
        // Not asked yet: the name alone.
        assert_eq!(branch_of(&head, None, Some("develop")), Some(Branch { name: "main".into(), ..Branch::default() }));
        let commit = branch_of(&Head::Detached("fe2b300".into()), None, None).unwrap();
        assert!(commit.detached && !commit.is_default);
        assert_eq!(branch_of(&Head::Unknown, None, None), None);
    }

    /// The bytes the system hands over for a socket, as far as we read them.
    fn socket_bytes(kind: i32, state: i32, port: u16) -> Vec<u8> {
        let mut bytes = vec![0_u8; SOCKET_FDINFO];
        bytes[SOI_KIND..SOI_KIND + 4].copy_from_slice(&kind.to_ne_bytes());
        bytes[PRI_TCP + TCP_STATE..PRI_TCP + TCP_STATE + 4].copy_from_slice(&state.to_ne_bytes());
        bytes[PRI_TCP + LOCAL_PORT..PRI_TCP + LOCAL_PORT + 4].copy_from_slice(&i32::from(port.to_be()).to_ne_bytes());
        bytes
    }

    #[test]
    fn a_listening_tcp_socket_gives_its_port_and_nothing_else_does() {
        assert_eq!(listening_port(&socket_bytes(KIND_TCP, TCP_LISTEN, 3000)), Some(3000));
        assert_eq!(listening_port(&socket_bytes(KIND_TCP, TCP_LISTEN, 65535)), Some(65535));
        // Connected, not waiting; or UDP / a Unix socket (other kinds); or no port.
        assert_eq!(listening_port(&socket_bytes(KIND_TCP, 4, 3000)), None);
        assert_eq!(listening_port(&socket_bytes(1, TCP_LISTEN, 3000)), None);
        assert_eq!(listening_port(&socket_bytes(3, TCP_LISTEN, 3000)), None);
        assert_eq!(listening_port(&socket_bytes(KIND_TCP, TCP_LISTEN, 0)), None);
        // An answer that was cut short is not read past its end.
        assert_eq!(listening_port(&socket_bytes(KIND_TCP, TCP_LISTEN, 3000)[..300]), None);
        assert_eq!(listening_port(&[]), None);
    }

    #[test]
    fn the_listening_sockets_of_linux_are_read_from_its_table() {
        let table = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 00000000:0BB8 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 12345 1 0000000000000000 100 0 0 10 0\n\
   1: 0100007F:1435 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1000        0 22222 1 0000000000000000 100 0 0 10 0\n\
   2: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 67890 1 0000000000000000 100 0 0 10 0\n";
        assert_eq!(parse_proc_net_tcp(table), vec![(3000, 12345), (8080, 67890)]);
        assert_eq!(parse_proc_net_tcp(""), vec![]);
        assert_eq!(parse_proc_net_tcp("header only\n"), vec![]);
        assert_eq!(socket_inode("socket:[12345]"), Some(12345));
        assert_eq!(socket_inode("pipe:[12345]"), None);
        assert_eq!(socket_inode("/dev/null"), None);
    }

    #[test]
    fn a_folder_is_asked_about_git_not_twice_at_once_not_oftener_than_every_five_seconds_and_rarely_when_nothing_changed() {
        let start = Instant::now();
        let later = |secs| start + Duration::from_secs(secs);
        assert!(status_due(None, false, false, true, start), "never asked: ask");
        assert!(!status_due(None, true, false, true, start), "asking now: never twice at once");
        // Nothing heard: the folder in front every half minute, the others every three.
        assert!(!status_due(Some(start), false, false, true, later(29)));
        assert!(status_due(Some(start), false, false, true, later(30)));
        assert!(!status_due(Some(start), false, false, false, later(179)));
        assert!(status_due(Some(start), false, false, false, later(180)));
        // Something heard to change (another branch, HEAD or the index written, an agent said something): at once, but
        // not within five seconds of the last time, nor while it is being asked.
        assert!(!status_due(Some(start), false, true, false, later(4)));
        assert!(status_due(Some(start), false, true, false, later(5)));
        assert!(!status_due(Some(start), true, true, true, later(60)));
    }

    #[test]
    fn ports_are_looked_for_when_a_program_changes_a_few_times_while_it_starts_and_every_ten_seconds() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        assert!(ports_due(None, None, start), "never looked: look");
        // Quiet: every ten seconds.
        assert!(!ports_due(Some(start), None, at(9)));
        assert!(ports_due(Some(start), None, at(10)));
        // The program changed after the look: at once.
        assert!(ports_due(Some(start), Some(at(3)), at(3)));
        // Just changed and looked: every two seconds for twelve, so that a server that takes a moment is found.
        assert!(!ports_due(Some(at(3)), Some(at(3)), at(4)));
        assert!(ports_due(Some(at(3)), Some(at(3)), at(5)));
        assert!(!ports_due(Some(at(13)), Some(at(3)), at(15)), "twelve seconds after the change the quick looks end");
        assert!(!ports_due(Some(at(14)), Some(at(3)), at(20)));
        assert!(ports_due(Some(at(14)), Some(at(3)), at(24)));
    }

    #[test]
    fn a_while_is_said_in_one_short_word() {
        assert_eq!(ago(100, 100), "now");
        assert_eq!(ago(159, 100), "now");
        assert_eq!(ago(160, 100), "1m");
        assert_eq!(ago(100 + 3 * 3600, 100), "3h");
        assert_eq!(ago(100 + 2 * 86400, 100), "2d");
        assert_eq!(ago(10, 100), "now", "a time in the future is now, not a wrap-around");
    }
}
