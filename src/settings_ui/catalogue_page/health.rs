//! What the page of one agent says of how the agent stands beyond its head and its hooks line (`build231_agents_page_health`, the owner's A703): the worst thing that is wrong with it in
//! plain words (`The adapter is 0.0.1, this Cursio uses 0.4.2`) and ONE button for its fix. An agent that has nothing wrong has no such line. The line sat under a row of the old list
//! and drew a `Details` with the six facts of the model (`agents_health`) under it; both are gone with the list, and the page draws the line in its frame `Cursio in <Agent>`
//! (`agent_page::cursio`), where the status and the hooks of the agent already are.
//!
//! The head of the page already has words and a button of its own for some of what is wrong (`Not installed`, `Needs sign-in`, the notice of a newer version, and `Needs one
//! step` with its `Set up` for the hooks), and a fault is not told twice, so the line leaves out the facts that the head says (`Head::says`), and its button is not drawn where the
//! head's own button does the same act (`Head::does`): a page has one button for one act. The hooks have a line of their own in the same frame, so the line leaves them out too.
//!
//! A button of the page that could not do what it says (a Set up, a Take out or a `Move now` that failed) leaves the first cause that the try gave (`health_failed`) in the hooks
//! line, and a press must never end in silence (the owner's A741: `Install extension` of OpenCode was pressed and nothing was said). It stays until the next try, and for ten minutes
//! after it came, also after a visit to another page and back (`agents_page/press.rs`).
//!
//! `Move now` is the one button of the line `The adapter is 2.3.0, this Cursio uses 2.6.0` (the owner's A741): it puts the adapter that this Cursio uses in place at once, in the
//! background, with no Thread and no terminal, and while it works the line says `Moving to 2.6.0` and has no button to press twice, and when it is done `Version
//! 2.6.0` (`told_of`, `said_with_press`; the press's record is `press::Record` in `agents_page/press.rs`). A second press of a button that is at work joins the first.
//!
//! What the model needs of the computer is read out of the way of the window, once when the page is opened and again when a step ends
//! (`catalogue_ask_health`: files only, no agent is run), and kept in `CataloguePage::health`; what the page knows better than the files (whether
//! the agent is here, what Check learned of its sign-in, what the check of updates found) is laid over it (`found_for`), so that the head and the
//! line never disagree.

use super::rows::Step;
use super::*;
use crate::settings_ui::agents_page::press::{Course, Press};
use crate::agents_health::{self, Fix, Found, Grade, Health, Kind as Of, Newest};
use crate::vendors::VendorId;
use crate::welcome::stand::Stand;

/// What the head of a row says and does already, so that the line under it says no word of it again and has no second button for the same act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Head {
    /// How the row stands: its word.
    pub stand: Stand,
    /// Its one button, if it has one.
    pub step: Option<Step>,
    /// Whether the head (or the line under it that the card's known bad versions have) tells of a newer or a mended version already.
    pub update: bool,
}

impl Head {
    /// Whether the head says this fact in its own words.
    fn says(&self, of: Of) -> bool {
        match of {
            Of::Installed => self.stand == Stand::NotInstalled,
            Of::SignedIn => self.stand == Stand::SignIn,
            Of::Update => self.update,
            // `Needs setup` with its Set up IS the hooks (and the skill) that are not in place.
            Of::Hooks => self.stand == Stand::OneStep,
            Of::Adapter | Of::Sessions => false,
        }
    }

    /// Whether the head's own button does what this fix does.
    fn does(&self, fix: &Fix) -> bool {
        matches!(
            (fix, self.step),
            (Fix::SignIn, Some(Step::SignIn | Step::OpenInTab)) | (Fix::InstallHooks, Some(Step::SetUp(_))) | (Fix::ShowUpdateLine, Some(Step::Update(_)))
        )
    }
}

