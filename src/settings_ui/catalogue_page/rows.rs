//! How each agent of the Agents page stands, as the page of one agent says it (`agent_page`): one of six words (`welcome::stand`), whether it is at work now, and the ONE step that
//! is left for it, if any. The rows of the old list that used these are gone (the page's own list at the left has the mark of each agent with its dot), and so is the open card
//! under a row; what is left here is what both of them knew and the page still asks: the catalogue's look, what Check learned, and how far Cursio is set up in the agent.

use super::agents_page::{Can, Setup};
use super::*;
use crate::welcome::stand::Stand;

/// The one sentence that the page opens with: the first screen's own words, without its promise of a way back.
pub(in crate::settings_ui) const SENTENCE: &str = tr_const!("The agents Cursio found, and what each one needs.");

/// What the tooltips of `Set up` and `Take out` say on the page of an agent, and the sentence at its foot that sends to Computers: each is said in one place, which the tests of the words read.
pub(in crate::settings_ui) const SET_UP_TIP: &str = tr_const!("Lets the agent tell Cursio when it works or waits, and teaches it about Cursio. Applies to new sessions");
pub(in crate::settings_ui) const TAKE_OUT: &str = tr_const!("Take Cursio out of it");
pub(in crate::settings_ui) const TAKE_OUT_SAYS: &str = tr_const!("Removes only what Cursio added.");
pub(in crate::settings_ui) const COMPUTERS_SAY: &str = tr_const!("Agents on another computer are set up from Computers.");

/// What `Set up` does in this agent, for the tooltip of its button: only what Cursio can put into THAT agent is said. An agent with hooks and no skill gets no teaching, and one with a skill and no hooks
/// (omp tells Cursio how it is by itself) does not tell Cursio anything new.
pub(in crate::settings_ui) fn set_up_tip(can: Can) -> &'static str {
    match (can.hooks, can.skill) {
        (true, false) => tr!("Lets the agent tell Cursio when it works or waits. Applies to new sessions"),
        (false, true) => tr!("Teaches the agent about Cursio. Applies to new sessions"),
        _ => tr!(SET_UP_TIP),
    }
}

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

/// How the program of an agent stands, from what the look at the disk saw of it, what Check learned while the program was still here, and what it did when it was asked its version
/// (`firstrun::runs`). Check, where it talked to the program, is the later word and stands over the others. Where it did not, a program that was only seen stands as it was seen, unless it
/// could not be run or did not answer in time when it was asked its version: that is a failure, and says why.
pub(in crate::settings_ui) fn state_of_program(seen: Option<&State>, checked: Option<&State>, ran: Option<&Result<(), String>>) -> State {
    match (seen, checked, ran) {
        (Some(State::NotFound) | None, _, _) => State::NotFound,
        (_, Some(checked), _) => checked.clone(),
        (Some(State::Found), None, Some(Err(why))) => State::Failed(why.clone()),
        (Some(seen), None, _) => seen.clone(),
    }
}

/// Whether the program has been run and ran: when it was asked its version, or when Check talked to it.
pub(in crate::settings_ui) fn has_run(ran: Option<&Result<(), String>>, checked: bool) -> bool {
    matches!(ran, Some(Ok(()))) || checked
}

/// What the asking of versions answered, less what was said of a file that is not the agent's program now. An answer is for the file that was asked: one for a file that has gone since, or that
/// another copy has since come before, says nothing of the program that is there (`here_now` says, by id, which file that is). A file is the same file by the words of its place, as a PC spells them
/// (`os_fs::same_place`): the window's thread reads no disk for it, and a PATH that names the folder of the copy in another case is no other copy.
pub(in crate::settings_ui) fn answers_for_the_file_that_is_there(
    asked: Vec<(String, std::path::PathBuf, Result<(), String>)>,
    here_now: &dyn Fn(&str) -> Option<std::path::PathBuf>,
) -> Vec<(String, Result<(), String>)> {
    asked.into_iter().filter(|(id, file, _)| here_now(id).is_some_and(|now| crate::os_fs::same_place(&now, file))).map(|(id, _, said)| (id, said)).collect()
}

/// The answers that are kept, less those of a program that is not here (`seen`): what a file said when it ran is no word for the one that is put in its place, which is asked afresh.
pub(in crate::settings_ui) fn forget_what_is_gone(ran: &mut HashMap<String, Result<(), String>>, seen: &HashMap<String, State>) {
    ran.retain(|id, _| seen.get(id).is_some_and(|seen| *seen != State::NotFound));
}

/// `Found` (the word `Installed`) is true of a program that has run: one that was only seen on the disk, and has not, is `Seen`, which says `Found` and no more. Every other stand is what it was.
pub(in crate::settings_ui) fn stand_after_run(stand: Stand, has_run: bool) -> Stand {
    if stand == Stand::Found && !has_run { Stand::Seen } else { stand }
}

/// The one button an agent has at rest, from how it stands: none where nothing is left to do, and none where there is no way to get the
/// agent (Grok and dsh have no line to install them by).
pub(in crate::settings_ui) fn step_of(entry: &Entry, line: &Line, stand: Stand) -> Option<Step> {
    let chat = entry.kind == catalogue::Kind::Acp;
    match stand {
        // A found agent has no button at rest on this page: its sign-in is the Check (`Stand::Found` is the first screen's `Sign in`, where the row has room for one).
        Stand::Ready | Stand::Found | Stand::Seen => None,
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
        Stand::Ready | Stand::Found | Stand::Seen => theme.text_dim,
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
        working_of(self.catalogue_busy(&entry.id), line.follows.and_then(|agent| self.setup_busy(agent))).or_else(|| self.adapter_fetching(entry).then(|| tr!("Setting up\u{2026}")))
    }

    /// How the agent stands: what `stand_of` says of its program, unless the look at the program found a version that its card knows not to work, and
    /// then it needs an update, in the headline and in the dot, and not the green word that the line under it denies (`fix292_pi_card_honest`). It does not
    /// where the newest version is itself one that the card knows not to work (`bad_newest`): an update would give the same version back, so the row says nothing of one and the words under it say why.
    pub(super) fn row_stand(&self, entry: &Entry, state: &State, line: &Line) -> Stand {
        let stand = self.run_stand(entry, stand_of(state, line));
        if self.update_for_bad(entry) { stand.when_known_bad() } else { stand }
    }

    /// `stand_after_run` for the row of this agent: the page runs each program when it is shown (`catalogue_ask_runs`), so the word follows the answer; the agent of the person's own has no card
    /// to ask it by and stays as it was seen.
    pub(super) fn run_stand(&self, entry: &Entry, stand: Stand) -> Stand {
        stand_after_run(stand, self.catalogue_has_run(&entry.id))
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
            out.push_str(&format!("  stand {}: {} [{step}]\n", entry.id, word_of(stand, working)));
            // Whether Cursio has heard a pane of the agent tell how it stands (build195, h4).
            if let Some(words) = self.agent_heard(entry, stand) {
                out.push_str(&format!("  heard {}: {words}\n", entry.id));
            }
            // What the window says of the agent's update, when it follows one (b918): its words, in place of the versions. Else a newer version, when one is out: what the line says. Both stand in the one
            // line of the page that opens the Updates page, where the update is listed and has its button (`agent_page_update_says`), so each ends with that door and not with a button of its own.
            if let Some(said) = self.agent_said(entry) {
                out.push_str(&format!("  said {}: {} [Updates page]\n", entry.id, said.words));
            } else if let Some(newer) = self.agent_newer(entry, stand) {
                out.push_str(&format!("  newer {}: {} [Updates page]\n", entry.id, newer.sentence()));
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
