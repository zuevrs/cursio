//! `Check for Updates` in the window (`build135_updates_download`, t1): a press asks the daily check's question of the same place at once, and answers
//! in ONE sentence that the About page shows at its row and a one-line note repeats; it is never silent.
//!
//! What a press comes to is decided by `update_check::now::press` (pure): `check_updates` off asks nothing, a build with no repository asks nothing,
//! a second press within a minute of a look that reached GitHub says the last sentence again (one that reached nothing is asked again at once), an agent at work in this window says so, and else the question is asked. The
//! answer is learned as the daily one is (`update_check::learn`, with the one difference that a failure is not counted against the day's two), so
//! a newer version found by a press has its mark, its row in the list and its card ONCE, like one that the day's check found.
//!
//! The app is on this Mac: a window of another computer hands the press to this Mac's window (`WorkspaceEvent::CheckForUpdates`).

use super::*;
use crate::update_check::{self, Answer, now as words, now::Press};

impl Workspace {
    /// The look that a person asked for: the Cursio menu's, the palette's and the About page's `Check now`.
    pub fn check_for_updates_now(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            cx.emit(WorkspaceEvent::CheckForUpdates);
            return;
        }
        let now = update_check::now();
        let (repo, program) = (self.update.repo.clone(), self.update.program.clone());
        let press = words::press(self.config.check_updates(), repo.is_some() && program.is_some(), self.any_agent_working(cx), self.update.pressed, now);
        match press {
            Press::Off => self.update_say(words::OFF.to_string(), cx),
            // A build that is not a release has no repository: said, and nothing runs.
            Press::NoRepo => self.update_say(words::NO_REPO.to_string(), cx),
            Press::Working => self.update_say(words::WORKING.to_string(), cx),
            Press::Soon => {
                let again = self.update.said.clone().unwrap_or_else(|| words::CHECKING.to_string());
                self.update_say(again, cx);
            }
            Press::Ask => {
                let (Some(repo), Some(program)) = (repo, program) else { return };
                self.update.pressed = Some(now);
                self.update.said = None;
                // A press is where a person has just changed something (a proxy, a VPN): the way to GitHub is read again.
                update_check::transport::forget();
                let channel = self.config.update_channel();
                cx.spawn(async move |this, cx| {
                    let (answer, why) = cx.background_executor().spawn(async move { update_check::ask_on(channel, &program, &repo) }).await;
                    let _ = this.update(cx, |this, cx| this.update_answered(answer, why, cx));
                })
                .detach();
            }
        }
    }

    /// What the look found: learned as the daily check learns, and told in its sentence.
    fn update_answered(&mut self, answer: Answer, why: Option<String>, cx: &mut Context<Self>) {
        // Turned off while the look was out: what it found is not shown, and the sentence says why.
        if !self.config.check_updates() {
            self.update_say(words::OFF.to_string(), cx);
            return;
        }
        let sentence = words::said(&answer, why.as_deref(), &self.update.installed);
        self.update.said = Some(sentence.clone());
        self.update.pressed = words::remembered(&answer, self.update.pressed);
        let record = update_check::learn(self.update.record.clone(), &answer, update_check::now(), false);
        self.update_learn(record, true, cx);
        // A version that this look found is downloaded as one that the day's check found.
        self.update_download_start(cx);
        self.update_say(sentence, cx);
    }

    /// The sentence goes out twice: as a note (the banner and the line in the window, `Tell`) and to the About page (`UpdateChecked`), whose row
    /// shows it. A press that ends in a sentence is never silent. The sentence is English where it is made and read (`now::shown` puts it in the words of the window): the
    /// note is told in them, and the page asks for them where it draws it.
    fn update_say(&mut self, sentence: String, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Tell(words::shown(&sentence)));
        cx.emit(WorkspaceEvent::UpdateChecked(sentence));
        cx.notify();
    }
}
