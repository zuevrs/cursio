//! Who a commit is by, asked where it is wanted. A person who has not told git their name and email has a Changes panel that says so at once, before any commit was tried: one calm
//! line in the commit box, with the button that opens two lines to write them in and keeps them in the git config of the computer (`gitops::set_author`). It turns red only when a
//! commit was tried and stopped for it, and then it is the one card: the failed commit is not told a second time. A project on another computer is not written from here: its line
//! keeps the command to run there.

use super::ship_view::{foot_button, notice};
use super::*;
use crate::controls::FieldState;
use crate::design::Form;
use crate::workspace::ship::{self, Place};

/// Which of the two lines something is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Which {
    Name,
    Email,
}

/// The two lines that the name and the email are typed in, while they are open.
pub(in crate::workspace) struct Who {
    name: Entity<Field>,
    email: Entity<Field>,
    /// Why what was typed is not written, and which line it is about.
    trouble: Option<(Which, String)>,
    /// The write into the config is running.
    saving: Option<Task<()>>,
}

impl Who {
    /// Which line the refusal under the lines is about, while there is one.
    pub(in crate::workspace) fn refused(&self) -> Option<Which> {
        self.trouble.as_ref().map(|(which, _)| *which)
    }
}

/// What was typed, trimmed; or which line is wrong and why. A name is any words with no control letter in them; an email has something before its `@` and something after it, no space, and
/// neither begins with a dash (git would take it for an option).
pub(in crate::workspace) fn who_typed(name: &str, email: &str) -> Result<(String, String), (Which, &'static str)> {
    let (name, email) = (name.trim(), email.trim());
    if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) {
        return Err((Which::Name, tr!("Enter your name")));
    }
    let sound = !email.starts_with('-')
        && !email.chars().any(|letter| letter.is_whitespace() || letter.is_control())
        && email.split_once('@').is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty() && !domain.contains('@'));
    if !sound {
        return Err((Which::Email, tr!("Enter an email address")));
    }
    Ok((name.to_string(), email.to_string()))
}

/// Whether the card of the identity is red: a commit was tried and stopped for it (that card is then the one that says it, and the failed commit is not told a second time), or the
/// identity could not be read for a reason other than a missing name and email. Before any commit the missing name and email is a calm line.
pub(in crate::workspace) fn card_is_red(error: &gitops::Error, problem: Option<&ship::Problem>) -> bool {
    !matches!(error, gitops::Error::NoIdentity)
        || problem.is_some_and(|problem| problem.at == ship::Where::Commit && ship::problem_repeats_the_author_card(Some(&Err(error.clone())), problem))
}