/// The line under a row: the fact that it says, its words, and the fix that it offers (never one that the head's own button does).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Said {
    pub kind: Of,
    pub words: String,
    /// Whether what is wrong is missing and not only to be looked at: it is the warm word and not the quiet one.
    pub missing: bool,
    pub fix: Option<Fix>,
}

/// What the line under a row says: the worst of the facts that the head does not say. None where there is nothing: every fact is `Ok` or `Unknown`, or the
/// head says all that is wrong. The row itself asks `said_without`, which may hold one fact back; the tests ask this plain case.
#[cfg(test)]
pub(in crate::settings_ui) fn said_of(health: &Health, head: &Head) -> Option<Said> {
    said_without(health, head, None)
}

/// `said_of` with one more fact left out, `held`: the one that the head said before the step that is going on and no longer says, while the facts of the page are still those of before
/// the step (the hooks, from the card's Set up until they are read again). The next worst fact stays in its line, so that a row with another thing wrong keeps the line it had.
pub(in crate::settings_ui) fn said_without(health: &Health, head: &Head, held: Option<Of>) -> Option<Said> {
    let fact = health.worst_where(|of| !head.says(of) && Some(of) != held)?;
    Some(Said {
        kind: fact.kind,
        words: agents_health::window_words(fact.grade.why()?),
        missing: matches!(fact.grade, Grade::Missing(_)),
        fix: fact.fix.clone().filter(|fix| !head.does(fix)),
    })
}

/// What a press of one of the line's own buttons (`Install hooks`, `Install extension`, `Move now`) is doing or came to, in the line's own words (`told_of`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::settings_ui) struct Told {
    /// The fact the words are about: where they give way to what the facts say.
    pub kind: Of,
    pub words: String,
    /// The press goes on: the row has this one thing to say, whatever else is wrong, and no button for a second press.
    pub going: bool,
    /// The facts of the page were not read again since the press ended, so what they say may still be what they said before it.
    pub fresh: bool,
}

/// The words of a press for the line under a row. `extension` is whether what the hooks' button puts in is an extension that the agent loads (pi, OpenCode) and not
/// hooks. None for the buttons of the card (Set up and Take out say what they did in the head of the row), and for a press that failed: that one is told in the
/// colour of a fault, under the line (`health_failed`).
pub(in crate::settings_ui) fn told_of(press: Press, course: &Course, fresh: bool, extension: bool) -> Option<Told> {
    let (kind, words, going) = match (press, course) {
        (Press::Hooks, Course::Going(_)) => (Of::Hooks, agents_health::hooks_going(extension).to_string(), true),
        (Press::Hooks, Course::Done(_)) => (Of::Hooks, agents_health::hooks_done(extension).to_string(), false),
        (Press::Move, Course::Going(Some(to))) => (Of::Adapter, tr_f!("Moving to {to}", to = to), true),
        (Press::Move, Course::Done(Some(version))) => (Of::Adapter, tr_f!("Version {version}", version = version), false),
        _ => return None,
    };
    Some(Told { kind, words, going, fresh })
}

/// What the line under a row says while a press of its buttons goes on or has just ended (`told_of`), over what the facts say (`said_of`): while it goes on, what
/// it does, whatever else was the worst thing (the row that works has one thing to say, and no button for a second press); when it ended, what it came to, in place
/// of no line at all, and in place of a line about the same fact that the facts may not have been read again to unsay (`Told::fresh`); a fault of another fact stays
/// the line: an ending is no reason to hide it, and neither is a fault that the facts show after they were read again, which the press did not mend.
pub(in crate::settings_ui) fn said_with_press(said: Option<Said>, told: Option<&Told>) -> Option<Said> {
    let line = |told: &Told| Said { kind: told.kind, words: told.words.clone(), missing: false, fix: None };
    match (told, said) {
        (Some(told), _) if told.going => Some(line(told)),
        (Some(told), None) => Some(line(told)),
        (Some(told), Some(said)) if told.fresh && said.kind == told.kind => Some(line(told)),
        (_, said) => said,
    }
}

