//! How each agent of the Agents page stands, as the page of one agent says it (`agent_page`): one of six words (`welcome::stand`), whether it is at work now, and the ONE step that
//! is left for it, if any. The rows of the old list that used these are gone (the page's own list at the left has the mark of each agent with its dot), and so is the open card
//! under a row; what is left here is what both of them knew and the page still asks: the catalogue's look, what Check learned, and how far Cursio is set up in the agent.

use super::agents_page::Setup;
use super::*;
use crate::welcome::stand::Stand;

/// The one sentence that the page opens with: the first screen's own words, without its promise of a way back.
pub(in crate::settings_ui) const SENTENCE: &str = tr_const!("Cursio watches your agents to tell you when one needs you, and teaches them to use it.");

/// What the tooltips of `Set up` and `Take out` say on the page of an agent, and the sentence at its foot that sends to Computers: each is said in one place, which the tests of the words read.
pub(in crate::settings_ui) const SET_UP_TIP: &str = tr_const!("Lets the agent tell Cursio when it works or waits, and teaches it about Cursio. Applies to new sessions");
pub(in crate::settings_ui) const TAKE_OUT: &str = tr_const!("Take Cursio out of it");
pub(in crate::settings_ui) const TAKE_OUT_SAYS: &str = tr_const!("Take-out removes only what Cursio added to this agent\u{2019}s own settings folder.");
pub(in crate::settings_ui) const COMPUTERS_SAY: &str = tr_const!("Agents on another computer are set up from Computers.");

/// The button of a row whose update is typed into a Terminal tab (a jump to a newer major line, an update that needs the person), as the dump of the page says it.
const OPEN_IN_TERMINAL: &str = tr_const!("Open in Terminal");

/// Whether there is anything of Cursio's in the agent to take out again: the button for it and the sentence that says what it removes go
/// together, and an agent that has nothing of Cursio's in it shows neither.
pub(in crate::settings_ui) fn takes_out(setup: &Setup) -> bool {
    matches!(setup, Setup::On | Setup::Part(_))
}

/// The one button an agent has at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) enum Step {
    /// Put Cursio's hooks and skill into the agent.
    SetUp(welcome::Agent),
    /// Sign in at a terminal.
    SignIn,
    /// An agent with no Thread that needs to sign in is opened in a tab, where it asks.
    OpenInTab,
    /// How to get the program.
    Install,
    /// Ask the agent again.
    Check,
    /// Mend a version that the agent's card knows not to work: the line of the card's row, typed into a new tab for the person to send.
    Update(&'static str),
}

impl Step {
    /// What the button says: the word that goes with the stand, except for the one agent that has no Thread to sign in to.
    pub(in crate::settings_ui) fn label(self) -> &'static str {
        let word = match self {
            Step::SetUp(_) => Stand::OneStep.action(),
            Step::SignIn => Stand::SignIn.action(),
            Step::OpenInTab => Some(tr!("Open in a tab")),
            Step::Install => Stand::NotInstalled.action(),
            Step::Check => Stand::Failed.action(),
            Step::Update(_) => Stand::Update.action(),
        };
        word.unwrap_or_default()
    }
}

/// How an agent stands: its program's state, and whether Cursio has a step left to take for it (Set up finishes what is not whole).
pub(in crate::settings_ui) fn stand_of(state: &State, line: &Line) -> Stand {
    Stand::of(state, matches!(line.setup, Setup::Off | Setup::Part(_)))
}

/// The one button an agent has at rest, from how it stands: none where nothing is left to do, and none where there is no way to get the
/// agent (Grok and dsh have no line to install them by).
pub(in crate::settings_ui) fn step_of(entry: &Entry, line: &Line, stand: Stand) -> Option<Step> {
    let chat = entry.kind == catalogue::Kind::Acp;
    match stand {
        // A found agent has no button at rest on this page: its sign-in is the Check (`Stand::Found` is the first screen's `Sign in`, where the row has room for one).
        Stand::Ready | Stand::Found => None,
        Stand::OneStep => line.follows.map(Step::SetUp),
        Stand::SignIn if chat => Some(Step::SignIn),
        Stand::SignIn => Some(Step::OpenInTab),
        Stand::NotInstalled => (!entry.how_to_install.is_empty()).then_some(Step::Install),
        Stand::Failed => chat.then_some(Step::Check),
        // The line that mends it is the card's, which this table has not got: `SettingsView::row_step` finds it.
        Stand::Update => None,
    }
}

/// What an agent is doing now, in place of its word: it is being asked, or its files are being changed.
pub(in crate::settings_ui) fn working_of(checking: bool, changing: Option<bool>) -> Option<&'static str> {
    match (checking, changing) {
        (true, _) => Some(tr!("Checking\u{2026}")),
        (false, Some(true)) => Some(tr!("Setting up\u{2026}")),
        (false, Some(false)) => Some(tr!("Taking out\u{2026}")),
        (false, None) => None,
    }
}

