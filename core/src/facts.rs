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

/// How a pull request stands. A draft is an open one that is not ready for review; the window makes this of what GitHub said
/// (`workspace/tab_facts.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrState {
    Open,
    Draft,
    Merged,
    Closed,
}

/// What a pull request's checks add up to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checks {
    Passing,
    Failing,
    Pending,
    /// It has none, or it does not matter any more (a merged or a closed one).
    Absent,
    Unknown,
}

/// The pull request of a branch, as far as a row of the list of tabs says it (`Facts::pr`).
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

/// How long after they were said the last words of an agent are still the preview of its row: a day, in seconds.
pub const PREVIEW_STALE: u64 = 24 * 60 * 60;

/// Everything a tab says of itself. A fact that is not known is `None` or empty, and is not shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub branch: Option<Branch>,
    /// What the programs of its panes listen on, sorted, once each.
    pub ports: Vec<u16>,
    /// The pull request of the branch, as the window last heard it from GitHub (`ship::branch` keeps the folder asked on the policy of
    /// `gitops::watcher`); none where the branch has none, or GitHub was not asked or did not answer.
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

    /// The facts as a row's preview reads them at `now` (Unix seconds): the last words are left out once they were said more than a day ago (`PREVIEW_STALE`), because a row
    /// says what its tab is at and a day-old answer says what it was. Words with no time (`Last::at` is none: they were there when the window began) are kept, since nothing
    /// says they are old. The card keeps every answer, with how long ago it was said.
    pub fn fresh(&self, now: u64) -> std::borrow::Cow<'_, Facts> {
        match &self.last {
            Some(last) if last.at.is_some_and(|at| now.saturating_sub(at) > PREVIEW_STALE) => std::borrow::Cow::Owned(Facts { last: None, ..self.clone() }),
            _ => std::borrow::Cow::Borrowed(self),
        }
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

    #[cfg(any(test, test_support))]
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

/// `text` at most `most` characters long, cut at the end with a `…`, between whole clusters (`graphemes::head`: a family of emoji or a
/// letter with its accents is kept whole or left out).
pub fn cut_chars(text: &str, most: usize) -> String {
    let count = text.chars().count();
    if count <= most {
        return text.to_string();
    }
    if most == 0 {
        return String::new();
    }
    let mut cut = crate::graphemes::head(text, most - 1).to_string();
    cut.truncate(cut.trim_end().len());
    cut.push(ELLIPSIS);
    cut
}

/// The most characters that a cut steps back over to leave the word it would fall in: a longer word is cut where `cut_chars` cuts it.
const MOST_STEPPED_BACK: usize = 20;

/// `text` cut as `cut_chars` cuts it, except that a cut that falls inside a word falls before the word, so that a line told to a Manager does not end in half of one (`cr...`). The comma or colon left at
/// the end of what is kept goes with the word. A word longer than `MOST_STEPPED_BACK`, a text with no space in the end of what is kept (Chinese, a line of emoji) and a cut between words are cut as `cut_chars` cuts them.
fn cut_chars_at_word(text: &str, most: usize) -> String {
    let cut = cut_chars(text, most);
    if text.chars().count() <= most {
        return cut;
    }
    let Some(kept) = cut.strip_suffix(ELLIPSIS) else {
        return cut;
    };
    let inside_a_word = kept.chars().next_back().is_some_and(char::is_alphanumeric) && text[kept.len()..].chars().next().is_some_and(char::is_alphanumeric);
    let Some(space) = kept.rfind(char::is_whitespace).filter(|_| inside_a_word) else {
        return cut;
    };
    if kept[space..].chars().count() > MOST_STEPPED_BACK {
        return cut;
    }
    let words = kept[..space].trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':'));
    if words.is_empty() {
        return cut;
    }
    format!("{words}{ELLIPSIS}")
}

