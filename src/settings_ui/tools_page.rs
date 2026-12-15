//! The Tools page, as the owner chose it (`design6_settings_calm`, the way A): one sentence for a person who has never met the word
//! "tools", the one decision (how much an agent may do) as three rows that each say what an agent can do and when that is what you
//! want, then who has the tools (the Threads of Cursio first, then each agent that can be given them, with its state in a word and the
//! one step that is left), then the browser's card (how it stands, the panel, the engine, the zoom, the reset: since b3783 it is on the page and not behind `More`),
//! and everything else behind `More`: pointing at the screen, Claude Code's limits.
//!
//! The levels' sentences are written by hand and guarded against what the level really gives (`ToolsSet::options`, `Options::can`) by
//! the tests of `tests/tools_calm.rs`: a level that gains a power its sentence does not say fails there.

use super::*;
use crate::mcp::Options;
use crate::vendors::VendorId;
use mcp_setup::Standing;
use crate::design::{Form, Lit, Shaped};

/// The page's one sentence: it says what to do with the two lists, since the page has no heading over either.
pub(super) const WHAT_IT_IS: &str = tr_const!("Tools let an agent use Cursio itself.");

/// What a search lists the card of the three levels as (it has no heading over it), and the words that find it.
pub(super) const LEVELS_LABEL: &str = tr_const!("What agents may do");
pub(super) const LEVELS_WORDS: &str = "mcp tools panes browser screen look read only computer use mouse keyboard level may do";

/// The fold that holds the rest of the page: its name to the scripts is `settings-advanced-tools`, its stop of the Tab key `tools-fold`.
pub(super) const ADVANCED_TOOLS: &str = "tools";
/// The parts of `More`: what is about the browser, what is about pointing at the screen, and the two lines that are about what an agent is told or shows.
const BROWSER_PART: &str = tr_const!("Browser");
const SCREEN_PART: &str = tr_const!("Screen");
const AGENTS_PART: &str = tr_const!("Agents");

/// The size of the mark that every row of the list starts with. Its corner is the one rule of every mark, `Form::of_side`.
pub(super) const MARK: f32 = 28.0;

/// The size of the ring that a level is chosen by: what stands under the words of the level is set in by it.
const LEVEL_RING: f32 = 18.0;

/// The name of the pointer row, which says where the key for pointing at the screen is set: the name of the row it points to on the Keyboard page (`mac_only.rs`), in three words.
const POINT_AT: &str = tr_const!("Point at screen");
const POINTER_ABOUT: &str = tr_const!("Its key, and talking after the frame, are set on the Shortcuts page");
const TRY_WORDS: &str = "point screen frame picture region screenshot show agent button";

/// Whether a row inside `More` is not as it is when nothing was chosen. That is what makes the fold start open (`advanced_set`, the one rule
/// of every fold of the Settings pages), so that a person is never left with a setting turned on behind a line they have to find: Claude Code's limits are shown (`limits_on`: they are in Claude
/// Code's own file and not in the config, so the page says what it read). The rest of what is inside says nothing that could be on or off:
/// the pointer row is a way to the Shortcuts page, `Try pointing` is a button. The browser's rows (the panel, the browser by hand, the engine, the zoom) were here
/// and are the page's own card now (b3783), which is always drawn, as the three levels, `Also the screen` among them, are.
pub(super) fn more_is_set(limits_on: bool) -> bool {
    limits_on
}

/// Whether Claude Code's status line is Cursio's, as the page asks it when it opens. A test says its own (`set_test_limits`): the answer
/// is in the settings file of Claude Code on the Mac that runs the test, and a test of the page must not depend on that.
pub(super) fn limits_now() -> bool {
    #[cfg(test)]
    if let Some(on) = TEST_LIMITS.with(|slot| slot.get()) {
        return on;
    }
    crate::install::usage_on()
}

#[cfg(test)]
thread_local! {
    static TEST_LIMITS: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// What `limits_now` says for the test that is running, instead of what the Mac says (none: ask the Mac).
#[cfg(test)]
pub(super) fn set_test_limits(on: Option<bool>) {
    TEST_LIMITS.with(|slot| slot.set(on));
}

/// One of the three levels of what an agent may do: what is chosen, its name, what an agent can do at it, and when that is what you want.
pub(super) struct Level {
    pub(super) set: config::ToolsSet,
    pub(super) title: &'static str,
    pub(super) what: &'static str,
}

impl Level {
    /// What a script clicks the row by: the names the segmented choice had, so that nothing that knew them is lost.
    pub(super) fn probe(&self) -> String {
        format!("tools-set-{}", probe::slug(self.title, || "level".to_string()))
    }
}

pub(super) const LEVELS: [Level; 3] = [
    Level {
        set: config::ToolsSet::Panes,
        title: tr_const!("Panes and browser"),
        what: tr_const!("Run commands in panes, use the browser, read project files, start and archive tasks."),
    },
    Level {
        set: config::ToolsSet::Look,
        title: tr_const!("Look only"),
        what: tr_const!("Only read: what a pane or the browser shows, and your project’s files."),
    },
    Level {
        set: config::ToolsSet::Screen,
        title: tr_const!("Also the screen"),
        what: tr_const!("Panes and browser, any window, and commit, push and pull requests. macOS asks first."),
    },
];

/// The name of a level, as the rows say it.
pub(super) fn level_name(set: config::ToolsSet) -> &'static str {
    LEVELS.iter().find(|level| level.set == set).map_or("", |level| tr!(level.title))
}

/// What a Thread that was given Cursio's tools at `level` can do, in the words of the card of the levels (the list that the Tools chip of a Thread opens says them too, so that the page and the
/// list never say it two ways). None for a Thread that has no tools, which is no level of the card.
pub(crate) fn what_a_level_gives(level: config::ChatTools) -> Option<&'static str> {
    let set = level_of_chat(level)?;
    LEVELS.iter().find(|card| card.set == set).map(|card| tr!(card.what))
}

/// Which level an agent's list has, from what it starts `cursio mcp` with; none for a set that is none of the three.
pub(super) fn level_of(serve: &[String]) -> Option<config::ToolsSet> {
    LEVELS.iter().map(|level| level.set).find(|set| set.options().words() == serve)
}

/// The level of the card that goes with what the Threads of a folder are given (`ChatTools::of` the other way round); none for a folder
/// whose Threads have no tools, which is no level of the card.
pub(super) fn level_of_chat(level: config::ChatTools) -> Option<config::ToolsSet> {
    LEVELS.iter().map(|card| card.set).find(|set| config::ChatTools::of(*set) == level)
}

