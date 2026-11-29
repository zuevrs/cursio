//! A link in the Thread to an issue or a pull request of the project's own GitHub remote, as a small chip: `#123`, a dot for how it
//! stands, and on a rest of the pointer the card with its title and state. What GitHub says is the window's to ask (`gh` is run for the
//! folder of the pane, away from the window thread: `workspace/issue_chips.rs`), so this file holds only what needs no window: which
//! links are worth asking about (`refs_in`, `scan`), what was answered (a cache of the process, `remember`), and the plugin that gives the
//! Thread's Markdown the chip (`Chips`) once there is an answer. With no answer the link is drawn as it always was.
//!
//! The cache is shared by the Threads of the process, keyed by `owner/repo#N` in lower case: the answer for one repository's issue does
//! not depend on which Thread asked. A link to another repository is never asked about, so it never gets an entry and stays a link.

use super::*;
use crate::chat::Item;
use crate::gitops::{self, ItemKind};
use gpui_kit::component::text::{MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use crate::design::{Form, Shaped};

/// The most links of one look that are asked of GitHub (the newest): a long session that is loaded again does not send a hundred reads.
pub const MOST_ASKED: usize = 8;

/// A link that was asked about is not asked again before this has passed, whether it was answered or not.
const ASK_AGAIN: Duration = Duration::from_secs(120);

/// The longest title the card says; a longer one is cut at a whole letter (`graphemes::head`).
const MOST_TITLE: usize = 70;

/// How many bytes of an address are read: the host, an owner and a repository of a hundred letters each, a word, and a number of nine digits come to under 250, and what
/// follows the number says nothing.
const MOST_ADDRESS: usize = 512;

/// How tall the chip is, in design points: a step under the line of the prose (24), so that it sits in it without moving the line.
pub(super) const CHIP_H: f32 = 20.0;

/// One issue or pull request, as a link names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ref {
    pub owner: String,
    pub repo: String,
    pub number: u64,
    /// The link said `pull` and not `issues`.
    pub pull: bool,
}

impl Ref {
    /// What the cache is keyed by: GitHub does not tell `Acme/Widgets` from `acme/widgets`, and a number is the same on both sides of it.
    pub fn key(&self) -> String {
        format!("{}/{}#{}", self.owner.to_ascii_lowercase(), self.repo.to_ascii_lowercase(), self.number)
    }

    /// The address of the page, rebuilt from the parts that were understood.
    pub fn address(&self) -> String {
        format!("https://github.com/{}/{}/{}/{}", self.owner, self.repo, if self.pull { "pull" } else { "issues" }, self.number)
    }
}

/// The most digits of a number: GitHub's are far below a billion (the same bound as `gitops::named`).
const MOST_DIGITS: usize = 9;

/// The parts of an address of an issue or a pull request on github.com, none for any other address. What follows the number (`/files`,
/// `#issuecomment-1`, `?x=1`) is not a part of it; `www.` is not GitHub's host for it, and a word that is not `issues` or `pull` is not one.
pub fn ref_of_url(url: &str) -> Option<Ref> {
    let rest = url.trim().strip_prefix("https://")?;
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let mut parts = path.split('/');
    let (host, owner, repo, word, number) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let clean = |part: &str| !part.is_empty() && part.len() <= 100 && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'));
    if !host.eq_ignore_ascii_case("github.com") || !matches!(word, "issues" | "pull") {
        return None;
    }
    if !clean(owner) || !clean(repo) || owner.starts_with(['-', '.']) || repo.starts_with(['-', '.']) {
        return None;
    }
    if number.is_empty() || number.len() > MOST_DIGITS || !number.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number: u64 = number.parse().ok().filter(|number| *number > 0)?;
    Some(Ref { owner: owner.to_string(), repo: repo.to_string(), number, pull: word == "pull" })
}

