//! Bringing Cursio into every agent that is here, from Settings: one sheet for all of them.
//!
//! `Set up agents` (Settings, Agents, the first line of the list while an agent is here; and the palette) opens the sheet `Set up all agents`, which says first, agent by agent, what Cursio would write and where, lets a person untick an
//! agent, and on the one press does for each ticked agent what the `Set up` of its row does and what Continue of the first screen does (`agents_page::bring_in::run`, which is `change` of
//! the page). It adds nothing of its own to what is written, and says the one setting that the press turns on, the note at the start of a session, as the Set up of a row turns it on. An agent that has all of it already is not listed and is not touched, so a second press finds nothing to do and the sheet says that
//! every agent has it. The agents are set up one after the other, each ticked off as its own step ends, and one that fails says why under its own name. The other half of the pair, the way
//! out, is `leave.rs`, and the last line of the sheet opens it.
//!
//! The agents it offers are the ones that are here: ticked where they are not known to be signed out (`Found` and `Ready` in the list of the page), and listed but left unticked where the
//! agent said that it wants signing in (`NeedsSignIn`). Only two of the cards can tell a sign-in, so "signed in" can be no more than that. The same files are written whether an agent opens in a
//! Thread or in the Terminal, for what reads them is the agent.
//!
//! A finding on Diagnostics (an agent whose Cursio integration is out of date or not set up) opens the same sheet for that ONE agent (`bring_in_open_one`): it stands over the page that the button is on, lists
//! that agent alone with the files it would write, writes only on the press, and asks the page to look at the computer again when it is done.
//!
//! A window that keeps its data apart from the person's own (`Places::keeps_apart`) refuses: it leaves the folders of the agents as they are.

use super::agents_page::bring_in::{self, Missing, Part, Verdict};
use super::agents_page;
use super::*;
use crate::catalogue::State as Here;
use crate::design::card as anatomy;

#[cfg(test)]
mod logic_tests;

/// The title of the first line of the list on the Agents page (a name is three words at most, `calm.rs`), what is said under it and the words that find it.
pub(super) const TITLE: &str = tr_const!("Set up agents");
/// The title of the sheet that the line opens: it says that the sheet is for all the agents that are here, which the first screen of the same name is not.
const SHEET_TITLE: &str = tr_const!("Set up all agents");
pub(super) const ABOUT: &str = tr_const!("Puts Cursio's status and skill into each agent here. It shows the files first.");
pub(super) const WORDS: &str = "bring in my agents set up install add all every hooks skill status extension cursio";

/// What a window that keeps its data apart is told.
const REFUSED: &str = tr_const!("This window keeps its data in a folder of its own, so it leaves the folders of your agents as they are. Nothing is put in here.");

/// How wide the sheet is: as wide as the sheet that takes Cursio out.
const SHEET_WIDTH: f32 = 440.0;

/// How far the sheet has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The sheet says what it would write and waits for the press.
    Asking,
    /// The files are being written, off the window's thread.
    Running,
    /// The files were written and read again: each agent is in, or says why not.
    Done,
    /// The window keeps its data apart: the sheet says that it writes nothing.
    Refused,
}

/// An agent that the sheet lists, and whether the person left it ticked.
struct Offer {
    missing: Missing,
    ticked: bool,
    /// The agent said that it wants signing in: it is listed all the same and starts unticked, for what is written goes in whether or not it is signed in yet.
    signed_out: bool,
}

/// How a step of the sheet stands: the agents are set up one after the other, so an agent is done or failed once its own step ended, is the one that goes on now while the job runs and the
/// one before it has ended, and waits otherwise. `ended` are the verdicts of the steps that ended, in the order the agents were given.
fn mark_of(at: usize, ended: &[Verdict], running: bool) -> leave::Mark {
    match ended.get(at) {
        Some(verdict) if verdict.why.is_none() => leave::Mark::Done,
        Some(_) => leave::Mark::Failed,
        None if running && at == ended.len() => leave::Mark::Now,
        None => leave::Mark::Todo,
    }
}