/// What each of the three levels serves, in the order of `LEVELS`, counted once: the list of tools does not change while Cursio runs, and a page is drawn every frame.
fn costs() -> &'static [crate::mcp::cost::Served; 3] {
    static COSTS: std::sync::OnceLock<[crate::mcp::cost::Served; 3]> = std::sync::OnceLock::new();
    COSTS.get_or_init(|| LEVELS.each_ref().map(|level| crate::mcp::cost::served_by(&level.set.options())))
}

/// The quiet line under the card of the levels, for the level that is chosen: what it adds to each agent that takes the tools, `Cursio adds 44 tools, about 11,600 tokens, to each agent that
/// takes them` (b1413; the last words are A1061b item 4: the count is of what an agent is given, and an agent whose list Cursio does not change is not in it, its row says why). The
/// count is the one the budget test holds to its lines (`mcp::cost::served_by`); the tokens are an estimate from the bytes of the list and of the instructions, so they are said to
/// the nearest hundred and with `about`. None where no level is chosen (a project whose Threads have no tools) or where the level serves nothing: the page says nothing then.
pub(super) fn cost_words(chosen: Option<config::ToolsSet>) -> Option<String> {
    counts_of(chosen).map(|(tools, tokens)| tr_f!("Cursio adds {tools} tools, about {tokens} tokens, to each agent that takes them", tools = tools, tokens = tokens))
}

/// What a level serves as the two pieces of a quiet line say it: the count of tools and the tokens to the nearest hundred, each with its comma. None for no level, or for one that serves nothing.
fn counts_of(set: Option<config::ToolsSet>) -> Option<(String, String)> {
    let served = costs()[LEVELS.iter().position(|level| Some(level.set) == set)?];
    let tokens = (served.tokens() + 50) / 100 * 100;
    (served.tools > 0).then(|| (crate::diff::thousands(served.tools), crate::diff::thousands(tokens)))
}

/// How one agent stands with the tools: what a row says of it and what can be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Stands {
    /// The window is changing its list.
    Working,
    /// It is not on this Mac.
    NotHere,
    /// It is here and has none of the tools.
    NoTools,
    /// It has the tools at the level that is chosen (what it starts `cursio mcp` with).
    Holds(Vec<String>),
    /// It has the tools at another level than the one that is chosen, or at one of its own.
    Other(Vec<String>),
    /// Its list names something that is not this Cursio, which is gone or is another.
    Elsewhere { command: String, gone: bool },
    /// Its list could not be read.
    Cannot(String),
    /// It is here and Cursio does not put tools on its own list (`mcp_setup::apart`): why, and the name it is said with in the one line that tells the person what they can do.
    Apart(mcp_setup::Apart, &'static str),
}

/// How an agent stands: whether it is here, what its own list says, whether the window is changing it, and what the chosen level is
/// started with.
pub(super) fn stands_of(here: bool, standing: &Standing, busy: bool, wanted: &[String]) -> Stands {
    if busy {
        return Stands::Working;
    }
    if !here {
        return Stands::NotHere;
    }
    match standing {
        Standing::Absent => Stands::NoTools,
        Standing::Current(serve) if serve == wanted => Stands::Holds(serve.clone()),
        Standing::Current(serve) => Stands::Other(serve.clone()),
        Standing::Elsewhere { command, gone } => Stands::Elsewhere { command: command.clone(), gone: *gone },
        Standing::Broken(why) => Stands::Cannot(why.clone()),
    }
}

impl ToolEntry {
    /// The agent of `cursio mcp` that this row is, where Cursio can put tools on its own list: none for a row that only says why it cannot.
    pub(super) fn give(&self) -> Option<mcp_setup::Agent> {
        mcp_setup::Agent::try_from(self.agent.id()).ok()
    }

    /// Whether the agent is given its tools as ones it finds when it needs them and not as ones it carries on every turn (what its card says of the
    /// command that puts them on its list: pi's `--exposure deferred`).
    pub(super) fn finds_tools_when_needed(&self) -> bool {
        self.agent.spec().mcp_cli_setup.is_some_and(|cli| cli.deferred_description)
    }
}

/// How the agent of a row stands, whichever card it is: one that is given tools stands as `stands_of` says; one that is not and is not here is
/// `Not installed`, as every row of one that is not here says; one that is not and is here says why it has no step.
pub(super) fn row_stands(entry: &ToolEntry, busy: Option<mcp_setup::Agent>, wanted: &[String]) -> Stands {
    match entry.give() {
        Some(agent) => stands_of(entry.here, &entry.standing, busy == Some(agent), wanted),
        None if !entry.here => Stands::NotHere,
        None => Stands::Apart(mcp_setup::apart(entry.agent.id()).unwrap_or(mcp_setup::Apart::NoWay), entry.agent.title()),
    }
}

/// What the row says when `Give` or `Update` ended with its own command saying nothing wrong and the list of the agent, read again, does not have Cursio's tools.
const NOT_GIVEN: &str = tr_const!("Not given: its list does not have the tools after all");

/// What the row says when `Take away` ended with its own command saying nothing wrong and the list of the agent, read again, still has Cursio's tools.
const NOT_TAKEN: &str = tr_const!("Not taken away: its list still has them");

/// What the page says once a change of an agent's tools has ended, and whether it is a failure: where the agent's own command said that it failed, its words as they were said; where it did not, what the
/// list says when it is read again, so that a row never says `Given` over a list that has no tools of Cursio's on it, nor `Taken away` over one that still has them. A list that could not be read (or an
/// agent that is not among the rows) says nothing against what the command said.
pub(super) fn tools_verdict(remove: bool, lines: &[mcp_setup::Line], after: Option<&Standing>) -> (String, bool) {
    if let Some(line) = lines.iter().find(|line| line.bad) {
        return (line.text.clone(), true);
    }
    match (remove, after) {
        (true, Some(Standing::Current(_) | Standing::Elsewhere { .. })) => (tr!(NOT_TAKEN).to_string(), true),
        (false, Some(Standing::Absent | Standing::Elsewhere { .. })) => (tr!(NOT_GIVEN).to_string(), true),
        (true, _) => (tr!("Taken away").to_string(), false),
        (false, _) => (tr!("Given: it takes them up the next time it starts").to_string(), false),
    }
}

