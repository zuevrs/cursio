//! How much of the conversation goes along when it is handed to another agent or forked into a tab of its own (`handoff::HandoffMode`).
//!
//! The choice is made in a bar over the field that a chip in the strip under it opens, and it is kept for the rest of the chat: what the
//! window does for a hand-off, a fork from a message and a switch of agent reads it (`ChatView::handoff_choice`) when it makes the brief.
//! Full Context is what a hand-off always was, so a chat whose bar is never opened hands off as before. The changes that Summary + Git Diff
//! carries are read when that mode is chosen, and again when a turn has ended since, away from the keys: the window's hand-off is
//! synchronous and git is not to be waited for there.

use super::*;
use crate::gitops::{self, Scope};
use crate::handoff::{Extras, HandoffMode, MOST_DIFF};

/// The most of a patch that is kept in the window while it waits to be handed over: the brief keeps `MOST_DIFF` of it.
const MOST_KEPT: usize = MOST_DIFF * 4;

/// The uncommitted changes of a folder, as they were read.
struct Changes {
    /// Where they were read, and after which turn (the footer that ended the last one), to read them again when another ends.
    root: PathBuf,
    after: Option<usize>,
    /// Where git could not say (it is not a clone, or it is not there) there is none.
    patch: Option<String>,
    /// How many files, added lines and removed lines it has.
    counts: (usize, usize, usize),
}

/// What a chat keeps of the choice.
#[derive(Default)]
pub(super) struct State {
    pub mode: HandoffMode,
    /// Whether the bar is open.
    pub open: bool,
    changes: Option<Changes>,
    /// Where the changes are being read.
    reading: Option<PathBuf>,
}

/// The staged and the loose changes of a folder as one patch: none where git cannot say.
fn read_changes(root: &Path) -> Option<String> {
    let staged = gitops::diff_all(root, None, Scope::Staged).ok()?;
    let loose = gitops::diff_all(root, None, Scope::Unstaged).ok()?;
    Some(format!("{staged}{loose}").chars().take(MOST_KEPT).collect())
}

/// The mode in the few words of the chip.
fn short(mode: HandoffMode) -> &'static str {
    match mode {
        HandoffMode::Full => "Full",
        HandoffMode::SummaryAndDiff => "Summary + diff",
        HandoffMode::PlanOnly => "Plan only",
    }
}

impl ChatView {
    /// What a hand-off or a fork of this conversation carries: the mode that was chosen, and what goes with it (the changes only for the
    /// mode that has them, and only if they were read where the agent works).
    pub(crate) fn handoff_choice(&self, cx: &App) -> (HandoffMode, Extras) {
        let mode = self.handoff.mode;
        let todos = self.terminal.read(cx).chat().map(|log| log.todos.clone()).unwrap_or_default();
        let diff = if mode.carries_diff() {
            let root = self.agent_root(cx);
            self.handoff.changes.as_ref().filter(|changes| Some(&changes.root) == root.as_ref()).and_then(|changes| changes.patch.clone())
        } else {
            None
        };
        (mode, Extras { diff, todos })
    }

    /// A pill of the bar was chosen: the mode is this from now on, and its changes are read where it has some.
    pub(crate) fn set_handoff_mode(&mut self, mode: HandoffMode, cx: &mut Context<Self>) {
        self.handoff.mode = mode;
        if mode.carries_diff() {
            self.read_handoff_changes(cx);
        }
        cx.notify();
    }

    /// What a window does when it is about to show the choice, in the bar or in its door of a hand-off: the changes of the folder are read
    /// if the mode that is chosen carries them, so they are there when the choice is made.
    pub(crate) fn prepare_handoff(&mut self, cx: &mut Context<Self>) {
        if self.handoff.mode.carries_diff() {
            self.read_handoff_changes(cx);
        }
    }

    /// The chip was clicked: the bar opens, or shuts.
    pub(super) fn toggle_handoff_bar(&mut self, cx: &mut Context<Self>) {
        self.handoff.open = !self.handoff.open;
        if self.handoff.open {
            self.prepare_handoff(cx);
        }
        cx.notify();
    }

    /// The footer that ended the last turn: what tells that another turn has ended since the changes were read.
    fn last_turn_end(&self, cx: &App) -> Option<usize> {
        self.terminal.read(cx).chat().and_then(|log| log.items.iter().rposition(|item| matches!(item, Item::Footer { .. })))
    }

    /// The changes are read again when a turn has ended since they were, for as long as the mode that carries them is the one that is chosen.
    /// It is called at every change of the conversation, so what it asks is cheap where nothing is to be done.
    pub(super) fn handoff_refresh(&mut self, cx: &mut Context<Self>) {
        if !self.handoff.mode.carries_diff() || self.handoff.reading.is_some() {
            return;
        }
        if self.handoff.changes.as_ref().is_some_and(|changes| changes.after == self.last_turn_end(cx)) {
            return;
        }
        self.read_handoff_changes(cx);
    }