/// The words of the main button: how many agents it sets up. With none ticked it is the plain `Set up`, and it is no button to press then.
fn go_words(ticked: usize) -> String {
    if ticked == 0 { tr!("Set up").to_string() } else { tr_n!(ticked, "Set up {n} agent", "Set up {n} agents") }
}

/// What the head of the sheet says when it is done: that Cursio is in every agent, or in how many of them while the rest are told below.
fn in_words(with: usize, all: usize) -> String {
    if with == all {
        tr_n!(all, "Cursio is in {n} agent.", "Cursio is in all {n} agents.")
    } else {
        tr_n!(all, "Cursio is in {with} of the {n} agent; the rest are below.", "Cursio is in {with} of the {n} agents; the rest are below.", with = with)
    }
}

/// What a step said, with this person's home folder written as `~`, as the sheet writes the place of everything it would write: the line of a failed step names a file, and the whole
/// path of it is more than the person needs to find it.
fn home_as_tilde(text: &str) -> String {
    tilde_in_words(crate::os_paths::home_var().map(std::path::PathBuf::from).as_deref(), text)
}

/// `home_as_tilde` for a home that is given: a home that is the root, or none, is left out so that every slash of a line is not turned into `~`.
fn tilde_in_words(home: Option<&std::path::Path>, text: &str) -> String {
    match home.filter(|home| home.as_os_str().len() > 1) {
        Some(home) => text.replace(home.to_string_lossy().as_ref(), "~"),
        None => text.to_string(),
    }
}

/// Whether an agent that the sheet lists starts ticked: it lacks something that a press would write, and it did not say that it wants signing in.
fn starts_ticked(missing: &Missing, signed_out: bool) -> bool {
    missing.writes() && !signed_out
}

/// How many agents a press would set up: the ones that are ticked and lack something.
fn ticked_in(offers: &[Offer]) -> usize {
    offers.iter().filter(|offer| offer.ticked && offer.missing.writes()).count()
}

/// One open sheet.
pub(super) struct Sheet {
    focus: FocusHandle,
    stage: Stage,
    /// The one agent that the sheet is for, when a finding on Diagnostics opened it: only that agent is listed, whether or not the Agents page lists it. None for the sheet of every agent that is here.
    only: Option<welcome::Agent>,
    /// The agents that were here and not known to be signed out when the sheet opened, whether or not they lacked anything: with no offers, whether that is none or all of them being in.
    candidates: Vec<welcome::Agent>,
    /// The agents that lack something, each with what and where.
    offers: Vec<Offer>,
    /// The agents the press went to.
    chosen: Vec<welcome::Agent>,
    /// How each of them stands after the press.
    verdicts: Vec<Verdict>,
    /// The job that writes; dropped with the sheet.
    task: Option<Task<()>>,
}

impl Sheet {
    /// Whether a press of Escape or on the ground puts the sheet away: not while the files are written, for a job that is cut off half way leaves a file half done.
    fn can_close(&self) -> bool {
        self.stage != Stage::Running
    }

    /// How many agents a press would set up.
    fn ticked(&self) -> usize {
        ticked_in(&self.offers)
    }

    /// Whether anything is ticked that a press would write.
    fn ready(&self) -> bool {
        self.ticked() > 0
    }
}

/// What the window keeps of the sheet.
#[derive(Default)]
pub(super) struct BringIn {
    sheet: Option<Sheet>,
}

impl BringIn {
    /// Whether the sheet is open.
    pub(super) fn is_open(&self) -> bool {
        self.sheet.is_some()
    }
}

// ---- the row and what a press does -------------------------------------------------------------------------------------------------------

impl SettingsView {
    /// The first line of the list on the Agents page: its button opens the sheet. The list draws it (`agent_list`) and the page tells the search that it stands there.
    pub(super) fn bring_in_row(&self, cx: &mut Context<Self>) -> Item {
        let open = named(
            widgets::button("bring-in-open", tr!("Set up\u{2026}"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.bring_in_open(window, cx))),
            || "bring-in-open".to_string(),
        );
        self.calm_row(calm::Row::new(TITLE).hint(ABOUT).words(WORDS), open)
    }