/// The rows of the list, one for each card of `cards` and no card left out, in the one order of the page: the agents that are on this Mac first,
/// each group in the order of the cards. `here` says whether an agent's program is on this Mac, and `standing` what the own list of an agent that
/// is given tools says: the page asks both of the Mac (`read_tools`), a test says its own.
pub(super) fn rows_of(cards: &[VendorId], here: impl Fn(VendorId) -> bool, standing: impl Fn(mcp_setup::Agent) -> Standing) -> Vec<ToolEntry> {
    let mut rows: Vec<ToolEntry> = cards
        .iter()
        .map(|&vendor| ToolEntry {
            agent: welcome::Agent::from(vendor),
            here: here(vendor),
            standing: mcp_setup::Agent::try_from(vendor).map_or(Standing::Absent, &standing),
        })
        .collect();
    // A stable sort: only what is on this Mac moves, to the front, and each group keeps the order of the cards.
    rows.sort_by_key(|entry| !entry.here);
    rows
}

impl Stands {
    /// The word on the row: where it stands, and nothing more.
    pub(super) fn word(&self) -> &'static str {
        match self {
            Stands::Working => tr!("Working\u{2026}"),
            Stands::NotHere => tr!("Not installed"),
            Stands::NoTools => tr!("No tools"),
            Stands::Holds(_) => tr!("Has tools"),
            Stands::Other(_) => tr!("Other level"),
            Stands::Elsewhere { .. } => tr!("Points elsewhere"),
            // words-allow: A value of a row, not a place: fix14_states_one_look kept `Cannot read its list` on purpose, and `Did not load` is the owner's to ask for
            Stands::Cannot(_) => tr!("Cannot read its list"),
            // What a person does, not an error of Cursio's: the line under the name says why, and this is the word that tells at a glance that the row has no `Give`.
            Stands::Apart(..) => tr!("Add by hand"),
        }
    }

    /// The one step that is left, on the row: none when there is nothing to do or nothing that can be.
    pub(super) fn step(&self) -> Option<&'static str> {
        match self {
            Stands::NoTools => Some(tr!("Give")),
            Stands::Other(_) | Stands::Elsewhere { .. } => Some(tr!("Update")),
            Stands::Working | Stands::NotHere | Stands::Holds(_) | Stands::Cannot(_) | Stands::Apart(..) => None,
        }
    }

    /// Whether the tools it has can be taken away: it has some, or its list holds something that starts a Cursio.
    pub(super) fn can_take(&self) -> bool {
        matches!(self, Stands::Holds(_) | Stands::Other(_) | Stands::Elsewhere { .. })
    }

    /// The first sentence of what is behind the row, with the chosen level in it where it matters.
    pub(super) fn sentence(&self, wanted: config::ToolsSet) -> String {
        match self {
            Stands::Working => tr!("Working on it.").to_string(),
            Stands::NotHere => tr_f!("Not on {}.", controls::Host::ThisMac.in_a_sentence()),
            Stands::NoTools => tr!("It cannot use Cursio yet. Give puts the tools on its own list.").to_string(),
            Stands::Holds(serve) => match level_of(serve) {
                Some(set) => tr_f!("It has the tools at \u{201c}{}\u{201d}.", level_name(set)),
                None => tr!("It has the tools.").to_string(),
            },
            Stands::Other(serve) => match level_of(serve) {
                Some(set) => tr_f!(
                    "It has \u{201c}{}\u{201d}; you chose \u{201c}{}\u{201d}. Update gives it the one you chose.",
                    level_name(set),
                    level_name(wanted)
                ),
                None => tr_f!("It has a set of its own; you chose \u{201c}{}\u{201d}. Update gives it that one.", level_name(wanted)),
            },
            Stands::Elsewhere { gone: true, .. } => tr!("Its tools start a Cursio that is not there any more.").to_string(),
            Stands::Elsewhere { gone: false, .. } => tr!("Its tools start a different Cursio than this one.").to_string(),
            Stands::Cannot(why) => why.clone(),
            Stands::Apart(why, name) => apart_words(*why, name),
        }
    }

    /// The second line of what is behind the row: what the agent can do with the tools it has, or what Give would let it do.
    pub(super) fn can_line(&self, wanted: config::ToolsSet) -> Option<String> {
        let says = |serve: &[String]| Options::parse(serve).ok().map(|options| options.can());
        match self {
            Stands::Holds(serve) | Stands::Other(serve) => says(serve).map(|can| tr_f!("It can {can}.", can = can)),
            Stands::NoTools => Some(tr_f!("At \u{201c}{}\u{201d} it could {}.", level_name(wanted), wanted.options().can())),
            Stands::Elsewhere { command, .. } => Some(tr_f!("It starts {command}.", command = command)),
            Stands::Working | Stands::NotHere | Stands::Cannot(_) | Stands::Apart(..) => None,
        }
    }

    /// The third line of what is behind the row, for an agent that takes tools: what they come to for THIS agent, at the level its own list has, or at the one that `Give` would
    /// put there. It is the count of the line under the levels (`counts_of`), said of one agent, and said only of one that takes some: an agent whose list Cursio does not change, one that
    /// is not here, one that is being changed and one whose list cannot be read take none, so they have no count, and nor has a list at a set of its own, whose count the page does not
    /// know. An agent that finds its tools when it needs them (`finds_when_needed`, pi) is told the count and not the tokens, which it does not carry.
    pub(super) fn count_line(&self, wanted: config::ToolsSet, finds_when_needed: bool) -> Option<String> {
        let (set, has) = match self {
            Stands::Holds(serve) | Stands::Other(serve) => (level_of(serve)?, true),
            Stands::NoTools => (wanted, false),
            _ => return None,
        };
        let (tools, tokens) = counts_of(Some(set))?;
        Some(match (has, finds_when_needed) {
            (true, false) => tr_f!("It has {tools} tools, about {tokens} tokens", tools = tools, tokens = tokens),
            (true, true) => tr_f!("It has {tools} tools, which it finds when it needs them", tools = tools),
            (false, false) => tr_f!("It would have {tools} tools, about {tokens} tokens", tools = tools, tokens = tokens),
            (false, true) => tr_f!("It would have {tools} tools, which it finds when it needs them", tools = tools),
        })
    }
}

/// The one line that an agent whose own list Cursio does not change has under its name: why, and what a person can do, in words of the person's side
/// and not of the card's (no file name and no fact of a card). It says the agent's name where the agent is meant, as a row of its own does. Through
/// `tr!`, as every word of a row that is new is (the table has its Russian).
pub(super) fn apart_words(why: mcp_setup::Apart, name: &str) -> String {
    match why {
        mcp_setup::Apart::NoPlace => {
            tr_f!("Cursio does not know where {name} keeps its tools yet. You can add Cursio's MCP server in {name}'s own settings.", name = name)
        }
        mcp_setup::Apart::NoWay => {
            tr_f!("Cursio does not add its tools to {name}'s list yet. You can add Cursio's MCP server in {name}'s own settings.", name = name)
        }
    }
}