/// What a fetch of an adapter that a window made ahead of the first Thread says when it failed: the Thread's own plain words for the cause, with what to do (`adapter_words`). None for a cause
/// that no person can do anything about (a wait that was too long, an end that no npm word explains, npm itself not found): the first Thread says what it finds in its own words.
pub(in crate::settings_ui) fn fetch_cause_words(who: &str, failed: &crate::adapters::Failed) -> Option<String> {
    use crate::adapters::Reason;
    let reason = failed.reason.filter(|reason| matches!(reason, Reason::Certificate | Reason::Offline | Reason::ProxyLogin | Reason::Registry | Reason::DiskFull | Reason::NoRight))?;
    Some(crate::thread_states::adapter_words::line(who, reason))
}

/// What the model is given of an agent in this window: what the look at the computer found, with what the page knows laid over it. A program that the
/// page finds (through the person's shell too) is here whatever the look at the programs' folders found, how Check left the agent says whether it is
/// signed in, and a newer version is the one that the About page's own record says, which the head draws. `said` is what the agent said when it was checked: an agent
/// that said that no sign-in is needed (`Reply::needs_no_sign_in`) and whose card found no file or variable of one is told as that, and not as one whose sign-in was found.
pub(in crate::settings_ui) fn found_for(read: &Found, state: &State, said: Option<&catalogue::Reply>, newer: Option<&about_page::AgentNewer>) -> Found {
    let mut found = read.clone();
    found.here = *state != State::NotFound;
    match state {
        State::NeedsSignIn => found.signed_in = Some(false),
        State::Ready => {
            found.no_sign_in_needed = read.signed_in != Some(true) && said.is_some_and(catalogue::Reply::needs_no_sign_in);
            found.signed_in = Some(true);
        }
        State::NotFound | State::Found | State::Failed(_) => {}
    }
    found.update = newer.map(|newer| Newest { installed: newer.installed.clone(), newest: newer.newest.clone(), give: newer.give.clone() });
    found
}

impl CataloguePage {
    /// What the model finds of an agent on this computer, as the last look left it: None until the first look is back.
    fn health_read(&self, vendor: VendorId) -> Option<&Found> {
        self.health.get(&vendor)
    }
}

impl SettingsView {
    /// The six facts of the agent of this row. None for an agent of the person's own and for one whose card Cursio does not have, and until the look at
    /// the computer is back.
    pub(super) fn row_health(&self, entry: &Entry, state: &State, stand: Stand) -> Option<Health> {
        if entry.own {
            return None;
        }
        let vendor = crate::vendors::by_name(&entry.name)?;
        let read = self.catalogue.health_read(vendor)?;
        let said = self.catalogue.checked.get(&entry.id).and_then(|checked| checked.reply.as_ref());
        let found = found_for(read, state, said, self.agent_newer(entry, stand));
        let found = Found { broken: self.catalogue_run_failed(&entry.id), ..found };
        Some(agents_health::judge(vendor.spec(), &found, crate::os_words::windows_words()))
    }

    /// What the page of an agent says of how it stands beyond its head and its hooks line: the worst fact that neither says, in words, with the button of its fix (never one that
    /// the head's own button does). None where there is nothing to say, for an agent of the person's own, and until the look at the computer is back. The hooks are left out here
    /// while the frame's line of hooks has `Set up` (nothing is set up, or part of it): that line says what is missing and its button puts it in, and what a press of it said went
    /// wrong stands in it. Where `Set up` has nothing to offer (Cursio is set up, or a folder of the person's was left alone) a fact of the hooks stays in this line with the button of
    /// its own fix, which is then the one place that offers it (`Install hooks`, `Install extension`).
    pub(super) fn page_health(&self, entry: &Entry, state: &State, line: &Line, stand: Stand, cx: &mut Context<Self>) -> Option<(Said, Option<AnyElement>)> {
        let health = self.row_health(entry, state, stand)?;
        let hooks_line_sets_up = matches!(line.setup, agents_page::Setup::Off | agents_page::Setup::Part(_));
        let said = self.row_said(entry, &health, &self.row_head(entry, line, stand), hooks_line_sets_up)?;
        let button = said.fix.clone().and_then(|fix| self.health_button(entry, fix, cx));
        Some((said, button))
    }

