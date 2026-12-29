//! Which agent the first run is for, on the card (`welcome::choice`): a press on a mark chooses that agent, by its id and not by the place of its row, and a press on the one that is
//! chosen lets it go. Nothing is written, fetched or started for an agent the person has not chosen. The one thing the card does for them is to choose the one agent that is here and can
//! be set up, when there is only one and the person has not chosen yet (`auto_choose`): its mark is lit, what Continue would change for it is said in words before the press, and Esc,
//! which sets nothing up, is the way out. Only the card of the first run asks (`first_run`): the card that the menu opens again keeps its one switch for every agent that is here.
//!
//! What Continue would change is read BEFORE the press from the dry runs of the writers (`refresh_plan`, `welcome::choice::changes`), and only when something it depends on moves (the
//! choice, the switch, the rows): the dry runs read the agent's files, and a frame must not. The review (`steps::changes_for`) says it in plain words, from the same plan that the press
//! writes by, so that the card never does something it did not say, and never says what it does not do.

use super::*;
use crate::settings_ui::agents_page::PutKind;
use std::path::Path;

type Changes = crate::welcome::choice::Changes<crate::settings_ui::agents_page::PutIn>;

/// What stands under the marks once the programs have answered: one thing, whichever way the marks stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Under {
    /// The programs are still being asked: nothing is said of how an agent stands.
    Looking,
    /// The card of a first run that has not asked anyone yet is the card that the menu opens again: no agent is chosen, and the one switch is for every agent that is here and can be set up.
    Everyone,
    /// Nobody is chosen and no program of an agent is here.
    NoneFound,
    /// Nobody is chosen, no agent that is here can be set up, and these have to sign in first.
    SignIn(Vec<Agent>),
    /// Nobody is chosen and some agent that is here can be set up: which one is the first Thread's is the person's to say.
    Pick,
    /// The chosen agent is not here: Continue waits for it to be, or for another choice. Esc is the way out.
    NotHere(Agent),
    /// The chosen agent is here and has to sign in first: it is not written to, and its first Thread has the sign-in that its own page names.
    NeedsSignIn(Agent),
    /// The chosen agent is here and its program cannot be run: the red lines say why, and its first Thread says it again where it is used.
    Broken(Agent),
    /// The chosen agent is here and can be set up: what Continue changes for it, and the switch.
    Served(Agent),
    /// Nobody is chosen and there is nothing to say (the only agents that are here cannot be run).
    Nothing,
}

pub(super) use super::progress::ChangeLine;

/// A dry run's own line (`install::would_change_for`) as an item of the list: the agent's name before it and the `would` of the dry run are left off, and so are the words that say nothing was
/// written (the list says that once, in its header). A line that is not in that form is kept as it is.
fn said_plainly(line: &str, title: &str) -> String {
    let line = line.strip_prefix(title).and_then(|rest| rest.strip_prefix(": ")).unwrap_or(line);
    let line = line.strip_suffix(" (nothing was written)").or_else(|| line.strip_suffix(" (nothing was removed)")).unwrap_or(line);
    let line = line.strip_prefix("would ").unwrap_or(line);
    in_words(line).unwrap_or_else(|| line.to_string())
}

/// The shapes that a dry run says of a file it would change (`install::Done::says`), in the window's language: how many lines the file has now and after, or that it is as wanted. The
/// English is what the writer says. Any other line of a writer is kept as the writer says it.
pub(super) fn in_words(line: &str) -> Option<String> {
    let rest = line.strip_prefix("change ")?;
    if let Some(path) = rest.strip_suffix(": nothing, it is as wanted") {
        return Some(tr_f!("change {path}: nothing, it is as wanted", path = path));
    }
    let (path, counts) = rest.rsplit_once(": ")?;
    let (before, after) = counts.split_once(" become ").or_else(|| counts.split_once(" becomes "))?;
    let (before, unit) = before.split_once(' ')?;
    if !matches!(unit, "line" | "lines") {
        return None;
    }
    let (before, after): (usize, usize) = (before.parse().ok()?, after.parse().ok()?);
    Some(if before == 1 {
        tr_f!("change {path}: 1 line becomes {to}", path = path, to = after)
    } else {
        tr_f!("change {path}: {before} lines become {to}", path = path, before = before, to = after)
    })
}

