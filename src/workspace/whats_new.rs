//! What is new: the card that says Cursio was updated, and the page of the notes of the version that runs.
//!
//! `update.json` keeps the version that ran last (`Record::last_run_version`). At the start, with that file read (`update_learn`), `rule` says
//! what to do from it and from the version that runs now: the first start of a NEWER version shows ONE card in the place of the update card
//! (`Cursio updated to 0.1.0-alpha.2`, with `What's new`, which opens the page of that version's tag in the browser, and `Close`); the first
//! start ever, the same version again, an older version after a downgrade and a field that is no version show no card, and the file is told
//! which version runs. The card comes once for a version: the file is told when the card is first drawn, so a restart does not bring it back,
//! and it waits, as the update card does, while a sheet of the shell is open (`set_update_covered`), over the overview and while a pane asks
//! the person something. The page is a link and nothing is fetched: no release body is read or shown in the window. What the card lists of its own (b1584) is a few lines
//! of what changed between the version that ran last and this one, picked from `CHANGELOG.md`, which the build carries (`whats_new_notes`): the card stays what it was where the
//! file has nothing for those versions.
//!
//! The window of another computer has nothing of it (the app is on this Mac), and a build with no repository told (`update_check::release_repo`:
//! every build a developer makes) has no page to send anyone to, so it has no card and writes nothing. `Release notes` in the palette and
//! `Release Notes` in the Help menu open the page of the version that runs, with no card and no file.

use super::update_notice;
use super::*;
use crate::design::{self, Tone, card as anatomy};
use crate::update_check;
use crate::update_version;

/// What a start does about the card, from the version that ran last and the one that runs now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rule {
    /// Nothing: this version ran last, and the file already says so.
    Nothing,
    /// No card, and the file is told which version runs now: the first start ever (or a file that could not be read), a version OLDER than
    /// the one that ran last (a downgrade), or a field that does not read as a version (it is mended).
    Remember,
    /// The version that runs is newer than the one that ran last: the card comes once.
    Show,
}

/// The rule, by the version that ran last (`""` when the file has none) and the one that runs now.
pub(super) fn rule(last_run: &str, running: &str) -> Rule {
    let (last, running) = (last_run.trim(), running.trim());
    if running.is_empty() || last == running {
        Rule::Nothing
    } else if !last.is_empty() && update_version::is_newer(last, running) {
        Rule::Show
    } else {
        Rule::Remember
    }
}

/// What the card is for: the version that runs now, the one before it, and the page of the notes of the new one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct WhatsNew {
    pub(super) version: String,
    pub(super) before: String,
    pub(super) url: String,
    /// What changed since `before`, a few plain lines (`whats_new_notes::since`), newest first; none when the changelog has nothing for those versions.
    pub(super) notes: Vec<String>,
}

impl WhatsNew {
    /// What the card says first.
    pub(super) fn headline(&self) -> String {
        tr_f!("Cursio updated to {}", self.version)
    }

    /// The line under it.
    pub(super) fn detail(&self) -> String {
        tr_f!("You had {}.", self.before)
    }
}

/// The notes of the card as a fact of the anatomy: the label `What changed` over one row for each note, a mark at the left and the words beside it, so that a note of two lines
/// hangs from its mark. Each row is named `whats-new-note-N` for a script.
fn notes_fact(theme: &Theme, notes: &[String]) -> gpui_kit::Div {
    let rows = notes.iter().enumerate().map(|(at, note)| {
        probe::named(
            div()
                .flex()
                .gap(px(design::SM))
                // A dot of the set on the middle of the note's first line, not a bullet typed as a letter (`controls::icon_tests`).
                .child(div().h(px(anatomy::SUB_LINE)).flex().items_center().flex_none().child(widgets::dot(theme.text_faint, 4.0)))
                .child(anatomy::sub(theme.text_dim).flex_1().child(SharedString::from(note.clone()))),
            move || format!("whats-new-note-{}", at + 1),
        )
    });
    anatomy::fact(anatomy::label(theme, tr!("What changed")), div().flex().flex_col().gap(px(anatomy::ROW_GAP)).children(rows))
}

impl Workspace {
    /// The window has read `update.json` and holds it as `update.record`: the rule is asked, and the card is made when it says so. Only a
    /// window that has a file and a page to send to (a repository is told) comes here.
    pub(super) fn whats_new_learn(&mut self, cx: &mut Context<Self>) {
        let running = self.update.installed.clone();
        let before = self.update.record.last_run_version.clone();
        match rule(&before, &running) {
            Rule::Nothing => {}
            Rule::Remember => self.remember_running_version(),
            Rule::Show => {
                let Some(repo) = self.update.repo.clone() else { return };
                let url = update_check::release_url(&repo, &running);
                let notes = whats_new_notes::since(whats_new_notes::CHANGELOG, &before, &running, cfg!(windows));
                self.update.whats_new = Some(WhatsNew { version: running, before, url, notes });
                cx.notify();
            }
        }
    }

    /// The file is told which version runs now (written whole, once: when it already says so nothing is written).
    fn remember_running_version(&mut self) {
        if self.update.record.last_run_version != self.update.installed {
            self.update.record.last_run_version = self.update.installed.clone();
            self.update.record.save(&self.update.path);
        }
    }

    /// The card, if it may be drawn now: not over the overview or a sheet of the shell, and not while a pane asks the person something (it
    /// waits, and is drawn when the question is answered).
    fn whats_new_now(&self, cx: &gpui_kit::App) -> Option<WhatsNew> {
        let card = self.update.whats_new.clone()?;
        if self.machine.is_some() || self.overview.is_some() || self.update.covered {
            return None;
        }
        let agents = self.agents(cx);
        (!self.board_alerts(&agents, cx).urgent()).then_some(card)
    }

