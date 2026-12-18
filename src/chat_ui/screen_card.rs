//! The card over the field that says what a share would be before anything is given, and holds its place while it starts: who gets the pictures, of what, how far it reaches and what the
//! person has to know first. It is the Thread's own foot card (`foot_card.rs`: one head, one way on, the sentences under it), in the Thread that holds the share, and it is the one place where the
//! person says yes: nothing reaches the controller before `Start showing` is pressed here.
//!
//! Each thing the person must know is a `Note` of the share's preview (`attended_ui::Preview::notes`); this file only says each in words. A whole screen is a warning and says so first: it is not
//! one window, and everything open on it is shown. What the card does not say is whether the agent really sees: that is the controller's, and the card is only the person's side of it.

use super::foot_card::{FootCard, Sign, Way};
use super::*;
use crate::glimpse::Glimpse;
use crate::screen::attended_ui as share;

/// What a window or a screen is called to the person: the app and the title of a window (the chip's label), the name of the screen for a whole screen.
pub(super) fn scope_words(scope: &share::Scope) -> String {
    match scope {
        share::Scope::Window { app, title, .. } => {
            let label = Glimpse::new(app, title, None).label();
            if label.is_empty() { tr!("a window").to_string() } else { label }
        }
        share::Scope::Display { name, .. } if name.trim().is_empty() => tr!("the whole screen").to_string(),
        share::Scope::Display { name, .. } => name.clone(),
    }
}

/// The question that the card asks, with who and what in it: `Show Notes to Codex?` for a window of Notes, with the window's title after the app.
fn question_words(preview: &share::Preview) -> String {
    let agent = preview.recipient.agent.as_str();
    match &preview.scope {
        share::Scope::Window { .. } => tr_f!("Show {what} to {agent}?", what = scope_words(&preview.scope), agent = agent),
        share::Scope::Display { .. } => tr_f!("Show the whole screen to {agent}?", agent = agent),
    }
}

/// Whether the card is a warning and not only a fact: a whole screen is, because it is more than the person may have in mind when they chose it. What a window is allowed is said in its notes.
pub(super) fn warns(preview: &share::Preview) -> bool {
    preview.notes.contains(&share::Note::WholeDisplay)
}

/// One thing the person is told before anything is given, in a sentence.
pub(super) fn note_words(note: share::Note, agent: &str) -> String {
    match note {
        share::Note::WholeDisplay => tr!("This is the whole screen, not one window: everything open on it is shown, other apps and notifications too.").to_string(),
        share::Note::ViewOnly => tr_f!("{agent} can look and point things out. It clicks and types nothing.", agent = agent),
        share::Note::WorksOneWindow => tr_f!("{agent} can work this one window, and shows each step first.", agent = agent),
        share::Note::PicturesLeave => tr_f!("Pictures go to {agent}, and through it to the company that runs its model, for as long as you share.", agent = agent),
        share::Note::PasswordsManual => tr!("Passwords are always typed by you.").to_string(),
    }
}

/// What this Thread's card is about: a share that is asked about, one that starts, a question that a share that goes on puts to the person, or a share that is over.
enum Shown {
    Preview(share::Preview),
    Starting(share::Preview),
    Asking(share::Ask, String),
    Over(share::Ended),
}

impl ChatView {
    /// The card of this Thread's share over the field: the preview that says who gets what (`Start showing` or `Cancel`), the start (`Cancel` only: the controller has not answered), a question
    /// about the agent's next step, and the plain statement that a share is over (`Dismiss`). Nothing where this Thread holds no share, and nothing before a controller is connected.
    pub(super) fn screen_strip(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !share::connected() {
            return None;
        }
        let owner = self.share_owner(cx);
        let shown = share::with(|ui| {
            if !ui.is_of(&owner) {
                return None;
            }
            match ui.step() {
                share::Step::Preview(preview) => Some(Shown::Preview(preview.clone())),
                share::Step::Starting(preview) => Some(Shown::Starting(preview.clone())),
                share::Step::Live(live) => live.asking.clone().map(|ask| Shown::Asking(ask, live.agent.clone())),
                share::Step::Ended(ended) => Some(Shown::Over(ended.clone())),
                share::Step::Idle => None,
            }
        })?;
        let theme = self.theme;
        let card = match shown {
            Shown::Preview(preview) => {
                let agent = preview.recipient.agent.clone();
                let cancel = Way::new("chat-screen-cancel", tr!("Cancel"), cx.listener(|this, _: &ClickEvent, window, cx| this.press_share(share::Intent::Cancel, window, cx)));
                let go = Way::new("chat-screen-go", tr!("Start showing"), cx.listener(|this, _: &ClickEvent, window, cx| this.press_share(share::Intent::Share, window, cx))).main();
                let said = preview.notes.iter().map(|note| note_words(*note, &agent)).collect::<Vec<_>>().join(" ");
                let warning = warns(&preview);
                let sign = if warning { Sign::Warn } else { Sign::Info };
                let mut card = FootCard::new(theme, "chat-screen-card", sign, question_words(&preview)).said(said).said_warns(warning).ways([cancel, go]);
                if let share::Scope::Display { name, .. } = &preview.scope {
                    if !name.trim().is_empty() {
                        card = card.note(name.clone());
                    }
                }
                card
            }
            Shown::Starting(preview) => {
                let cancel = Way::new("chat-screen-cancel", tr!("Cancel"), cx.listener(|this, _: &ClickEvent, window, cx| this.press_share(share::Intent::Stop, window, cx)));
                let title = tr_f!("Starting to show {what} to {agent}", what = scope_words(&preview.scope), agent = preview.recipient.agent);
                FootCard::new(theme, "chat-screen-card", Sign::Working, title).ways([cancel])
            }
            Shown::Asking(ask, agent) => {
                let said = screen_ask::question(&ask, &agent);
                let id = ask.id;
                let (no, yes) = if said.by_hand { (tr!("Skip"), tr!("Done")) } else { (tr!("Don't allow"), tr!("Allow")) };
                let refuse = Way::new("chat-screen-refuse", no, cx.listener(move |this, _: &ClickEvent, window, cx| this.press_share(share::Intent::Refuse(id), window, cx)));
                let allow = Way::new("chat-screen-allow", yes, cx.listener(move |this, _: &ClickEvent, window, cx| this.press_share(share::Intent::Allow(id), window, cx)));
                let allow = if said.warns { allow.danger() } else { allow.main() };
                let sign = if said.warns { Sign::Warn } else if said.by_hand { Sign::Edit } else { Sign::Info };
                FootCard::new(theme, "chat-screen-card", sign, said.title).said(said.says).said_warns(said.warns).ways([refuse, allow])
            }
            Shown::Over(ended) => {
                let (title, says) = screen_ask::over(&ended);
                let dismiss = Way::new("chat-screen-dismiss", tr!("Dismiss"), cx.listener(|this, _: &ClickEvent, window, cx| this.dismiss_share(window, cx))).main();
                let warning = screen_ask::over_warns(&ended.why);
                let sign = if warning { Sign::Warn } else { Sign::Info };
                FootCard::new(theme, "chat-screen-card", sign, title).said(says).said_warns(warning).ways([dismiss])
            }
        };
        Some(card.width(self.foot_width()).element())
    }
}