    /// What the line says: what the facts say (`said_of`), and over it what the press of the line's own buttons is doing or has done (`said_with_press`). `leave_hooks` says that the
    /// hooks have a line of their own and are left out whatever they are, as they are while the step that finishes them is going on.
    fn row_said(&self, entry: &Entry, health: &Health, head: &Head, leave_hooks: bool) -> Option<Said> {
        let extension = crate::vendors::by_name(&entry.name).is_some_and(|vendor| agents_health::is_extension(vendor.spec()));
        let agent = agents_page::follows(entry);
        let told = agent
            .and_then(|agent| self.setup_told(agent))
            .and_then(|record| told_of(record.press, &record.course, record.fresh, extension))
            .or_else(|| self.fetch_told(entry));
        // From the card's Set up until the facts are read again they are of the files as they were before it, and the head no longer says the hooks (it says `Setting up...`, then
        // `Ready` by the files): a line of `Hooks are not installed` would stand under the row for that moment, with a button for the act that the row is doing, and take its height from
        // the row below it (b1461). So the hooks are left out until they are read again, as they were while the head said them; another fact that is wrong keeps its line.
        let held = (leave_hooks || agent.is_some_and(|agent| self.setup_unread(agent))).then_some(Of::Hooks);
        said_with_press(said_without(health, head, held), told.as_ref())
    }

    /// Whether the window is putting this agent's adapter on the computer in the background now (`adapters::ahead`): its row says `Setting up…` meanwhile, as it does while its files are changed.
    pub(super) fn adapter_fetching(&self, entry: &Entry) -> bool {
        crate::vendors::by_name(&entry.name).is_some_and(|vendor| crate::adapters::ahead::going_for(&self.adapter_home(), vendor.spec().key))
    }

    /// The line under a row that says why the window could not put this agent's adapter on the computer ahead of its first Thread, which tries by itself all the same: only where npm's own words
    /// gave a cause that a person can do something about (`fetch_cause_words`), for ten minutes, and not once the adapter is in place.
    fn fetch_told(&self, entry: &Entry) -> Option<Told> {
        let card = crate::vendors::by_name(&entry.name)?.spec();
        let crate::adapters::ahead::Standing::Failed(failed) = crate::adapters::ahead::standing(&self.adapter_home(), card.key)? else { return None };
        Some(Told { kind: Of::Adapter, words: fetch_cause_words(card.display_name, &failed)?, going: false, fresh: true })
    }

    /// What the last try of a button of this row said went wrong, as ONE line: the first cause that the try gave, after the title that only the opened panel
    /// of the row shows (`setup_said`: it has all the lines). None where nothing failed, for an agent that Cursio cannot set up, ten minutes after the try failed
    /// and when the next try begins.
    fn health_failed(&self, entry: &Entry) -> Option<String> {
        let said = self.setup_said(agents_page::follows(entry)?);
        said.get(1).or(said.first()).cloned()
    }

    /// The button of the fix of a line: what the window already does, as the row's own buttons do it.
    fn health_button(&self, entry: &Entry, fix: Fix, cx: &mut Context<Self>) -> Option<AnyElement> {
        let card = crate::vendors::by_name(&entry.name)?.spec();
        let label = fix.label(card);
        // `Move now` is named for what it does, as the row's own buttons are (`agent-move-now-ID`).
        let stem = if fix == Fix::MoveAdapter { "agent-move-now" } else { "agents-health-fix" };
        Some(self.catalogue_button(stem, &entry.id, label, Kind::Quiet, cx, move |this, id, _, cx| this.health_fix(id, &fix, cx)))
    }

