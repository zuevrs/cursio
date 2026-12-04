//! What the Changes panel reaches of git beside the commit, without leaving it: the stashes of the project (a quiet row in the foot with their count, the
//! list under it when it is pressed, and a menu on each one: bring it back, or drop it, which asks once). Each is read out of the way of the window, through
//! `cursio git` as the rest of the panel is (`ship::ask`: here, or by the Cursio on the other computer), and each change that it makes is `ship_run`, one thing
//! at a time. Nothing is drawn until there is something to say, so a project with no stash looks as it did.

use super::*;
use crate::design::{self, Tone};
use crate::gitops::{self, Oid, Stash};
use crate::workspace::card::session_rows::SessionMenu;
use gpui_kit::Focusable as _;
use std::time::{Duration, Instant};
use super::ship_view::{foot_button, notice};
use crate::workspace::ship::{self, Do, Where, ask, field};
use serde_json::Value;
use crate::design::{Form, Shaped};

/// How long a list that was read is believed when neither the commit nor the number of changed files has moved, on this computer and on another (where
/// each look is a call over ssh).
pub(super) const BELIEVED_HERE: Duration = Duration::from_secs(20);
pub(super) const BELIEVED_THERE: Duration = Duration::from_secs(60);
/// How many rows of a list the foot shows at once; the rest is said as a count.
pub(super) const SHOWN: usize = 8;
/// The height of a row of those lists.
pub(super) const ROW: f32 = 26.0;

/// A list that was read for a project, and what the folder was like then.
pub(in crate::workspace) struct Listed<T> {
    pub root: PathBuf,
    /// The commit that HEAD was at and how many files had changed: a commit, a switch or a change of the files is a reason to ask again.
    pub key: (Option<Oid>, usize),
    pub at: Instant,
    pub said: Result<T, gitops::Error>,
}

/// What the panel keeps of those: the lists, what is open, and the question that is asked of one thing at a time.
#[derive(Default)]
pub(in crate::workspace) struct Depth {
    pub stashes: Option<Listed<Vec<Stash>>>,
    pub stashes_reading: Option<Task<()>>,
    pub stashes_open: bool,
    /// The stash that "Drop it?" is asked of, by its hash (its place in the list moves when another is made).
    pub dropping: Option<Oid>,
    /// The tags (`ship_tags`).
    pub tags: super::ship_tags::Tags,
    /// The history of a file, when the menu of a file asked for it (`ship_history`).
    pub history: Option<super::ship_history::History>,
}

impl Depth {
    /// Something that can be asked a second time is waiting for the answer.
    pub(in crate::workspace) fn asking(&self) -> bool {
        self.dropping.is_some() || self.tags.deleting.is_some()
    }

    /// Escape, or a click beside: what was asked is not done.
    pub(in crate::workspace) fn forget_questions(&mut self) {
        self.dropping = None;
        self.tags.deleting = None;
    }

    /// Something was put aside or let go: the lists are asked for again.
    pub(in crate::workspace) fn forget_lists(&mut self) {
        self.stashes = None;
    }
}

/// What the quiet row over the stashes says: `Stashes · 3`, and `100+` where the list was cut to the most that is asked for.
pub(in crate::workspace) fn stashes_words(count: usize) -> String {
    tr_f!("Stashes \u{b7} {count}", count = crate::diff::at_least(count, count >= gitops::stash::MOST_STASHES))
}

/// A title in the quotes of a sentence.
pub(super) fn quoted(title: &str) -> String {
    format!("\u{201c}{title}\u{201d}")
}

/// What the note under the facts says after something was put aside, brought back or let go.
pub(in crate::workspace) fn note_of(what: &Do, value: &Value) -> Option<String> {
    match what {
        Do::StashSave => field::<Stash>(value, "stash").map(|stash| tr_f!("Put {title} aside", title = quoted(&stash.title()))),
        Do::StashApply(_) => field::<Stash>(value, "stash").map(|stash| tr_f!("Brought {title} back; it is still in the list", title = quoted(&stash.title()))),
        Do::StashDrop(_) => field::<Stash>(value, "dropped").map(|stash| tr_f!("Dropped {title}", title = quoted(&stash.title()))),
        _ => super::ship_tags::note_of(what, value),
    }
}