/// `text` at most `most` characters long, cut in the middle with a `…`: the end of a branch name (`login-form`) is as
/// telling as its start (`feature/`), and a cut at the end loses that one. Both pieces are whole clusters (`graphemes`): one that does not
/// fit in its half is left out, and the room is not given to the other.
pub fn cut_middle(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    match most {
        0 => String::new(),
        1 => ELLIPSIS.to_string(),
        _ => {
            let keep = most - 1;
            let (head, tail) = (keep.div_ceil(2), keep / 2);
            let mut out = crate::graphemes::head(text, head).to_string();
            out.push(ELLIPSIS);
            out.push_str(crate::graphemes::tail(text, tail));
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
/// `✗`, `…`); the `✗` is the one colour a pull request gets. The list of tabs draws this after a tab's name.
pub fn pr_pieces(pr: &PrFact) -> Vec<Piece> {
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
/// request: `fix-login ●3 ↑1 · :3000 · Done: tests pass`. What has to give does so in an order: the last message is
/// cut, and left out when what is left of it is not worth a line; then the ports, then the pull request; the name of
/// the branch is cut in the middle last. Nothing known (or nothing wanted) is an empty line. The last message is said as it
/// was said: no quotes of ours go round it, so that a quote in it is the speaker's and nothing else is.
pub fn line(facts: &Facts, shown: Shown, room: usize) -> Vec<Piece> {
    line_by(facts, shown, room, false)
}

/// `line` for the row of a stack of panes (`by`): the last message is told as the pane that said it said it (`dsh · Done: tests pass`), since a stack has more than one agent in it and the
/// words under its name are the latest of any of them. A message that has no one to say it (`Last::who` is empty) stands alone, as it does for a tab of one pane (`by` false).
pub fn line_by(facts: &Facts, shown: Shown, room: usize, by: bool) -> Vec<Piece> {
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
        if let Some(last) = facts.last.as_ref().filter(|last| !last.text.trim().is_empty()) {
            let left = room.saturating_sub(spent + if parts.is_empty() { 0 } else { sep });
            // The words go in as they were said, after the name of who said them for a stack. A few words are worth the line when all of them fit; a cut one needs room for a dozen
            // characters to say something.
            let lead = if by && !last.who.trim().is_empty() { format!("{}{SEP}", last.who.trim()) } else { String::new() };
            let lead_len = lead.chars().count();
            let whole = lead_len + last.text.chars().count() <= left;
            if left >= lead_len + LEAST_LAST || whole || (spent == 0 && left > lead_len) {
                parts.push(vec![Piece::calm(format!("{lead}{}", cut_chars(&last.text, left - lead_len)))]);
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
    // The row's words say more than the word when they begin with it (`Needs approval` is the word of a request to be allowed something, and a wait says either, in the words of the window).
    let said_more = |begin: &str| said.starts_with(begin).then(|| said.clone());
    let (text, tone, dated) = match state {
        AgentState::Waiting => (said_more(word).or_else(|| said_more(tr!("Needs approval"))).unwrap_or_else(|| word.to_string()), Tone::Waiting, true),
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
    // How long it has stood, once that is news: a minute.
    let text = match held.filter(|secs| dated && *secs >= 60) {
        Some(secs) => format!("{text}{SEP}{}", crate::elapsed::span(secs)),
        None => text,
    };
    Some((text, tone))
}

/// The line that says how a tab stands, cut for the well that the card sets a loud one in (`card_kit::Row::note_well`): the reason, which is what stands before the first colon (`Needs you`,
/// `Needs approval`, `Failed`), and what is said after it, the question or what failed. A line with no colon, or none after it, is the reason alone.
pub fn reason_and_message(line: &str) -> (&str, Option<&str>) {
    match line.split_once(": ") {
        Some((reason, message)) if !reason.trim().is_empty() && !message.trim().is_empty() => (reason, Some(message)),
        _ => (line, None),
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
    /// Whose words a row that quotes someone is, and when they were said (`Last`): the card sets them on the label's line (`Last · reviewer · 2m ago`), where a clamp of the words
    /// cannot take them away, and a script reads them after the words as it always did (`plain`). Empty for every other row.
    pub by: Vec<String>,
}

/// The label of the row that says how many files changed: its value (`3 files changed`) says what it is, so the card draws it with no label over it.
pub const CHANGES: &str = "Changes";

impl Row {
    /// It is the line of how the tab stands, which has the whole width of the card.
    pub fn is_state(&self) -> bool {
        self.label == STATE
    }

    /// Its value says what it is, so a label over it would say it twice (his A1013d): the card draws it as the one line.
    pub fn says_itself(&self) -> bool {
        self.label == CHANGES
    }

    /// The row as one string, the way a script reads it: the words, and after them in brackets whose they are and when they were said (`"Updated the docs" (claude, 1m ago)`).
    pub fn plain(&self) -> String {
        if self.by.is_empty() { self.value.clone() } else { format!("{} ({})", self.value, self.by.join(", ")) }
    }

    /// The label as the card sets it, in the words of the window: `Last`, and after it whose words they are, about whom when they are about a helper, and when they were said, in the one line.
    pub fn label_line(&self) -> String {
        let label = label_words(self.label);
        if self.by.is_empty() { label.to_string() } else { format!("{label} \u{b7} {}", self.by.join(" \u{b7} ")) }
    }
}

/// The words of the window for the labels of the card (the rows keep the English label, which the card and the scripts tell them by).
fn label_words(label: &'static str) -> &'static str {
    match label {
        "Last" => tr!("Last"),
        "Branch" => tr!("Branch"),
        "Ports" => tr!("Ports"),
        "Pull request" => tr!("Pull request"),
        "Remote" => tr!("Remote"),
        other => other,
    }
}

fn row(label: &'static str, value: impl Into<String>, tone: Tone) -> Row {
    Row { label, value: value.into(), tone, links: Vec::new(), by: Vec::new() }
}

/// The card: what the tab does or waits for, then the last thing its agent said, whole and with who said it and when, and then a
/// row for each fact that says something, with what the line leaves out (every port, how far the branch is from its remote). The
/// branch is a row only when it is not the usual one (the project's default, with nothing changed in it says nothing), and the changes
/// only when there are some. The last sentence is not a row when the state has said it already (an agent that works says what it does
/// and that is also its last word), and a state in a colour of its own (a question to answer, a failure) is the one coloured line:
/// the changes are said calmly beside it, as the sidebar does for the dot of a branch. What a later fact adds goes at the end.
#[cfg(any(test, test_support))]
pub fn card(facts: &Facts, now: u64) -> Vec<Row> {
    card_with(facts, now, &[])
}

/// `card` for a tab that has helpers (`family` are their names): a last word that is a note about one of them (`reviewer needs you: Run the tests?`) is told as that helper's, with
/// its name where whose it is stands, and is left out when the line of how the tab stands says what the helper said (the head says it once, his A1146e/f).
pub fn card_with(facts: &Facts, now: u64, family: &[&str]) -> Vec<Row> {
    let mut rows = Vec::new();
    let accent = facts.state.as_ref().is_some_and(|(_, tone)| *tone != Tone::Calm);
    let said_above = |text: &str| facts.state.as_ref().is_some_and(|(words, _)| !text.is_empty() && words.contains(text));
    if let Some((words, tone)) = &facts.state {
        rows.push(row(STATE, words.clone(), *tone));
    }
    if let Some(last) = facts.last.as_ref() {
        // A note about a helper is the helper's: its name stands where whose the words are stands, and what it said is the quotation. A note with no words of its own (a helper
        // that only stopped) is its row's word in the list of helpers, and not a row here.
        let note = helper_note(&last.text, family);
        let (text, who) = match &note {
            Some(note) => (note.said, note.who),
            None => (last.text.as_str(), last.who.as_str()),
        };
        if !text.is_empty() && !said_above(text) {
            let mut said = row("Last", text, Tone::Calm);
            // Words of the Manager that name one of its helpers are about that helper (`omp` said of `Antigravity` that it waits for input): the label's line says it, after who said it.
            let about = if note.is_none() { about_helper(text, who, family) } else { None };
            said.by = [
                Some(who.to_string()).filter(|who| !who.is_empty()),
                about.map(|name| tr_f!("about {name}", name = name)),
                last.at.map(|at| crate::elapsed::ago(now.saturating_sub(at))),
            ]
            .into_iter()
            .flatten()
            .collect();
            rows.push(said);
        }
    }
    if let Some(branch) = &facts.branch {
        if branch.detached || !branch.is_default {
            let name = if branch.detached { tr_f!("detached at {name}", name = branch.name) } else { branch.name.clone() };
            rows.push(row("Branch", name, Tone::Calm));
        }
        if branch.dirty > 0 {
            let tone = if accent { Tone::Calm } else { Tone::Dirty };
            // A counted noun, as every other count of files is: the form follows the count in Russian, and a count from a thousand up has its comma.
            let changed = tr_n!(branch.dirty, "{n} file changed", "{n} files changed", n = crate::diff::thousands(branch.dirty as usize));
            rows.push(row(CHANGES, changed, tone));
        }
        let (ahead, behind) = (branch.ahead, branch.behind);
        if ahead > 0 || behind > 0 {
            let words: Vec<String> = [(ahead > 0).then(|| tr_f!("{n} ahead", n = ahead)), (behind > 0).then(|| tr_f!("{n} behind", n = behind))]
                .into_iter()
                .flatten()
                .collect();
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
            PrState::Open => tr!("open"),
            PrState::Draft => tr!("draft"),
            PrState::Merged => tr!("merged"),
            PrState::Closed => tr!("closed"),
        };
        let checks = match pr.checks {
            Checks::Passing => format!(", {}", tr!("checks passing")),
            Checks::Failing => format!(", {}", tr!("checks failing")),
            Checks::Pending => format!(", {}", tr!("checks running")),
            Checks::Absent | Checks::Unknown => String::new(),
        };
        let tone = if pr.checks == Checks::Failing { Tone::Failing } else { Tone::Calm };
        rows.push(row("Pull request", format!("#{} {state}{checks}", pr.number), tone));
    }
    rows
}

// ---- the programs of a tab ----------------------------------------------------------------------------------------

/// How many rows of programs a card shows before it counts the others.
pub const PROGRAMS_SHOWN: usize = 8;
/// The most characters of a folder that a row keeps: a longer path loses its middle and keeps the name of the folder it ends in.
const PROGRAM_FOLDER: usize = 34;

/// An agent that runs in a pane, as the window has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentLine {
    /// What it is called: `Claude Code`, or the name its tab was given (`builder`).
    pub name: String,
    /// How it says it is, as its tab takes it; none is an agent that has said nothing, and a row has no word for that.
    pub state: Option<AgentState>,
    /// The first sentence of what it said last (`first_sentence`, the words the tab's `Last` row has); none when it has said nothing.
    pub said: Option<String>,
    /// For how many seconds it has stood as `state` says (`rail::Agent::for_secs`): the row says it after the word, from a minute.
    pub held: Option<u64>,
    /// The model it runs on and its level, in the agent's own words, where its Thread says them (`family::how_words`); none for an agent in a
    /// terminal, which has no Thread to ask.
    pub how: Option<String>,
}

/// What the window has of one pane, for the list of programs in the card of a tab (and, for its own panes alone, the pile of its row): the
/// panes of the tab in the order they lie, and after them the panes those began that are in other tabs. `M` is the mark the window draws for the pane (a picture and a colour):
/// it goes to the row and is never read here, so that this file keeps no window in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneLine<M> {
    pub pane: u32,
    pub mark: M,
    /// The program in front, as a person calls it (`python3 dash.py` is `dash.py`); none when nothing is known of it yet.
    pub program: Option<String>,
    /// Set when an agent runs in the pane.
    pub agent: Option<AgentLine>,
    /// Where the program works: the whole path.
    pub folder: Option<String>,
    /// How the program ended, once it has.
    pub exited: Option<i32>,
    /// The pane that began this one (`cursio agent start`).
    pub parent: Option<u32>,
    /// The name it was given, which names it before anything else: the tab that holds only this pane has one (`cursio agent start --name
    /// builder`), and a pane that stands beside its parent in a shared tab keeps the one it was started with; the Sessions panel calls the
    /// pane so.
    pub called: Option<String>,
}

/// One row of the list of programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProgramRow<M> {
    pub pane: u32,
    pub mark: M,
    /// What it is called: an agent by its name, any other program as it was started.
    pub name: String,
    /// Where it works, from the home folder (`~/new/agent-fleet`).
    pub folder: Option<String>,
    /// How it stands. An agent says it in its own word (`Working`, `Needs you`, `Done`, `Failed`), and any other program only once it
    /// has ended: `Done` after 0, `Failed (exit 3)` after any other code. A program that runs has none: nobody has told what it is at.
    pub word: Option<String>,
    pub tone: Tone,
    /// Another pane began it, and that one has a row above it.
    pub kid: bool,
    /// What the agent in the pane said last, in one sentence (`AgentLine::said`): the row says it between the name and the folder, so
    /// that two agents in a tab are told apart by their own words. A program that is no agent has none.
    pub said: Option<String>,
    /// For how many seconds the agent has stood as its word says (`AgentLine::held`): none for a program that is no agent and for one that ended.
    pub held: Option<u64>,
    /// What the agent runs on (`AgentLine::how`), said after the folder.
    pub how: Option<String>,
}

impl<M> ProgramRow<M> {
    /// Whether the agent in the pane is at work: the one state in which its row has a second line (`said_line`).
    pub fn works(&self) -> bool {
        self.word.as_deref() == Some(crate::activity::state_word(Some(AgentState::Working)))
    }

    /// The sentence the card draws under this row (his A1013d: a pane is ONE line, and a second line only for a pane that works, so that the card
    /// is not a wall of sentences). An agent that is done, waits or failed has said it already: in how the tab stands, or in the tab's `Last` row.
    pub fn said_line(&self) -> Option<&str> {
        self.said.as_deref().filter(|_| self.works())
    }
}

/// Whether a pane has a row: its program ended, an agent runs in it, or the program in front is no shell. A shell at its prompt is
/// the pane's own business, and a row for it would say nothing a tab does not.
pub fn is_listed(program: Option<&str>, agent: bool, exited: Option<i32>) -> bool {
    exited.is_some() || agent || program.is_some_and(|name| !name.trim().is_empty() && !crate::procinfo::is_shell(name))
}

/// The list of programs of a tab, with the folders from the home of this computer. See `programs_at`.
pub fn programs<M: Clone>(lines: &[PaneLine<M>]) -> Vec<ProgramRow<M>> {
    programs_at(lines, crate::procinfo::home().as_deref())
}

/// The rows of the card's list of programs, from the panes of a tab in the order they lie and then the panes they began: each pane that
/// has a row in turn, and right after it the panes it began, one level whatever the depth (as the Sessions panel stands a family: the
/// head is the farthest pane above that has a row, and the others stand under it in the order they came). A pane that began panes but
/// has no row of its own (a shell at its prompt) leaves them to stand as any other. A tab with fewer than two rows has no list: what
/// one program says of itself is in the line of how the tab stands, and a list of one would say it twice. The lines of the card are the
/// tab's panes and then the panes those began in other tabs; the pile mark of a tab's row counts the panes of the tab alone (`Row::panes`, as the strip's cards
/// do, a shell at its prompt too), since a pane that stands in a tab of its own has a row there.
pub fn programs_at<M: Clone>(lines: &[PaneLine<M>], home: Option<&Path>) -> Vec<ProgramRow<M>> {
    let listed: Vec<bool> = lines.iter().map(|line| is_listed(line.program.as_deref(), line.agent.is_some(), line.exited)).collect();
    let place = |pane: u32| lines.iter().position(|line| line.pane == pane);
    // The farthest pane above each one that has a row. A ring of panes that each began the one before is walked once.
    let heads: Vec<Option<usize>> = lines
        .iter()
        .enumerate()
        .map(|(at, line)| {
            let (mut found, mut next) = (None, line.parent);
            for _ in 0..lines.len() {
                let Some(above) = next.and_then(place).filter(|above| *above != at) else { break };
                if listed[above] {
                    found = Some(above);
                }
                next = lines[above].parent;
            }
            found
        })
        .collect();
    let mut order: Vec<(usize, bool)> = Vec::new();
    for at in (0..lines.len()).filter(|at| listed[*at] && heads[*at].is_none()) {
        order.push((at, false));
        order.extend((0..lines.len()).filter(|kid| listed[*kid] && heads[*kid] == Some(at)).map(|kid| (kid, true)));
    }
    // What stands under a ring of heads is under none of them: each of those is put where it came.
    let left: Vec<usize> = (0..lines.len()).filter(|at| listed[*at] && !order.iter().any(|(done, _)| done == at)).collect();
    order.extend(left.into_iter().map(|at| (at, false)));
    if order.len() < 2 {
        return Vec::new();
    }
    order.into_iter().map(|(at, kid)| row_of(&lines[at], kid, home)).collect()
}

/// The rows of the card of a tab of several panes (`build147`, t4): ONE row for each pane, in the order of `lines`, a shell at its prompt too. The
/// list of programs (`programs`) leaves such a pane out because nobody told what it is at, but the stack draws a card for every pane of the tab, so the
/// card that is rested on lists them all. `own` are the panes of the tab itself: a pane that stands in another tab is a step in, as it is in the list of
/// programs. A tab with one pane has no list (its line of how it stands says it).
pub fn pane_rows<M: Clone>(lines: &[PaneLine<M>], own: &[u32]) -> Vec<ProgramRow<M>> {
    pane_rows_at(lines, own, crate::procinfo::home().as_deref())
}

/// `pane_rows` with the home folder given, for a test.
pub fn pane_rows_at<M: Clone>(lines: &[PaneLine<M>], own: &[u32], home: Option<&Path>) -> Vec<ProgramRow<M>> {
    if own.len() < 2 {
        return Vec::new();
    }
    lines.iter().map(|line| row_of(line, !own.contains(&line.pane), home)).collect()
}

/// What a pane is called in the list: the name it was given, else the agent that runs in it, else the program in front, and a `Terminal` when none of them says what it is.
pub fn called<M>(line: &PaneLine<M>) -> &str {
    let named = |name: &str| !name.trim().is_empty() && !is_version(name);
    let agent = line.agent.as_ref().map(|agent| agent.name.as_str());
    [line.called.as_deref(), agent, line.program.as_deref()].into_iter().flatten().find(|name| named(name)).map_or(tr!("Terminal"), str::trim)
}

/// Whether a name is only a version (`19.0.0`, `v2.1.19`): the name of a binary that is kept in a folder of its version, which says nothing of what the program is. A pane that
/// runs one is a terminal with a program in it (his picture 5 of A1146e had a row called `19.0.0`), and its row says that.
pub fn is_version(name: &str) -> bool {
    let name = name.trim();
    let digits = name.strip_prefix(['v', 'V']).unwrap_or(name);
    digits.contains('.') && !digits.ends_with('.') && digits.starts_with(|c: char| c.is_ascii_digit()) && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// What a Manager's last word says when it is a note about one of its helpers: whose it is (the helper's name) and what was said, which is nothing for a helper that only stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelperNote<'a> {
    pub who: &'a str,
    pub said: &'a str,
}

/// The note that the Manager's Thread keeps of a helper (`manager::wake_note`: `reviewer needs you: Run the tests?`, `builder is done: “Wrote the schema”`, `fixer failed: exit 1`),
/// and the line that a pane's status carries for a helper's question (`Subagent pane 5 (reviewer): Run the tests?`), as the helper's: none for any other sentence. A name in
/// the note is one of `family` (the helpers the card lists), a whole word, so that `reviewers need you` and `reviewer asked about the needs you have` are nobody's.
pub fn helper_note<'a>(text: &'a str, family: &[&'a str]) -> Option<HelperNote<'a>> {
    let text = text.trim();
    // `Subagent pane 1048577 (reviewer): Run the tests?`: the name is in brackets after the number.
    if let Some(rest) = text.strip_prefix("Subagent pane ") {
        let (number, rest) = rest.split_once(' ')?;
        let (name, said) = rest.strip_prefix('(')?.split_once(')')?;
        if number.chars().all(|c| c.is_ascii_digit()) && !number.is_empty() && !name.trim().is_empty() {
            let said = said.strip_prefix(':').unwrap_or(said).trim();
            return Some(HelperNote { who: name.trim(), said });
        }
        return None;
    }
    let mut names: Vec<&str> = family.iter().copied().filter(|name| !name.trim().is_empty()).collect();
    // The longest first: `reviewer-2` is not `reviewer`.
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    for name in names {
        let Some(rest) = text.strip_prefix(name) else { continue };
        for (verb, quoted) in [(" needs you", false), (" is done", true), (" failed", false)] {
            let Some(after) = rest.strip_prefix(verb) else { continue };
            let said = match after.strip_prefix(':') {
                Some(said) => said.trim(),
                // Nothing may follow the verb but the end of the note: a word is not a note.
                None if after.trim().is_empty() => "",
                None => continue,
            };
            let said = if quoted { said.trim_matches(|c| c == '\u{201c}' || c == '\u{201d}') } else { said };
            return Some(HelperNote { who: name, said });
        }
    }
    None
}

/// The helper that some words are about: the first of `family` (the helpers the card lists) that the words name as a whole word, in any case (`Antigravity (agy, pane 1048577) waits for
/// input`), unless it is the one who said them (`said_by`): a helper's own words are about itself. None when no helper is named.
pub fn about_helper<'a>(text: &str, said_by: &str, family: &[&'a str]) -> Option<&'a str> {
    let word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    // Where the name stands in the words as a whole word, in any case: the byte it begins at.
    let find = |name: &str| {
        let name: Vec<char> = name.chars().collect();
        text.char_indices().find_map(|(at, _)| {
            let mut have = text[at..].chars();
            let mut len = 0;
            for &want in &name {
                let c = have.next().filter(|&c| same(c, want))?;
                len += c.len_utf8();
            }
            let before = text[..at].chars().next_back().is_some_and(word);
            let after = text[at + len..].chars().next().is_some_and(word);
            (!name.is_empty() && !before && !after).then_some(at)
        })
    };
    family
        .iter()
        .copied()
        .filter(|name| !name.trim().is_empty() && !name.eq_ignore_ascii_case(said_by.trim()))
        .filter_map(|name| find(name).map(|at| (at, std::cmp::Reverse(name.len()), name)))
        .min()
        .map(|(_, _, name)| name)
}

/// What `helper_note` finds for the line that a Manager's row says (`reviewer needs you: Run the tests?`) when the helpers are not known: the name is what stands before ` needs you: `,
/// at most 40 characters and with no colon in it. None for a sentence that is not a note about a helper.
pub fn helper_ask(text: &str) -> Option<HelperNote<'_>> {
    if let Some(note) = helper_note(text, &[]) {
        return Some(note);
    }
    let (who, said) = text.trim().split_once(" needs you: ")?;
    let (who, said) = (who.trim(), said.trim());
    (!who.is_empty() && !said.is_empty() && !who.contains(':') && who.chars().count() <= 40).then_some(HelperNote { who, said })
}

/// The rows of a card whose head is the pane that speaks for the tab (`lead`): that pane's row is the head over again and is left out, the panes it began come first, right under the
/// head that they hang from (each keeps its `kid`), and the tab's other panes follow them. A head that none of the rows is leaves them as they stand. `row` says which `ProgramRow`
/// an item is, so that the rows of the list of programs and the entries of the card of panes are both put in order here.
pub fn under_head<T, M>(items: Vec<T>, row: impl Fn(&T) -> &ProgramRow<M>, lead: u32) -> Vec<T> {
    if !items.iter().any(|item| row(item).pane == lead) {
        return items;
    }
    let (kids, own): (Vec<T>, Vec<T>) = items.into_iter().filter(|item| row(item).pane != lead).partition(|item| row(item).kid);
    kids.into_iter().chain(own).collect()
}

/// The first pane of the list that is not the tab's own (`own`) and waits for the person: a pane that one of the tab's began, whose
/// question the card of the tab says and Answer goes to. A pane of the tab itself is not looked for here: the card speaks for it already.
pub fn asking_kid<'a, M>(lines: &'a [PaneLine<M>], own: &[u32]) -> Option<&'a PaneLine<M>> {
    lines.iter().find(|line| !own.contains(&line.pane) && line.agent.as_ref().is_some_and(|agent| agent.state == Some(AgentState::Waiting)))
}

fn row_of<M: Clone>(line: &PaneLine<M>, kid: bool, home: Option<&Path>) -> ProgramRow<M> {
    let (word, tone) = match (line.exited, line.agent.as_ref().and_then(|agent| agent.state)) {
        (Some(0), _) => (Some(crate::activity::state_word(Some(AgentState::Done)).to_string()), Tone::Calm),
        (Some(code), _) => (Some(format!("{} (exit {code})", crate::activity::state_word(Some(AgentState::Error)))), Tone::Failing),
        (None, Some(state)) => {
            let tone = match state {
                AgentState::Waiting => Tone::Waiting,
                AgentState::Error => Tone::Failing,
                AgentState::Working | AgentState::Done => Tone::Calm,
            };
            (Some(crate::activity::state_word(Some(state)).to_string()), tone)
        }
        // An agent that has said nothing is at rest, in the list's word for it (`Idle`); a program that is no agent has none: nobody has told what it is at.
        (None, None) if line.agent.is_some() => (Some(crate::activity::state_word(None).to_string()), Tone::Calm),
        (None, None) => (None, Tone::Calm),
    };
    let folder = line.folder.as_deref().map(str::trim).filter(|folder| !folder.is_empty());
    ProgramRow {
        pane: line.pane,
        mark: line.mark.clone(),
        name: called(line).to_string(),
        folder: folder.map(|folder| crate::activity::cut_path(&from_home(folder, home), PROGRAM_FOLDER)),
        word,
        tone,
        kid,
        said: line.agent.as_ref().and_then(|agent| agent.said.as_deref()).map(str::trim).filter(|said| !said.is_empty()).map(str::to_string),
        // How long it has stood so is the agent's: a program that ended is dated by nothing the row knows.
        held: line.agent.as_ref().filter(|_| line.exited.is_none()).and_then(|agent| agent.held),
        how: line.agent.as_ref().and_then(|agent| agent.how.clone()),
    }
}

/// A path as a person writes it from home: `/Users/me/new/app` is `~/new/app` and home itself `~`; a path elsewhere is as it is.
fn from_home(path: &str, home: Option<&Path>) -> String {
    let place = Path::new(path);
    // Home is told by its words as the system tells words apart: a Windows disk does not tell `Users\Me` from `users\me`, so a program that was started in the other letters is in the same home.
    match home.filter(|home| crate::os_fs::is_within(place, home)) {
        Some(home) => {
            let rest: std::path::PathBuf = place.components().skip(home.components().count()).collect();
            if rest.as_os_str().is_empty() { "~".to_string() } else { crate::os_paths::tilde_form(&rest) }
        }
        None => path.to_string(),
    }
}

/// The rows a card shows, and how many it leaves for the line that counts them (`+ 3 more`).
pub fn cut_programs<M>(rows: &[ProgramRow<M>]) -> (&[ProgramRow<M>], usize) {
    let shown = rows.len().min(PROGRAMS_SHOWN);
    (&rows[..shown], rows.len() - shown)
}

/// The rows as a script reads them, one line each: the name, the folder when there is one, and after a colon the word when there is one.
pub fn programs_plain<M>(rows: &[ProgramRow<M>]) -> Vec<String> {
    rows.iter()
        .map(|row| {
            let folder = row.folder.as_deref().map(|folder| format!(" {folder}")).unwrap_or_default();
            let word = row.word.as_deref().map(|word| format!(": {word}")).unwrap_or_default();
            format!("{}{}{folder}{word}", if row.kid { "> " } else { "" }, row.name)
        })
        .collect()
}

/// Whether one of the rows says what the tab's `Last` row would say. A tab whose list of programs draws what an agent that works said
/// (`said_line`) has the words of its last one on that agent's row, so the `Last` row, which is the sentence of the first pane that has one,
/// would say them twice and is left out. It stays when no row draws its words: the pane that said it is not at work (its row has one line),
/// has no row in the list (it is past the cut, or it is not listed), or the tab has no list at all (one program), where nothing else says it.
pub fn rows_say<'a, M: 'a>(rows: impl IntoIterator<Item = &'a ProgramRow<M>>, last: &Last) -> bool {
    let words = last.text.trim();
    !words.is_empty() && rows.into_iter().any(|row| row.said_line() == Some(words))
}

// ---- the last message ---------------------------------------------------------------------------------------------

/// The most characters kept of a last message: a line holds what fits and a card a little more.
const LAST_MOST: usize = 200;

/// The first sentence of what an agent said, in Markdown, as plain text: the fenced code and the marks of the
/// formatting are left out (`**bold**`, `` `code` ``, `# Heading`, `- item`, `[a link](url)`), and the text is cut at the
/// first full stop that ends a sentence. An empty answer is `None`.
pub fn first_sentence(markdown: &str) -> Option<String> {
    let text = plain_line(markdown);
    let first = end_of_sentence(&text).map_or(text.as_str(), |end| &text[..end]);
    let first = cut_chars(first.trim(), LAST_MOST);
    (!first.is_empty()).then_some(first)
}

/// The first line of what an agent said that has words in it, as a person reads it and not as it was written (`plain_lines` has them all).
/// Nothing said is an empty line.
pub fn plain_line(markdown: &str) -> String {
    plain_lines(markdown).next().unwrap_or_default()
}

/// The lines of what an agent said that have words in them, in the order they were said, each as a person reads it and not as it was
/// written: no mark of a heading, a quote, a bullet or a number in front of it, none of emphasis or code round its words, a link as its text,
/// the box of a task as `\u{2610}` or `\u{2611}`. A `#`, a `*` or a `~` that is part of the words stays (`issue #42`, `C#`, `2 * 3`, `~/app`).
/// What says no words is passed over: the blank lines, a fence and all that is in it, a rule, a table with all its rows, and a line that is
/// only the mark of a list (`-`, `3.`, `- [ ]`). It is the ONE place that says which line of an answer is its first (b717): the grey line of
/// the head, the rail, the overview card, the Go-to-a-tab row, the recap of a session and the message that a finished agent leaves
/// (`wire::tidy_answer`) all take it, so that none of them shows the markup of an answer that began with a table. The lines are read as they
/// are asked for, so that a long answer costs what the first words of it cost.
pub fn plain_lines(markdown: &str) -> impl Iterator<Item = String> + '_ {
    scan(markdown, false).map(|line| line.text)
}