/// The links of an issue or a pull request in some Markdown, once each, in the order they stand. An address ends at a blank or at a mark
/// that closes it (`)`, `]`, `>`, a quote or a tick), and the stops and commas of the sentence it ends are not a part of it. The plain
/// words `owner/repo#12` are links to ask about too (`plain_refs`: those in plain text and not in code or in a link's own words); they do not say
/// whether they name an issue or a pull request, so they are told as issues and the window asks for the other when there is no issue.
pub fn refs_in(markdown: &str) -> Vec<Ref> {
    const OPEN: &str = "https://github.com/";
    let mut seen: Vec<(usize, Ref)> = Vec::new();
    let mut from = 0;
    while let Some(at) = markdown[from..].find(OPEN) {
        let start = from + at;
        let tail = &markdown[start..];
        // An address is not read past `MOST_ADDRESS` bytes (cut where a letter begins, not inside one): a run of openers with nothing between them was read to its end for each.
        let mut reach = tail.len().min(MOST_ADDRESS);
        while !tail.is_char_boundary(reach) {
            reach -= 1;
        }
        let tail = &tail[..reach];
        let end = tail.find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '\'' | '`' | '<')).unwrap_or(tail.len());
        from = start + OPEN.len();
        let address = tail[..end].trim_end_matches(['.', ',', ';', ':', '!', '?']);
        if let Some(each) = ref_of_url(address) {
            seen.push((start, each));
        }
    }
    seen.extend(super::plain_refs::refs_at(markdown));
    seen.sort_by_key(|(at, _)| *at);
    let mut told: HashSet<String> = HashSet::new();
    let mut found: Vec<Ref> = Vec::new();
    for (_, each) in seen {
        if told.insert(each.key()) {
            found.push(each);
        }
    }
    found
}

/// The links that the rows after the first `seen` of a Thread say, for the rows that the agent said (what a person typed is theirs, and
/// what a tool printed is not a link in a message). The rows are looked at once, and only while the Thread rests: an answer that is still
/// being written has half a link in it. At most `MOST_ASKED` of them, the newest.
pub(super) fn scan(items: &[Item], seen: &mut usize, resting: bool) -> Vec<Ref> {
    if !resting {
        return Vec::new();
    }
    let from = (*seen).min(items.len());
    *seen = items.len();
    let mut told: HashSet<String> = HashSet::new();
    let mut found: Vec<Ref> = Vec::new();
    for item in &items[from..] {
        if let Item::Said(words) = item {
            for each in refs_in(words) {
                if told.insert(each.key()) {
                    found.push(each);
                }
            }
        }
    }
    if found.len() > MOST_ASKED {
        found.drain(..found.len() - MOST_ASKED);
    }
    found
}

/// How an issue or a pull request stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Open,
    Closed,
    Merged,
}

impl Standing {
    /// What `gh` says in `state` (`OPEN`, `CLOSED`, `MERGED`); none for a word that is not one of the three.
    pub fn of_gh(state: &str) -> Option<Standing> {
        match state.trim().to_ascii_lowercase().as_str() {
            "open" => Some(Standing::Open),
            "closed" => Some(Standing::Closed),
            "merged" => Some(Standing::Merged),
            _ => None,
        }
    }

    /// The word of the card.
    pub fn word(self) -> &'static str {
        match self {
            Standing::Open => tr!("Open"),
            Standing::Closed => tr!("Closed"),
            Standing::Merged => tr!("Merged"),
        }
    }

    /// The colour of the dot, by the tokens for dots (the one rule of the Branch view's `branch_dot`): what is open waits for somebody, what
    /// was merged is done, and what was closed without is nothing worth a colour.
    pub fn tone(self) -> BranchTone {
        match self {
            Standing::Open => BranchTone::Waiting,
            Standing::Merged => BranchTone::Done,
            Standing::Closed => BranchTone::Quiet,
        }
    }
}

/// What GitHub said of one of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Known {
    pub pull: bool,
    pub title: String,
    pub standing: Standing,
}

impl Known {
    /// What `gh` printed, as the chip has it; none where it said no state that is one of the three (there is no chip for words that
    /// are not understood).
    pub fn of_item(item: &gitops::Item) -> Option<Known> {
        Some(Known { pull: item.kind == ItemKind::Pull || item.url.contains("/pull/"), title: item.title.clone(), standing: Standing::of_gh(&item.state)? })
    }