    /// What the button of a line does: the same as the head's own button for the same act, and nothing that is run.
    pub(in crate::settings_ui) fn health_fix(&mut self, id: &str, fix: &Fix, cx: &mut Context<Self>) {
        let Some(entry) = self.catalogue.entry(id).cloned() else { return };
        match fix {
            Fix::SignIn => self.catalogue_sign_in(id, cx),
            // The hooks, or the extension, and nothing more: the button says no more than that, so a skill that Set up leaves alone is not in its way.
            Fix::InstallHooks => {
                if let Some(agent) = agents_page::follows(&entry) {
                    self.setup_hooks(agent, cx);
                }
            }
            // The card's line is TYPED into a new tab and not run: the Return is the person's. The notice's own `Update` runs the line in place (`agent_update_run.rs`) and this is the old
            // way, left for a line of facts that has to offer one (the page says the update itself wherever it has the notice's button, so this line is not drawn there).
            Fix::ShowUpdateLine => {
                if let Some(line) = crate::vendors::by_name(&entry.name).and_then(|vendor| vendor.spec().update_line) {
                    cx.emit(SettingsEvent::TypeInNewTab(line.to_string()));
                }
            }
            // The adapter this Cursio uses is put in place by the window itself, in the background (nothing is typed into a tab, as the first answer did): the row says
            // where it goes, and what came of it.
            Fix::MoveAdapter => {
                if let Some(agent) = agents_page::follows(&entry) {
                    self.setup_move(agent, cx);
                }
            }
            Fix::OpenFolder(folder) => crate::files::open(folder, crate::files::Open::Show),
        }
    }

    /// What the head of a row says and does: how it stands, its one button, and whether it tells of an update (the notice of a newer version, the words of
    /// the window's own update, or a version that the card knows not to work).
    pub(super) fn row_head(&self, entry: &Entry, line: &Line, stand: Stand) -> Head {
        let working = self.row_working(entry, line).is_some();
        let update = self.agent_newer(entry, stand).is_some() || self.agent_said(entry).is_some() || self.update_for_bad(entry) || stand == Stand::Update;
        Head { stand, step: self.row_step(entry, line, stand, working), update }
    }

    /// What the lines of the agents say, for the scripts: for each agent that is listed, whether the look at the computer is back, what its line says and what
    /// its button is.
    pub(super) fn health_describe(&self) -> String {
        let mut out = String::new();
        for (entry, state, line) in self.agent_lines() {
            let stand = self.row_stand(entry, &state, &line);
            // What the last failed try said stands under the row, whatever the row's own line says.
            let failed = self.health_failed(entry).map(|words| format!("    health {} failed: {words}\n", entry.id)).unwrap_or_default();
            // What the page says of an agent whose own screen refused the account (`sign_in_refused`), in the frame of Cursio's part: the lines, in the order the page has them.
            if let Some(says) = self.refused_says(entry, &state) {
                let words: Vec<&str> = says.iter().map(|(words, _)| words.as_str()).collect();
                out.push_str(&format!("  refused {}: {}\n", entry.id, words.join(" | ")));
            }
            let Some(health) = self.row_health(entry, &state, stand) else {
                out.push_str(&format!("  health {}: not read\n{failed}", entry.id));
                continue;
            };
            let Some(said) = self.row_said(entry, &health, &self.row_head(entry, &line, stand), false) else {
                out.push_str(&format!("  health {}: nothing to say\n{failed}", entry.id));
                continue;
            };
            let button = match (&said.fix, crate::vendors::by_name(&entry.name)) {
                (Some(fix), Some(vendor)) => format!("[{}]", fix.label(vendor.spec())),
                _ => "[no button]".to_string(),
            };
            out.push_str(&format!("  health {}: {} -- {} {button}\n", entry.id, said.kind.key(), said.words));
            out.push_str(&failed);
        }
        out
    }
}