/// A line of an answer that says words, as `scan` finds it.
struct Said {
    /// The words, as a person reads them; the line itself, with its blanks cut, for a line of code.
    text: String,
    /// Whether the line is code from inside a fence (`scan` gives those only when asked).
    code: bool,
    /// Whether a table, a rule or a fence with nothing in it stood between this line and the one before it: the two are then no one passage.
    apart: bool,
}

/// The lines of an answer that say words (`plain_lines`), and with `code` the lines inside a fence too, as they stand.
fn scan(markdown: &str, code: bool) -> impl Iterator<Item = Said> + '_ {
    let mut lines = markdown.lines().map(str::trim).peekable();
    // The fence that is open (its mark and how many of it opened it), whether the line before was a row of a table, whether the fence that is open has had a
    // line of code to give, and whether something that says no words stood since the last line given.
    let (mut fence, mut table, mut filled, mut apart) = (None::<(char, usize)>, false, false, false);
    std::iter::from_fn(move || {
        while let Some(line) = lines.next() {
            // What is inside a fence is code, whatever it looks like; only the line of its marks ends it.
            if let Some((mark, count)) = fence {
                if closes_fence(line, mark, count) {
                    fence = None;
                    apart |= !filled;
                } else if code && !line.is_empty() {
                    filled = true;
                    return Some(Said { text: line.to_string(), code: true, apart: std::mem::take(&mut apart) });
                }
                continue;
            }
            if let Some(opened) = opens_fence(line) {
                (fence, table, filled) = (Some(opened), false, false);
                continue;
            }
            // A row of a table begins with a pipe, or has one in a table that began with a header (the row of dashes under it tells it, and
            // after it every line with a pipe is a row, down to the blank line or the first line that has none). A pipe in a sentence is a word.
            let row = line.starts_with('|') || (line.contains('|') && (table || lines.peek().is_some_and(|next| is_delimiter_row(next))));
            table = row;
            if row || line.is_empty() || line.chars().all(|c| matches!(c, '-' | '=' | '*' | '_' | '|' | ':' | ' ')) {
                apart |= !line.is_empty();
                continue;
            }
            let plain = plain_words(line);
            if !plain.is_empty() {
                return Some(Said { text: plain, code: false, apart: std::mem::take(&mut apart) });
            }
        }
        None
    })
}

