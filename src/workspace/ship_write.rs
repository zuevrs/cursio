//! "Write it for me" in the window: which agent is asked, which button a field has, what a press and a second press do, and where the words go
//! when they come. What is asked and how the answer is read is `ship_text`; the one-off conversation is `acp::write_within_as`.
//!
//! The words come into the field as a whole, by the field's own replace that its undo knows, so the person's earlier text is one undo away.
//! Nothing is committed, pushed or opened from here.

use super::ship::{Place, SheetState, Where};
use super::ship_text::{self, Aim, Kind, Offer, Written};
use super::*;

impl Workspace {
    /// The agent of the Thread that has the keyboard, as the program and the words that start it. Only a Thread has one that is asked: a
    /// Terminal pane shows the agent's own screen, which is no conversation to begin beside it. A line that needs a shell to be run is none.
    fn write_agent(&self, cx: &gpui_kit::App) -> Option<Vec<String>> {
        let pane = self.focused_pane().filter(|pane| pane.shows_chat())?;
        let command = pane.terminal.read(cx).chat_command()?;
        ship_text::argv_of(crate::agents::acp_command_of(command)?)
    }

    /// The model that the person chose for small jobs for the agent of the Thread that has the keyboard (`[small_job_model]`), with the agent's key
    /// (what is told of the try after it). None where none is chosen, and then the words are written as they always were.
    fn write_model(&self, cx: &gpui_kit::App) -> Option<(&'static str, String)> {
        let pane = self.focused_pane().filter(|pane| pane.shows_chat())?;
        let key = crate::vendors::by_name(&pane.terminal.read(cx).chat()?.who)?.spec().key;
        Some((key, self.config.small_job_model_of(key)?.to_string()))
    }

    /// Which button the field of `aim` has now. It is not drawn where it would only fail: no Thread, a project on another computer, nothing
    /// staged to word, a message that is being amended (it already has its words), or something else that is being done.
    pub(super) fn ship_write_offer(&self, aim: Aim, cx: &gpui_kit::App) -> Offer {
        let ship = &self.files.card.ship;
        let local = matches!(self.ship_target(), Ok((Place::Here, _)));
        let usable = match aim {
            // Under the sheet of the pull request the box is not the one that is looked at: the sheet has the button.
            Aim::Commit => ship.staged() > 0 && !ship.amend && ship.busy.is_none() && ship.sheet.is_none(),
            Aim::PullRequest => ship.sheet.as_ref().is_some_and(|sheet| matches!(sheet.state, SheetState::Ready | SheetState::Failed(_))),
        };
        ship_text::offer(aim, ship.write.running(), self.write_agent(cx).is_some(), local, usable)
    }

    /// The press of the button of `aim`: `Write` asks the agent, `Cancel` ends the try. A press that has no button is nothing.
    pub(super) fn ship_write(&mut self, aim: Aim, window: &mut Window, cx: &mut Context<Self>) {
        match self.ship_write_offer(aim, cx) {
            Offer::Hidden => {}
            Offer::Cancel => {
                self.files.card.ship.write.cancel();
                cx.notify();
            }
            Offer::Write => self.ship_write_begin(aim, window, cx),
        }
    }

    fn ship_write_begin(&mut self, aim: Aim, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(command), Ok((Place::Here, root))) = (self.write_agent(cx), self.ship_target()) else { return };
        let kind = match aim {
            Aim::Commit => Kind::Commit,
            Aim::PullRequest => {
                let Some(sheet) = self.files.card.ship.sheet.as_ref() else { return };
                // Where the sheet does not say (no branch of the remote was read) the writer looks for the project's usual trunk.
                Kind::PullRequest { base: sheet.bases.get(sheet.base).cloned().or_else(|| sheet.trunk.clone()).unwrap_or_default() }
            }
        };
        let model = self.write_model(cx);
        let Some(turn) = self.files.card.ship.write.begin(aim) else { return };
        let (cancel, serial) = (turn.cancel, turn.serial);
        let asked = root.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let wanted = model.as_ref().map(|(_, model)| model.clone());
            let answer = cx.background_executor().spawn(async move { ship_text::run_as(&command, &asked, &kind, &cancel, wanted.as_deref()) }).await;
            // What became of the model that was chosen is told to the Settings row, whether or not the person still wants the words.
            let answer = answer.map(|(written, used)| {
                if let Some((agent, asked)) = &model {
                    crate::small_jobs::outcome(agent, asked, &used);
                }
                written
            });
            let _ = this.update_in(cx, |this, window, cx| this.ship_written(serial, aim, &root, answer, window, cx));
        });
        self.files.card.ship.write.hold(serial, task);
        cx.notify();
    }

    /// The agent answered, or could not. What comes is wanted only if the person did not end the try, the project is still the one shown,
    /// and what the words are for is still as it was.
    fn ship_written(&mut self, serial: u64, aim: Aim, root: &Path, answer: Result<Written, String>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.files.card.ship.write.end(serial) {
            return;
        }
        cx.notify();
        let ship = &mut self.files.card.ship;
        if !ship.is_shown(root) || (aim == Aim::Commit && ship.amend) || (aim == Aim::PullRequest && ship.sheet.is_none()) {
            return;
        }
        match answer {
            Err(why) => ship.write.failed = Some((aim, ship_text::failure_words(aim, &why))),
            Ok(written) => self.ship_write_fill(aim, &written, window, cx),
        }
    }

    /// The words into the field, whole and by its own replace: its undo brings the earlier text back.
    fn ship_write_fill(&mut self, aim: Aim, written: &Written, window: &mut Window, cx: &mut Context<Self>) {
        match aim {
            Aim::Commit => {
                let Some(message) = self.files.card.ship.message.clone() else { return };
                message.update(cx, |message, cx| message.replace_all(written.message(), window, cx));
                let ship = &mut self.files.card.ship;
                // What was said of the last try is not said of this text.
                if ship.problem.as_ref().is_some_and(|problem| problem.at == Where::Commit) {
                    ship.problem = None;
                }
            }
            Aim::PullRequest => {
                let Some(sheet) = self.files.card.ship.sheet.as_ref() else { return };
                let (title, body) = (sheet.title.clone(), sheet.body.clone());
                // The title is a line: selecting what is there and typing over it is one step that its undo takes back.
                title.update(cx, |title, cx| {
                    title.select_all(window, cx);
                    title.type_text(&written.subject, window, cx);
                });
                body.update(cx, |body, cx| body.replace_all(written.body.clone(), window, cx));
            }
        }
    }
}