/// The one line that pi has behind its row where pi is here (b2086), and Gemini CLI's own rule about trusted folders where it is here (below). A Thread starts pi with Cursio's tools (`--tools panes`), and neither road of pi hands the list to pi (the adapter `pi-acp` keeps it and says in its
/// own README that it does not, and the bridge that is the default road has no place to give it), so pi, asked, tells the person that it has no Cursio tool, and the page, which lists pi with
/// the agents that can have them, said nothing of it. The line is what is so and no more: that the tools are kept and not handed on, and it names no program, because the road is the person's to
/// pick. Handing them to pi is another work, and nothing here is a step for it. Through `tr!`, as every word of a row that is new is (the table has its Russian).
pub(super) fn tools_note(agent: welcome::Agent, here: bool) -> Option<&'static str> {
    if !here {
        return None;
    }
    match agent {
        welcome::Agent::Pi => Some(tr!("Cursio's tools stay with the Thread and are not handed to pi, so pi says it has none.")),
        // Seen on Gemini CLI 0.68.0 (A1061b item 2): a server on the user's own list is turned off in a folder that is not trusted, and a new folder is asked about once. It is the program's own rule and
        // no fault of the entry, so the row says it in a line of its own and is not painted as one.
        welcome::Agent::Gemini => Some(tr!("Gemini CLI uses these tools only in a folder you have told it to trust. It asks once for a new folder.")),
        // Seen on Devin 3000.14.30821 (b5379): it takes the tool servers of a new session with no error and starts none of them, only the ones on its own list. The card says so (`ToolsDoor::File`), and
        // what a Thread cannot give it the row's own step can: it runs the agent's own `mcp add` (`mcp_cli_setup`).
        card if card.spec().tools_door == crate::vendors::ToolsDoor::File => {
            Some(tr!("It starts only the tools on its own list and uses none that a Thread gives it, so Cursio's tools reach it through that list: Give runs its own mcp add."))
        }
        _ => None,
    }
}

/// The words that find the card of the list: its own (`page_words::AGENTS_WITH_THE_TOOLS_WORDS`) and the name of every agent that has a row in it, as its card
/// says it (the key, and the program where that is one word), so that a person who looks for Droid or Grok finds the page, and one more card is found with
/// no edit but its own. Put together once: the cards do not change while Cursio runs.
pub(super) fn agents_words() -> &'static str {
    static WORDS: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        let mut words = page_words::AGENTS_WITH_THE_TOOLS_WORDS.to_string();
        for vendor in mcp_setup::every_card() {
            let spec = vendor.spec();
            for name in [spec.key, spec.tui_binary] {
                if !name.contains('-') && !words.split_whitespace().any(|known| known == name) {
                    words.push(' ');
                    words.push_str(name);
                }
            }
        }
        Box::leak(words.into_boxed_str())
    })
}

/// How the mark of a row stands: a dot of a colour at its corner, a quiet tile with a grey dot (it is not here), or no dot.
#[derive(Clone, Copy, Debug)]
enum Dot {
    Ring(Hsla),
    Absent,
    Plain,
}

impl SettingsView {
    /// The items of the Tools page: the sentence, the three levels, who has the tools, the browser's status and when its panel opens, and the rest behind `More`: the browser's other rows, pointing at the screen,
    /// Claude Code's limits and what a Thread tells its agent.
    pub(super) fn tool_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![
            Item::About(tr!(WHAT_IT_IS)),
            Item::Card { label: tr!(LEVELS_LABEL), #[cfg(test)] words: LEVELS_WORDS, body: self.tools_levels(cx).into_any_element() },
            Item::Card {
                label: tr!(page_words::AGENTS_WITH_THE_TOOLS),
                #[cfg(test)]
                words: agents_words(),
                body: self.tools_list(cx).into_any_element(),
            },
        ];
        let (browser, browser_more) = self.browser_items(cx);
        items.extend(browser);
        let more = self.tools_more(browser_more, cx);
        items.push(self.calm_more_stop(calm::MoreFold { id: ADVANCED_TOOLS }, "tools-fold", more, cx));
        items
    }