/// The line that tells a finished turn to the one who asked for it: the first line of the answer that says words (`plain_line`) and, when that line breaks off with
/// a colon so that the sentence goes on in the next (`The first line of README.md is:` and then the line itself, inside a fence, in a list or in a paragraph of its
/// own), the two as one line, cut at the length that a last message keeps, before the word that the cut would fall in (`cut_chars_at_word`). The next line is read as the first is (no mark of a list, a heading, a quote or
/// emphasis), except a line of code, which is the words as they stand. A line whose colon is in the middle, a colon that ends the whole answer and one that a
/// table, a rule or a fence with nothing in it follows are told as they were, for the next line would not be what the colon promised.
pub fn lead_in_line(markdown: &str) -> String {
    let mut lines = scan(markdown, true);
    let Some(first) = lines.by_ref().find(|line| !line.code) else {
        return String::new();
    };
    if !first.text.ends_with([':', '\u{ff1a}']) {
        return first.text;
    }
    let goes_on = lines.next().filter(|next| !next.apart).map(|next| next.text.split_whitespace().collect::<Vec<_>>().join(" "));
    match goes_on {
        Some(next) if !next.is_empty() => cut_chars_at_word(&format!("{} {next}", first.text), LAST_MOST),
        _ => first.text,
    }
}

/// The marks and how many of them a line opens a fence with: three or more backticks or tildes, and for backticks no backtick in what
/// follows them (`` ```a``` `` is code in a line and no fence).
fn opens_fence(line: &str) -> Option<(char, usize)> {
    let mark = line.chars().next().filter(|mark| matches!(mark, '`' | '~'))?;
    let count = line.chars().take_while(|c| *c == mark).count();
    (count >= 3 && (mark == '~' || !line[count..].contains('`'))).then_some((mark, count))
}