/// What Continue would change for one agent, one line for each thing and the folders it makes in one: the places as a person says them (`~` for the home folder), in the order they are
/// written. Whatever the writers' own dry runs say of the hooks goes in as they say it, for it is what is true of the file (a file that Codex is told to trust its hooks in is named there).
pub(super) fn change_lines(change: &Changes, home: Option<&Path>) -> Vec<ChangeLine> {
    let title = change.agent.title();
    let at = |place: &Path| crate::projects::shown(place, home);
    let good = |text: String| ChangeLine { text, bad: false };
    let folders: Vec<String> = change.put.puts.iter().filter(|put| put.kind == PutKind::Folder).filter_map(|put| put.place.as_deref()).map(at).collect();
    let mut lines: Vec<ChangeLine> = Vec::new();
    let mut folders_said = false;
    for put in &change.put.puts {
        match put.kind {
            PutKind::Folder => {
                if !std::mem::replace(&mut folders_said, true) && !folders.is_empty() {
                    lines.push(good(if folders.len() == 1 {
                        tr_f!("make the folder {place}", place = folders[0])
                    } else {
                        tr_f!("make the folders {places}", places = folders.join(", "))
                    }));
                }
            }
            PutKind::Link => lines.extend(put.place.as_deref().map(|place| good(tr_f!("link Cursio's skill at {place}", place = at(place))))),
            PutKind::Unlink => lines.extend(put.place.as_deref().map(|place| good(tr_f!("take away the link {place}", place = at(place))))),
            PutKind::Hooks if put.says.is_empty() => lines.push(good(match put.place.as_deref() {
                Some(place) => tr_f!("put Cursio's status in {place}", place = at(place)),
                None => tr!("put Cursio's extension in place").to_string(),
            })),
            PutKind::Hooks => lines.extend(put.says.iter().map(|said| good(said_plainly(said, title)))),
        }
    }
    if change.put.left_alone {
        lines.push(good(tr!("leave the skill that is already there as it is").to_string()));
    }
    if change.note {
        lines.push(good(tr!("turn on the note at the start of each session").to_string()));
    }
    if change.adapter.is_some() {
        lines.push(good(tr_f!("download the adapter that {name} runs through, in the background", name = title)));
    }
    lines.extend(change.put.trouble.iter().map(|trouble| ChangeLine { text: trouble.clone(), bad: true }));
    lines
}

/// A dry run can describe the same edit after another editor changed the
/// existing file. Compare metadata too, without reading any account data.
pub(super) fn reviewed_files(changes: &[Changes]) -> Vec<Option<(u64, std::time::SystemTime)>> {
    changes.iter().flat_map(|change| &change.put.puts).filter_map(|put| put.place.as_deref()).map(|path| {
        let file = std::fs::symlink_metadata(path).ok()?;
        Some((file.len(), file.modified().ok()?))
    }).collect()
}

impl WelcomeView {
    /// What stands under the marks: see `Under`.
    pub(super) fn under(&self) -> Under {
        if self.asking {
            return Under::Looking;
        }
        if let Choice::Agent(agent) = self.choice {
            return match self.rows.iter().find(|row| row.agent == agent).map(Dot::of_row) {
                Some(Dot::Ready | Dot::Found) => Under::Served(agent),
                Some(Dot::NeedsSignIn) => Under::NeedsSignIn(agent),
                Some(Dot::Broken) => Under::Broken(agent),
                Some(Dot::NotInstalled) | None => Under::NotHere(agent),
            };
        }
        let readiness = plan::readiness(&self.rows);
        if readiness.none_found() {
            Under::NoneFound
        } else if readiness.serves() {
            if self.choice == Choice::Everyone { Under::Everyone } else { Under::Pick }
        } else if let Some(agents) = readiness.sign_in_only() {
            Under::SignIn(agents.to_vec())
        } else {
            Under::Nothing
        }
    }

    /// The person chose this agent, by its id: Continue sets up and fetches for it and for no other, and its first Thread is the one that is started. What was red was about the other choice
    /// and is let go. An agent that is not here is chosen all the same: the card says what is next for it and keeps the choice when the person comes back (`back_in_front`).
    pub fn choose(&mut self, agent: Agent, cx: &mut Context<Self>) {
        self.by_person = true;
        self.set_choice(Choice::Agent(agent), cx);
    }