    /// The lines of the card: the number and the title, then what it is and how it stands.
    pub fn card(&self, number: u64) -> (String, String) {
        let title = crate::graphemes::head(self.title.trim(), MOST_TITLE);
        let cut = if title.len() < self.title.trim().len() { "\u{2026}" } else { "" };
        let label = if title.is_empty() { format!("#{number}") } else { format!("#{number} {title}{cut}") };
        (label, format!("{} \u{b7} {}", if self.pull { tr!("Pull request") } else { tr!("Issue") }, self.standing.word()))
    }
}

#[derive(Default)]
struct Cache {
    /// Counts what changed, so that a view of Markdown that parsed with less is parsed again (`MarkdownExtensions::parser_revision`).
    generation: u64,
    known: HashMap<String, Known>,
    asked: HashMap<String, Instant>,
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(Cache::default()));

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What was answered for a link, if anything was.
pub fn known(each: &Ref) -> Option<Known> {
    cache().known.get(&each.key()).cloned()
}

/// Whether anything was answered at all: with nothing, the Markdown is set exactly as it was before the chips.
pub fn any() -> bool {
    !cache().known.is_empty()
}

/// What changes with each answer: the number that a view of Markdown is told to parse again by.
pub fn generation() -> u64 {
    cache().generation
}

/// An answer came: the link is a chip from the next frame.
pub fn remember(each: &Ref, said: Known) {
    let mut cache = cache();
    if cache.known.get(&each.key()) != Some(&said) {
        cache.generation += 1;
        cache.known.insert(each.key(), said);
    }
}

/// The links of `wanted` that are to be asked of GitHub now: those not asked within `ASK_AGAIN` (a link that was answered is not asked
/// again at all, its state is as old as the process and a Thread does not poll). They are marked as asked.
pub fn claim(wanted: &[Ref], now: Instant) -> Vec<Ref> {
    let mut cache = cache();
    let mut asked = Vec::new();
    for each in wanted {
        let key = each.key();
        if cache.known.contains_key(&key) || cache.asked.get(&key).is_some_and(|at| now.duration_since(*at) < ASK_AGAIN) {
            continue;
        }
        cache.asked.insert(key, now);
        asked.push(each.clone());
    }
    asked
}

impl ChatView {
    /// How many rows of the Thread were looked at for links (a window test reads it).
    #[cfg(test)]
    #[cfg(unix)]
    pub(crate) fn links_seen(&self) -> usize {
        self.pills.links
    }

    /// The links that the Thread's new rows hold are told to the window, once each, when the Thread rests (`ChatEvent::IssueRefs`): the window
    /// reads the ones of the project's own remote, and a chip is drawn for each that GitHub answered.
    pub(super) fn links_look(&mut self, cx: &mut Context<Self>) {
        let found = {
            let Some(log) = self.terminal.read(cx).chat() else { return };
            scan(&log.items, &mut self.pills.links, log.working.is_none())
        };
        if !found.is_empty() {
            cx.emit(ChatEvent::IssueRefs(found));
        }
    }
}

/// What the chip is made from, parsed with the Markdown and kept in its node.
#[derive(Clone, Debug)]
struct Chip {
    each: Ref,
    known: Known,
    /// What the link opened: the page as the message said it.
    url: String,
}

/// Whether the words of a link say nothing that its address does not: the address itself (a bare one, or one in angle brackets), or no
/// words, or the number as `#123` or `owner/repo#123`. A link with words of its own (`[the fix](https://...)`) keeps them: a person's
/// words are not replaced by a number.
fn says_only_the_address(link: &markdown_ast::Link, each: &Ref) -> bool {
    let words: String = link
        .children
        .iter()
        .map(|child| match child {
            markdown_ast::Node::Text(text) => Some(text.value.as_str()),
            _ => None,
        })
        .collect::<Option<Vec<&str>>>()
        .map(|parts| parts.concat())
        .unwrap_or_else(|| "\u{0}".to_string());
    let words = words.trim();
    words.is_empty()
        || words == link.url
        || words.eq_ignore_ascii_case(&format!("#{}", each.number))
        || words.eq_ignore_ascii_case(&format!("{}/{}#{}", each.owner, each.repo, each.number))
}