    /// The palette's `Set up agents in Settings`: the page of the agents, and the sheet that says what goes into each agent before anything does.
    pub fn show_bring_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        self.bring_in_open(window, cx);
    }

    /// Whether an agent is here for the line to set up. With none, the sheet that the line opens could only say that it found none, so the list does not draw the line (the palette's own door still opens the sheet).
    pub(super) fn bring_in_has_agents(&self) -> bool {
        !self.bring_in_candidates().is_empty()
    }

    /// The agents that are here, in the order the list of the page has them, each once, and whether the agent said that it wants signing in.
    fn bring_in_candidates(&self) -> Vec<(welcome::Agent, bool)> {
        let mut agents: Vec<(welcome::Agent, bool)> = Vec::new();
        for entry in self.catalogue_shown() {
            let signed_out = match self.catalogue_state(&entry.id) {
                Here::Found | Here::Ready => false,
                Here::NeedsSignIn => true,
                _ => continue,
            };
            if let Some(agent) = agents_page::follows(entry).filter(|agent| agents.iter().all(|(seen, _)| seen != agent)) {
                agents.push((agent, signed_out));
            }
        }
        agents
    }

    /// Opens the sheet: reads what each of those agents lacks and lists it. Nothing is written. A window that keeps its data apart gets the sheet that says it does nothing.
    pub(super) fn bring_in_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bring_in_open_for(None, window, cx);
    }

    /// The same sheet for ONE agent, where a finding on Diagnostics asks for it: the page stays where it is, and only that agent's files are read and listed.
    pub(super) fn bring_in_open_one(&mut self, agent: welcome::Agent, window: &mut Window, cx: &mut Context<Self>) {
        self.bring_in_open_for(Some(agent), window, cx);
    }

    fn bring_in_open_for(&mut self, only: Option<welcome::Agent>, window: &mut Window, cx: &mut Context<Self>) {
        if self.bring_in.is_open() || self.leave.is_open() {
            return;
        }
        let places = self.setup_places();
        // A test that opens the sheet gives the window a home of its own first: the sheet reads the folders of the agents and, once pressed, writes in them.
        #[cfg(test)]
        assert!(places.is_throwaway() || places.keeps_apart(), "a test that opens the sheet that brings Cursio in gives the page a home of its own (`Places::under`)");
        let focus = cx.focus_handle();
        let mut sheet = Sheet { focus: focus.clone(), stage: Stage::Asking, only, candidates: Vec::new(), offers: Vec::new(), chosen: Vec::new(), verdicts: Vec::new(), task: None };
        if places.keeps_apart() {
            sheet.stage = Stage::Refused;
        } else {
            // The agent of a finding is the one that the person pressed it for, and is listed whatever the list of the Agents page says of it.
            let here = match only {
                Some(agent) => vec![(agent, false)],
                None => self.bring_in_candidates(),
            };
            sheet.candidates = here.iter().map(|(agent, _)| *agent).collect();
            // An agent that has all of it already is not offered: it is told neither to be written to nor to be left alone, and when every agent is like that the sheet says so.
            sheet.offers = bring_in::list(&places, &sheet.candidates)
                .into_iter()
                .filter(|missing| missing.writes() || missing.left.is_some())
                .map(|missing| {
                    let signed_out = here.iter().any(|(agent, out)| *agent == missing.agent && *out);
                    Offer { ticked: starts_ticked(&missing, signed_out), signed_out, missing }
                })
                .collect();
        }
        self.bring_in.sheet = Some(sheet);
        window.focus(&focus, cx);
        cx.notify();
    }

    /// An agent was ticked or unticked.
    fn bring_in_toggle(&mut self, agent: welcome::Agent, on: bool, cx: &mut Context<Self>) {
        let Some(sheet) = self.bring_in.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Asking) else { return };
        if let Some(offer) = sheet.offers.iter_mut().find(|offer| offer.missing.agent == agent && offer.missing.writes()) {
            offer.ticked = on;
            cx.notify();
        }
    }

    /// The press that begins: every ticked agent gets what the Set up of its row gives, one agent after the other and each as a job of its own off the window's thread, so that the sheet ticks
    /// an agent when its step ends and says what came of it before the next begins. The files of an agent are read again when its own step ended. A page that is changing the files of an
    /// agent right now is waited for by the person (the press is not heard), so that two jobs never write one file; a second press while the jobs go on finds the stage changed and does
    /// nothing, and one after them finds nothing missing.
    pub(super) fn bring_in_start(&mut self, cx: &mut Context<Self>) {
        if self.setup_files_going() {
            return;
        }
        let places = self.setup_places();
        let (name_tabs, note_is_off) = (self.config.agents_name_tabs, !self.config.tell_agents);
        let Some(sheet) = self.bring_in.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Asking) else { return };
        let chosen: Vec<welcome::Agent> = sheet.offers.iter().filter(|offer| offer.ticked && offer.missing.writes()).map(|offer| offer.missing.agent).collect();
        if chosen.is_empty() {
            return;
        }
        sheet.stage = Stage::Running;
        sheet.chosen = chosen.clone();
        sheet.verdicts.clear();
        // What the Set up of a row does first for an agent whose skill can carry it: the note at the start of a session is turned on.
        if note_is_off && chosen.iter().any(|agent| bring_in::gives_the_note(*agent)) {
            self.pick(Pick::TellAgents(true), cx);
        }
        let task = cx.spawn(async move |this, cx| {
            for agent in chosen {
                let (said, after) = cx
                    .background_executor()
                    .spawn({
                        let places = places.clone();
                        async move { (bring_in::run(&places, agent, name_tabs), bring_in::list(&places, &[agent])) }
                    })
                    .await;
                if this.update(cx, |this, cx| this.bring_in_stepped(agent, said, after, cx)).is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |this, cx| this.bring_in_finished(cx));
        });
        if let Some(sheet) = self.bring_in.sheet.as_mut() {
            sheet.task = Some(task);
        }
        cx.notify();
    }

    /// The step of one agent ended and its files were read again: it is ticked as in, or says why not.
    fn bring_in_stepped(&mut self, agent: welcome::Agent, said: Vec<String>, after: Vec<Missing>, cx: &mut Context<Self>) {
        let Some(sheet) = self.bring_in.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Running) else { return };
        sheet.verdicts.extend(bring_in::verdicts(&[agent], &after, &[(agent, said)]));
        cx.notify();
    }

    /// Every step ended: the sheet says how many agents are in.
    fn bring_in_finished(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.bring_in.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Running) else { return };
        sheet.stage = Stage::Done;
        sheet.task = None;
        // The rows of the Agents page say how each agent stands from its files: they are read again. So is the computer, where the sheet stands over Diagnostics, so that its finding is gone where the files
        // are in place and stands where they are not.
        self.catalogue_ask_health(cx);
        if self.page == Page::Diagnostics {
            self.diagnostics_look(cx);
        }
        cx.notify();
    }

    /// The last line of the sheet: this sheet is put away, and the one that takes Cursio out of every agent opens in its place, as the palette's row opens it. Not while the files are written.
    fn bring_in_way_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bring_in.sheet.as_ref().is_some_and(Sheet::can_close) {
            self.bring_in_close(window, cx);
            self.show_leave_agents(window, cx);
        }
    }

    /// The sheet is put away, and the keyboard goes back to the page.
    fn bring_in_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bring_in.sheet.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// Escape, or a press on the ground round the card: puts the sheet away where it may be put away.
    fn bring_in_dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bring_in.sheet.as_ref().is_some_and(Sheet::can_close) {
            self.bring_in_close(window, cx);
        }
    }

    /// Every key while the sheet is open is the sheet's: Escape puts it away, and the page behind hears none of the others. Whether a key was the sheet's.
    pub(super) fn bring_in_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.bring_in.sheet.is_none() {
            return false;
        }
        if event.keystroke.key == "escape" {
            self.bring_in_dismiss(window, cx);
        }
        true
    }

    /// What the window says of an open sheet, for the scripts: how far it is, what each agent lacks and whether it is ticked, and how each agent stands after the press.
    pub(super) fn bring_in_describe(&self) -> String {
        let Some(sheet) = self.bring_in.sheet.as_ref() else { return String::new() };
        // The words of the dump are the names of what the sheet holds, in lower case (`asking`, `done`), so that a script and a test read one name for one thing.
        let mut out = format!("  bring-in sheet: {:?}\n", sheet.stage).to_lowercase();
        if let Some(agent) = sheet.only {
            out.push_str(&format!("    only: {}\n", agent.spec().key));
        }
        for offer in &sheet.offers {
            let key = offer.missing.agent.spec().key;
            let parts = offer.missing.parts.iter().map(Part::line).collect::<Vec<_>>().join("; ");
            out.push_str(&match (offer.missing.writes(), offer.ticked) {
                (false, _) => format!("    {key}: left alone: {}\n", offer.missing.left.clone().unwrap_or_default()),
                (true, true) => format!("    {key}: ticked; {parts}\n"),
                (true, false) if offer.signed_out => format!("    {key}: unticked; needs sign-in; {parts}\n"),
                (true, false) => format!("    {key}: unticked; {parts}\n"),
            });
        }
        if sheet.stage == Stage::Asking && sheet.offers.is_empty() {
            out.push_str(&format!("    nothing to bring in: {} agents are here\n", sheet.candidates.len()));
        }
        if sheet.stage == Stage::Asking && !sheet.offers.is_empty() {
            out.push_str(&format!("    sets up: {}\n", sheet.ticked()));
        }
        if matches!(sheet.stage, Stage::Running | Stage::Done) {
            out.push_str(&format!("    steps ended: {} of {}\n", sheet.verdicts.len(), sheet.chosen.len()));
        }
        for verdict in &sheet.verdicts {
            let key = verdict.agent.spec().key;
            match &verdict.why {
                None => out.push_str(&format!("    {key}: in\n")),
                Some(why) => out.push_str(&format!("    {key}: not in: {why}\n")),
            }
        }
        out
    }
}