    /// The person let go of the agent that was chosen, or skipped the choice: nothing is set up, nothing is fetched and no Thread is started for any agent.
    pub fn opt_out(&mut self, cx: &mut Context<Self>) {
        self.by_person = true;
        self.set_choice(Choice::Nobody, cx);
    }

    /// Whether this is the card of the first run, which asks which agent the first Thread is of: the one that was told to look for the folders of its second page (`look_for_folders`). The
    /// card that the menu opens again is not, and its marks are not pressed.
    pub(super) fn first_run(&self) -> bool {
        self.folders.asked()
    }

    /// The card is the first run's: it asks, and nobody is chosen until the card chooses the one agent that can be set up or the person chooses.
    pub(super) fn begin_first_run(&mut self) {
        if self.choice == Choice::Everyone {
            self.choice = Choice::Nobody;
        }
        self.auto_choose();
        self.refresh_plan();
    }

    /// A press on a mark: the agent is chosen, or let go when it is the one that is.
    pub(super) fn press_mark(&mut self, agent: Agent, cx: &mut Context<Self>) {
        // While the programs are being asked nothing is known of how an agent stands, once the card is over it is nobody's, and a card that is not the first run's asks nothing.
        if self.ended || self.asking || !self.first_run() {
            return;
        }
        if self.choice == Choice::Agent(agent) {
            self.opt_out(cx);
        } else {
            self.choose(agent, cx);
        }
    }

    fn set_choice(&mut self, choice: Choice, cx: &mut Context<Self>) {
        if self.choice != choice {
            self.choice = choice;
            self.failed.clear();
            self.partial = None;
            self.tried = false;
            // A Continue that waited for the other agent to be here is not for this one.
            self.continue_when_heard = false;
            self.refresh_plan();
            cx.notify();
        }
    }

    /// While the person has not chosen, the card chooses the one agent that is here and can be set up, when there is one and no other, and nobody otherwise: with two the choice is theirs to
    /// make, and an agent that has to sign in or is not here is never chosen for them. It is looked at again whenever the rows move, so that an agent that turns out to be signed out is not
    /// the card's choice any more. What the person chose, or let go, is never touched.
    pub(super) fn auto_choose(&mut self) {
        if self.by_person || !self.first_run() {
            return;
        }
        self.choice = match plan::served(&self.rows).as_slice() {
            [only] => Choice::Agent(*only),
            _ => Choice::Nobody,
        };
    }

    /// What Continue would change for the choice and the switch as they stand, read from the dry runs of the writers (nothing is written) and kept until something it depends on moves.
    pub(super) fn refresh_plan(&mut self) {
        if self.asking {
            return;
        }
        // A card of a test that gave no folders of its own never looks at this computer's.
        let places = match &self.places {
            Some(places) => Some(places.clone()),
            None if cfg!(test) => None,
            None => Some(Places::current()),
        };
        // Only a card that asks says what Continue changes: the one that the menu opens again has its switch and its note, as it had.
        let planned = match places {
            Some(places) if self.choice != Choice::Everyone => choice::changes(&self.choice.plan(&self.rows, self.on), &places),
            _ => Vec::new(),
        };
        let files = reviewed_files(&planned);
        if self.folders.on_review() && (self.planned != planned || self.reviewed_files != files) && self.on {
            self.review_changed = true;
        }
        self.reviewed_files = files;
        self.planned = planned;
    }

    /// What Continue would change for the choice and the switch as they stand, read from the disk now (`refresh_plan` keeps what the card draws): for the tests, which change the disk under it.
    #[cfg(test)]
    pub fn planned_changes(&self) -> Vec<Changes> {
        let places = self.places.clone().unwrap_or_else(Places::current);
        choice::changes(&self.choice.plan(&self.rows, self.on), &places)
    }