/// The chip that a link of Markdown is, where there is an answer for it and it says only the address.
fn chip_of(link: &markdown_ast::Link) -> Option<Chip> {
    let each = ref_of_url(&link.url)?;
    let known = known(&each)?;
    says_only_the_address(link, &each).then(|| Chip { each, known, url: link.url.clone() })
}

/// The Markdown of a Thread's words as the library is given it: the pictures it draws itself (`pictures`), and the chips of the links that
/// GitHub has answered for. Asked for each view, every frame: what the library keeps of a document is told by `generation`, so a view
/// parses again when an answer came, and not otherwise.
pub(super) fn extensions(theme: Theme, door: &WeakEntity<ChatView>) -> MarkdownExtensions {
    let chips_door = door.clone();
    let door = door.clone();
    let extensions = MarkdownExtensions::default()
        .parser_revision(generation())
        .block_parser(pictures::parse_block)
        .block_renderer(pictures::BLOCK, move |node, _, _| pictures::block(node, theme, &door))
        // A picture on the web in the middle of a sentence is its words, not an empty stretch.
        .plugin(pictures::RemoteInline { theme });
    if any() { extensions.plugin(Chips { theme, door: chips_door }) } else { extensions }
}

/// The plugin of the chips: a link node that has an answer becomes a node of its own, drawn as one object in the line.
pub(super) struct Chips {
    pub theme: Theme,
    /// The Thread's view: a press on a chip opens the page where the setting `Open web links in` says (`view_links`).
    pub door: WeakEntity<ChatView>,
}

impl MarkdownPlugin for Chips {
    fn name(&self) -> &str {
        "issue-chip"
    }

    fn parse(&self, node: &markdown_ast::Node, _cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let markdown_ast::Node::Link(link) = node else { return None };
        let chip = chip_of(link)?;
        let words = format!("#{}", chip.each.number);
        Some(MarkdownNode::new("issue-chip", chip).text(words))
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        match node.data::<Chip>() {
            Some(chip) => drawn(chip, self.theme, &self.door),
            None => div().child(node.as_text().to_string()).into_any_element(),
        }
    }
}

