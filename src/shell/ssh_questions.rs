//! What the window does with the questions that ssh asks while a Computer is reached (`ssh_ask`): a task of the window hears of every change from the threads
//! that ask, the heading of each Computer that waits is told so (`Machines::set_asking`), and the card (`ssh_ask_ui`) shows the oldest question that was not put
//! away. A card that is put away leaves its question open for ssh; the menu of the Computer's heading and the page of the Computer bring it back.

use super::*;
use crate::ssh_ask::{Kind, Question, Reply};
use crate::ssh_ask_ui::{AskEvent, AskView};

impl Shell {
    /// Listens to the hub: it wakes the window from whatever thread the program of ssh talked to, and the window looks at what is open then.
    pub(super) fn listen_for_questions(&mut self, window: &Window, cx: &mut Context<Self>) {
        // Not in the tests of the crate: the program of ssh is a thread there, and a test scheduler may be woken only from its own. A window test calls
        // `questions_changed` where the wake would.
        if cfg!(test) {
            return;
        }
        let (wake, mut woken) = futures::channel::mpsc::unbounded::<()>();
        self.questions.on_change(move || {
            let _ = wake.unbounded_send(());
        });
        self.ask_watch = Some(cx.spawn_in(window, async move |this, cx| {
            while woken.next().await.is_some() {
                // A burst of changes is one look.
                while woken.try_recv().is_ok() {}
                if this.update_in(cx, |this, window, cx| this.questions_changed(window, cx)).is_err() {
                    break;
                }
            }
        }));
    }

    /// The open questions are not what they were: the Computers that wait are told, a card whose question is gone is taken away, and the oldest question that was
    /// not put away gets a card when none is shown.
    pub(super) fn questions_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.questions.open();
        self.put_away.retain(|id| open.iter().any(|question| question.id == *id));
        let mut waiting: Vec<String> = Vec::new();
        for question in open.iter().filter(|question| question.kind != Kind::Note) {
            if !waiting.contains(&question.machine) {
                waiting.push(question.machine.clone());
            }
        }
        self.machines.update(cx, |machines, cx| machines.set_asking(&waiting, cx));
        if let Some(card) = &self.ask {
            let shown = card.read(cx).question().id;
            if !open.iter().any(|question| question.id == shown) {
                self.close_card(window, cx);
            }
        }
        if self.ask.is_none()
            && let Some(next) = open.iter().find(|question| !self.put_away.contains(&question.id))
        {
            self.show_card(next.clone(), window, cx);
        }
        cx.notify();
    }

    fn show_card(&mut self, question: Question, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.local().read(cx).theme;
        let mono = SharedString::from(self.config.font.family.clone());
        let card = cx.new(|cx| AskView::new(question, theme, mono, window, cx));
        self._ask_events = Some(cx.subscribe_in(&card, window, Self::on_ask));
        self.ask = Some(card);
        cx.notify();
    }

    /// The card is taken away and the keyboard goes back to what was under it: the sheets of the first window that stand under it, or the pane that had it.
    fn close_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ask.take().is_none() {
            return;
        }
        self._ask_events = None;
        if let Some(import) = &self.import {
            import.update(cx, |import, cx| import.take_keyboard(window, cx));
        } else if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.take_keyboard(window, cx));
        } else if let Some(sheet) = &self.customize {
            sheet.update(cx, |sheet, cx| sheet.take_keyboard(window, cx));
        } else if let Some(workspace) = self.workspace() {
            workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
        }
        cx.notify();
    }

    fn on_ask(&mut self, _: &Entity<AskView>, event: &AskEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            AskEvent::Answered { id, text } => {
                self.questions.answer(*id, Reply::Answer(text.clone().into()));
                self.close_card(window, cx);
            }
            AskEvent::Refused(id) => {
                self.questions.answer(*id, Reply::Refuse);
                self.close_card(window, cx);
            }
            AskEvent::PutAway(id) => {
                self.put_away.push(*id);
                self.close_card(window, cx);
            }
        }
        // What was behind the card that went may be a question that waits for its card.
        self.questions_changed(window, cx);
    }

    /// The key that closes a pane while the card is over the window puts the card away, as it does for every sheet.
    /// Types into the field of the card that shows a question of ssh, as the input method would; false when there is no card. For a script.
    pub(crate) fn type_into_question(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(card) = self.ask.clone() else { return false };
        card.update(cx, |card, cx| card.type_text(text, window, cx));
        true
    }

    pub(super) fn put_the_question_away(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(card) = self.ask.clone() {
            card.update(cx, |card, cx| card.put_away(cx));
        }
    }

    /// The card of what ssh asks of the Computer at `ix` comes back (the menu of its heading, its page): a card that is over the window for another Computer is put away
    /// first, and its question stays open.
    pub(super) fn show_question_of(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.list.get(ix).map(|machine| machine.name.clone()) else { return };
        let Some(chosen) = self.questions.open().into_iter().find(|question| question.machine == name && question.kind != Kind::Note) else { return };
        if let Some(shown) = self.ask.as_ref().map(|card| card.read(cx).question().id) {
            if shown == chosen.id {
                if let Some(card) = &self.ask {
                    card.update(cx, |card, cx| card.take_keyboard(window, cx));
                }
                return;
            }
            self.put_away.push(shown);
            self.ask = None;
            self._ask_events = None;
        }
        self.put_away.retain(|id| *id != chosen.id);
        self.show_card(chosen, window, cx);
    }

    /// The questions of this window, for a test (`ssh_questions_tests`, which only a Unix runs).
    #[cfg(all(test, unix))]
    pub(crate) fn questions(&self) -> &crate::ssh_ask::Hub {
        &self.questions
    }

    /// The card that is over the window, for a test.
    #[cfg(all(test, unix))]
    pub(crate) fn ask_card(&self) -> Option<&Entity<AskView>> {
        self.ask.as_ref()
    }
}