    /// What `More` holds, in three parts: the browser's other rows (`browser`), the key for pointing at the screen and the button to try it, and Claude Code's limits with the switch that says where the agent runs.
    fn tools_more(&self, browser: Vec<Item>, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let mut items = vec![calm::part_title(tr!(BROWSER_PART), &theme)];
        items.extend(browser);
        items.push(calm::part_title(tr!(SCREEN_PART), &theme));
        // The key for pointing at the screen, and talking after the frame, are set where the shortcuts are.
        items.push(calm::calmed(self.pointer(tr!(POINT_AT), tr!(POINTER_ABOUT), "link-point-at-the-screen", tr!("Open Shortcuts"), Page::Shortcuts, cx)));
        items.push(calm::calmed(self.row(
            tr!("Try pointing"),
            "",
            TRY_WORDS,
            named(
                widgets::button("region-now", tr!("Point at the screen"), Kind::Secondary, theme)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::PointAtScreen))),
                || "region-now".to_string(),
            ),
        )));
        items.push(calm::part_title(tr!(AGENTS_PART), &theme));
        items.push(calm::calmed(self.row_told(
            tr!(CLAUDE_LIMITS),
            Some(match &self.limits_said {
                Some(problem) => (SharedString::from(problem.clone()), theme.danger),
                None => (SharedString::from(tr!(LIMITS_ABOUT)), theme.text_dim),
            }),
            LIMITS_WORDS,
            self.limits_switch(cx),
        )));
        // The last rows of `More` are seldom wanted switches, and a row here leaves the page at rest, and the numbers of its cards, as they were.
        items.push(self.calm_says(
            tr!(CLIENT_PROMPT),
            Some(SharedString::from(client_prompt_about())),
            CLIENT_PROMPT_WORDS,
            self.switch("client-prompt", self.config.client_prompt.is_on(), Pick::ClientPrompt, cx),
        ));
        items.push(self.calm_says(
            tr!(MODE_SWITCH),
            Some(SharedString::from(tr!(MODE_SWITCH_ABOUT))),
            MODE_SWITCH_WORDS,
            self.switch("mode-switch", self.config.agents_may_switch_mode, Pick::AgentsMaySwitchMode, cx),
        ));
        items
    }

    /// What a search is given of the page: the title, what it says, the words that find it, and the fold the row is in. In step with
    /// what `tool_items` lays out (`search_queries_give_the_same_rows_in_order_including_library_and_automations`).
    pub(super) fn tools_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let inside = Some(ADVANCED_TOOLS);
        let limits_detail = match &self.limits_said {
            Some(problem) => problem.clone(),
            None => tr!(LIMITS_ABOUT).to_string(),
        };
        // The browser's status and its panel stand on the page; the rest of its rows are behind `More`.
        let mut rows = vec![
            (tr!(LEVELS_LABEL), String::new(), LEVELS_WORDS, None),
            (tr!(page_words::AGENTS_WITH_THE_TOOLS), String::new(), agents_words(), None),
            (tr!("Browser"), self.browser_status_line().0, browser_card::BROWSER_WORDS, None),
            (
                tr!("Open browser panel"),
                tr!("Auto makes a Browser tab when an agent opens a page").to_string(),
                "browser panel auto manual open show agent page web chromium",
                None,
            ),
            self.browser_search_searchable(inside),
            self.browser_zoom_searchable(inside),
        ];
        if self.browsers_are_listed() {
            rows.push((
                tr!("Browsers found"),
                tr!(browser_card::FOUND_ABOUT).to_string(),
                "browser browsers found chrome chromium brave edge arc vivaldi detected installed",
                inside,
            ));
        }
        rows.push((
            tr!("Browser profile"),
            self.browser_reset_line().0,
            "browser reset profile cookies logins sign out clear forget cache stop",
            inside,
        ));
        rows.push((tr!("Try pointing"), String::new(), TRY_WORDS, inside));
        rows.push((tr!(CLAUDE_LIMITS), limits_detail, LIMITS_WORDS, inside));
        rows.push((tr!(CLIENT_PROMPT), client_prompt_about(), CLIENT_PROMPT_WORDS, inside));
        rows.push((tr!(MODE_SWITCH), tr!(MODE_SWITCH_ABOUT).to_string(), MODE_SWITCH_WORDS, inside));
        rows
    }

    /// The three levels: three rows, each a choice, each saying what an agent can do and when you would want that. The one that is
    /// chosen is raised. The three are one stop of the Tab key and the arrows choose inside it, as they did in the row of words.
    fn tools_levels(&self, cx: &mut Context<Self>) -> Div {
        let chosen = self.card_level();
        #[cfg(all(test, feature = "offscreen"))]
        LEVELS.iter().for_each(|level| built(Pick::Tools(level.set)));
        let mut rows: Vec<Div> = LEVELS.iter().map(|level| div().flex_none().child(self.level_row(level, chosen, cx))).collect();
        // Under the last row, which is `Also the screen`: what macOS has not let Cursio do yet, while that is the level.
        rows.extend(self.screen_access_row(cx));
        let at = LEVELS.iter().position(|level| Some(level.set) == chosen).unwrap_or(0);
        let sets: Vec<config::ToolsSet> = LEVELS.iter().map(|level| level.set).collect();
        // Under the card, one quiet line of what the chosen level adds to an agent's list (`cost_words`, b1413); a level that is not chosen has none.
        let cost = cost_words(chosen).map(|words| {
            div().mt(px(controls::SM)).px(px(controls::MD)).text_size(px(12.0)).line_height(px(17.0)).text_color(self.theme.text_dim).child(SharedString::from(words))
        });
        div()
            .flex_none()
            .child(self.stop_of(
                "tools-set",
                Form::Panel.corner(),
                move |this, event, _, cx| {
                    let Some(to) = keys::choice_key(event.keystroke.key.as_str(), at, sets.len(), event.is_held) else { return false };
                    if to != at {
                        this.pick(Pick::Tools(sets[to]), cx);
                    }
                    true
                },
                self.list_card(rows),
                cx,
            ))
            .children(cost)
    }

    /// The level that the card stands on: the page's own (`tools.set`), and where `This project` is on show and the project says a level of
    /// its own for its Threads, that one (none where the project gives its Threads no tools: no row is the chosen one then).
    pub(super) fn card_level(&self) -> Option<config::ToolsSet> {
        let view = self.shown();
        if view.is_set(crate::config::project::Key::ChatTools) { level_of_chat(view.chat_tools) } else { Some(self.config.tools.set) }
    }

    /// One level: a ring to choose it by, its name, what an agent can do at it and when you would want that.
    fn level_row(&self, level: &'static Level, chosen: Option<config::ToolsSet>, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let narrow_rows = self.rows_wrap.get() || self.rows_in_column.get();
        let on = Some(level.set) == chosen;
        let set = level.set;
        let ring = div()
            .flex_none()
            .size(px(LEVEL_RING))
            .mt(px(2.0))
            .flex()
            .items_center()
            .justify_center()
            .shaped(crate::design::Form::Round)
            .tone(&theme, Tone::Sunken)
            // A ring, so that a choice that is not taken still reads as a choice in the light look, where the well is pale.
            .border_1()
            .border_color(if on { theme.text } else { theme.text_faint })
            .when(on, |disc| disc.child(widgets::dot(theme.text, 8.0)));
        named(
            div()
                .id(SharedString::from(level.probe()))
                .flex_none()
                .px(px(controls::MD))
                .py(px(controls::SM))
                .flex()
                .items_start()
                .gap(px(controls::MD))
                .cursor_pointer()
                .when(on, |row| row.selected_tone(&theme, Tone::Raised))
                .lit(&theme, Lit::Row)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(Pick::Tools(set), cx)))
                .child(ring)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(div().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(tr!(level.title)))
                        // One line where the window is wide, as every hint of a calm page is, and a second where it is narrow, so that a sentence of a level (at most `calm::HINT_CHARS_MOST` letters) is told
                        // whole; one that a language made longer is cut.
                        .child(
                            div()
                                .overflow_hidden()
                                .when(!narrow_rows, |words| words.whitespace_nowrap().text_ellipsis())
                                .when(narrow_rows, |words| words.line_clamp(calm::HINT_LINES_NARROW).text_ellipsis())
                                .text_size(px(12.0))
                                .line_height(px(17.0))
                                .text_color(theme.text_dim)
                                .child({
                                    // The second line of a sentence never holds one word alone (as the hints of the other pages).
                                    let said = tr!(crate::os_words::system_words(level.what));
                                    if narrow_rows { SharedString::from(crate::chat_states::keep_last_two(said)) } else { SharedString::from(said.to_string()) }
                                }),
                        ),
                ),
            move || level.probe(),
        )
    }

    /// What macOS has let Cursio do is asked again: when the page opens, when the settings file changes (the level may have become
    /// `Also the screen`) and when the window comes back to the front (the person was in System Settings, switching it on). Only the Tools
    /// page asks, and only while the level is the one that needs it: what is not drawn is not looked into.
    pub(super) fn read_screen_access(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Tools {
            return;
        }
        let access = if self.config.tools.set == config::ToolsSet::Screen { crate::screen::access() } else { crate::screen::Access::ALL };
        if access != self.screen_access {
            self.screen_access = access;
            cx.notify();
        }
    }

    /// The sentence under the row `Also the screen`: there only while that is the level and macOS has not let Cursio do both things.
    fn screen_access_said(&self) -> Option<&'static str> {
        if self.card_level() != Some(config::ToolsSet::Screen) {
            return None;
        }
        self.screen_access.sentence()
    }

    /// Under the row `Also the screen`, while macOS has not let Cursio read the screen and work the mouse and keyboard: what is missing in
    /// one sentence, and the one button that asks. Nothing at all when the level is another, or when both are allowed.
    fn screen_access_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        let said = self.screen_access_said()?;
        let theme = self.theme;
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(controls::SM))
                // The words stand under the words of the level, not under its ring: the ring and its gap are the room at the left.
                .pl(px(controls::MD + LEVEL_RING + controls::MD))
                .pr(px(controls::MD))
                .pt(px(controls::XS))
                .pb(px(controls::MD))
                .child(named(
                    div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(said),
                    || "tools-screen-access-note".to_string(),
                ))
                .child(named(
                    widgets::button("tools-screen-allow", tr!("Allow in System Settings"), Kind::Secondary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.allow_screen(cx))),
                    || "tools-screen-access-allow".to_string(),
                )),
        )
    }

    /// The button under the row `Also the screen`: has macOS ask for what is missing (its own question, shown the first time, the way
    /// `cursio screen check --ask` has it ask) and opens the pane of System Settings where that is switched on. What the person allowed
    /// there is read when the window comes back to the front.
    fn allow_screen(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = crate::screen::ask_access(self.screen_access) {
            crate::links::open(pane.pane_address(), cx);
        }
        self.read_screen_access(cx);
    }

    /// Who has the tools: the Threads of Cursio first, then each agent that can be given them, and the note that goes with the list. An agent that is not installed has nothing to give the tools
    /// to: where some agent is here, the ones that are not stand behind ONE line, `Not installed: 6` with `Show`, as the Agents list has them.
    fn tools_list(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut rows = vec![self.tools_threads_row(cx)];
        let (here, missing) = (self.tools.iter().filter(|entry| entry.here).count(), self.tools.iter().filter(|entry| !entry.here).count());
        let folded = here > 0 && !self.tools_missing_shown;
        rows.extend(self.tools.iter().enumerate().filter(|(_, entry)| entry.here || !folded).map(|(ix, entry)| self.tool_row(ix, entry, cx)));
        if here > 0 && missing > 0 {
            rows.push(self.tools_missing_line(missing, cx));
        }
        div().flex_none().flex().flex_col().gap(px(controls::SM)).child(self.list_card(rows)).child(named(
            div()
                .px(px(controls::MD))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(theme.text_dim)
                .child(tr!(page_words::TOOLS_FOUND_AT_START)),
            || "tools-restart-note".to_string(),
        ))
    }

    /// The last line of the list while some agent is not installed (`calm_missing_line`, the line that the Agents list ends in too). A panel that was open on a row that goes away goes with it. The
    /// text is named as the words of a row are (`WORDS` of the tests): it is a text and not a control.
    fn tools_missing_line(&self, missing: usize, cx: &mut Context<Self>) -> Div {
        self.calm_missing_line(missing, self.tools_missing_shown, "tools-agent-missing", "tools-missing-toggle", |this, cx| {
            this.tools_missing_shown = !this.tools_missing_shown;
            let open_one_is_away = this.tools_open.is_some_and(|agent| this.tools.iter().any(|entry| entry.agent == agent && !entry.here));
            if !this.tools_missing_shown && open_one_is_away {
                this.tools_open = None;
            }
            cx.notify();
        }, cx)
    }

    /// The row of the Threads of Cursio: the one switch that is the master for them. It is a row of the list as an agent is, with the mark
    /// of a Thread and the word of where it stands; what it means for a new Thread and for one that is running is in its tooltip.
    fn tools_threads_row(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let config = &self.config;
        // The one switch of the page that a project may say for itself: where `This project` is chosen it shows the project's own.
        let view = self.shown();
        let on = view.chat_tools != config::ChatTools::None;
        let level = config::ChatTools::of(config.tools.set);
        let switch = self.switch_for(
            "chat-tools",
            "chat-tools".to_string(),
            on,
            move |on| Pick::ChatTools(if on { level } else { config::ChatTools::None }),
            cx,
        );
        // A press on the words of the row is a press on the switch, as the row of any switch is.
        let flip = switch.flip.clone();
        let tile = widgets::brand_tile(
            MARK,
            catalogue_page::agent_page::everyone::threads_tint(),
            widgets::Face::Glyph(assets::BOT),
            on.then_some(theme.ok),
            theme,
        );
        let text = self.tool_words(
            tr!(mcp_setup::TOOLS_FOR_THREADS),
            if on { tr!("Has tools") } else { tr!("No tools") },
            theme.text,
            theme.text_dim,
            ("tools-threads", 0),
        );
        let press = named(
            self.press_area()
                .id("tools-row-threads")
                .tooltip(widgets::tip(tr!(page_words::TOOLS_FOR_THREADS_ABOUT), None, None, theme))
                .on_click(move |event: &ClickEvent, window, cx| flip(event, window, cx))
                .child(tile)
                .child(text),
            || "tools-row-threads".to_string(),
        );
        // Where the project says it itself, the dot and `Reset to general` stand before the switch.
        let mark = self.project_mark(&view, crate::config::project::Key::ChatTools, cx);
        self.list_row_to_press().child(press).children(mark).child(div().flex_none().flex().items_center().child(switch))
    }

    /// The name of a row and the word of where it stands, on one line of ONE size (b42, way A: a name at 13.5 and a word at 12 on
    /// `items_baseline()` stood half a point off each other, because a text has no baseline for a flex row to align). The weight and the
    /// quiet ink tell the two apart, as they do in a card's head; the word is cut before the name is. The pieces are named `PREFIX-name-IX`
    /// and `PREFIX-rest-IX` for the tests.
    fn tool_words(&self, name: &str, word: &'static str, ink: Hsla, tone: Hsla, id: (&'static str, usize)) -> Div {
        crate::workspace::name_and_rest::name_and_rest(
            13.5,
            controls::SM,
            (SharedString::from(name.to_string()), ink, gpui_kit::FontWeight::MEDIUM),
            Some((SharedString::from(word), tone)),
            id,
        )
        .flex_1()
    }

    /// How one agent stands, as the page has it now.
    pub(super) fn tool_stands(&self, entry: &ToolEntry) -> Stands {
        row_stands(entry, self.tools_busy, &self.config.tools.set.options().words())
    }

    /// The mark of an agent, as the first screen draws it: its logo on a tile of its own colour and one dot at the corner for how it
    /// stands; one that is not here is a quiet tile with its logo faint and a grey dot.
    fn tool_mark(&self, name: &str, dot: Dot) -> Div {
        let theme = self.theme;
        let logo = crate::mark::auto_logo(name);
        if let Dot::Absent = dot {
            let face = match logo {
                Some(path) => glyph(path, controls::in_tile(MARK), theme.text_faint).into_any_element(),
                None => div()
                    .text_size(px(widgets::initials_size(MARK, 2)))
                    .text_color(theme.text_faint)
                    .child(SharedString::from(crate::rail::monogram(name)))
                    .into_any_element(),
            };
            return div()
                .relative()
                .size(px(MARK))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::of_side(MARK))
                .tone(&theme, Tone::Sunken)
                .child(face)
                .child(widgets::dot(theme.text_faint, 6.0).absolute().top(px(-2.0)).right(px(-2.0)));
        }
        let ring = match dot {
            Dot::Ring(color) => Some(color),
            _ => None,
        };
        let face = match logo {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(crate::rail::monogram(name)),
        };
        widgets::brand_tile(MARK, crate::mark::auto_rgb(name), face, ring, theme)
    }

    /// The colour of a state's word, and of the dot at the corner of the mark.
    fn tool_tone(&self, stands: &Stands) -> (Hsla, Dot) {
        let theme = self.theme;
        match stands {
            Stands::Working | Stands::NoTools | Stands::Apart(..) => (theme.text_dim, Dot::Plain),
            Stands::NotHere => (theme.text_faint, Dot::Absent),
            Stands::Holds(_) => (theme.text_dim, Dot::Ring(theme.ok)),
            Stands::Other(_) | Stands::Elsewhere { .. } => (theme.warn, Dot::Ring(theme.warn)),
            Stands::Cannot(_) => (theme.danger, Dot::Ring(theme.danger)),
        }
    }

    /// One agent in one row: its mark, its name and the word of where it stands, the one step that is left, and a chevron that opens what
    /// is behind the row (what the agent can do with the tools it has, and `Take away`). A press on the words opens it too, with the
    /// pointer; the Tab key reaches the step and the chevron.
    fn tool_row(&self, ix: usize, entry: &ToolEntry, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let agent = entry.agent;
        let slug = probe::slug(agent.title(), String::new);
        let stands = self.tool_stands(entry);
        if let Stands::Apart(..) = stands {
            return self.tool_row_apart(ix, entry, &stands);
        }
        let (tone, dot) = self.tool_tone(&stands);
        let open = self.tools_open == Some(agent);
        let words = self.tool_words(agent.title(), stands.word(), if entry.here { theme.text } else { theme.text_dim }, tone, ("tools-agent", ix));
        let give = entry.give();
        let press = named(
            self.press_area()
                .id(("tools-row", ix))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_tools_panel(agent, cx)))
                .child(self.tool_mark(agent.title(), dot))
                .child(words),
            {
                let slug = slug.clone();
                move || format!("tools-row-{slug}")
            },
        );
        let step = stands.step().map(|label| {
            let slug = slug.clone();
            named(
                widgets::button(("tools-give", ix), label, Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(give) = give {
                        this.change_tools(give, false, cx);
                    }
                })),
                move || format!("tools-give-{slug}"),
            )
        });
        let more = format!("tools-more-{slug}");
        let stop = self.stop(&more, cx);
        let ring = self.ringed(&stop);
        let chevron = named(
            controls::icon_button(("tools-more", ix), if open { assets::CHEVRON_UP } else { assets::CHEVRON_DOWN }, theme)
                .on(Tone::Card)
                .selected(open)
                .track_focus(&stop.tab_stop(true))
                .when(ring, move |button| button.shadow(controls::focus_ring(&theme)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_tools_panel(agent, cx))),
            move || more.clone(),
        );
        let head =
            self.list_row_to_press().child(press).child(div().flex_none().flex().items_center().gap(px(controls::SM)).children(step).child(chevron));
        div().flex_none().flex().flex_col().child(head).children(open.then(|| self.tool_panel(&slug, ix, entry, &stands, cx)))
    }

    /// The row of an agent that is here and whose own list Cursio does not change: its mark, its name and the word of where it stands, and under
    /// them the one line that says why and what a person can do. Nothing in it is pressed, so it has no step and no chevron and its line is
    /// always drawn, as a person who looks for the agent reads it at once and not behind a press (`tools-why-NAME`, for the tests and the scripts).
    fn tool_row_apart(&self, ix: usize, entry: &ToolEntry, stands: &Stands) -> Div {
        let theme = self.theme;
        let agent = entry.agent;
        let slug = probe::slug(agent.title(), String::new);
        let (tone, dot) = self.tool_tone(stands);
        let words = self.tool_words(agent.title(), stands.word(), theme.text, tone, ("tools-agent", ix));
        let why = named(
            div().text_size(px(12.0)).line_height(px(17.0)).text_color(theme.text_dim).child(SharedString::from(stands.sentence(self.config.tools.set))),
            {
                let slug = slug.clone();
                move || format!("tools-why-{slug}")
            },
        );
        let text = div().flex_1().min_w_0().flex().flex_col().gap(px(2.0)).child(words).child(why);
        let press = named(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(controls::MD))
                .py(px(crate::scale::row_pad(crate::scale::Row::Listed)))
                .child(self.tool_mark(agent.title(), dot))
                .child(text),
            move || format!("tools-row-{slug}"),
        );
        self.list_row_to_press().child(press)
    }

    /// What is behind an agent's row: what it has and can do, what the last change said, and `Take away` when there is something to take.
    fn tool_panel(&self, slug: &str, ix: usize, entry: &ToolEntry, stands: &Stands, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let agent = entry.agent;
        let wanted = self.config.tools.set;
        let give = entry.give();
        let said = self.tools_said.iter().find(|(said_of, ..)| Some(*said_of) == give);
        let line = |text: String, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text));
        // Take away has a place of its own that holds the keyboard when the button does: Esc puts it back on the chevron.
        let take = stands.can_take().then(|| {
            let slug = slug.to_string();
            let place = self.stop(&format!("tools-take-{slug}"), cx);
            div().flex().track_focus(&place).child(named(
                widgets::button(("tools-take", ix), tr!("Take away"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(give) = give {
                        this.change_tools(give, true, cx);
                    }
                })),
                move || format!("tools-take-{slug}"),
            ))
        });
        // The one line that an agent whose tools are kept and not handed on has (pi), in a box of its own for the tests and the scripts that look for it.
        let note = tools_note(agent, entry.here).map(|text| {
            let slug = slug.to_string();
            named(line(text.to_string(), theme.text_dim), move || format!("tools-note-{slug}"))
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .pl(px(controls::MD + MARK + controls::MD))
            .pr(px(controls::MD))
            .pb(px(controls::MD))
            .child(line(stands.sentence(wanted), theme.text_dim))
            .children(stands.can_line(wanted).map(|text| line(text, theme.text_dim)))
            .children(stands.count_line(wanted, entry.finds_tools_when_needed()).map(|text| line(text, theme.text_dim)))
            .children(note)
            .when_some(said, |panel, (_, text, bad)| panel.child(line(text.clone(), if *bad { theme.danger } else { theme.text_dim })))
            .children(take)
    }

    /// A row's panel is opened by its chevron or by a press on its words, and shut by the same; one is open at a time.
    pub(super) fn toggle_tools_panel(&mut self, agent: welcome::Agent, cx: &mut Context<Self>) {
        self.tools_open = if self.tools_open == Some(agent) { None } else { Some(agent) };
        cx.notify();
    }

    /// Esc shuts the panel that is open (the settings stay): it takes the keyboard back to the row's chevron when the keyboard was in the
    /// panel or on the chevron. Whether there was a panel to shut.
    pub(super) fn close_tools_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.page != Page::Tools {
            return false;
        }
        let Some(agent) = self.tools_open.take() else { return false };
        let slug = probe::slug(agent.title(), String::new);
        let chevron = self.stop(&format!("tools-more-{slug}"), cx);
        let take = self.stop(&format!("tools-take-{slug}"), cx);
        if chevron.contains_focused(window, cx) || take.contains_focused(window, cx) {
            window.focus(&chevron, cx);
        }
        cx.notify();
        true
    }

    /// What the Tools page says of itself, for tests and scripts: the level, where the Threads and each agent stand, the panel that is
    /// open and whether `More` is.
    pub(super) fn tools_describe(&self) -> String {
        if self.page != Page::Tools {
            return String::new();
        }
        // The Threads' level is the project's where `This project` is chosen, as the row says it.
        let threads = if self.shown().chat_tools != config::ChatTools::None { tr!("Has tools") } else { tr!("No tools") };
        let agents: Vec<String> = self.tools.iter().map(|entry| format!("{} {}", entry.agent.title(), self.tool_stands(entry).word())).collect();
        let mut line = format!(
            "  tools: level {}; {} {threads}; {}; panel {}; more {}\n",
            self.card_level().map_or("none", level_name),
            mcp_setup::TOOLS_FOR_THREADS,
            if agents.is_empty() { "no agents".to_string() } else { agents.join(", ") },
            self.tools_open.map_or("none", |agent| agent.title()),
            if self.expanded_advanced.contains(ADVANCED_TOOLS) { "open" } else { "shut" },
        );
        // The line behind pi's row, while that panel is open (`tools_note`): it is the one thing that the panel of one agent says that the others do not.
        let open_note = self.tools_open.and_then(|agent| self.tools.iter().find(|entry| entry.agent == agent).and_then(|entry| tools_note(agent, entry.here)));
        if let Some(note) = open_note {
            line.push_str(&format!("  tools note: {note}\n"));
        }
        // And what the open panel says that its agent's tools come to (`count_line`): a count for that agent and none for one that takes none.
        let open_count = self.tools_open.and_then(|agent| self.tools.iter().find(|entry| entry.agent == agent)).and_then(|entry| {
            self.tool_stands(entry).count_line(self.config.tools.set, entry.finds_tools_when_needed())
        });
        if let Some(count) = open_count {
            line.push_str(&format!("  tools count: {count}\n"));
        }
        // One line for each agent that is here and has no step, with the reason its row says (`tool_row_apart`).
        for entry in &self.tools {
            let stands = self.tool_stands(entry);
            if let Stands::Apart(..) = stands {
                line.push_str(&format!("  tools apart: {}: {}\n", entry.agent.title(), stands.sentence(self.config.tools.set)));
            }
        }
        // The line under the levels says what the chosen one adds to an agent's list; it is not there where no level is chosen.
        if let Some(words) = cost_words(self.card_level()) {
            line.push_str(&format!("  tools cost: {words}\n"));
        }
        // A line more only while the row under `Also the screen` is drawn: at rest the page says what it always said.
        if let Some(said) = self.screen_access_said() {
            line.push_str(&format!("  tools screen access: {said}\n"));
        }
        // And one while `More` is open, where the switch of `client_prompt` is drawn.
        if self.expanded_advanced.contains(ADVANCED_TOOLS) {
            line.push_str(&format!("  tools client prompt: {}\n", self.config.client_prompt.word()));
        }
        line
    }
}