    /// The uncommitted changes of where the agent works are read, away from the keys. Where the agent is on another computer, git here
    /// would say something of the wrong folder: they are not read, and the brief says so.
    fn read_handoff_changes(&mut self, cx: &mut Context<Self>) {
        if !self.local || self.handoff.reading.is_some() {
            return;
        }
        let Some(root) = self.agent_root(cx) else { return };
        let after = self.last_turn_end(cx);
        self.handoff.reading = Some(root.clone());
        cx.spawn(async move |this, cx| {
            let folder = root.clone();
            let patch = cx.background_executor().spawn(async move { read_changes(&folder) }).await;
            this.update(cx, |this, cx| {
                let counts = patch.as_deref().map_or((0, 0, 0), context::diff_counts);
                this.handoff.reading = None;
                this.handoff.changes = Some(Changes { root, after, patch, counts });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The chip in the strip under the field: how much a hand-off carries, and a way to the bar that changes it. It is there once there is
    /// something to hand off, and tinted when what goes along is not the whole of it. Nothing before then.
    pub(super) fn handoff_chip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let handing = self.terminal.read(cx).chat().is_some_and(|log| !log.over && log.items.iter().any(|item| matches!(item, Item::User { queued: false, .. })));
        if !handing {
            return None;
        }
        let theme = self.theme;
        let mode = self.handoff.mode;
        let lean = mode != HandoffMode::Full;
        let ink = if lean { legible(theme.accent, theme) } else { dim(theme) };
        let view = cx.entity().downgrade();
        Some(named(
            div()
                .id("chat-footer-handoff-pill")
                .flex_none()
                .h(px(CHIP))
                .px(px(S2))
                .flex()
                .items_center()
                .gap(px(S1))
                .rounded(px(CHIP / 2.0))
                .bg(if lean { theme.accent.opacity(0.12) } else { theme.chip })
                .text_size(px(META))
                .text_color(ink)
                .cursor_pointer()
                .hover(|style| style.bg(theme.pill_hover))
                .tooltip(widgets::tip_with("What a hand-off carries".to_string(), mode.note().to_string(), theme))
                .on_click(move |_: &ClickEvent, _, cx| {
                    view.update(cx, |this, cx| this.toggle_handoff_bar(cx)).ok();
                })
                .child(glyph(assets::SWAP, 11.0, ink))
                .child(SharedString::from(format!("Hand-off: {}", short(mode)))),
            || "chat-footer-handoff".to_string(),
        )
        .into_any_element())
    }

    /// The bar over the field while it is open: the three modes as pills, what the chosen one carries, and where it has changes how many.
    pub(super) fn handoff_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.handoff.open {
            return None;
        }
        let theme = self.theme;
        let dim = dim(theme);
        let mode = self.handoff.mode;
        let view = cx.entity().downgrade();
        let pills = HandoffMode::ALL.map(|pill| {
            let chosen = pill == mode;
            let pick = view.clone();
            named(
                div()
                    .id(("chat-handoff-pill", pill as usize))
                    .flex_none()
                    .h(px(PILL))
                    .px(px(S3))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .rounded(px(PILL / 2.0))
                    .border_1()
                    .border_color(if chosen { theme.accent.opacity(0.7) } else { theme.card_border })
                    .bg(if chosen { theme.accent.opacity(0.16) } else { theme.chip })
                    .text_size(px(META))
                    .font_weight(if chosen { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                    .text_color(if chosen { theme.text } else { dim })
                    .cursor_pointer()
                    .hover(|style| style.bg(theme.pill_hover))
                    .tooltip(widgets::tip_with(pill.label().to_string(), pill.note().to_string(), theme))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        pick.update(cx, |this, cx| this.set_handoff_mode(pill, cx)).ok();
                    })
                    .when(chosen, |this| this.child(glyph(assets::CHECK, 11.0, legible(theme.accent, theme))))
                    .child(pill.label()),
                move || format!("chat-handoff-mode-{}", pill.key()),
            )
        });
        let now = match (mode.carries_diff(), &self.handoff.changes, self.handoff.reading.is_some()) {
            (false, _, _) => mode.note().to_string(),
            (true, _, _) if !self.local => "The changes cannot be read for an agent on another computer: the brief will say so".to_string(),
            (true, _, true) => "Reading the uncommitted changes".to_string(),
            (true, Some(Changes { patch: Some(patch), counts, .. }), false) if !patch.trim().is_empty() => {
                format!("{} \u{b7} {}", mode.note(), context::diff_label(counts.0, counts.1, counts.2, false))
            }
            (true, Some(Changes { patch: Some(_), .. }), false) => "Nothing is uncommitted in the folder: the brief will say so".to_string(),
            (true, _, false) => "The changes could not be read: the brief will say so".to_string(),
        };
        let close = view.clone();
        Some(named(
            div()
                .w_full()
                .min_w_0()
                .mb(px(S2))
                .px(px(S3))
                .py(px(S2))
                .flex()
                .flex_col()
                .gap(px(S2))
                .rounded(px(CARD))
                .bg(theme.chip)
                .border_1()
                .border_color(theme.card_border)
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(S2))
                        .child(glyph(assets::SWAP, 13.0, dim))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(ROW)).font_weight(FontWeight::MEDIUM).text_color(theme.text).child("What a hand-off carries"))
                        .child(named(
                            div()
                                .id("chat-handoff-close-box")
                                .size(px(22.0))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(S1))
                                .cursor_pointer()
                                .hover(|style| style.bg(theme.pill_hover))
                                .tooltip(widgets::tip_with("Close".to_string(), "Keep the choice and put the bar away".to_string(), theme))
                                .on_click(move |_: &ClickEvent, _, cx| {
                                    close.update(cx, |this, cx| this.toggle_handoff_bar(cx)).ok();
                                })
                                .child(glyph(assets::CLOSE, 11.0, theme.text_faint)),
                            || "chat-handoff-close".to_string(),
                        )),
                )
                .child(div().w_full().flex().flex_wrap().gap(px(S2)).children(pills))
                .child(div().w_full().text_size(px(META)).line_height(relative(1.45)).text_color(dim).child(SharedString::from(format!(
                    "{now}. It applies to Fork from here, to Switch agent and to Hand off."
                )))),
            || "chat-handoff-bar".to_string(),
        )
        .into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_says_the_mode_in_few_words() {
        assert_eq!(HandoffMode::ALL.map(short), ["Full", "Summary + diff", "Plan only"]);
    }