/// Whether a line ends the fence that `count` of `mark` opened: only marks, and as many as opened it or more.
fn closes_fence(line: &str, mark: char, count: usize) -> bool {
    line.chars().all(|c| c == mark) && line.chars().count() >= count
}

/// Whether a line is the row of dashes under the header of a table: dashes, colons, blanks and at least one pipe (`|---|:---:|`, `--- | ---`).
fn is_delimiter_row(line: &str) -> bool {
    line.contains('|') && line.contains('-') && line.chars().all(|c| matches!(c, '-' | ':' | '|' | ' '))
}

/// One line of Markdown as its words: what stands in front of it is taken off first, then what is round the words.
fn plain_words(line: &str) -> String {
    let mut rest = line;
    let (mut heading, mut item) = (false, false);
    loop {
        let here = rest.trim_start();
        if let Some(quoted) = here.strip_prefix('>') {
            rest = quoted;
        } else if let Some(titled) = heading_text(here) {
            (rest, heading) = (titled, true);
        } else if let Some(bulleted) = bullet_text(here) {
            (rest, item) = (bulleted, true);
        } else if let Some(numbered) = numbered_text(here) {
            (rest, item) = (numbered, true);
        } else {
            rest = here;
            break;
        }
    }
    let text = if heading { without_closing_hashes(rest) } else { rest };
    // The box of a task is only one at the start of a list item: `[x]` in the middle of a line is what it says. A box with no words after it
    // is a list mark that nothing follows.
    let (boxed, text) = match (item, text.trim_end()) {
        (true, "[ ]" | "[x]" | "[X]") => (None, ""),
        (true, text) if text.starts_with("[ ] ") => (Some('\u{2610}'), &text[4..]),
        (true, text) if text.starts_with("[x] ") || text.starts_with("[X] ") => (Some('\u{2611}'), &text[4..]),
        (_, text) => (None, text),
    };
    let words = plain_inline(text).split_whitespace().collect::<Vec<_>>().join(" ");
    match boxed {
        Some(mark) if !words.is_empty() => format!("{mark} {words}"),
        _ => words,
    }
}

/// The text of a heading, when the line is one: one to six `#` and then a blank. A `#` that is stuck to its word (`#42`, `C#`) is a word.
fn heading_text(line: &str) -> Option<&str> {
    let hashes = line.chars().take_while(|c| *c == '#').count();
    let rest = &line[hashes..];
    ((1..=6).contains(&hashes) && rest.chars().next().is_none_or(char::is_whitespace)).then_some(rest)
}

/// A heading may end in hashes of its own (`## Part 1 ##`): they are no words of it, as the `#` of `C#` is.
fn without_closing_hashes(text: &str) -> &str {
    let text = text.trim_end();
    match text.rsplit_once(char::is_whitespace) {
        Some((head, tail)) if !tail.is_empty() && tail.chars().all(|c| c == '#') => head.trim_end(),
        _ => text,
    }
}

/// The text of a numbered item, when the line is one: `3. text` and `3) text` without their number.
fn numbered_text(line: &str) -> Option<&str> {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = &line[digits..];
    if digits == 0 || digits > 3 {
        return None;
    }
    // A number and its mark and nothing after them is a list mark that nothing follows.
    rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")).or_else(|| matches!(rest, "." | ")").then_some(""))
}

/// The text of a bulleted item, when the line is one: `- text`, `* text`, `+ text` and `\u{2022} text` without their mark, and none where
/// the mark stands alone. A mark that is stuck to its word is a word (`-1`, `*bold*`).
fn bullet_text(line: &str) -> Option<&str> {
    ["-", "*", "+", "\u{2022}"].iter().find_map(|bullet| {
        let rest = line.strip_prefix(bullet)?;
        (rest.is_empty() || rest.starts_with(char::is_whitespace)).then_some(rest)
    })
}

/// A part of a line of Markdown while its emphasis is not settled: words as they are, or a run of `*`, `_` or `~` that is a mark
/// only where another run of the same kind closes it.
enum Part {
    Words(String),
    Run { ch: char, len: usize, opens: bool, closes: bool },
}

/// The words of a line of Markdown: code as it was written, a link as its text, an emphasis without its marks, an escaped mark as itself.
/// A run of marks with nothing to close it (`src/*.rs`, `2 * 3`) is words, and so is a `_` inside a word (`snake_case`).
fn plain_inline(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut ahead = Ahead::default();
    let mut parts: Vec<Part> = Vec::new();
    let mut words = String::new();
    let mut at = 0;
    while at < chars.len() {
        let ch = chars[at];
        let next = chars.get(at + 1).copied();
        match ch {
            '\\' if next.is_some_and(|next| next.is_ascii_punctuation()) => {
                words.push(chars[at + 1]);
                at += 2;
            }
            '`' => {
                let len = chars[at..].iter().take_while(|c| **c == '`').count();
                match ahead.closing_ticks(&chars, at + len, len) {
                    Some(close) => {
                        words.extend(&chars[at + len..close]);
                        at = close + len;
                    }
                    None => {
                        words.extend(&chars[at..at + len]);
                        at += len;
                    }
                }
            }
            '[' | '!' if ch == '[' || next == Some('[') => {
                let open = if ch == '!' { at + 1 } else { at };
                match ahead.link_end(&chars, open) {
                    Some((label_end, end)) => {
                        let label: String = chars[open + 1..label_end].iter().collect();
                        words.push_str(&plain_inline(&label));
                        at = end;
                    }
                    None => {
                        words.push(ch);
                        at += 1;
                    }
                }
            }
            '<' => {
                if let Some((end, gap)) = html_tag(&chars, at) {
                    // A tag of HTML that a person put in Markdown says no words (`<details>`, `<summary>`, `<br>`): the words between two of them are the line's.
                    if gap {
                        words.push(' ');
                    }
                    at = end;
                } else {
                    match chars[at + 1..].iter().take_while(|c| **c != '<').take(MOST_ADDRESS + 1).position(|c| *c == '>').map(|n| at + 1 + n) {
                        Some(close) if is_address(&chars[at + 1..close]) => {
                            words.extend(&chars[at + 1..close]);
                            at = close + 1;
                        }
                        _ => {
                            words.push('<');
                            at += 1;
                        }
                    }
                }
            }
            '*' | '_' | '~' => {
                let len = chars[at..].iter().take_while(|c| **c == ch).count();
                let (before, after) = (at.checked_sub(1).map(|before| chars[before]), chars.get(at + len).copied());
                let spaced = |side: Option<char>| side.is_none_or(char::is_whitespace);
                let in_word = |side: Option<char>| ch == '_' && side.is_some_and(char::is_alphanumeric);
                let mark = if ch == '~' { len == 2 } else { len <= 3 };
                let opens = mark && !spaced(after) && !in_word(before);
                let closes = mark && !spaced(before) && !in_word(after);
                if opens || closes {
                    parts.push(Part::Words(std::mem::take(&mut words)));
                    parts.push(Part::Run { ch, len, opens, closes });
                } else {
                    words.extend(&chars[at..at + len]);
                }
                at += len;
            }
            c => {
                words.push(c);
                at += 1;
            }
        }
    }
    parts.push(Part::Words(words));
    // A run that closes is a mark with the nearest run of its kind before it that opened; both go, and what stood between them is left.
    let mut gone = vec![false; parts.len()];
    let mut open: Vec<usize> = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        let Part::Run { ch, len, opens, closes } = part else { continue };
        let same = |earlier: &usize| matches!(&parts[*earlier], Part::Run { ch: c, len: l, .. } if c == ch && l == len);
        if *closes && let Some(found) = open.iter().rposition(same) {
            gone[open[found]] = true;
            gone[at] = true;
            open.truncate(found);
            continue;
        }
        if *opens {
            open.push(at);
        }
    }
    let mut out = String::new();
    for (at, part) in parts.iter().enumerate() {
        match part {
            Part::Words(words) => out.push_str(words),
            Part::Run { ch, len, .. } if !gone[at] => out.push_str(&ch.to_string().repeat(*len)),
            Part::Run { .. } => {}
        }
    }
    out
}

/// Where the nearest `target` at or after `from` stands, with the look remembered: a look that begins at or after the place where the one before it began and no
/// later than what that one found has the same answer, and so has any look after one that found nothing. The looks of a line come in the order of the line.
#[derive(Default)]
struct Nearest {
    from: usize,
    found: Option<usize>,
    asked: bool,
}

impl Nearest {
    fn after(&mut self, chars: &[char], from: usize, target: char) -> Option<usize> {
        if self.asked && from >= self.from && self.found.is_none_or(|found| from <= found) {
            return self.found;
        }
        let found = chars.get(from..).and_then(|rest| rest.iter().position(|c| *c == target)).map(|n| from + n);
        *self = Self { from, found, asked: true };
        found
    }
}

/// What a line has ahead of the mark that is being read, found once for the line and only when a mark asks for it. A `[` looked to the end of the line for its `]`
/// and then for the `)` that closes its address, and a run of ticks looked for the run that closes it, each one again for the next mark of its kind: a line of a hundred
/// thousand `[` was read in the time of its square. A look is remembered now (`Nearest`), and the runs of ticks of a line are listed by their length when the first of them
/// asks, so that the answers are the ones that the looks gave, from the one pass.
#[derive(Default)]
struct Ahead {
    label: Nearest,
    address: Nearest,
    reference: Nearest,
    /// The place where each run of ticks begins, for each length of run, in the order of the line.
    runs: Option<std::collections::HashMap<usize, Vec<usize>>>,
}

