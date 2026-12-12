//! Bringing Cursio into every agent that is here, from Settings: one sheet for all of them.
//!
//! `Bring in my agents` (Settings, Agents, in More just above `Take Cursio out`; and the palette) says first, agent by agent, what Cursio would write and where, lets a person untick an
//! agent, and on the one press does for each ticked agent what the `Set up` of its row does and what Continue of the first screen does (`agents_page::bring_in::run`, which is `change` of
//! the page). It adds nothing of its own to what is written. An agent that has all of it already is not listed and is not touched, so a second press finds nothing to do and the sheet says that
//! every agent has it. The other half of the pair, the way out, is `leave.rs`.
//!
//! The agents it offers are the ones that are here and not known to be signed out (`Found` and `Ready` in the list of the page): only two of the cards can tell a sign-in, so "signed in" can be
//! no more than that. The same files are written whether an agent opens in a Thread or in the Terminal, for what reads them is the agent.
//!
//! A window that keeps its data apart from the person's own (`Places::keeps_apart`) refuses: it leaves the folders of the agents as they are.

use super::agents_page::bring_in::{self, Missing, Part, Verdict};
use super::agents_page;
use super::*;
use crate::catalogue::State as Here;
use crate::design::card as anatomy;

/// The title of the row in More on the Agents page, what is said under it and the words that find it.
pub(super) const TITLE: &str = tr_const!("Bring in agents");
pub(super) const ABOUT: &str = tr_const!("Puts Cursio's status and skill into each agent that is here. It lists them first.");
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
}

/// One open sheet.
pub(super) struct Sheet {
    focus: FocusHandle,
    stage: Stage,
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

    /// Whether anything is ticked that a press would write.
    fn ready(&self) -> bool {
        self.offers.iter().any(|offer| offer.ticked && offer.missing.writes())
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
    /// The row in More on the Agents page, just above the one that takes Cursio out: its button opens the sheet.
    pub(super) fn bring_in_row(&self, cx: &mut Context<Self>) -> Item {
        let open = named(
            widgets::button("bring-in-open", tr!("Bring in\u{2026}"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.bring_in_open(window, cx))),
            || "bring-in-open".to_string(),
        );
        self.calm_row(calm::Row::new(TITLE).hint(ABOUT).words(WORDS), open)
    }

    /// The palette's `Bring in my agents`: the page of the agents, and the sheet that says what goes into each agent before anything does.
    pub fn show_bring_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        self.bring_in_open(window, cx);
    }

    /// The agents that are here and not known to be signed out, in the order the list of the page has them, each once.
    fn bring_in_candidates(&self) -> Vec<welcome::Agent> {
        let mut agents: Vec<welcome::Agent> = Vec::new();
        for entry in self.catalogue_shown() {
            if !matches!(self.catalogue_state(&entry.id), Here::Found | Here::Ready) {
                continue;
            }
            if let Some(agent) = agents_page::follows(entry).filter(|agent| !agents.contains(agent)) {
                agents.push(agent);
            }
        }
        agents
    }

    /// Opens the sheet: reads what each of those agents lacks and lists it. Nothing is written. A window that keeps its data apart gets the sheet that says it does nothing.
    pub(super) fn bring_in_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.bring_in.is_open() || self.leave.is_open() {
            return;
        }
        let places = self.setup_places();
        // A test that opens the sheet gives the window a home of its own first: the sheet reads the folders of the agents and, once pressed, writes in them.
        #[cfg(test)]
        assert!(places.is_throwaway() || places.keeps_apart(), "a test that opens the sheet that brings Cursio in gives the page a home of its own (`Places::under`)");
        let focus = cx.focus_handle();
        let mut sheet = Sheet { focus: focus.clone(), stage: Stage::Asking, candidates: Vec::new(), offers: Vec::new(), chosen: Vec::new(), verdicts: Vec::new(), task: None };
        if places.keeps_apart() {
            sheet.stage = Stage::Refused;
        } else {
            sheet.candidates = self.bring_in_candidates();
            // An agent that has all of it already is not offered: it is told neither to be written to nor to be left alone, and when every agent is like that the sheet says so.
            sheet.offers = bring_in::list(&places, &sheet.candidates)
                .into_iter()
                .filter(|missing| missing.writes() || missing.left.is_some())
                .map(|missing| Offer { ticked: missing.writes(), missing })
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

    /// The press that begins: every ticked agent gets what the Set up of its row gives, in one job off the window's thread, and the files are read again after it. A page that is changing the
    /// files of an agent right now is waited for by the person (the press is not heard), so that two jobs never write one file; a second press while the job goes on finds the stage changed
    /// and does nothing, and one after it finds nothing missing.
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
        let candidates = sheet.candidates.clone();
        // What the Set up of a row does first for an agent whose skill can carry it: the note at the start of a session is turned on.
        if note_is_off && chosen.iter().any(|agent| bring_in::gives_the_note(*agent)) {
            self.pick(Pick::TellAgents(true), cx);
        }
        let task = cx.spawn(async move |this, cx| {
            let (said, after) = cx
                .background_executor()
                .spawn(async move {
                    let said: Vec<(welcome::Agent, Vec<String>)> = chosen.iter().map(|agent| (*agent, bring_in::run(&places, *agent, name_tabs))).collect();
                    let after = bring_in::list(&places, &candidates);
                    (said, after)
                })
                .await;
            let _ = this.update(cx, |this, cx| this.bring_in_finished(said, after, cx));
        });
        if let Some(sheet) = self.bring_in.sheet.as_mut() {
            sheet.task = Some(task);
        }
        cx.notify();
    }