/// What the switch of Claude Code's limits is called, what it says under its title, and the words that find it.
const CLAUDE_LIMITS: &str = tr_const!("Claude Code limits");
const LIMITS_ABOUT: &str = tr_const!("Shows the 5-hour and weekly limits. Off puts your own status line back");
const LIMITS_WORDS: &str = "claude code limits usage 5 hour weekly week status line statusline show";

/// The switch of `client_prompt` (b1544): its title, what is under the title, and the words that find it. It says plainly what is sent: each agent is told where
/// it runs, and which of Cursio's tools it has, when a Thread begins (`client_prompt_about`).
const CLIENT_PROMPT: &str = tr_const!("Thread briefing");
// The old titles (`Tell the agent where it runs`, `Tell a Thread\u{2019}s agent where it runs`) are among the words, so that a person who knew the row by one still finds it.
const CLIENT_PROMPT_WORDS: &str = "tell the agent where it runs tell a thread's agent where it runs briefing system prompt paragraph client prompt";

/// The switch of `agents_may_switch_mode`: its title, what is under the title, and the words that find it. It says what it lets an agent do and that nothing that allows more is let through, in two short
/// sentences; the Thread says each time that it answered (`acp::mode_switch`).
const MODE_SWITCH: &str = tr_const!("Plan mode without asking");
const MODE_SWITCH_ABOUT: &str = tr_const!("Lets an agent go into Plan mode on its own. Anything that allows more still asks");
const MODE_SWITCH_WORDS: &str = "plan mode planning switch mode enter plan agent without asking approve allow automatically card";

/// What is under the switch of `client_prompt`: every agent of a Thread is told where it runs and which of Cursio's tools it has when the Thread begins, in its system prompt where its card
/// takes one (`vendors::delivery`) and in a note with its first message where not; the one line says what is sent and leaves the way to the cards.
pub(super) fn client_prompt_about() -> String {
    tr!("Tells each agent in a Thread that it is in Cursio and which tools it has").to_string()
}