impl Ahead {
    /// Where the run of exactly `len` ticks that closes the code which began before `from` is, if there is one.
    fn closing_ticks(&mut self, chars: &[char], from: usize, len: usize) -> Option<usize> {
        let runs = self.runs.get_or_insert_with(|| {
            let mut runs: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
            let mut at = 0;
            while at < chars.len() {
                if chars[at] == '`' {
                    let run = chars[at..].iter().take_while(|c| **c == '`').count();
                    runs.entry(run).or_default().push(at);
                    at += run;
                } else {
                    at += 1;
                }
            }
            runs
        });
        let starts = runs.get(&len)?;
        starts.get(starts.partition_point(|start| *start < from)).copied()
    }

    /// Where the label of the link that opens at `open` ends (its `]`) and where the link does: `[text](url)` and `[text][ref]` are
    /// links, `[text]` alone is not.
    fn link_end(&mut self, chars: &[char], open: usize) -> Option<(usize, usize)> {
        let close = self.label.after(chars, open, ']')?;
        let end = match chars.get(close + 1)? {
            '(' => self.address.after(chars, close + 2, ')')?,
            '[' => self.reference.after(chars, close + 2, ']')?,
            _ => return None,
        } + 1;
        Some((close, end))
    }
}

/// How far from its `<` the `>` of an address may stand (`<https://example.com>`): what is further is words. An address holds no `<`, so the look ends at the
/// next one, and a line of nothing but `<` is read in one pass.
const MOST_ADDRESS: usize = 2048;

/// The tags of HTML that Markdown lets through and that say no words of their own, by name in lower case. `Vec<String>`, `<T>` and `a < b` are no tags: a name
/// that is not one of these is a word, as are the ones that begin with a capital letter, which is how a type is written.
const HTML_TAGS: [&str; 41] = [
    "details", "summary", "br", "hr", "p", "div", "span", "img", "picture", "source", "sup", "sub", "kbd", "center", "table", "thead", "tbody", "tr", "td", "th",
    "ul", "ol", "li", "blockquote", "pre", "strong", "em", "b", "i", "u", "s", "a", "code", "h1", "h2", "h3", "h4", "h5", "h6", "dl", "dt",
];

/// The tags among `HTML_TAGS` that stand inside a word without breaking it (`<b>bold</b>er`): the others stand between words.
const INLINE_TAGS: [&str; 11] = ["span", "sup", "sub", "kbd", "strong", "em", "b", "i", "u", "s", "code"];

/// The longest tag that is read (a name and its attributes): a `<` with no `>` that near is a word.
const MOST_TAG: usize = 240;

/// Where the tag that begins at `at` (`<details>`, `</summary>`, `<img src="a.png" />`) ends, and whether it stands between words (so that a space takes its
/// place). None where the `<` is no tag of HTML: a name that is not in `HTML_TAGS`, an attribute that holds a `<` or a `>` too far to be one, or a `<` that
/// nothing closes. One pass over at most `MOST_TAG` letters, so a line of `<` is read in a time that grows with its length and no faster.
fn html_tag(chars: &[char], at: usize) -> Option<(usize, bool)> {
    let mut end = at + 1;
    if chars.get(end) == Some(&'/') {
        end += 1;
    }
    let name_at = end;
    while chars.get(end).is_some_and(|c| c.is_ascii_alphanumeric()) && end - name_at < 12 {
        end += 1;
    }
    let name: String = chars[name_at..end].iter().collect();
    if !HTML_TAGS.contains(&name.as_str()) {
        return None;
    }
    // After the name: the end, a `/` and the end, or a white space and attributes that hold no `<` and no `>` before the end.
    match chars.get(end)? {
        '>' => {}
        '/' if chars.get(end + 1) == Some(&'>') => end += 1,
        c if c.is_whitespace() => {
            let limit = (at + MOST_TAG).min(chars.len());
            end = chars[end..limit].iter().position(|c| matches!(c, '>' | '<')).map(|n| end + n).filter(|&close| chars[close] == '>')?;
        }
        _ => return None,
    }
    Some((end + 1, !INLINE_TAGS.contains(&name.as_str())))
}