// ---- what is drawn -----------------------------------------------------------------------------------------------------------------------

impl SettingsView {
    /// A button of the sheet, named for the tests and scripts that press it. The main one is lit while there is something to write and quiet while there is not, and is no button to press then.
    fn bring_in_button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        kind: Kind,
        enabled: bool,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        named(
            widgets::button(id, label, kind, self.theme)
                .disabled(!enabled)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
            || id.to_string(),
        )
        .into_any_element()
    }

    /// An agent that lacks something: its tick, its name, and under it each thing that would be written and the place of it. An agent that cannot be written to says why, and has no tick; neither has the
    /// one agent of a sheet that a finding opened (`alone`): Cancel is its way out, and there is no other agent to leave out.
    fn bring_in_offer(&self, offer: &Offer, alone: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = offer.missing.agent;
        let key = agent.spec().key;
        let lines: Vec<Div> = if offer.missing.writes() {
            // An agent that wants signing in is listed and unticked: the line says why it starts so.
            let why = offer.signed_out.then(|| anatomy::sub(theme.warn).child(SharedString::from(Here::NeedsSignIn.word())));
            why.into_iter().chain(offer.missing.parts.iter().map(|part| anatomy::sub(theme.text_dim).child(SharedString::from(part.line())))).collect()
        } else {
            let why = offer.missing.left.clone().unwrap_or_default();
            vec![anatomy::sub(theme.warn).child(SharedString::from(tr_f!("left alone: {why}", why = why)))]
        };
        let words = div().min_w_0().flex_1().child(anatomy::fact(anatomy::label(&theme, agent.title()), div().flex().flex_col().children(lines)));
        let tick = (offer.missing.writes() && !alone).then(|| {
            let name = format!("bring-in-tick-{key}");
            self.switched(
                SharedString::from(name.clone()).into(),
                name,
                offer.ticked,
                move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.bring_in_toggle(agent, now, cx),
                cx,
            )
        });
        named(div().flex().items_start().gap(px(controls::SM)).children(tick).child(words), move || format!("bring-in-agent-{key}")).into_any_element()
    }

    /// The steps of the press, one for each agent it goes to, in the order they run: each with its mark and, once its own step ended, what came of it by name: in, or why not.
    fn bring_in_steps(&self, sheet: &Sheet) -> Vec<AnyElement> {
        let theme = self.theme;
        let running = sheet.stage == Stage::Running;
        sheet
            .chosen
            .iter()
            .enumerate()
            .map(|(at, agent)| {
                let (title, key) = (agent.title(), agent.spec().key);
                let mark = mark_of(at, &sheet.verdicts, running);
                // The name of an agent whose step failed stays in the plain ink: the badge and the line under it say it failed, in red, and a name in red too would be two voices for one fact.
                let ink = match mark {
                    leave::Mark::Todo => theme.text_faint,
                    leave::Mark::Now | leave::Mark::Failed => theme.text,
                    _ => theme.text_dim,
                };
                let told = sheet.verdicts.get(at).map(|verdict| match &verdict.why {
                    None => (tr!("Cursio is in").to_string(), theme.ok),
                    Some(why) => (tr_f!("not in: {why}", why = home_as_tilde(leave::without_name(why, title))), theme.danger),
                });
                let words = div().min_w_0().flex().flex_col().child(anatomy::sub(ink).child(SharedString::from(title))).children(
                    told.map(|(text, ink)| named(anatomy::sub(ink).child(SharedString::from(text)), move || format!("bring-in-verdict-{key}"))),
                );
                named(div().flex().items_start().gap(px(controls::SM)).child(self.leave_badge(mark)).child(words), move || format!("bring-in-step-{key}")).into_any_element()
            })
            .collect()
    }

    /// The last line of the sheet: it names the way out, which is the sheet that takes Cursio out of every agent again, and opens it.
    fn bring_in_way_out_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let link = self.bring_in_button("bring-in-way-out", tr!("Take Cursio out"), Kind::Quiet, true, cx, |this, window, cx| this.bring_in_way_out(window, cx));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(controls::XS))
            .child(anatomy::sub(theme.text_faint).flex_none().child(SharedString::from(tr!("Undo it any time with"))))
            .child(link)
            .into_any_element()
    }

    /// The card of the sheet: its head, what it says and shows, and its foot.
    fn bring_in_body(&self, sheet: &Sheet, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        // The sheet of every agent that is here, or of the one agent that a finding on Diagnostics opened it for: what it says is about that one agent, and it has no way out to the sheet of all of them.
        let only = sheet.only.map(welcome::Agent::title);
        let say = |ink: Hsla, text: &str| anatomy::sub(ink).child(SharedString::from(text.to_string()));
        let mut subs: Vec<Div> = Vec::new();
        let mut middle: Vec<AnyElement> = Vec::new();
        let mut buttons: Vec<AnyElement> = Vec::new();
        let close = |this: &Self, label: &'static str, cx: &mut Context<Self>| this.bring_in_button("bring-in-close", label, Kind::Secondary, true, cx, |this, window, cx| this.bring_in_close(window, cx));
        match sheet.stage {
            Stage::Refused => {
                subs.push(say(theme.text_dim, tr!(REFUSED)));
                buttons.push(close(self, tr!("Close"), cx));
            }
            Stage::Asking if sheet.offers.is_empty() => {
                let words = match only {
                    Some(agent) => tr_f!("Cursio is already in {agent}.", agent = agent),
                    None if sheet.candidates.is_empty() => tr!("No agent that is here and not signed out was found.").to_string(),
                    None => tr!("Cursio is already in every agent that is here.").to_string(),
                };
                subs.push(say(theme.text_dim, &words));
                if only.is_none() {
                    middle.push(self.bring_in_way_out_line(cx));
                }
                buttons.push(close(self, tr!("Close"), cx));
            }
            Stage::Asking => {
                let nothing_yet = if only.is_some() { tr!("Nothing is written until you press Set up.") } else { tr!("Untick an agent to leave it out. Nothing is written until you press Set up.") };
                subs.push(say(theme.text_dim, nothing_yet));
                middle.extend(sheet.offers.iter().map(|offer| self.bring_in_offer(offer, only.is_some(), cx)));
                // The note at the start of a session is a setting of Cursio's own that the press turns on, as the Set up of a row does: it is said among what is written, so that nothing is.
                if !self.config.tell_agents && sheet.offers.iter().any(|offer| offer.ticked && offer.missing.writes() && bring_in::gives_the_note(offer.missing.agent)) {
                    middle.push(named(say(theme.text_dim, tr!("Also turns on Start note.")), || "bring-in-note".to_string()).into_any_element());
                }
                if only.is_none() {
                    middle.push(self.bring_in_way_out_line(cx));
                }
                buttons.push(self.bring_in_button("bring-in-cancel", tr!("Cancel"), Kind::Quiet, true, cx, |this, window, cx| this.bring_in_close(window, cx)));
                // The main button waits for its form: it is the filled one while an agent is ticked, and it says how many it sets up (the sheet of one agent says no number).
                let ready = sheet.ready();
                let go = if only.is_some() { tr!("Set up").to_string() } else { go_words(sheet.ticked()) };
                buttons.push(self.bring_in_button("bring-in-go", go, if ready { Kind::Primary } else { Kind::Secondary }, ready, cx, |this, _, cx| this.bring_in_start(cx)));
            }
            Stage::Running => {
                let words = match only {
                    Some(agent) => tr_f!("Setting up {agent}\u{2026}", agent = agent),
                    None => tr!("Setting up your agents\u{2026}").to_string(),
                };
                subs.push(say(theme.text_dim, &words));
                middle.extend(self.bring_in_steps(sheet));
            }
            Stage::Done => {
                let (all, with) = (sheet.verdicts.len(), sheet.verdicts.iter().filter(|verdict| verdict.why.is_none()).count());
                let words = match only {
                    Some(agent) if with == all => tr_f!("Cursio is in {agent}.", agent = agent),
                    Some(agent) => tr_f!("Cursio could not be put into {agent}: the reason is below.", agent = agent),
                    None => in_words(with, all),
                };
                subs.push(say(if with == all { theme.ok } else { theme.danger }, &words));
                middle.extend(self.bring_in_steps(sheet));
                if only.is_none() {
                    middle.push(self.bring_in_way_out_line(cx));
                }
                buttons.push(close(self, tr!("Done"), cx));
            }
        }
        let title = match only {
            Some(agent) => tr_f!("Set up {agent}", agent = agent),
            None => tr!(SHEET_TITLE).to_string(),
        };
        // The head and the foot keep their places and the middle scrolls: a list of agents is taller than the card in the least window the settings are made at.
        anatomy::sheet_frame(&theme)
            .min_h_0()
            .gap(px(controls::MD))
            .p(px(anatomy::SHEET_PAD))
            .child(anatomy::head(&theme, title, subs).flex_none())
            .children((!middle.is_empty()).then(|| {
                named(
                    div().id("bring-in-scroll").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(anatomy::GAP)).children(middle),
                    || "bring-in-scroll".to_string(),
                )
            }))
            .children((!buttons.is_empty()).then(|| anatomy::foot(buttons).flex_none()))
    }

    /// The open sheet over the whole window, on the scrim that takes the press and the keyboard: the card, which the keys of the window do not reach (`bring_in_key`).
    pub(super) fn bring_in_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.bring_in.sheet.as_ref()?;
        let theme = self.theme;
        let body = self.bring_in_body(sheet, cx);
        Some(
            named(
                div()
                    .id("bring-in-sheet")
                    // The sheet holds Tab (`focus_trap`): its stops go round, and the stops of the page behind it, which nobody can see, are never reached.
                    .focus_trap("bring-in-trap", &sheet.focus)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .flex()
                    .justify_center()
                    .items_center()
                    .bg(theme.scrim)
                    // A press beside the card puts it away where it may be (not while the files are written). `prevent_default`, for the reason that the sheet that takes Cursio out says:
                    // the root of the sheet tracks a focus handle, and GPUI gives the focus to such an element after its listeners ran, so the keyboard that `bring_in_close` puts back into the
                    // page would go into the handle of the sheet that is gone.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.bring_in_dismiss(window, cx);
                        }),
                    )
                    .child(widgets::arrive(
                        div()
                            .w(px(SHEET_WIDTH))
                            .max_w(gpui_kit::relative(0.94))
                            .max_h(gpui_kit::relative(0.94))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .child(body),
                        "bring-in-card",
                    )),
                || "bring-in-sheet".to_string(),
            )
            .into_any_element(),
        )
    }
}