/// What went wrong with a stash, in the words of a stash, where the usual words of the error would say something else: a stash that clashes with what
/// has changed since is brought back all the same (its clashes are in the files, to be settled like any other), and the files that a stash would
/// write over are named as the reason. Other errors are told as the panel tells them.
pub(in crate::workspace) fn problem_words(what: &Do, error: &gitops::Error) -> Option<String> {
    match (what, error) {
        (Do::StashApply(_), gitops::Error::Conflicts) => Some(tr!("The stash clashes with what has changed since: the clashes are in the files now, to be settled like any other.").to_string()),
        (Do::StashApply(_), gitops::Error::Dirty { .. }) => Some(tr!("Some files that the stash changes have changes of their own: commit or discard those first.").to_string()),
        _ => None,
    }
}

/// What a press on a stash offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Line {
    Apply(Oid),
    Drop(Oid),
    /// A press on a tag (`ship_tags`): its name is copied, or it is deleted after the question.
    CopyTag(String),
    DeleteTag(String),
    /// The line of the menu that a right press on the branch chip opens (b3370): the name of the branch is copied.
    CopyBranch(String),
}

/// The lines of the menu of a stash: the words, the name that the scripts know it by, and whether it can be chosen now (one thing is done at a time).
pub(in crate::workspace) fn stash_lines(stash: &Stash, idle: bool) -> Vec<(Line, &'static str, &'static str, bool)> {
    vec![
        (Line::Apply(stash.oid.clone()), tr!("Apply"), "ship-stash-apply", idle),
        (Line::Drop(stash.oid.clone()), tr!("Drop\u{2026}"), "ship-stash-drop", idle),
    ]
}

/// The one line of the menu of the branch chip (b3370), as the menu of a tag has its `Copy name`: the name of the branch goes to the clipboard. A name can always be copied, so the line can be chosen
/// at any time, while something else is being done too.
pub(in crate::workspace) fn branch_name_lines(name: &str) -> Vec<(Line, &'static str, &'static str, bool)> {
    vec![(Line::CopyBranch(name.to_string()), tr!("Copy name"), "ship-branch-copy", true)]
}

impl Workspace {
    /// Keeps the lists up to date while the Changes view is shown (`ship_follow`): the stashes are asked for when there is no list of this project, or the
    /// commit or the number of changed files is not what it was at the last look, or it is old, and never while a look is under way. What git says
    /// is asked out of the way of the window.
    pub(in crate::workspace) fn depth_follow(&mut self, root: &Path, place: &ship::Place, cx: &mut Context<Self>) {
        let ship = &self.files.card.ship;
        let Some(read) = ship.read.as_ref().filter(|read| read.root == root) else { return };
        let believed = if matches!(place, ship::Place::There(_)) { BELIEVED_THERE } else { BELIEVED_HERE };
        let depth = &ship.depth;
        let fresh = depth.stashes.as_ref().is_some_and(|listed| {
            listed.root == root && listed.key.0 == read.status.branch.oid && listed.key.1 == read.status.files.len() && listed.at.elapsed() < believed
        });
        if depth.stashes_reading.is_none() && !fresh {
            let key = (read.status.branch.oid.clone(), read.status.files.len());
            let (asked, there) = (root.to_path_buf(), place.clone());
            self.files.card.ship.depth.stashes_reading = Some(cx.spawn(async move |this, cx| {
                let at = asked.clone();
                let said = cx.background_executor().spawn(async move { ask(&there, &at, &Do::StashList) }).await;
                let _ = this.update(cx, |this, cx| this.depth_stashes_read(asked, key, said, cx));
            }));
        }
        self.depth_follow_tags(root, place, cx);
    }

    /// The stashes came back (or the project could not say: a Cursio on another computer that is older than this one does not know the word, and the
    /// row is simply not there).
    fn depth_stashes_read(&mut self, root: PathBuf, key: (Option<Oid>, usize), said: Result<Value, gitops::Error>, cx: &mut Context<Self>) {
        let depth = &mut self.files.card.ship.depth;
        depth.stashes_reading = None;
        let said = said.map(|value| field::<Vec<Stash>>(&value, "stashes").unwrap_or_default());
        let news = depth.stashes.as_ref().map(|listed| (&listed.root, &listed.said)) != Some((&root, &said));
        depth.stashes = Some(Listed { root, key, at: Instant::now(), said });
        if news {
            cx.notify();
        }
    }