/// Whether what stands between `<` and `>` is an address that Markdown writes that way (`<https://example.com>`), not a tag.
fn is_address(inside: &[char]) -> bool {
    let inside: String = inside.iter().collect();
    !inside.contains(char::is_whitespace) && (inside.contains("://") || inside.contains('@'))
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

/// The branch that a rebase going on will put back, from the file that holds its name (`rebase-merge/head-name` for the merge and the interactive rebase, `rebase-apply/head-name`
/// for the one that applies patches): `refs/heads/feature`. While a rebase goes git has `HEAD` on a commit, and this is the branch the person is on all the same. A rebase that was
/// begun on a commit and not on a branch says `detached HEAD`, which is no branch.
pub fn rebase_branch_of(text: &str) -> Option<String> {
    let name = text.lines().next()?.trim().strip_prefix("refs/heads/")?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// Where the git folder is, when `.git` is a file (a linked worktree, or a submodule): `gitdir: ../.git/worktrees/x`,
/// said from the project's root.
pub fn gitdir_of(dot_git_file: &str, root: &Path) -> Option<PathBuf> {
    let target = Path::new(dot_git_file.trim().lines().next()?.strip_prefix("gitdir:")?.trim());
    (!target.as_os_str().is_empty()).then(|| if target.is_absolute() { target.to_path_buf() } else { root.join(target) })
}

/// The branch that `remote` calls its own, from the file `refs/remotes/REMOTE/HEAD`: `ref: refs/remotes/origin/main`. The name of the remote is taken off whole, so a remote with a slash in its
/// name (`team/origin`) leaves the branch and not the end of the name, and a file that tells of another remote tells nothing.
pub fn default_branch_of(head: &str, remote: &str) -> Option<String> {
    let name = head.trim().strip_prefix("ref: refs/remotes/")?.strip_prefix(remote)?.strip_prefix('/')?;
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
                "branch.oid" if value != "(initial)" => status.oid = value.get(..SHORT).map(str::to_string),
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
#[cfg(any(test, test_support))]
pub const SOCKET_FDINFO: usize = 792;
/// Where, in that answer, the kind of the socket is (`soi_kind`), and the part for TCP (`pri_tcp`) begins.
#[cfg(any(target_os = "macos", any(test, test_support)))]
const SOI_KIND: usize = 24 + 232;
#[cfg(any(target_os = "macos", any(test, test_support)))]
const PRI_TCP: usize = 24 + 240;
/// `SOCKINFO_TCP`, and the state of a socket that waits to be connected to (`TSI_S_LISTEN`).
#[cfg(any(target_os = "macos", any(test, test_support)))]
const KIND_TCP: i32 = 2;
#[cfg(any(target_os = "macos", any(test, test_support)))]
const TCP_LISTEN: i32 = 1;
/// In `pri_tcp`: `tcpsi_ini.insi_lport` (4 bytes in, after the foreign port), and `tcpsi_state` (after the 80 bytes of
/// `in_sockinfo`).
#[cfg(any(target_os = "macos", any(test, test_support)))]
const LOCAL_PORT: usize = 4;
#[cfg(any(target_os = "macos", any(test, test_support)))]
const TCP_STATE: usize = 80;

/// The port a socket listens on, from what the system answered for it (`proc_pidfdinfo` with `PROC_PIDFDSOCKETINFO`): none
/// when it is no TCP socket, or does not wait to be connected to, or the answer is cut short.
#[cfg(any(target_os = "macos", any(test, test_support)))]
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
#[cfg(any(target_os = "linux", any(test, test_support)))]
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
#[cfg(any(target_os = "linux", any(test, test_support)))]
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
mod hostile_tests;
#[cfg(test)]
mod said_tests;
#[cfg(test)]
mod answer_line_tests;
#[cfg(test)]
mod pane_rows_tests;
#[cfg(test)]
mod line_cost_tests;
#[cfg(test)]
mod status_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod home_tests;
#[cfg(test)]
mod family_tests;
#[cfg(test)]
mod well_tests;
#[cfg(test)]
mod lead_in_tests;
#[cfg(test)]
mod changes_words_tests;
#[cfg(test)]
mod said_by_tests;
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
        // The last message goes in as it was said: no quotes of ours round it (A1572).
        assert_eq!(wide(Shown::all()), "fix-login \u{25cf}3 \u{b7} :3000 \u{b7} Done: tests pass");
        assert_eq!(wide(Shown::default()), "fix-login \u{25cf}3 \u{b7} Done: tests pass");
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
        assert!(full.ends_with(" Done: all of the tests pass now"), "{full}");
        // Cut, and with no quotes of ours to keep the two characters they took are the words' own.
        let cut = plain(&line(&all, Shown::all(), 46));
        assert_eq!(cut, "fix-login \u{25cf}3 \u{b7} :3000 :5173 \u{b7} Done: all of the\u{2026}");
        assert_eq!(cut.chars().count(), 46);
        // Not worth a line (less than a dozen characters of it): gone, and the rest stays.
        let none = plain(&line(&all, Shown::all(), 40));
        assert_eq!(none, "fix-login \u{25cf}3 \u{b7} :3000 :5173");
        let none = plain(&line(&all, Shown::all(), 30));
        assert_eq!(none, "fix-login \u{25cf}3 \u{b7} :3000 :5173");
        // A few words that fit whole are kept, though a dozen characters of room were not left.
        let short = facts("fix-login", 2, &[], Some("All set."));
        assert_eq!(plain(&line(&short, Shown::default(), 23)), "fix-login \u{25cf}2 \u{b7} All set.");
        assert_eq!(plain(&line(&short, Shown::default(), 22)), "fix-login \u{25cf}2", "one short of it: gone, not cut to a stub");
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
        let plain: Vec<String> = rows.iter().map(Row::plain).collect();
        let said: Vec<(&str, &str)> = rows.iter().zip(&plain).map(|(row, plain)| (row.label, plain.as_str())).collect();
        assert_eq!(
            said,
            vec![
                ("Last", "Done: tests pass (claude, 3m ago)"),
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
        let said = |who: &str, at| card(&Facts { last: Some(Last { text: "ok".into(), who: who.into(), at }), ..Facts::default() }, 7_300)[0].plain();
        assert_eq!(said("", None), "ok");
        assert_eq!(said("codex", None), "ok (codex)");
        assert_eq!(said("", Some(100)), "ok (2h ago)");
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
            Some(("Needs you: Allow Bash(git push)? \u{b7} 4m".into(), Tone::Waiting))
        );
        // A request to be allowed something has its word, and a shell that rang says nothing but that it wants the person.
        assert_eq!(say(Some(Waiting), "Needs approval: run cargo test", None, None), Some(("Needs approval: run cargo test".into(), Tone::Waiting)));
        assert_eq!(say(Some(Waiting), "", None, Some(7_300)), Some(("Needs you \u{b7} 2h".into(), Tone::Waiting)));
        // What works: the word, then what it does: the words of the row when they say it, else its last step.
        assert_eq!(say(Some(Working), "Running cargo test", None, Some(125)), calm("Working: Running cargo test \u{b7} 2m"));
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
    fn the_line_of_what_an_agent_said_has_no_marks_of_markdown_and_words_that_look_like_marks_stay() {
        let cases: &[(&str, &str)] = &[
            // What stands in front of a line.
            ("# Heading one", "Heading one"),
            ("## Part 1", "Part 1"),
            ("###### The sixth", "The sixth"),
            ("## Part 1 ##", "Part 1"),
            ("> quoted words", "quoted words"),
            ("- one item", "one item"),
            ("* another item", "another item"),
            ("+ a third", "a third"),
            ("12. a numbered one", "a numbered one"),
            ("3) with a bracket", "with a bracket"),
            ("- [x] a task that is done", "\u{2611} a task that is done"),
            ("1. [ ] a task to do", "\u{2610} a task to do"),
            // What is round the words.
            ("**Bold** and *italic* and __strong__ and _em_ and ~~gone~~", "Bold and italic and strong and em and gone"),
            ("***both*** at once", "both at once"),
            ("run `cargo test` now", "run cargo test now"),
            ("``a `tick` inside`` the code", "a `tick` inside the code"),
            ("[the docs](https://example.com/a_b) say so", "the docs say so"),
            ("![a logo](logo.png) first", "a logo first"),
            ("[the docs][1] say so", "the docs say so"),
            ("**[a bold link](u)** ends it", "a bold link ends it"),
            ("see <https://example.com/x> now", "see https://example.com/x now"),
            // Words that look like marks are words.
            ("Fixed issue #42 in the parser", "Fixed issue #42 in the parser"),
            ("The C# and F# tests pass", "The C# and F# tests pass"),
            ("#42 was the one", "#42 was the one"),
            ("####### seven hashes are no heading", "####### seven hashes are no heading"),
            ("2 * 3 * 4 is 24", "2 * 3 * 4 is 24"),
            ("snake_case and a_b_c stay", "snake_case and a_b_c stay"),
            ("~/projects/alpha is the folder", "~/projects/alpha is the folder"),
            ("the glob src/*.rs is left alone", "the glob src/*.rs is left alone"),
            ("`ls *.rs` is code", "ls *.rs is code"),
            ("a [x] box in the middle", "a [x] box in the middle"),
            ("- a [x] box in the middle", "a [x] box in the middle"),
            ("[x] no item, no box", "[x] no item, no box"),
            ("\\*not emphasis\\*", "*not emphasis*"),
            // Which line is the first that says something.
            ("\n\n  \n## Title\n\nBody", "Title"),
            ("```rust\nfn main() {}\n```\nIt compiles", "It compiles"),
            ("---\n***\nAfter the rules", "After the rules"),
            ("  many \t blanks   here  ", "many blanks here"),
            ("", ""),
            ("```rust", ""),
            ("#", ""),
        ];
        for (markdown, plain) in cases {
            assert_eq!(plain_line(markdown), *plain, "{markdown:?}");
        }
    }

    #[test]
    fn the_tags_of_html_in_an_answer_say_no_words_and_a_type_or_a_comparison_is_no_tag() {
        let cases: &[(&str, &str)] = &[
            ("<details><summary>Details that fold</summary>", "Details that fold"),
            ("<details>\n<summary>Details that fold</summary>\n\nThe body", "Details that fold"),
            ("<br>\n<hr/>\nAfter the breaks", "After the breaks"),
            ("Use <b>bold</b> and <i>italic</i> words", "Use bold and italic words"),
            ("<p align=\"center\">Centered</p>", "Centered"),
            ("<img src=\"logo.png\" alt=\"Logo\" />", ""),
            ("<h2>Title</h2>", "Title"),
            // Not tags: a type, a comparison, a name that is not one of HTML's or begins with a capital, a tag that nothing closes, an address.
            ("Use Vec<String> and Option<u8> here", "Use Vec<String> and Option<u8> here"),
            ("if a < b and c > d", "if a < b and c > d"),
            ("<Details> stays", "<Details> stays"),
            ("<custom>kept</custom>", "<custom>kept</custom>"),
            ("a <b", "a <b"),
            ("x <div never closed", "x <div never closed"),
            ("<div a<b>", "<div a"),
            ("<https://example.com> is a link", "https://example.com is a link"),
            ("`<details>` in code", "<details> in code"),
        ];
        for (markdown, plain) in cases {
            assert_eq!(plain_line(markdown), *plain, "{markdown:?}");
        }
        // The first line that says something is read past the lines of tags, and the sentence of the pane's head is the words of it.
        assert_eq!(first_sentence("<details>\n<summary>Details that fold</summary>\nIt opens. More."), Some("Details that fold".into()));
    }

    #[test]
    fn a_line_of_angle_brackets_and_a_line_of_unclosed_tags_are_read_in_a_time_that_grows_with_their_length() {
        // Each of these was a pass over the rest of the line from every `<`: a quarter of a million of them is minutes.
        let brackets = "<".repeat(250_000);
        assert_eq!(plain_line(&brackets), brackets);
        let tags = "<div ".repeat(80_000);
        assert_eq!(plain_line(&tags).len(), tags.trim_end().len());
        let attributes = format!("<div {}>", "a=1 ".repeat(100_000));
        assert_eq!(plain_line(&attributes), attributes.split_whitespace().collect::<Vec<_>>().join(" "));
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
        // Mended to the new fact: the file is read for the remote that the project has, and not for `origin` alone.
        assert_eq!(default_branch_of("ref: refs/remotes/origin/main\n", "origin").as_deref(), Some("main"));
        assert_eq!(default_branch_of("ref: refs/remotes/upstream/release/1.x", "upstream").as_deref(), Some("release/1.x"));
        assert_eq!(default_branch_of("ref: refs/remotes/team/origin/main", "team/origin").as_deref(), Some("main"), "a slash in the name of the remote is a part of it");
        for other in [("ref: refs/remotes/upstream/main", "origin"), ("ref: refs/remotes/origin/main", "ori"), ("ref: refs/remotes/origin/main", ""), ("ref: refs/remotes/origin/", "origin")] {
            assert_eq!(default_branch_of(other.0, other.1), None, "{other:?}");
        }
        assert_eq!(default_branch_of("abc123", "origin"), None);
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

    // ---- the programs of a tab ----

    fn program(pane: u32, name: &str) -> PaneLine<u32> {
        PaneLine { pane, mark: pane, program: Some(name.to_string()), agent: None, folder: None, exited: None, parent: None, called: None }
    }

    fn agent(pane: u32, name: &str, state: Option<AgentState>) -> PaneLine<u32> {
        PaneLine { agent: Some(AgentLine { name: name.to_string(), state, said: None, held: None, how: None }), ..program(pane, "claude") }
    }

    fn rows(lines: &[PaneLine<u32>]) -> Vec<ProgramRow<u32>> {
        programs_at(lines, Some(Path::new("/Users/me")))
    }

    fn names(rows: &[ProgramRow<u32>]) -> Vec<(&str, bool)> {
        rows.iter().map(|row| (row.name.as_str(), row.kid)).collect()
    }

    #[test]
    fn a_tab_with_one_program_or_one_agent_has_no_list_because_the_line_of_how_it_stands_says_it() {
        assert!(rows(&[]).is_empty());
        assert!(rows(&[program(1, "vim")]).is_empty());
        assert!(rows(&[agent(1, "Claude Code", Some(AgentState::Working))]).is_empty());
        // The shell beside it has no row, so it is still one.
        assert!(rows(&[program(1, "zsh"), program(2, "vim")]).is_empty());
        // Two have a list.
        assert_eq!(rows(&[program(1, "vim"), program(2, "htop")]).len(), 2);
    }

    #[test]
    fn the_panes_stand_in_the_order_they_lie_under_the_name_a_person_calls_their_program() {
        let found = rows(&[
            PaneLine { folder: Some("/Users/me/new/agent-fleet".to_string()), ..program(7, "Python") },
            agent(3, "Claude Code", Some(AgentState::Working)),
            program(5, "node"),
        ]);
        assert_eq!(names(&found), [("Python", false), ("Claude Code", false), ("node", false)]);
        assert_eq!(found.iter().map(|row| row.pane).collect::<Vec<_>>(), [7, 3, 5], "a row names its pane, and the mark it was given goes with it");
        assert_eq!(found.iter().map(|row| row.mark).collect::<Vec<_>>(), [7, 3, 5]);
    }

    #[test]
    fn a_pane_is_called_by_the_name_it_was_given_then_by_its_agent_and_then_by_its_program() {
        let given = PaneLine { called: Some("builder".to_string()), ..agent(1, "Claude Code", Some(AgentState::Working)) };
        assert_eq!(called(&given), "builder");
        assert_eq!(called(&agent(1, "Claude Code", None)), "Claude Code");
        assert_eq!(called(&program(1, "vim")), "vim");
        // A blank name is none, and the program is told as it was found.
        assert_eq!(called(&PaneLine { called: Some("  ".to_string()), ..program(1, " python ") }), "python");
        assert_eq!(called(&PaneLine { program: None, ..program(1, "x") }), "Terminal");
        // The row of a pane begun with a name has it.
        let found = rows(&[program(2, "vim"), given]);
        assert_eq!(names(&found), [("vim", false), ("builder", false)]);
    }

    #[test]
    fn the_pane_a_card_speaks_for_when_a_pane_it_began_asks_is_the_first_such_pane_that_waits_and_never_one_of_its_own() {
        let lines = [
            agent(1, "Claude Code", Some(AgentState::Waiting)),
            agent(2, "builder", Some(AgentState::Working)),
            agent(3, "reviewer", Some(AgentState::Waiting)),
            agent(4, "fixer", Some(AgentState::Waiting)),
        ];
        // 1 is the tab's own and asks for itself; 3 is the first of what it began that waits, and 4 the next once 3 is answered.
        assert_eq!(asking_kid(&lines, &[1]).map(|line| line.pane), Some(3));
        assert_eq!(asking_kid(&lines, &[1, 3]).map(|line| line.pane), Some(4));
        // Nothing that was begun waits: the working one and the done one say nothing to answer.
        assert!(asking_kid(&lines[..2], &[1]).is_none());
        assert!(asking_kid(&[agent(5, "helper", Some(AgentState::Done)), program(6, "vim")], &[]).is_none());
    }

    #[test]
    fn a_shell_at_its_prompt_has_no_row_and_one_that_ended_has() {
        let shell = |pane, name: &str| PaneLine { program: Some(name.to_string()), ..program(pane, "x") };
        let found = rows(&[shell(1, "zsh"), shell(2, "-bash"), shell(3, "fish"), program(4, "vim"), PaneLine { program: None, ..program(5, "x") }, program(6, "htop")]);
        assert_eq!(names(&found), [("vim", false), ("htop", false)]);
        // A shell that died at once has something to say, and the pane stays for it.
        let died = PaneLine { exited: Some(1), ..shell(2, "zsh") };
        let found = rows(&[died, program(4, "vim")]);
        assert_eq!(names(&found), [("zsh", false), ("vim", false)]);
        assert_eq!(found[0].word.as_deref(), Some("Failed (exit 1)"));
    }

    #[test]
    fn a_program_that_runs_has_no_word_and_one_that_ended_says_done_or_how_it_failed() {
        let found = rows(&[
            program(1, "dashboard.py"),
            PaneLine { exited: Some(0), ..program(2, "build") },
            PaneLine { exited: Some(3), ..program(3, "deploy") },
            PaneLine { exited: Some(130), ..program(4, "tests") },
        ]);
        let words: Vec<_> = found.iter().map(|row| (row.word.as_deref(), row.tone)).collect();
        assert_eq!(
            words,
            [(None, Tone::Calm), (Some("Done"), Tone::Calm), (Some("Failed (exit 3)"), Tone::Failing), (Some("Failed (exit 130)"), Tone::Failing)]
        );
    }

    #[test]
    fn an_agent_says_its_own_word_in_the_colour_every_list_has_for_it() {
        let found = rows(&[
            agent(1, "Claude Code", Some(AgentState::Working)),
            agent(2, "Codex", Some(AgentState::Waiting)),
            agent(3, "omp", Some(AgentState::Done)),
            agent(4, "pi", Some(AgentState::Error)),
            agent(5, "opencode", None),
        ]);
        let words: Vec<_> = found.iter().map(|row| (row.word.as_deref(), row.tone)).collect();
        // What asks is `Needs you`, as every place says it; one that has said nothing is `Idle`, as the list of the tabs says it (his A1146e/f: the card of a Manager showed `builder` with no
        // word where its row said `Idle`; mended to the new fact, a program that runs still has no word, above).
        assert_eq!(
            words,
            [(Some("Working"), Tone::Calm), (Some("Needs you"), Tone::Waiting), (Some("Done"), Tone::Calm), (Some("Failed"), Tone::Failing), (Some("Idle"), Tone::Calm)]
        );
        // An agent whose program ended is told by how the program ended.
        let ended = PaneLine { exited: Some(2), ..agent(6, "Claude Code", Some(AgentState::Working)) };
        assert_eq!(rows(&[ended, program(7, "vim")])[0].word.as_deref(), Some("Failed (exit 2)"));
    }

    #[test]
    fn the_folder_is_written_from_home_and_a_long_one_keeps_the_folder_it_ends_in() {
        let at = |folder: &str| {
            let found = rows(&[PaneLine { folder: Some(folder.to_string()), ..program(1, "vim") }, program(2, "htop")]);
            found[0].folder.clone()
        };
        assert_eq!(at("/Users/me/new/agent-fleet/agents/atlas").as_deref(), Some("~/new/agent-fleet/agents/atlas"));
        assert_eq!(at("/Users/me").as_deref(), Some("~"));
        // Another folder that starts with the same letters is not home.
        assert_eq!(at("/Users/mercury/app").as_deref(), Some("/Users/mercury/app"));
        assert_eq!(at("/srv/app").as_deref(), Some("/srv/app"));
        let long = at("/Users/me/new/agent-fleet/agents/some/very/deep/folder/atlas").unwrap();
        assert!(long.chars().count() <= PROGRAM_FOLDER && long.ends_with("/atlas") && long.starts_with("~/"), "{long}");
        // No home to write it from leaves it whole, and a blank folder is none.
        assert_eq!(programs_at(&[PaneLine { folder: Some("/Users/me/app".to_string()), ..program(1, "vim") }, program(2, "htop")], None)[0].folder.as_deref(), Some("/Users/me/app"));
        assert_eq!(at("  "), None);
    }

    #[test]
    fn the_panes_a_pane_began_stand_right_after_it_one_level_whatever_the_depth() {
        let child = |pane, parent, name: &str| PaneLine { parent: Some(parent), ..program(pane, name) };
        // 1 began 3, and 3 began 4; 2 is another program of the tab, laid between them.
        let found = rows(&[program(1, "Python"), program(2, "vim"), child(3, 1, "atlas"), child(4, 3, "nova")]);
        assert_eq!(names(&found), [("Python", false), ("atlas", true), ("nova", true), ("vim", false)]);
        // Two heads, each with its own, in the order of the heads.
        let found = rows(&[program(1, "a"), program(2, "b"), child(3, 2, "b1"), child(4, 1, "a1"), child(5, 2, "b2")]);
        assert_eq!(names(&found), [("a", false), ("a1", true), ("b", false), ("b1", true), ("b2", true)]);
    }

    #[test]
    fn a_pane_whose_beginner_has_no_row_or_is_not_in_the_list_stands_as_any_other() {
        let child = |pane, parent, name: &str| PaneLine { parent: Some(parent), ..program(pane, name) };
        // Begun from a shell at its prompt, or from a pane that is in no list of this card: no row to stand under.
        let found = rows(&[program(1, "zsh"), child(2, 1, "atlas"), child(3, 99, "nova")]);
        assert_eq!(names(&found), [("atlas", false), ("nova", false)]);
        // A pane two above, with a row, takes it when the one between has none.
        let found = rows(&[program(1, "Python"), program(2, "zsh"), child(3, 1, "x"), child(4, 2, "atlas")]);
        assert_eq!(names(&found), [("Python", false), ("x", true), ("atlas", false)]);
    }

    #[test]
    fn panes_that_each_began_the_other_are_all_listed_once() {
        let child = |pane, parent, name: &str| PaneLine { parent: Some(parent), ..program(pane, name) };
        let found = rows(&[child(1, 2, "a"), child(2, 1, "b"), child(3, 1, "c"), program(4, "d")]);
        let mut seen = found.iter().map(|row| row.pane).collect::<Vec<_>>();
        seen.sort_unstable();
        assert_eq!(seen, [1, 2, 3, 4]);
        // A pane that began itself is no head of itself.
        let found = rows(&[child(1, 1, "a"), program(2, "b")]);
        assert_eq!(names(&found), [("a", false), ("b", false)]);
    }

    #[test]
    fn a_card_shows_eight_rows_and_counts_the_rest() {
        let many = |count: u32| rows(&(1..=count).map(|pane| program(pane, "vim")).collect::<Vec<_>>());
        assert_eq!(cut_programs(&many(8)).0.len(), 8);
        assert_eq!(cut_programs(&many(8)).1, 0);
        let eleven = many(11);
        let (shown, more) = cut_programs(&eleven);
        assert_eq!((shown.len(), more), (8, 3));
        assert_eq!(shown.last().map(|row| row.pane), Some(8));
        assert_eq!((cut_programs(&many(0)).0.len(), cut_programs(&many(0)).1), (0, 0));
    }

    #[test]
    fn the_rows_are_read_by_a_script_one_line_each() {
        let found = rows(&[
            PaneLine { folder: Some("/Users/me/new/agent-fleet".to_string()), ..program(1, "Python") },
            PaneLine { parent: Some(1), exited: Some(0), folder: Some("/Users/me/new/agent-fleet/agents/atlas".to_string()), ..program(2, "atlas") },
            PaneLine { parent: Some(1), ..agent(3, "Claude Code", Some(AgentState::Waiting)) },
        ]);
        assert_eq!(
            programs_plain(&found),
            ["Python ~/new/agent-fleet", "> atlas ~/new/agent-fleet/agents/atlas: Done", "> Claude Code: Needs you"]
        );
    }
}