impl Workspace {
    /// The button was pressed: the two lines open, with the keyboard in the one for the name.
    pub(in crate::workspace) fn who_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.ship.who.is_some() || self.machine.is_some() {
            return;
        }
        let theme = self.theme;
        let name = cx.new(|cx| Field::new(tr!("Your name"), theme, 12.5, window, cx));
        let email = cx.new(|cx| Field::new(tr!("Your email"), theme, 12.5, window, cx));
        // A refusal is about what was typed: it goes when something else is.
        for field in [&name, &email] {
            cx.subscribe_in(field, window, |this, _, _: &FieldEvent, _, cx| {
                if let Some(who) = this.files.card.ship.who.as_mut() {
                    who.trouble = None;
                }
                cx.notify();
            })
            .detach();
        }
        let focus = name.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.files.card.ship.who = Some(Who { name, email, trouble: None, saving: None });
        cx.notify();
    }

    /// The two lines are put away, and the keyboard goes back to the pane.
    pub(in crate::workspace) fn who_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.ship.who.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A key in the lines that is not for the text: Enter in the name goes on to the email and in the email writes both, Tab goes from one to the other, and Escape puts them away.
    pub(in crate::workspace) fn who_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(who) = self.files.card.ship.who.as_ref() else { return };
        let (name, email) = (who.name.read(cx).focus.clone(), who.email.read(cx).focus.clone());
        match event.keystroke.key.as_str() {
            "escape" => self.who_close(window, cx),
            "enter" if name.is_focused(window) => window.focus(&email, cx),
            "enter" => self.who_save(window, cx),
            "tab" if name.is_focused(window) => window.focus(&email, cx),
            "tab" => window.focus(&name, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// What is typed is written to the git config of the computer, out of the way of the window, and the identity is read again from git: the line goes when git knows who the person is
    /// now, and where it was refused (by what is typed, or by git) the lines stay with why under them.
    pub(in crate::workspace) fn who_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(who) = self.files.card.ship.who.as_mut() else { return };
        if who.saving.is_some() {
            return;
        }
        let (name, email) = (who.name.read(cx).text().to_string(), who.email.read(cx).text().to_string());
        let (name, email) = match who_typed(&name, &email) {
            Ok(typed) => typed,
            Err((which, why)) => {
                who.trouble = Some((which, why.to_string()));
                let focus = match which {
                    Which::Name => who.name.read(cx).focus.clone(),
                    Which::Email => who.email.read(cx).focus.clone(),
                };
                window.focus(&focus, cx);
                cx.notify();
                return;
            }
        };
        // A project on another computer is not written from here: its line keeps the command to run there.
        let Ok((Place::Here, root)) = self.ship_target() else { return };
        let asked = root.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let at = asked.clone();
            let said = cx.background_executor().spawn(async move { gitops::set_author(&at, &name, &email).and_then(|()| gitops::author(&at)) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.who_written(asked, said, window, cx));
        });
        if let Some(who) = self.files.card.ship.who.as_mut() {
            who.saving = Some(task);
        }
        cx.notify();
    }

    /// What the write came to: the identity as git has it now (the commit box says who the next commit is by, and the line is gone), or why git refused, under the lines, which stay.
    pub(in crate::workspace) fn who_written(&mut self, root: PathBuf, said: Result<String, gitops::Error>, window: &mut Window, cx: &mut Context<Self>) {
        let ship = &mut self.files.card.ship;
        match said {
            Ok(who) => {
                ship.author = Some((root, Ok(who)));
                ship.who = None;
                // What a commit that stopped for this said is not true any more.
                if ship.problem.as_ref().is_some_and(|problem| problem.at == ship::Where::Commit && problem.words == ship::explain(&gitops::Error::NoIdentity).0) {
                    ship.problem = None;
                }
                self.focus_current(window, cx);
            }
            Err(error) => {
                if let Some(who) = ship.who.as_mut() {
                    who.saving = None;
                    who.trouble = Some((Which::Email, ship::explain(&error).0));
                }
            }
        }
        cx.notify();
    }

    /// Where the commit box tells that git does not know who the person is: the sentence in a calm tone, and under it the button that opens the two lines (or the lines, with what to do with
    /// them). `bad` is for a commit that was tried and stopped for it. Another reason that the identity could not be read, and a project on another computer, keep the sentence with the
    /// command to run.
    pub(in crate::workspace) fn ship_who(&self, error: &gitops::Error, bad: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let (words, command) = ship::explain(error);
        if !matches!(error, gitops::Error::NoIdentity) || self.machine.is_some() {
            return self.ship_notice(&words, command.as_deref(), bad, cx);
        }
        let theme = self.theme;
        let block = notice(theme, bad).child(SharedString::from(words));
        match self.files.card.ship.who.as_ref() {
            None => {
                let button = probe::named(
                    foot_button("ship-who-set", tr!("Set name and email"), false, true, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.who_open(window, cx))),
                    || "ship-who-set".to_string(),
                );
                let stop = self.card_stop("ship-who-set", button, Form::Chip.corner(), window, cx, |this, window, cx| this.who_open(window, cx));
                block.child(div().flex().child(stop)).into_any_element()
            }
            Some(who) => block.child(self.ship_who_lines(who, window, cx)).into_any_element(),
        }
    }

    /// The two lines with the keyboard in them, the reason under them when one was refused, and the buttons that write and put away.
    fn ship_who_lines(&self, who: &Who, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let focused = (who.name.read(cx).focus.is_focused(window), who.email.read(cx).focus.is_focused(window));
        let state = |which: Which, focused: bool| match who.refused() {
            Some(at) if at == which => FieldState::Refused,
            _ if focused => FieldState::Focused,
            _ => FieldState::Rest,
        };
        let line = |field: &Entity<Field>, state: FieldState, name: &'static str| {
            probe::named(controls::field_well(&theme, state).child(div().flex_1().min_w_0().child(field.clone())), move || name.to_string())
        };
        let saving = who.saving.is_some();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(design::XS))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.who_key(event, window, cx)))
            .child(line(&who.name, state(Which::Name, focused.0), "ship-who-name"))
            .child(line(&who.email, state(Which::Email, focused.1), "ship-who-email"))
            .children(who.trouble.as_ref().map(|(_, why)| {
                probe::named(div().px(px(4.0)).text_size(px(11.0)).text_color(theme.danger).child(SharedString::from(why.clone())), || "ship-who-trouble".to_string())
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(design::XS))
                    .child(probe::named(
                        foot_button("ship-who-save", tr!("Save"), true, !saving, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.who_save(window, cx))),
                        || "ship-who-save".to_string(),
                    ))
                    .child(probe::named(
                        foot_button("ship-who-cancel", tr!("Cancel"), false, true, theme).on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.who_close(window, cx))),
                        || "ship-who-cancel".to_string(),
                    )),
            )
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "ship_who_tests.rs"]
mod ship_who_tests;
