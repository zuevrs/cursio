//! `Check for Updates` in the window (`build135_updates_download`, t1): a press asks the daily check's question of the same place at once, and answers
//! in ONE sentence that the About page shows at its row and a one-line note repeats; it is never silent.
//!
//! What a press comes to is decided by `update_check::now::press` (pure): `check_updates` off asks nothing, a build with no repository asks nothing,
//! a second press within a minute of a look that reached GitHub says the last sentence again (one that reached nothing is asked again at once), an agent at work in this window says so, and else the question is asked. The
//! answer is learned as the daily one is (`update_check::learn`, with the one difference that a failure is not counted against the day's two), so
//! a newer version found by a press has its mark, its row in the list and its card ONCE, like one that the day's check found.
//!
//! The app is on this Mac: a window of another computer hands the press to this Mac's window (`WorkspaceEvent::CheckForUpdates`).
//!
//! A look that got no answer is never the last word on what the window says. It is made again by itself (`look_for_updates_again`): after a pause that grows (`update_check::look_again_after`, kept by
//! `update_look_later` until a look has its answer or the switch is turned off) and when the page of the updates is opened with no answer on it. That look is a press that says nothing of its own: no
//! note, and not a word where a press would say why it did not look (the switch is off, an agent is at work, a look was made a moment ago). The page of the updates is told its sentence, so its row follows.

use super::*;
use crate::update_check::{self, Answer, now as words, now::Press};

impl Workspace {
    /// The look that a person asked for: the Cursio menu's, the palette's and the About page's `Check now`.
    pub fn check_for_updates_now(&mut self, cx: &mut Context<Self>) {
        self.look_for_updates(true, cx);
    }

    /// The look that Cursio makes by itself because the last one got no answer: a press that says nothing of its own (see the head of this file).
    pub fn look_for_updates_again(&mut self, cx: &mut Context<Self>) {
        self.look_for_updates(false, cx);
    }

    /// A press (`loud`) or a look of the window's own, by the same rules.
    fn look_for_updates(&mut self, loud: bool, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            if loud {
                cx.emit(WorkspaceEvent::CheckForUpdates);
            }
            return;
        }
        let now = update_check::now();
        let (repo, program) = (self.update.repo.clone(), self.update.program.clone());
        let working = self.any_agent_working(cx);
        let press = words::press(self.config.check_updates(), repo.is_some() && program.is_some(), working, self.update.pressed, now);
        // Opening Settings may have checked Cursio moments ago. A press can still be the first look at the agents.
        if loud && !working && matches!(press, Press::Ask | Press::Soon) {
            self.check_due_agents(now, cx);
        }
        match press {
            // A look of the window's own that cannot be made now says nothing: the next one is after the next pause.
            Press::Off | Press::NoRepo | Press::Working | Press::Soon if !loud => {}
            Press::Off => self.update_say(words::OFF.to_string(), true, cx),
            // A build that is not a release has no repository: said, and nothing runs.
            Press::NoRepo => self.update_say(words::NO_REPO.to_string(), true, cx),
            Press::Working => self.update_say(words::WORKING.to_string(), true, cx),
            Press::Soon => {
                let again = self.update.said.clone().unwrap_or_else(|| words::CHECKING.to_string());
                self.update_say(again, true, cx);
            }
            Press::Ask => {
                let (Some(repo), Some(program)) = (repo, program) else { return };
                self.update.pressed = Some(now);
                self.update.said = None;
                // The page of the updates says that a look is out, whoever asked for it (a press, or the page's own look as it opens), until the answer comes: a press on its button while the look is out
                // is the same look and not a press that does nothing.
                cx.emit(WorkspaceEvent::UpdateLooking);
                // A press is where a person has just changed something (a proxy, a VPN): the way to GitHub is read again. So is a look after a failure: the network may be another one.
                update_check::transport::forget();
                let channel = self.config.update_channel();
                cx.spawn(async move |this, cx| {
                    let (answer, why) = cx.background_executor().spawn(async move { update_check::ask_on(channel, &program, &repo) }).await;
                    let _ = this.update(cx, |this, cx| this.update_answered(answer, why, loud, cx));
                })
                .detach();
            }
        }
    }

    /// What the look found: learned as the daily check learns, and told in its sentence (as a note too, where a press made the look). A look with no answer is made again after a pause; one that has an answer
    /// ends the waiting.
    fn update_answered(&mut self, answer: Answer, why: Option<String>, loud: bool, cx: &mut Context<Self>) {
        // Turned off while the look was out: what it found is not shown, and the sentence says why.
        if !self.config.check_updates() {
            self.update.retry = None;
            // The page is told whether it was a press or not: it was told that a look is out.
            self.update_say(words::OFF.to_string(), loud, cx);
            return;
        }
        let found = answer != Answer::Nothing;
        let sentence = words::said(&answer, why.as_deref(), &self.update.installed);
        self.update.said = Some(sentence.clone());
        self.update.pressed = words::remembered(&answer, self.update.pressed);
        let record = update_check::learn(self.update.record.clone(), &answer, update_check::now(), false);
        self.update_learn(record, true, cx);
        // A version that this look found is downloaded as one that the day's check found.
        self.update_download_start(cx);
        self.update_say(sentence, loud, cx);
        if found {
            self.update.retry = None;
        } else {
            self.update_look_later(cx);
        }
    }

    /// Looks again by itself after a look that got no answer: after the pauses of `update_check::look_again_after`, until a look has its answer (`update_answered` lets this go), the switch is turned off or
    /// the window is gone. One such wait at a time. A look that cannot be made when a pause is over (an agent is at work) is made after the next one.
    pub(super) fn update_look_later(&mut self, cx: &mut Context<Self>) {
        if self.update.retry.is_some() || self.update.repo.is_none() || self.update.program.is_none() {
            return;
        }
        self.update.retry = Some(cx.spawn(async move |this, cx| {
            let mut tries = 0;
            loop {
                cx.background_executor().timer(update_check::look_again_after(tries)).await;
                tries += 1;
                let Ok(on) = this.update(cx, |this, cx| {
                    let on = this.config.check_updates();
                    if on {
                        this.look_for_updates_again(cx);
                    } else {
                        this.update.retry = None;
                    }
                    on
                }) else {
                    return;
                };
                if !on {
                    return;
                }
            }
        }));
    }

    /// The sentence goes out twice: as a note (the banner and the line in the window, `Tell`; only where a press asked for the look) and to the About page (`UpdateChecked`), whose row
    /// shows it. A press that ends in a sentence is never silent. The sentence is English where it is made and read (`now::shown` puts it in the words of the window): the
    /// note is told in them, and the page asks for them where it draws it.
    fn update_say(&mut self, sentence: String, loud: bool, cx: &mut Context<Self>) {
        if loud {
            cx.emit(WorkspaceEvent::Tell(words::shown(&sentence)));
        }
        cx.emit(WorkspaceEvent::UpdateChecked(sentence));
        cx.notify();
    }
}