    #[test]
    fn the_changes_are_read_from_a_clone_the_staged_ones_first_and_no_more_than_the_window_keeps() {
        let dir = std::env::temp_dir().join(format!("cursio-handoff-bar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Not a clone: git cannot say, and nothing is kept.
        assert_eq!(read_changes(&dir), None);
        let git = |args: &[&str]| {
            let ran = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("git runs");
            assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        std::fs::write(dir.join("b.txt"), "x\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        assert_eq!(read_changes(&dir).as_deref(), Some(""), "a clone with nothing changed has an empty patch, which is not no patch");
        std::fs::write(dir.join("b.txt"), "x\ny\n").unwrap();
        git(&["add", "b.txt"]);
        std::fs::write(dir.join("a.txt"), "uno\n").unwrap();
        let patch = read_changes(&dir).unwrap();
        assert!(patch.find("b/b.txt").unwrap() < patch.find("b/a.txt").unwrap(), "{patch}");
        assert_eq!(context::diff_counts(&patch), (2, 2, 1));
        let long: String = (0..30_000).map(|n| format!("line {n}\n")).collect();
        std::fs::write(dir.join("a.txt"), long).unwrap();
        assert_eq!(read_changes(&dir).unwrap().chars().count(), MOST_KEPT);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// What a window does before it shows the choice, in GPUI's test context over a chat that has a clone to look at.
#[cfg(all(test, feature = "offscreen"))]
mod in_a_window {
    use super::super::window_tests::chat_window;
    use super::*;
    use crate::chat::{Event, How};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn getting_ready_for_the_door_reads_the_changes_for_the_level_that_carries_them_and_reads_nothing_for_the_others(cx: &mut TestAppContext) {
        let said = vec![
            Event::User { text: "change the readme".into(), queued: false, files: Vec::new() },
            Event::Said { text: "Changed it.".into(), fresh: true },
            Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
        ];
        let (_guard, _handle, terminal, view) = chat_window(cx, true, said);
        let dir = std::env::temp_dir().join(format!("cursio-handoff-ready-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let ran = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("git runs");
            assert!(ran.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ran.stderr));
        };
        git(&["init", "-q"]);
        std::fs::write(dir.join("README.md"), "hello").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        std::fs::write(dir.join("README.md"), "hello again").unwrap();
        terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
        // The whole of it has no changes to read: getting ready reads none, and the level is then set where nothing reads (the field itself).
        cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
        cx.run_until_parked();
        view.update(cx, |view, _| view.handoff.mode = HandoffMode::SummaryAndDiff);
        cx.update(|cx| assert_eq!(view.read(cx).handoff_choice(cx).1.diff, None, "nothing was read for the whole of it"));
        // The level that carries them has them read when the door is to be shown, and read again the next time it is.
        cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
        cx.run_until_parked();
        let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("the changes were read");
        assert!(diff.contains("+hello again"), "{diff}");
        std::fs::write(dir.join("README.md"), "hello once more").unwrap();
        cx.update(|cx| view.update(cx, |view, cx| view.prepare_handoff(cx)));
        cx.run_until_parked();
        let diff = cx.update(|cx| view.read(cx).handoff_choice(cx).1.diff).expect("they were read again");
        assert!(diff.contains("+hello once more") && !diff.contains("+hello again"), "{diff}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