    /// The words above the lines of what Continue changes, and the lines. The switch off, or an agent whose card has nothing to write, changes nothing, and says so.
    pub(super) fn changes_said(&self, agent: Agent) -> (String, Vec<ChangeLine>) {
        let title = agent.title();
        if !self.on {
            return (tr_f!("Nothing in {name}'s own settings will change.", name = title), Vec::new());
        }
        let home = crate::procinfo::home();
        let lines: Vec<ChangeLine> = self.planned.iter().filter(|change| change.agent == agent).flat_map(|change| change_lines(change, home.as_deref())).collect();
        if lines.is_empty() {
            (tr_f!("Nothing in {name}'s own settings will change.", name = title), lines)
        } else if lines.iter().all(|line| line.bad) {
            (tr_f!("{name} cannot be set up:", name = title), lines)
        } else {
            (tr_f!("Changes for {name} only:", name = title), lines)
        }
    }

    /// What the card says under the marks when the chosen agent is not here: that, and where Settings, Agents shows how to get it (`plan::install_way`).
    pub(super) fn not_here_marked(agent: Agent) -> String {
        format!("{}: {}", tr_f!("{name} is not installed", name = agent.title()), plan::install_way_of_chosen())
    }

    /// What the card says under the line that the chosen agent is not here: what can be done meanwhile, and what has to be so before its Thread opens.
    pub(super) fn not_here_said() -> &'static str {
        tr!("You can choose a folder now. It has to be here before the Thread opens.")
    }

    /// What the card says under the marks when the chosen agent can be set up: how it stands, in words. An agent that is only found has said nothing of its sign-in, and says so.
    pub(super) fn ready_line(&self, agent: Agent) -> String {
        let found = self.rows.iter().find(|row| row.agent == agent).is_some_and(|row| Dot::of_row(row) == Dot::Found);
        if found {
            tr_f!("{name} is installed. Cursio cannot see whether it is signed in.", name = agent.title())
        } else {
            tr_f!("{name} is installed and signed in.", name = agent.title())
        }
    }

    /// What the card says under that line: what comes next.
    pub(super) fn next_said() -> &'static str {
        tr!("Next: choose a folder.")
    }

    /// What the card says under the marks when nobody is chosen and some agent here can be.
    pub(super) fn pick_line() -> &'static str {
        tr!("Choose the agent for your first Thread")
    }

    /// The second sentence of the same: what a person who goes on without choosing finds.
    pub(super) fn pick_said() -> &'static str {
        tr!("Nothing is changed until the last step.")
    }

    /// What `describe` says of the choice and of what stands under the marks, for tests and scripts.
    pub(super) fn describe_under(&self, out: &mut String) {
        // The card of a first run starts at nobody, which nobody said: that is no line. What the person chose, or let go of, is.
        if !self.asking
            && let Some(choice) = self.choice.line()
            && (self.by_person || self.choice != Choice::Nobody)
        {
            out.push_str(&format!("  choice: {choice}\n"));
        }
        match self.under() {
            Under::Looking => {
                out.push_str(&format!("  line: {}\n", tr!(LOOKING)));
                out.push_str("  still asking the programs\n");
            }
            Under::NoneFound => out.push_str(&format!("  line: {}\n", plan::none_found_line())),
            Under::SignIn(agents) => out.push_str(&format!("  line: {}\n", plan::sign_in_line_of(&agents))),
            Under::Pick => {
                out.push_str(&format!("  line: {}\n", Self::pick_line()));
                out.push_str(&format!("  said: {}\n", Self::pick_said()));
            }
            Under::NotHere(agent) => {
                out.push_str(&format!("  line: {}\n", pointer::plain(&Self::not_here_marked(agent))));
                out.push_str(&format!("  said: {}\n", Self::not_here_said()));
            }
            Under::NeedsSignIn(agent) => {
                out.push_str(&format!("  line: {}\n", plan::sign_in_line_of(&[agent])));
                out.push_str(&format!("  said: {}\n", Self::next_said()));
            }
            Under::Everyone | Under::Broken(_) | Under::Nothing => {}
            // The first step says how the agent stands and what comes next; a card that is not the three steps says what its switch says.
            Under::Served(agent) if self.wizard() => {
                out.push_str(&format!("  line: {}\n", self.ready_line(agent)));
                out.push_str(&format!("  said: {}\n", Self::next_said()));
            }
            Under::Served(_) => {}
        }
    }
}