    /// What a script is told of the card (`describe`): no line while none is due, else one line, `card up` or `card waits` (a sheet, the
    /// overview or a question keeps it back); a script waits for it and not for a guess of how long a start takes.
    pub(super) fn describe_whats_new(&self, cx: &gpui_kit::App) -> Option<String> {
        let card = self.update.whats_new.as_ref()?;
        let shown = if self.whats_new_now(cx).is_some() { "card up" } else { "card waits" };
        Some(format!("whats new: {} ({shown})\n", card.headline()))
    }

    /// What a script is told of the notes of the card (`describe`): a line for each, `whats new note 1: TEXT`, in the order that the card draws them; nothing while there is
    /// no card or it has no notes.
    pub(super) fn describe_whats_new_notes(&self) -> String {
        let Some(card) = self.update.whats_new.as_ref() else { return String::new() };
        card.notes.iter().enumerate().map(|(at, note)| format!("whats new note {}: {note}\n", at + 1)).collect()
    }

    /// The card is over: put away, the file told (when the frame that drew it has not told it), and the page opened when it was `What's new`.
    pub(super) fn whats_new_done(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(card) = self.update.whats_new.take() else { return };
        self.remember_running_version();
        if open {
            crate::links::open(&card.url, cx);
        }
        cx.notify();
    }

    /// The card, in the place and the frame of the update card (`update_notice`): under the bar at the right, one margin from the edge, the
    /// same width, with the same head and foot. The first frame that draws it tells the file once it is done.
    pub(super) fn render_whats_new(&mut self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let card = self.whats_new_now(cx)?;
        let theme = self.theme;
        let (width, _) = size;
        let wide = (width - 2.0 * INSET).max(0.0);
        let top = self.bar_height() + design::SM;
        if self.update.record.last_run_version != card.version {
            cx.defer_in(window, |this, _, _| this.remember_running_version());
        }
        let close = probe::named(
            widgets::button("whats-new-close", tr!("Close"), widgets::Kind::Quiet, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.whats_new_done(false, cx);
            })),
            || "whats-new-close".to_string(),
        );
        let open = probe::named(
            widgets::button("whats-new-open", tr!("What's new"), widgets::Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.whats_new_done(true, cx);
            })),
            || "whats-new-open".to_string(),
        );
        let buttons: Vec<gpui_kit::AnyElement> = vec![close.into_any_element(), open.into_any_element()];
        Some(controls::mount(
            probe::named(
                anatomy::frame(&theme, Tone::Floating)
                    .absolute()
                    .top(px(top))
                    .right(px(INSET))
                    .w(px(wide.min(update_notice::CARD_WIDTH)))
                    .p(px(anatomy::PAD))
                    .gap(px(anatomy::GAP))
                    // A press on the card is not a press on the pane under it.
                    .occlude()
                    .child(anatomy::head(&theme, card.headline(), [anatomy::sub(theme.text_dim).child(SharedString::from(card.detail()))]))
                    .children((!card.notes.is_empty()).then(|| notes_fact(&theme, &card.notes)))
                    .child(anatomy::foot(buttons)),
                || "whats-new-card".to_string(),
            ),
            "whats-new-card",
        ))
    }

    /// `Release Notes`: the page of the version that runs, in the browser. It asks nothing of the network and needs no card. A build with no
    /// repository told has no page, and says so.
    pub fn open_release_notes(&mut self, cx: &mut Context<Self>) {
        match self.update.repo.clone().or_else(update_check::release_repo) {
            Some(repo) => crate::links::open(&update_check::release_url(&repo, &self.update.installed), cx),
            None => self.notice(tr!("This build has no page of release notes"), false, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_by_what_ran_last_and_what_runs_now() {
        let long = "9".repeat(500);
        // (what ran last, what runs now, what the start does)
        let table = [
            ("", "0.1.0-alpha.2", Rule::Remember),
            ("0.1.0-alpha.2", "0.1.0-alpha.2", Rule::Nothing),
            ("0.1.0-alpha.1", "0.1.0-alpha.2", Rule::Show),
            ("0.1.0-alpha.2", "0.1.0-alpha.10", Rule::Show),
            ("0.1.0-alpha.9", "0.1.0", Rule::Show),
            ("0.9.0", "0.10.0", Rule::Show),
            ("0.1.0-alpha.3", "0.1.0-alpha.2", Rule::Remember),
            ("0.2.0", "0.1.0", Rule::Remember),
            ("0.1.0", "0.1.0-beta.1", Rule::Remember),
            ("garbage", "0.1.0-alpha.2", Rule::Remember),
            ("0.1.0-alpha.1\u{0}", "0.1.0-alpha.2", Rule::Remember),
            (long.as_str(), "0.1.0-alpha.2", Rule::Remember),
            (" 0.1.0-alpha.2 ", "0.1.0-alpha.2", Rule::Nothing),
            ("0.1.0-alpha.1", "", Rule::Nothing),
            ("", "", Rule::Nothing),
            ("0.1.0-alpha.1", "not a version", Rule::Remember),
        ];
        for (last, running, want) in table {
            assert_eq!(rule(last, running), want, "ran last {last:?}, runs now {running:?}");
        }
    }

    #[test]
    fn the_card_says_what_it_is_for_in_two_lines() {
        let card = WhatsNew { version: "0.1.0-alpha.2".into(), before: "0.1.0-alpha.1".into(), url: "https://example.org/x".into(), notes: Vec::new() };
        assert_eq!(card.headline(), "Cursio updated to 0.1.0-alpha.2");
        assert_eq!(card.detail(), "You had 0.1.0-alpha.1.");
    }
}