    /// The sections that the foot has under the last commits: none while there is nothing to say.
    pub(in crate::workspace) fn ship_depth_view(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let ship = &self.files.card.ship;
        let shown = ship.read.as_ref().map(|read| read.root.as_path())?;
        let mut sections = Vec::new();
        sections.extend(self.stashes_view(shown, cx));
        sections.extend(self.tags_view(shown, cx));
        sections.extend(self.history_view(shown, cx));
        if let Some(problem) = ship.problem.as_ref().filter(|problem| problem.at == Where::Aside) {
            sections.push(self.ship_problem(problem, cx));
        }
        (!sections.is_empty()).then(|| div().flex_none().flex().flex_col().gap(px(design::SM)).children(sections).into_any_element())
    }

    /// The row over the stashes, with their count, and under it when it was pressed the list: each stash by its words, with the question that Drop asks.
    fn stashes_view(&self, shown: &Path, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let depth = &ship.depth;
        let all = depth.stashes.as_ref().filter(|listed| listed.root == shown).and_then(|listed| listed.said.as_ref().ok()).filter(|all| !all.is_empty())?;
        let open = depth.stashes_open;
        let idle = ship.busy.is_none();
        let mut column = div().flex_none().flex().flex_col().child(probe::named(
            div()
                .id("ship-stashes")
                .flex_none()
                .h(px(ROW))
                .px(px(design::SM))
                .flex()
                .items_center()
                .gap(px(design::XS))
                .shaped(Form::Chip)
                .cursor_pointer()
                .text_size(px(11.5))
                .text_color(theme.text_dim)
                .eased_hover_tone(&theme, Tone::Raised)
                .tooltip(widgets::tip(tr!("Changes put aside"), Some(if open { tr!("Press to put the list away") } else { tr!("Press to list them") }), None, theme))
                .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
                .child(SharedString::from(stashes_words(all.len())))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.depth_toggle_stashes(cx))),
            || "ship-stashes".to_string(),
        ));
        if open {
            let mono = SharedString::from(self.config.font.family.clone());
            let mut rows = div().id("ship-stash-rows").flex_none().flex().flex_col().max_h(px(ROW * SHOWN as f32)).overflow_y_scroll();
            for (ix, stash) in all.iter().enumerate() {
                let oid = stash.oid.clone();
                let on = match stash.branch.as_deref() {
                    Some(branch) => tr_f!("on {branch}", branch = branch),
                    None => tr!("on no branch").to_string(),
                };
                rows = rows.child(probe::named(
                    div()
                        .id(("ship-stash", ix))
                        .flex_none()
                        .h(px(ROW))
                        .px(px(design::SM))
                        .flex()
                        .items_center()
                        .gap(px(design::SM))
                        .shaped(Form::Chip)
                        .cursor_pointer()
                        .eased_hover_tone(&theme, Tone::Raised)
                        .tooltip(widgets::tip_with(stash.title(), format!("{} {on}", stash.short), theme))
                        .child(div().flex_none().font_family(mono.clone()).text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(stash.short.clone())))
                        .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(stash.title())))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.open_stash_menu(oid.clone(), event.position(), window, cx))),
                    move || format!("ship-stash-{ix}"),
                ));
            }
            column = column.child(rows);
        }
        if let Some(stash) = depth.dropping.as_ref().and_then(|oid| all.iter().find(|stash| &stash.oid == oid)) {
            column = column.child(
                notice(theme, true)
                    .child(SharedString::from(tr_f!(
                        "Drop {title}? It is gone from the list, and only its hash ({hash}) can bring it back.",
                        title = quoted(&stash.title()),
                        hash = stash.short
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(design::SM))
                            .child(probe::named(
                                foot_button("ship-stash-drop-yes", tr!("Drop it"), true, idle, theme)
                                    .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.depth_drop(window, cx)))),
                                || "ship-stash-drop-yes".to_string(),
                            ))
                            .child(probe::named(
                                foot_button("ship-stash-drop-no", tr!("Keep it"), false, true, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_cancel(window, cx))),
                                || "ship-stash-drop-no".to_string(),
                            )),
                    ),
            );
        }
        Some(column.into_any_element())
    }

    /// The row over the stashes is pressed: the list opens, or is put away.
    pub(in crate::workspace) fn depth_toggle_stashes(&mut self, cx: &mut Context<Self>) {
        let depth = &mut self.files.card.ship.depth;
        depth.stashes_open = !depth.stashes_open;
        cx.notify();
    }

    /// "Stash changes": what has changed is put aside, the new files too.
    pub(in crate::workspace) fn depth_stash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ship_run(Do::StashSave, window, cx);
    }

    /// A press on a stash of the list: its menu, in the panel's one popup, where the press fell.
    pub(in crate::workspace) fn open_stash_menu(&mut self, oid: Oid, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let ship = &self.files.card.ship;
        let Some(stash) = ship.depth.stashes.as_ref().and_then(|listed| listed.said.as_ref().ok()).and_then(|all| all.iter().find(|stash| stash.oid == oid)).cloned() else {
            return;
        };
        let lines = stash_lines(&stash, ship.busy.is_none());
        self.open_depth_menu(lines, at, window, cx);
    }

    /// A press with the right button on the branch chip of the foot's first line (b3370): its menu has one line, `Copy name`, and the name is the branch that the folder is on. A folder on no
    /// branch has no name to copy, and the press does nothing. The picker of the other branches, when it stands open, is put away first: one menu at a time.
    pub(in crate::workspace) fn open_branch_name_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let ship = &mut self.files.card.ship;
        let Some(name) = ship.read.as_ref().and_then(|read| read.status.branch.name.clone()) else { return };
        ship.branch_menu = None;
        self.open_depth_menu(branch_name_lines(&name), at, window, cx);
    }

    /// The menu of one thing of the foot (a stash, a tag): the lines, as the words, the name that the scripts know each by and whether it can be chosen now. It
    /// is the menu of a session's row again, the panel's one popup, closed by a click beside it or by Esc.
    pub(in crate::workspace) fn open_depth_menu(&mut self, lines: Vec<(Line, &'static str, &'static str, bool)>, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(160.0));
            for (act, label, name, enabled) in lines {
                let this = this.clone();
                let danger = matches!(act, Line::Drop(_) | Line::DeleteTag(_));
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let words = if !enabled { theme.text_faint } else if danger { theme.danger } else { theme.text };
                        probe::named(
                            div().w_full().child(div().w_full().h(px(controls::MENU_ROW)).flex().items_center().text_size(px(12.5)).text_color(words).child(label)),
                            move || name.to_string(),
                        )
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        let act = act.clone();
                        this.update(cx, |this, cx| {
                            this.files.card.menu = None;
                            this.focus_current(window, cx);
                            this.depth_line(act, window, cx);
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    /// A line of the menu of a stash was chosen: Apply brings it back at once; Drop asks first, and the question has the keyboard so that Escape answers it.
    pub(in crate::workspace) fn depth_line(&mut self, act: Line, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Line::Apply(oid) => self.ship_run(Do::StashApply(oid), window, cx),
            Line::Drop(oid) => self.depth_ask(
                |depth| {
                    depth.dropping = Some(oid);
                    depth.stashes_open = true;
                },
                window,
                cx,
            ),
            Line::CopyTag(name) => {
                cx.write_to_clipboard(ClipboardItem::new_string(name));
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.say(id, tr!("Copied").to_string(), false, cx);
                }
            }
            Line::DeleteTag(name) => self.depth_ask(|depth| depth.tags.deleting = Some(name), window, cx),
            Line::CopyBranch(name) => {
                cx.write_to_clipboard(ClipboardItem::new_string(name));
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.say(id, tr!("Copied branch name to clipboard").to_string(), false, cx);
                }
            }
        }
    }

    /// A question is asked of one thing in the foot: what else asks for Escape is put away (one question at a time), the question is set, and it has the
    /// keyboard.
    pub(in crate::workspace) fn depth_ask(&mut self, set: impl FnOnce(&mut Depth), window: &mut Window, cx: &mut Context<Self>) {
        let ship = &mut self.files.card.ship;
        ship.discarding.forget();
        ship.force = false;
        ship.chip = false;
        ship.menu = false;
        ship.branch_menu = None;
        ship.depth.forget_questions();
        set(&mut ship.depth);
        self.ship_ask_focus(window, cx);
        cx.notify();
    }

    /// "Drop it": the stash that was asked about goes.
    pub(in crate::workspace) fn depth_drop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(oid) = self.files.card.ship.depth.dropping.take() else { return };
        self.ship_run(Do::StashDrop(oid), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stash(oid: &str, words: &str) -> Stash {
        Stash { index: 0, oid: oid.to_string(), short: oid.chars().take(7).collect(), message: format!("On main: {words}"), branch: Some("main".to_string()), time: 1 }
    }

    #[test]
    fn the_row_says_how_many_stashes_there_are_and_a_hundred_is_a_list_that_was_cut() {
        assert_eq!(stashes_words(1), "Stashes \u{b7} 1");
        assert_eq!(stashes_words(3), "Stashes \u{b7} 3");
        assert_eq!(stashes_words(99), "Stashes \u{b7} 99");
        assert_eq!(stashes_words(100), "Stashes \u{b7} 100+");
    }

    #[test]
    fn what_was_done_to_a_stash_is_said_in_a_note_with_its_title_and_the_answer_of_another_word_is_no_note() {
        let made = serde_json::json!({ "ok": true, "stash": stash("abcdef0123", "login") });
        assert_eq!(note_of(&Do::StashSave, &made).as_deref(), Some("Put \u{201c}login\u{201d} aside"));
        assert_eq!(note_of(&Do::StashApply("abcdef0123".to_string()), &made).as_deref(), Some("Brought \u{201c}login\u{201d} back; it is still in the list"));
        let gone = serde_json::json!({ "ok": true, "dropped": stash("abcdef0123", "login") });
        assert_eq!(note_of(&Do::StashDrop("abcdef0123".to_string()), &gone).as_deref(), Some("Dropped \u{201c}login\u{201d}"));
        assert_eq!(note_of(&Do::StashSave, &gone), None, "the answer of another word says nothing");
        assert_eq!(note_of(&Do::Pull, &made), None);
    }

    #[test]
    fn the_command_line_of_a_stash_names_it_after_two_dashes_and_drop_always_says_yes_because_the_window_asked_first() {
        assert_eq!(Do::StashList.words(), ["stash", "list"]);
        assert_eq!(Do::StashSave.words(), ["stash", "save"]);
        assert_eq!(Do::StashApply("-x".to_string()).words(), ["stash", "apply", "--", "-x"], "after the dashes it is a name, whatever it begins with");
        assert_eq!(Do::StashDrop("abc".to_string()).words(), ["stash", "drop", "--yes", "--", "abc"]);
    }

    #[test]
    fn the_menu_of_a_stash_has_apply_and_drop_and_both_wait_while_one_thing_is_being_done() {
        let lines = stash_lines(&stash("abcdef0123", "x"), true);
        assert_eq!(lines.iter().map(|line| (line.1, line.2, line.3)).collect::<Vec<_>>(), [("Apply", "ship-stash-apply", true), ("Drop\u{2026}", "ship-stash-drop", true)]);
        assert_eq!(lines[0].0, Line::Apply("abcdef0123".to_string()));
        assert_eq!(lines[1].0, Line::Drop("abcdef0123".to_string()));
        assert!(stash_lines(&stash("abcdef0123", "x"), false).iter().all(|line| !line.3), "one thing is done at a time");
    }

    #[test]
    fn a_stash_that_clashes_is_told_as_a_stash_and_any_other_error_is_left_to_the_panel() {
        let apply = Do::StashApply("a".to_string());
        assert!(problem_words(&apply, &gitops::Error::Conflicts).is_some_and(|words| words.contains("clashes")));
        assert_eq!(problem_words(&Do::StashSave, &gitops::Error::Conflicts), None, "files in conflict stop a stash being made: the usual words are right");
        assert_eq!(problem_words(&apply, &gitops::Error::NotARepo), None);
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_depth_window_tests.rs"]
mod ship_depth_window_tests;

// The right button on the branch chip: `Copy name` (b3370).
#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_branch_name_window_tests.rs"]
mod ship_branch_name_window_tests;

// The button at the end of a row of Recent commits copies its whole hash.
#[cfg(all(test, feature = "offscreen"))]
#[path = "ship_recent_copy_tests.rs"]
mod ship_recent_copy_tests;