/// The word of an agent: what it is doing now, or how it stands.
pub(in crate::settings_ui) fn word_of(stand: Stand, working: Option<&'static str>) -> &'static str {
    working.unwrap_or_else(|| stand.word())
}

/// The tone of the word: the dot of the mark carries the colour, so a ready agent's word is quiet.
pub(in crate::settings_ui) fn tone_of(stand: Stand, working: bool, theme: &Theme) -> Hsla {
    match stand {
        _ if working => theme.text_dim,
        Stand::Ready | Stand::Found => theme.text_dim,
        Stand::OneStep | Stand::SignIn | Stand::Update => theme.warn,
        Stand::NotInstalled => theme.text_faint,
        Stand::Failed => theme.danger,
    }
}

impl SettingsView {
    /// The agents that are listed, in the order they are drawn, each with how it stands and how far it is set up.
    pub(super) fn agent_lines(&self) -> Vec<(&Entry, State, Line)> {
        let places = self.setup_places();
        self.catalogue_shown()
            .into_iter()
            .map(|entry| {
                let state = self.catalogue_state(&entry.id);
                let line = self.line_for(entry, &state, self.catalogue_busy(&entry.id), &places);
                (entry, state, line)
            })
            .collect()
    }

    /// What the agent is doing now: being asked (Check), or having its files changed (Set up, Take out).
    pub(super) fn row_working(&self, entry: &Entry, line: &Line) -> Option<&'static str> {
        working_of(self.catalogue_busy(&entry.id), line.follows.and_then(|agent| self.setup_busy(agent)))
    }

    /// How the agent stands: what `stand_of` says of its program, unless the look at the program found a version that its card knows not to work, and
    /// then it needs an update, in the headline and in the dot, and not the green word that the line under it denies (`fix292_pi_card_honest`). It does not
    /// where the newest version is itself one that the card knows not to work (`bad_newest`): an update would give the same version back, so the row says nothing of one and the words under it say why.
    pub(super) fn row_stand(&self, entry: &Entry, state: &State, line: &Line) -> Stand {
        let stand = stand_of(state, line);
        if self.update_for_bad(entry) { stand.when_known_bad() } else { stand }
    }

    /// Whether the version that the look found not to work is one that an update mends: the version is known not to work and the newest one is not (or is not known).
    pub(super) fn update_for_bad(&self, entry: &Entry) -> bool {
        self.catalogue.bad.contains_key(&entry.id) && self.bad_newest(entry).is_none()
    }

    /// The line that mends the version that the look found not to work: the `fix_line` of the card's row that said the words, where it has one (the
    /// file of known bad versions has no lines, so a version of it is told and has no button).
    fn fix_line(&self, entry: &Entry) -> Option<&'static str> {
        let words = self.catalogue.bad.get(&entry.id)?;
        let card = crate::vendors::by_name(&entry.name)?.spec();
        card.known_bad.iter().find(|row| row.words == *words).map(|row| row.fix_line).filter(|line| !line.is_empty())
    }

    /// The one button the agent has now, or none: nothing is left to do, or it is at work. A version that is known not to work has the card's own line
    /// to type, as its Update.
    pub(super) fn row_step(&self, entry: &Entry, line: &Line, stand: Stand, working: bool) -> Option<Step> {
        match (working, stand) {
            (true, _) => None,
            (false, Stand::Update) => self.fix_line(entry).map(Step::Update),
            (false, _) => step_of(entry, line, stand),
        }
    }

    /// What the agents stand at, for the scripts and for the tests: one line for each agent that is listed, with the word it shows (one of six,
    /// `welcome::stand`, or what it is doing now) and the one button it has at rest.
    pub(super) fn agents_stands(&self) -> String {
        let mut out = String::new();
        for (entry, state, line) in self.agent_lines() {
            let working = self.row_working(entry, &line);
            let stand = self.row_stand(entry, &state, &line);
            let head_step = self.row_step(entry, &line, stand, working.is_some());
            let step = head_step.map_or("no button", Step::label);
            // The head's own `Update` (the line that mends a version known not to work) is the one door that a newer version has not beside its words (`agent_page_update_says`): the others, `Sign in`
            // and `Set up`, are other doors, and `Update` stands beside "0.65.0 is out, you have 0.63.1" whatever the head offers (b5343).
            let head_updates = matches!(head_step, Some(Step::Update(_)));
            out.push_str(&format!("  stand {}: {} [{step}]\n", entry.id, word_of(stand, working)));
            // Whether Cursio has heard a pane of the agent tell how it stands (build195, h4).
            if let Some(words) = self.agent_heard(entry, stand) {
                out.push_str(&format!("  heard {}: {words}\n", entry.id));
            }
            // What the window says of the agent's update, when it follows one (b918): the words that stand in place of the versions and the button the
            // agent has (none: the list has none for that stage, the head has the update of its own, or the card has no line). Else a newer version, when one is out: what the
            // line says and the button it has (none: the head has the update of its own, or the card has no line).
            let newer = self.agent_newer(entry, stand);
            if let Some(said) = self.agent_said(entry) {
                let button = if said.button && !head_updates && working.is_none() && newer.is_some_and(|newer| newer.line.is_some()) { "Update" } else { "no button" };
                out.push_str(&format!("  said {}: {} [{button}]\n", entry.id, said.words));
            } else if let Some(newer) = newer {
                let button = if !head_updates && working.is_none() && newer.line.is_some() {
                    if newer.major().is_some() { tr!(OPEN_IN_TERMINAL) } else { "Update" }
                } else {
                    "no button"
                };
                out.push_str(&format!("  newer {}: {} [{button}]\n", entry.id, newer.sentence()));
            }
            // A version that the card knows not to work: the card's words, and the newest version when that one is known not to work either (no update is offered then).
            if let Some(words) = self.catalogue.bad.get(&entry.id) {
                out.push_str(&format!("  bad {}: {words}\n", entry.id));
                if let Some(newest) = self.bad_newest(entry) {
                    out.push_str(&format!("  bad newest {}: {newest}\n", entry.id));
                }
            }
        }
        out
    }
}