/// The chip: a rectangle of the ladder with the dot of its state and its number, a press opens the page, and at rest the pointer brings
/// the card with the title and the state. It is `chat-issue-chip-N` to a script.
fn drawn(chip: &Chip, theme: Theme, door: &WeakEntity<ChatView>) -> AnyElement {
    let (label, hint) = chip.known.card(chip.each.number);
    let (url, door) = (chip.url.clone(), door.clone());
    let number = chip.each.number;
    named(
        div()
            .id(("issue-chip", number as usize))
            .h(px(CHIP_H))
            .px(px(S2))
            .flex()
            .items_center()
            .gap(px(S2))
            .shaped(Form::Chip)
            .bg(design::hover(&theme, Tone::Raised))
            .hover_tone(&theme, Tone::Raised)
            .pressed_tone(&theme, Tone::Raised)
            .cursor_pointer()
            .text_size(px(META + 1.0))
            .text_color(theme.text)
            .tooltip(widgets::tip_with(label, hint, theme))
            .on_click(move |_: &ClickEvent, _, cx| view_links::follow(&door, &url, cx))
            .child(div().flex_none().child(widgets::dot(branch_dot(chip.known.standing.tone(), theme), 7.0)))
            .child(SharedString::from(format!("#{number}"))),
        move || format!("chat-issue-chip-{number}"),
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn each(owner: &str, repo: &str, number: u64) -> Ref {
        Ref { owner: owner.to_string(), repo: repo.to_string(), number, pull: false }
    }

    fn pull(owner: &str, repo: &str, number: u64) -> Ref {
        Ref { pull: true, ..each(owner, repo, number) }
    }

    #[test]
    fn the_address_of_an_issue_or_a_pull_request_on_github_is_taken_apart() {
        assert_eq!(ref_of_url("https://github.com/acme/widgets/issues/12"), Some(each("acme", "widgets", 12)));
        assert_eq!(ref_of_url("https://github.com/acme/widgets/pull/7/files"), Some(pull("acme", "widgets", 7)));
        assert_eq!(ref_of_url("https://github.com/acme/widgets/pull/7#issuecomment-99"), Some(pull("acme", "widgets", 7)));
        assert_eq!(ref_of_url("https://GitHub.com/Acme/Widgets.rs/issues/5?x=1"), Some(each("Acme", "Widgets.rs", 5)));
    }

    #[test]
    fn what_is_not_such_an_address_is_none() {
        for url in [
            "http://github.com/acme/widgets/issues/12",
            "https://gitlab.com/acme/widgets/issues/12",
            "https://github.com.evil.example/acme/widgets/issues/12",
            "https://github.com/acme/widgets/issues/",
            "https://github.com/acme/widgets/issues/0",
            "https://github.com/acme/widgets/issues/abc",
            "https://github.com/acme/widgets/issues/1234567890",
            "https://github.com/acme/widgets/commit/12",
            "https://github.com/acme/widgets",
            "https://github.com/-acme/widgets/issues/1",
            "https://github.com/acme/wid gets/issues/1",
            "javascript:alert(1)",
            "",
        ] {
            assert_eq!(ref_of_url(url), None, "{url}");
        }
    }

    #[test]
    fn the_links_of_some_words_are_found_once_each_in_the_order_they_stand() {
        let words = "See https://github.com/acme/widgets/issues/12, and (https://github.com/acme/widgets/pull/7). Again: \
                     https://github.com/acme/widgets/issues/12. In ticks `https://github.com/acme/widgets/issues/3` and <https://github.com/o/r/issues/4>, \
                     but not https://github.com/acme/widgets/tree/main or https://example.com/acme/widgets/issues/9.";
        let found: Vec<(String, u64)> = refs_in(words).into_iter().map(|each| (format!("{}/{}", each.owner, each.repo), each.number)).collect();
        assert_eq!(
            found,
            [("acme/widgets".to_string(), 12), ("acme/widgets".to_string(), 7), ("acme/widgets".to_string(), 3), ("o/r".to_string(), 4)]
        );
    }

    #[test]
    fn the_plain_words_of_a_reference_are_found_too_in_the_order_they_stand_and_not_in_code_or_a_link() {
        let words = "First https://github.com/acme/widgets/issues/1, then acme/widgets#2 and `acme/widgets#3`, then https://github.com/acme/widgets/pull/4 and \
                     acme/widgets#2 again, and [acme/widgets#5](https://example.com/x).";
        let found: Vec<(u64, bool)> = refs_in(words).into_iter().map(|each| (each.number, each.pull)).collect();
        assert_eq!(found, [(1, false), (2, false), (4, true)], "a plain reference does not say whether it is a pull request, and the same one is told once");
    }

    #[test]
    fn a_hostile_run_of_words_finds_nothing_and_does_not_panic() {
        for words in ["https://github.com/", "https://github.com/https://github.com/a/b/issues/1", "\u{202e}https://github.com/\u{0}/b/issues/1", &"https://github.com/".repeat(500)] {
            let _ = refs_in(words);
        }
        assert!(refs_in("https://github.com/https://github.com/a/b/issues/1x").is_empty());
    }

    /// An answer that links thousands of issues (a changelog, a list of what a release closed): each link is told apart from the ones before it by a look at what
    /// was seen, and not by a comparison with every one of them (each of which made two strings to be compared).
    #[test]
    fn an_answer_that_links_many_issues_is_read_in_a_time_that_grows_with_their_number() {
        crate::testkit::scale::grow("issue_chip/refs_in_links", 125, |n| {
            let words: String = (1..=n).map(|number| format!("https://github.com/acme/widgets/issues/{number} ")).collect();
            move || refs_in(&words)
        })
        .assert_linear();
    }

    /// A Thread that is opened with its rows already in it (a session that is resumed) is looked at for links in one go: the links of all its rows are told apart
    /// by a look at what was seen, and not by a comparison with each one that the rows before it had.
    #[test]
    fn a_session_of_many_rows_that_link_issues_is_scanned_in_a_time_that_grows_with_its_rows() {
        crate::testkit::scale::grow("issue_chip/scan_rows", 250, |n| {
            let items: Vec<Item> = (1..=n).map(|number| Item::Said(format!("See https://github.com/acme/widgets/issues/{number}."))).collect();
            move || scan(&items, &mut 0, true)
        })
        .assert_linear();
    }

    /// An address ends at a blank or at a mark that closes it, and one that has neither is read to the end of the answer: a long run of openers with nothing between
    /// them is read from each opener to the end, unless an address is read for no more than a name and a number can take.
    #[test]
    fn a_run_of_openers_with_nothing_between_them_is_read_in_a_time_that_grows_with_its_length() {
        crate::testkit::scale::grow("issue_chip/refs_in_openers", 250, |n| {
            let words = "https://github.com/".repeat(n);
            move || refs_in(&words)
        })
        .assert_linear();
    }

    /// What is cut from the far end of an address is nothing of the issue it names: a link with a long tail still names its issue, and a name or a number that
    /// is too long to be one names none, as before.
    #[test]
    fn a_link_with_a_long_tail_names_its_issue_and_one_with_a_too_long_name_names_none() {
        let tail = "x".repeat(5_000);
        let found = refs_in(&format!("See https://github.com/acme/widgets/issues/12/{tail} and https://github.com/acme/widgets/pull/7/files?{tail}."));
        assert_eq!(found, vec![each("acme", "widgets", 12), pull("acme", "widgets", 7)]);
        let long = "o".repeat(101);
        assert!(refs_in(&format!("https://github.com/{long}/widgets/issues/1")).is_empty());
        assert!(refs_in(&format!("https://github.com/acme/widgets/issues/1{}", "0".repeat(5_000))).is_empty());
    }

    #[test]
    fn rows_are_looked_at_once_and_only_when_the_thread_rests() {
        let items = vec![
            Item::User { text: "https://github.com/acme/widgets/issues/1".into(), queued: false, files: Vec::new() },
            Item::Said("The fix is https://github.com/acme/widgets/pull/2".into()),
        ];
        let mut seen = 0;
        assert!(scan(&items, &mut seen, false).is_empty(), "an answer that is being written is not looked at");
        assert_eq!(seen, 0, "and the look is not spent");
        assert_eq!(scan(&items, &mut seen, true), vec![pull("acme", "widgets", 2)], "what a person typed is not a link of the agent's");
        assert_eq!((seen, scan(&items, &mut seen, true)), (2, Vec::new()), "each row once");
        let mut more = items;
        more.push(Item::Said("and https://github.com/acme/widgets/issues/9".into()));
        assert_eq!(scan(&more, &mut seen, true), vec![each("acme", "widgets", 9)]);
    }

    #[test]
    fn a_long_session_asks_for_the_newest_few_only() {
        let words: String = (1..=30).map(|n| format!("https://github.com/acme/widgets/issues/{n} ")).collect();
        let found = scan(&[Item::Said(words)], &mut 0, true);
        assert_eq!(found.len(), MOST_ASKED);
        assert_eq!(found.last().map(|each| each.number), Some(30));
        assert_eq!(found.first().map(|each| each.number), Some(30 - MOST_ASKED as u64 + 1));
    }

    #[test]
    fn a_link_is_claimed_once_and_again_only_after_a_while_and_never_once_it_is_answered() {
        let (first, second) = (each("claims", "once", 1), each("claims", "once", 2));
        let now = Instant::now();
        assert_eq!(claim(&[first.clone(), second.clone()], now), vec![first.clone(), second.clone()]);
        assert!(claim(std::slice::from_ref(&first), now + Duration::from_secs(5)).is_empty(), "not asked again at once");
        assert_eq!(claim(std::slice::from_ref(&first), now + ASK_AGAIN + Duration::from_secs(1)), vec![first.clone()], "asked again when it is old");
        remember(&second, Known { pull: false, title: "t".into(), standing: Standing::Open });
        assert!(claim(std::slice::from_ref(&second), now + ASK_AGAIN * 5).is_empty(), "an answer is kept");
        assert_eq!(known(&second).map(|known| known.standing), Some(Standing::Open));
    }

    #[test]
    fn an_answer_that_is_the_same_does_not_move_the_generation() {
        let each = each("same", "answer", 3);
        let said = Known { pull: true, title: "Same".into(), standing: Standing::Merged };
        remember(&each, said.clone());
        let before = generation();
        remember(&each, said);
        assert_eq!(generation(), before, "nothing is parsed again for it");
        remember(&each, Known { pull: true, title: "Same".into(), standing: Standing::Closed });
        assert_ne!(generation(), before, "a new state is");
    }

    #[test]
    fn what_gh_says_of_the_state_is_one_of_three_or_no_chip() {
        assert_eq!(Standing::of_gh("OPEN"), Some(Standing::Open));
        assert_eq!(Standing::of_gh(" merged\n"), Some(Standing::Merged));
        assert_eq!(Standing::of_gh("Closed"), Some(Standing::Closed));
        assert_eq!(Standing::of_gh(""), None);
        assert_eq!(Standing::of_gh("DRAFT"), None);
        assert_eq!((Standing::Open.tone(), Standing::Merged.tone(), Standing::Closed.tone()), (BranchTone::Waiting, BranchTone::Done, BranchTone::Quiet));
    }

    #[test]
    fn the_card_says_the_title_cut_whole_and_what_it_is_and_how_it_stands() {
        let known = Known { pull: true, title: "Fix the crash".into(), standing: Standing::Merged };
        assert_eq!(known.card(12), ("#12 Fix the crash".to_string(), "Pull request \u{b7} Merged".to_string()));
        let issue = Known { pull: false, title: "  ".into(), standing: Standing::Open };
        assert_eq!(issue.card(3), ("#3".to_string(), "Issue \u{b7} Open".to_string()));
        let long = Known { pull: false, title: "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} ".repeat(MOST_TITLE), standing: Standing::Closed };
        let (label, _) = long.card(1);
        assert!(label.ends_with('\u{2026}') && label.chars().count() <= MOST_TITLE + 8, "{label}");
        assert!(!label.contains('\u{200d}') || label.matches('\u{1f468}').count() == label.matches("\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}").count(), "a family is never cut in the middle");
    }

    fn link(url: &str, words: &[&str]) -> markdown_ast::Link {
        markdown_ast::Link {
            children: words.iter().map(|words| markdown_ast::Node::Text(markdown_ast::Text { value: (*words).to_string(), position: None })).collect(),
            position: None,
            url: url.to_string(),
            title: None,
        }
    }

    #[test]
    fn a_link_is_a_chip_only_with_an_answer_and_only_when_it_says_its_address() {
        let url = "https://github.com/chips/only/pull/41";
        let wanted = pull("chips", "only", 41);
        assert!(chip_of(&link(url, &[url])).is_none(), "no answer, no chip: the link is as it was");
        remember(&wanted, Known { pull: true, title: "Add it".into(), standing: Standing::Open });
        assert!(chip_of(&link(url, &[url])).is_some(), "its address");
        assert!(chip_of(&link(url, &[])).is_some(), "no words");
        assert!(chip_of(&link(url, &["#41"])).is_some(), "its number");
        assert!(chip_of(&link(url, &["chips/only#41"])).is_some(), "its name and number");
        assert!(chip_of(&link(url, &["the fix"])).is_none(), "words of a person's own stay");
        assert!(chip_of(&link("https://github.com/chips/other/pull/41", &["https://github.com/chips/other/pull/41"])).is_none(), "another repository was never asked");
        assert!(chip_of(&link("https://example.com/chips/only/pull/41", &["https://example.com/chips/only/pull/41"])).is_none(), "another host");
    }
}