    /// The files were written and read again: each agent is in, or says why not.
    fn bring_in_finished(&mut self, said: Vec<(welcome::Agent, Vec<String>)>, after: Vec<Missing>, cx: &mut Context<Self>) {
        let Some(sheet) = self.bring_in.sheet.as_mut().filter(|sheet| sheet.stage == Stage::Running) else { return };
        sheet.verdicts = bring_in::verdicts(&sheet.chosen, &after, &said);
        sheet.stage = Stage::Done;
        sheet.task = None;
        // The rows of the Agents page say how each agent stands from its files: they are read again.
        self.catalogue_ask_health(cx);
        cx.notify();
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
        for offer in &sheet.offers {
            let key = offer.missing.agent.spec().key;
            let parts = offer.missing.parts.iter().map(Part::line).collect::<Vec<_>>().join("; ");
            out.push_str(&match (offer.missing.writes(), offer.ticked) {
                (false, _) => format!("    {key}: left alone: {}\n", offer.missing.left.clone().unwrap_or_default()),
                (true, true) => format!("    {key}: ticked; {parts}\n"),
                (true, false) => format!("    {key}: unticked; {parts}\n"),
            });
        }
        if sheet.stage == Stage::Asking && sheet.offers.is_empty() {
            out.push_str(&format!("    nothing to bring in: {} agents are here\n", sheet.candidates.len()));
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
        label: &'static str,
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

    /// An agent that lacks something: its tick, its name, and under it each thing that would be written and the place of it. An agent that cannot be written to says why, and has no tick.
    fn bring_in_offer(&self, offer: &Offer, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let agent = offer.missing.agent;
        let key = agent.spec().key;
        let lines: Vec<Div> = if offer.missing.writes() {
            offer.missing.parts.iter().map(|part| anatomy::sub(theme.text_dim).child(SharedString::from(part.line()))).collect()
        } else {
            let why = offer.missing.left.clone().unwrap_or_default();
            vec![anatomy::sub(theme.warn).child(SharedString::from(tr_f!("left alone: {why}", why = why)))]
        };
        let words = div().min_w_0().flex_1().child(anatomy::fact(anatomy::label(&theme, agent.title()), div().flex().flex_col().children(lines)));
        let tick = offer.missing.writes().then(|| {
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

    /// What became of each agent that the press went to, by name: in, or why not.
    fn bring_in_verdicts(&self, sheet: &Sheet) -> Vec<AnyElement> {
        let theme = self.theme;
        sheet
            .verdicts
            .iter()
            .map(|verdict| {
                let title = verdict.agent.title();
                let (text, ink) = match &verdict.why {
                    None => (tr!("Cursio is in").to_string(), theme.ok),
                    Some(why) => (tr_f!("not in: {why}", why = leave::without_name(why, title)), theme.danger),
                };
                let key = verdict.agent.spec().key;
                named(anatomy::fact(anatomy::label(&theme, title), anatomy::sub(ink).child(SharedString::from(text))), move || format!("bring-in-verdict-{key}")).into_any_element()
            })
            .collect()
    }

    /// The card of the sheet: its head, what it says and shows, and its foot.
    fn bring_in_body(&self, sheet: &Sheet, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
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
                let words = if sheet.candidates.is_empty() {
                    tr!("No agent that is here and not signed out was found.")
                } else {
                    tr!("Cursio is already in every agent that is here.")
                };
                subs.push(say(theme.text_dim, words));
                buttons.push(close(self, tr!("Close"), cx));
            }
            Stage::Asking => {
                subs.push(say(theme.text_dim, tr!("Each agent below is here and lacks something of Cursio's. Untick one to leave it out. Nothing is written before you press Bring in.")));
                middle.extend(sheet.offers.iter().map(|offer| self.bring_in_offer(offer, cx)));
                buttons.push(self.bring_in_button("bring-in-cancel", tr!("Cancel"), Kind::Quiet, true, cx, |this, window, cx| this.bring_in_close(window, cx)));
                // The main button waits for its form: it is the filled one while an agent is ticked.
                let ready = sheet.ready();
                buttons.push(self.bring_in_button("bring-in-go", tr!("Bring in"), if ready { Kind::Primary } else { Kind::Secondary }, ready, cx, |this, _, cx| this.bring_in_start(cx)));
            }
            Stage::Running => {
                subs.push(say(theme.text_dim, tr!("Bringing Cursio in\u{2026}")));
            }
            Stage::Done => {
                let (all, with) = (sheet.verdicts.len(), sheet.verdicts.iter().filter(|verdict| verdict.why.is_none()).count());
                let (ink, words) = if with == all {
                    (theme.ok, tr_n!(all, "Cursio is in {n} agent.", "Cursio is in all {n} agents."))
                } else {
                    (theme.danger, tr_f!("Cursio is in {with} of the {all} agents; the rest are below.", with = with, all = all))
                };
                subs.push(say(ink, &words));
                middle.extend(self.bring_in_verdicts(sheet));
                buttons.push(close(self, tr!("Done"), cx));
            }
        }
        // The head and the foot keep their places and the middle scrolls: a list of agents is taller than the card in the least window the settings are made at.
        anatomy::sheet_frame(&theme)
            .min_h_0()
            .gap(px(controls::MD))
            .p(px(anatomy::SHEET_PAD))
            .child(anatomy::head(&theme, tr!("Bring in my agents"), subs).flex_none())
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
