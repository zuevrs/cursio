//! The sheet that helps with a connection that does not work, in the window: what opens it, what its presses ask of the windows, and the one press that makes a Thread.
//!
//! The sheet (`connection_help::view`) draws and decides nothing. What opens it is a press on `Get help` (a card or a band of a Thread that failed) or the palette's `Connection help`; the shell
//! reads the Thread of the window that asked (`Workspace::help_for`) and the agents of THIS computer that could be asked (`help_recipients`), because a help Thread is only ever made here.
//! At the press that prepares the draft the shell reads both again and hands them to the sheet (`Sheet::press`), which compares them with what it showed and answers `Make` only if they hold;
//! then the Thread is made (`Workspace::help_start`), and the sheet goes. A put-away (Escape, Cancel, a press beside the card) closes it and gives the keyboard back to the pane that had it,
//! with its field and its draft as they were.

use super::*;
use crate::connection_help::draft::{Environment, Snapshot};
use crate::connection_help::offer::Offer;
use crate::connection_help::sheet::{Live, Pressed, Sheet};
use crate::connection_help::steps::Do;
use crate::connection_help::view::{HelpEvent, HelpView};
use crate::connection_help::{Decision, Machine};
use crate::layout::PaneId;

/// The sheet while it is open, and whose trouble it is about.
pub(super) struct HelpOpen {
    pub view: Entity<HelpView>,
    /// The window that asked (this computer's, or another computer's), which holds the Thread the trouble is in.
    pub source: Entity<Workspace>,
    pub pane: Option<PaneId>,
}

impl Shell {
    /// Opens the sheet for the trouble in `pane` of `source`, or brings the one that is open forward with what is true now.
    pub fn open_connection_help(&mut self, source: &Entity<Workspace>, pane: Option<PaneId>, window: &mut Window, cx: &mut Context<Self>) {
        let (case, decision) = source.read(cx).help_for(pane, cx);
        let (recipients, loops) = {
            let local = self.local();
            let local = local.read(cx);
            (local.help_recipients(cx), local.help_loops(cx))
        };
        let sheet = Sheet::open(case, decision, &recipients, &loops, &Environment::here());
        let theme = self.theme_for_the_sheets(cx);
        let view = cx.new(|cx| HelpView::new(sheet, theme, window, cx));
        self._help_events = Some(cx.subscribe_in(&view, window, Self::on_help));
        self.help = Some(HelpOpen { view, source: source.clone(), pane });
        cx.notify();
    }

    /// Puts the sheet away. The keyboard goes back to the pane that had it, whose field and draft were not touched.
    pub(super) fn close_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.help.take().is_none() {
            return;
        }
        self._help_events = None;
        // The keyboard goes back to what was under the sheet: the first screen, or the pane that had it.
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.take_keyboard(window, cx));
        } else if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
        cx.notify();
    }

    fn on_help(&mut self, _: &Entity<HelpView>, event: &HelpEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            HelpEvent::Close => self.close_help(window, cx),
            HelpEvent::Do(what) => self.help_do(*what, window, cx),
            HelpEvent::Look => self.help_look(cx),
            HelpEvent::Prepare => self.help_prepare(window, cx),
        }
    }

    /// What a step's button opens. The two pages of Settings stay beside the sheet, which the person comes back to with `Check again`; the two that go to a pane close it first, for the
    /// person's next move is there.
    fn help_do(&mut self, what: Do, window: &mut Window, cx: &mut Context<Self>) {
        let Some((source, pane)) = self.help.as_ref().map(|open| (open.source.clone(), open.pane)) else { return };
        match what {
            Do::OpenAgents => self.show_in_settings(window, cx, |settings, window, cx| settings.show_agent_catalogue(window, cx)),
            Do::OpenComputers => {
                let name = self.help.as_ref().and_then(|open| match open.view.read(cx).sheet().case().machine.clone() {
                    Machine::Computer(name) => Some(name),
                    Machine::ThisComputer => None,
                });
                match name {
                    Some(name) => self.show_in_settings(window, cx, move |settings, window, cx| settings.show_computer(&name, crate::settings_ui::Computing::Show, window, cx)),
                    None => self.show_in_settings(window, cx, |settings, window, cx| settings.show_agent_catalogue(window, cx)),
                }
            }
            Do::TypeInstall | Do::OpenScreen => {
                self.close_help(window, cx);
                source.update(cx, |workspace, cx| workspace.help_do(what, pane, window, cx));
            }
        }
    }

    /// `Check again`: what is on this computer is looked at, nothing is started, and the sheet says what it found.
    fn help_look(&mut self, cx: &mut Context<Self>) {
        let Some((view, source)) = self.help.as_ref().map(|open| (open.view.clone(), open.source.clone())) else { return };
        let key = view.read(cx).sheet().case().agent.key.clone();
        let standing = source.read(cx).help_look(&key);
        view.update(cx, |view, cx| view.looked(standing, cx));
    }

    /// What is true now, as the sheet compares it with what it showed: the agents that could be asked, the trouble made again from the Thread, and the report made again from it. The
    /// standing of the agent is the one that the sheet has (a look the person asked for), so that only a change of something else makes the report differ.
    fn help_live(&self, cx: &mut Context<Self>) -> Option<Live> {
        let open = self.help.as_ref()?;
        let (shown, standing) = {
            let sheet = open.view.read(cx).sheet();
            (sheet.decision(), sheet.case().standing)
        };
        let Decision::Trouble(trouble) = shown else { return None };
        let (mut case, _) = open.source.read(cx).help_for(open.pane, cx);
        case.standing = standing;
        let local = self.local();
        let local = local.read(cx);
        let offer = Offer::new(&case, trouble, &local.help_recipients(cx), &local.help_loops(cx));
        let snapshot = open.pane.map(|_| Snapshot::of(&case, trouble, &Environment::here()));
        Some(Live { offer, snapshot, machine: case.machine })
    }

    /// The press on `Prepare a draft`: the sheet compares what is true now with what it showed, and only if it holds is the Thread made. The Thread is on this computer, with the report in its
    /// field and nothing sent; where it cannot be made as the private one that was shown, nothing is made and the sheet says so.
    fn help_prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(live) = self.help_live(cx) else { return };
        let Some((view, pane)) = self.help.as_ref().map(|open| (open.view.clone(), open.pane)) else { return };
        let pressed = view.update(cx, |view, cx| view.press(&live, cx));
        let Pressed::Make(prepared) = pressed else { return };
        let local = self.local();
        match local.update(cx, |workspace, cx| workspace.help_start(&prepared, pane, window, cx)) {
            Ok(_) => {
                view.update(cx, |view, cx| view.made(cx));
                // The window that the new Thread is in has the keyboard, in its field.
                self.close_help(window, cx);
            }
            Err(why) => view.update(cx, |view, cx| view.not_made(why, cx)),
        }
    }

    /// What the sheet depends on changed (the settings were read again, an account was switched): what is shown is compared with what is true and follows it, with a line that says so.
    pub(super) fn refresh_help(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.help_live(cx) else { return };
        if let Some(view) = self.help.as_ref().map(|open| open.view.clone()) {
            view.update(cx, |view, cx| view.reconcile(&live, cx));
        }
    }
}
