use super::managers::ManagerLine;
use super::*;

impl Workspace {
    /// Opens the menu of a pane where the right button was pressed in it. The
    /// keyboard goes to it, to be given back when it is closed.
    pub(super) fn open_pane_menu(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu_of_pane(id, at, false, false, window, cx);
    }

    /// The same, with only the lines that carry the session in the pane on (fork, hand off) where `carry_only` is set: what the
    /// palette's "Hand Off This Session" opens.
    pub(super) fn open_pane_menu_of(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, carry_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu_of_pane(id, at, false, carry_only, window, cx);
    }

    fn open_menu_of_pane(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, own_only: bool, carry_only: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.note_focus(id, cx);
        let selected = self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).selection_text().is_some());
        let (ask, _) = self.who(cx);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        // What is done to the screen, then what is done to the pane itself: zoomed, moved to a tab, taken out to one.
        let items: Vec<(String, String, &'static str, PaneDo, bool)> = Self::pane_menu_items(selected, &ask)
            .into_iter()
            .filter(|_| !own_only && !carry_only)
            .map(|(label, key, shortcut, what, enabled)| (label, key.to_string(), shortcut, what, enabled))
            .chain(self.move_rows(id, cx).into_iter().filter(|_| !carry_only))
            .collect();
        // What carries the session on is not in the menu of the pane's own moves.
        let carry = if own_only { Vec::new() } else { self.carry_lines(id, cx) };
        // Chips of the pane's header that had no room in a narrow pane.
        let hidden_chips = if own_only || carry_only { Vec::new() } else { self.header_menu_rows(id, cx) };
        // The person's word that the agent in the pane leads the panes it started, and what is said to such an agent.
        let manager = if own_only || carry_only { Vec::new() } else { self.manager_lines(id, cx) };
        // A line sets the ask, and the rest of the screen, apart; and the first of the pane's own.
        let apart = |what: PaneDo| matches!(what, PaneDo::Ask | PaneDo::AskWhich | PaneDo::SelectAll);
        let own = |what: PaneDo| matches!(what, PaneDo::Zoom | PaneDo::MoveTo(_) | PaneDo::BreakOut);
        let popup = PopupMenu::build(window, cx, move |mut menu, _, _| {
            menu = menu.min_w(px(268.0));
            let (mut began, mut own_begun) = (false, false);
            for (label, key, shortcut, what, enabled) in items {
                let new_group = (apart(what) || (own(what) && !own_begun)) && began;
                (began, own_begun) = (true, own_begun || own(what));
                if new_group {
                    menu = menu.separator();
                }
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let keys = (!shortcut.is_empty()).then(|| shortcut.into());
                        let look = controls::MenuLook { keys, ..Default::default() };
                        let key = key.clone();
                        probe::named(controls::menu_line(label.clone(), look, enabled, theme), move || format!("pane-menu-{key}"))
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.pane_menu_do(what, id, window, cx)).ok();
                    }),
                );
            }
            for (ix, (label, key, what, enabled)) in hidden_chips.into_iter().enumerate() {
                if ix == 0 && began {
                    menu = menu.separator();
                }
                began = true;
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let key = key.clone();
                        probe::named(controls::menu_line(label.clone(), controls::MenuLook::default(), enabled, theme), move || format!("pane-menu-{key}"))
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.header_menu_do(what.clone(), id, window, cx)).ok();
                    }),
                );
            }
            // What carries the session of an agent on, apart from what is done with the screen.
            for (ix, (label, key, what)) in carry.into_iter().enumerate() {
                if ix == 0 && !carry_only {
                    menu = menu.separator();
                }
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let key = key.clone();
                        probe::named(controls::menu_line(label.clone(), controls::MenuLook::default(), true, theme), move || format!("pane-menu-{key}"))
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.carry_do(what, id, at, window, cx)).ok();
                    }),
                );
            }
            // Marking an agent as a manager, and briefing one.
            // A line that cannot be used (the server there is older than the managers) is greyed and says why when it is rested on.
            for (ix, ManagerLine { label, key, what, why_not }) in manager.into_iter().enumerate() {
                if ix == 0 {
                    menu = menu.separator();
                }
                let this = this.clone();
                menu = menu.item(
                    PopupMenuItem::element(move |_, _| {
                        let line = controls::menu_line(label.clone(), controls::MenuLook::default(), why_not.is_none(), theme).id(key);
                        let line = line.when_some(why_not, |line, why| line.tooltip(widgets::tip_with("Older Cursio server".to_string(), why.to_string(), theme)));
                        probe::named(line, move || format!("pane-menu-{key}"))
                    })
                    .disabled(why_not.is_some())
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.manager_do(what, id, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_pane_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.focus(&focus, cx);
        self.pane_menu_focus = Some(focus);
        self.pane_menu = Some(PaneMenu { pane: id, at: (f32::from(at.x), f32::from(at.y)), selected, ask, own_only, door: None, popup, _let_go: let_go });
        self.files_menu = None;
        self.mark_menu = None;
        cx.notify();
    }

    pub(super) fn close_pane_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane_menu.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// What the menu of a pane has, in the order it is shown: the label, the
    /// name the probes know it by, the keys that do the same, what it does, and
    /// whether it can be done now.
    pub(super) fn pane_menu_items(selected: bool, ask: &Who) -> Vec<(String, &'static str, &'static str, PaneDo, bool)> {
        let mut items = Vec::new();
        if selected {
            items.push(("Copy".to_string(), "copy", "\u{2318}C", PaneDo::Copy, true));
        }
        items.push(("Paste".to_string(), "paste", "\u{2318}V", PaneDo::Paste, true));
        // Which agent is asked: the one in front, the only one, or one that is picked from a list.
        match (ask, selected) {
            (Who::Here(name) | Who::One(name), true) => {
                items.push((format!("Ask {name} about this"), "ask", "\u{21e7}\u{2318}A", PaneDo::Ask, true));
            }
            (Who::Many, true) => {
                items.push(("Ask an agent about this\u{2026}".to_string(), "ask", "\u{21e7}\u{2318}A", PaneDo::AskWhich, true));
            }
            (_, selected) => {
                let label = if selected { "Ask an agent about this" } else { "Ask an agent about the selection" };
                items.push((label.to_string(), "ask", "\u{21e7}\u{2318}A", PaneDo::Ask, false));
            }
        }
        items.push(("Select all".to_string(), "select-all", "\u{2318}A", PaneDo::SelectAll, true));
        items.push(("Clear screen".to_string(), "clear", "\u{2318}K", PaneDo::Clear, true));
        items
    }

    /// Does what was picked in the menu of a pane, and closes the menu.
    pub(super) fn pane_menu_do(&mut self, what: PaneDo, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        let Some(view) = self.panes.get(&pane).map(|pane| pane.view.clone()) else {
            return;
        };
        match what {
            PaneDo::Copy => {
                view.update(cx, |view, cx| view.copy_selection(cx));
            }
            PaneDo::Paste => view.update(cx, |view, cx| view.paste_text(cx)),
            PaneDo::Ask | PaneDo::AskWhich => {
                self.ask_agent_in(pane, window, cx);
            }
            PaneDo::SelectAll => view.update(cx, |view, cx| view.select_everything(cx)),
            PaneDo::Clear => view.read(cx).terminal.read(cx).clear_screen(),
            PaneDo::Zoom => self.toggle_zoom(pane, window, cx),
            // Chosen from the menu, a move of the only pane of a tab is the asking for it: the line says the tab goes.
            PaneDo::MoveTo(tab) => self.move_pane_to_tab(pane, tab, true, window, cx),
            PaneDo::BreakOut => self.break_pane_out(pane, window, cx),
        }
        cx.notify();
    }

    // ---- what can be done with a file --------------------------------------

    /// Opens the menu of a file or a folder where it was asked for. The
    /// keyboard goes to it, to be given back when it is closed.
    pub(super) fn open_files_menu(&mut self, path: PathBuf, dir: bool, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let mark = self.files.tree.as_ref().and_then(|tree| tree.mark_of(&path));
        // The pane in front takes the name as it is. An agent that is not in front is another place it can go.
        let agent = match self.who(cx).0 {
            who @ (Who::One(_) | Who::Many) => who,
            _ => Who::Nobody,
        };
        let far = self.far.is_some();
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let door = self.editor_door_words().map(|(editor, title, _)| (editor, title));
        let items = Self::files_menu_items(dir, far, mark.is_some(), &agent, door.as_ref());
        // What running plugins offer to open the file with: a line each, `Open with NAME`, before the ones that copy its path.
        let openers = if dir { Vec::new() } else { plugins::openers_for(&self.plugins, &path.to_string_lossy()) };
        let popup = PopupMenu::build(window, cx, {
            let path = path.clone();
            move |mut menu, _, _| {
                menu = menu.min_w(px(252.0));
                for (label, key, what) in items {
                    if key == "copy" {
                        for line in plugins::open_with_items(&openers, &this, &path, theme) {
                            menu = menu.item(line);
                        }
                    }
                    let (this, path) = (this.clone(), path.clone());
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| {
                            probe::named(controls::menu_line(label.clone(), controls::MenuLook::default(), true, theme), {
                                let key = key.clone();
                                move || files_menu_probe(&key)
                            })
                        })
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.files_menu_do(what, path.clone(), window, cx)).ok();
                        }),
                    );
                }
                menu
            }
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_files_menu(window, cx));
        let focus = popup.focus_handle(cx);
        // When the press is over: the tree of the files takes the keyboard on a press that is on it, after the row has
        // had it, and the menu is to have it, for Esc and the arrows.
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        self.files_menu_focus = Some(focus);
        self.files_menu = Some(FilesMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.mark_menu = None;
        cx.notify();
    }

    pub(super) fn close_files_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_menu.take().is_some() {
            // The row the menu was of is outlined by the tree until its rows are made again.
            self.files.list_made = 0;
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// What the menu of a file has, in the order it is shown: the label, the
    /// name the probes know it by, and what it does.
    ///
    /// `door` is the editor that is chosen and what its entry says ("Open in Zed", "Open in Zed on devbox"): it comes next to
    /// "Show in Finder", for a file or a folder, here or on another computer, and takes the place of the entry of the same
    /// editor that opens a file of this Mac as the Mac does.
    pub(super) fn files_menu_items(
        dir: bool,
        far: bool,
        changed: bool,
        agent: &Who,
        door: Option<&(crate::editor::Editor, String)>,
    ) -> Vec<(String, String, FilesDo)> {
        let item = |label: &str, key: &str, what: FilesDo| (label.to_string(), key.to_string(), what);
        let door_item = door.map(|(_, title)| item(title, "open-editor", FilesDo::OpenInEditor(dir)));
        let mut items = vec![item("Put its name in the prompt", "mention", FilesDo::Mention)];
        match agent {
            Who::One(name) => {
                items.push((format!("Put its name in {name}\u{2019}s prompt"), "mention-agent".to_string(), FilesDo::MentionAgent));
            }
            Who::Many => {
                items.push(item("Put its name in an agent\u{2019}s prompt\u{2026}", "mention-agent", FilesDo::MentionAgent));
            }
            Who::Here(_) | Who::Nobody => {}
        }
        if !dir && changed {
            items.push(item("Show what changed", "diff", FilesDo::Diff));
        }
        if far {
            // What is on another computer is not for the Finder or the apps of this Mac: a file of it is brought here first.
            if dir {
                items.push(item("Open a tab here", "tab", FilesDo::Tab));
            } else {
                items.push(item("Download\u{2026}", "download", FilesDo::Download));
            }
            items.extend(door_item);
        } else if dir {
            items.push(item("Open a tab here", "tab", FilesDo::Tab));
            items.push(item("Show in Finder", "show", FilesDo::Show));
            items.extend(door_item);
        } else {
            items.push(item("Show in Finder", "show", FilesDo::Show));
            items.push(item("Open", "open", FilesDo::Open));
            items.extend(door_item);
            for editor in files::editors() {
                // The editor that has its own entry above is not offered twice.
                if door.is_some_and(|(chosen, _)| crate::editor::Editor::from_word(editor.app) == Some(*chosen)) {
                    continue;
                }
                items.push((format!("Open in {}", editor.name), format!("edit-{}", probe::slug(editor.name, || "editor".into())), FilesDo::Edit(editor.app)));
            }
        }
        items.push(item("Copy path", "copy", FilesDo::CopyPath));
        items.push(item("Copy path from the project", "copy-relative", FilesDo::CopyRelative));
        items
    }

    /// Does what was picked in the menu of a file, and closes the menu.
    fn files_menu_do(&mut self, what: FilesDo, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.files_menu = None;
        self.focus_current(window, cx);
        match what {
            FilesDo::Mention => self.mention_path(&path, window, cx),
            FilesDo::MentionAgent => {
                self.send_to_agent(Send::Mention(path), window, cx);
            }
            FilesDo::Tab => self.open_tab(Some(path), None, window, cx),
            FilesDo::Diff => self.show_changes(&path, window, cx),
            FilesDo::Show => files::open(&path, files::Open::Show),
            FilesDo::Open => files::open(&path, files::Open::Default),
            FilesDo::Edit(app) => files::open(&path, files::Open::With(app)),
            // A file is opened at its first line.
            FilesDo::OpenInEditor(dir) => self.open_in_editor(crate::editor::Which::Chosen, path.clone(), (!dir).then_some(1), cx),
            FilesDo::CopyPath | FilesDo::CopyRelative => {
                let text = match (what, self.files.tree.as_ref()) {
                    (FilesDo::CopyRelative, Some(tree)) => {
                        path.strip_prefix(tree.root()).unwrap_or(&path).to_string_lossy().into_owned()
                    }
                    _ => path.to_string_lossy().into_owned(),
                };
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.say(id, "Copied".to_string(), false, cx);
                }
            }
            // The settings are where the computers are, and the sheet that sends and fetches files is theirs.
            FilesDo::Download => self.computer_do(crate::settings_ui::Computing::Download(path.to_string_lossy().into_owned()), cx),
        }
        cx.notify();
    }

    /// A tab in the project that shows what changed in a file, as git says it
    /// (what is new to git is shown against nothing).
    pub(super) fn show_changes(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let Some(mark) = tree.mark_of(path) else { return };
        let root = tree.root().to_path_buf();
        let inside = path.strip_prefix(&root).unwrap_or(path).to_string_lossy();
        let Some(line) = changes_line(&inside, mark == files::Mark::Untracked) else {
            self.say_here(crate::view::NOT_TYPED.to_string(), true, cx);
            return;
        };
        self.open_tab(Some(root), Some(line), window, cx);
    }

    /// Asks git what has changed in the project that is shown, here or over
    /// there, out of the way of the window. Not while it is being asked, and
    /// not more often than it is worth: a big project takes git a while.
    pub(super) fn ask_changes(&mut self, cx: &mut Context<Self>) {
        self.ask_changes_when(false, cx);
    }

    /// The same for what was seen to change (see `card_woken`): not held back to once in a few seconds, since it
    /// is not a look to see whether anything did, but still not while git is at it, and not before it has been left
    /// three times as long as the last asking took. What is wanted while it cannot be is asked when it can.
    pub(super) fn ask_changes_now(&mut self, cx: &mut Context<Self>) {
        self.ask_changes_when(true, cx);
    }

    fn ask_changes_when(&mut self, seen: bool, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        if self.files.changing.is_some() {
            // It changed while git was looking, so what git says may be from before it: once more when it has said.
            self.files.changes_again |= seen;
            return;
        }
        let far = match (&self.machine, &self.far) {
            (Some(_), Some(far)) => Some(far.clone()),
            (Some(_), None) => return,
            (None, _) => None,
        };
        let floor = if seen { Duration::ZERO } else { CHANGES_EVERY };
        let held = changes_held(floor, self.files.changes_took, self.files.changes_at.map(|at| at.elapsed()));
        if !held.is_zero() {
            if seen {
                self.files.changes_again = true;
                if self.files.changes_retry.is_none() {
                    self.files.changes_retry = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(held).await;
                        let _ = this.update(cx, |this, cx| {
                            this.files.changes_retry = None;
                            if this.files.changes_again {
                                this.ask_changes_now(cx);
                            }
                        });
                    }));
                }
            }
            return;
        }
        self.files.changes_again = false;
        self.files.changes_at = Some(Instant::now());
        let root = tree.root().to_path_buf();
        self.files.changing = Some(cx.spawn(async move |this, cx| {
            let started = Instant::now();
            let asked = root.clone();
            let said = cx
                .background_executor()
                .spawn(async move {
                    match far {
                        Some(far) => far.ask(Question::Status { root: far::text_of(&asked) }).map(|told| told.changes),
                        None => crate::disk::status(&asked),
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.files.changing = None;
                this.files.changes_took = started.elapsed();
                this.changes_came(&root, said, cx);
                if this.files.changes_again {
                    this.ask_changes_now(cx);
                }
            });
        }));
    }

    /// Git said what has changed. Where it could not say, what was known stays.
    fn changes_came(&mut self, root: &Path, said: Result<Vec<crate::disk::Change>, String>, cx: &mut Context<Self>) {
        let Some(tree) = self.files.tree.as_mut() else { return };
        if tree.root() != root {
            // The pane went to another project while git was at the one that it was asked of, and what was asked for the
            // new one then was not, as git was busy: it is asked now, when git has said (see `ask_changes_when`).
            self.files.changes_again = true;
            return;
        }
        let news = match said {
            Ok(list) => tree.set_changes(list),
            Err(_) => false,
        };
        // Only the changed ones were listed, and none are left: the tree is what there is to see.
        if !tree.has_changes() {
            self.files.changed_only = false;
        }
        if news {
            cx.notify();
        }
        // What was woken for is looked at again now that the list is as git says: a change that is looked at, and the
        // counts of the lines.
        self.card_catch_up(cx);
    }
}

/// The name a script knows an entry of the menu of a file by: `files-menu-` and its key, except that the entry that opens the
/// file or the folder in an editor is `files-open-editor`.
pub(super) fn files_menu_probe(key: &str) -> String {
    if key == "open-editor" {
        "files-open-editor".to_string()
    } else {
        format!("files-menu-{key}")
    }
}

/// How much longer git is to be left alone, when it was last asked `since` ago: the shortest wait there is between two
/// askings (`floor`), or three times as long as the last one took, whichever is more, so that a project that is big
/// does not keep git busy. Nothing when it was never asked.
fn changes_held(floor: Duration, took: Duration, since: Option<Duration>) -> Duration {
    match since {
        Some(since) => floor.max(took * 3).saturating_sub(since),
        None => Duration::ZERO,
    }
}

/// What is typed into the shell of the tab that shows what changed in a file (its path from the project's folder), with the line
/// break that sends it: git's diff of it against the last commit, or against nothing for a file that git does not know yet. None
/// when the name holds a control character (see `view::shell_quote`): nothing is typed for it.
fn changes_line(inside: &str, untracked: bool) -> Option<String> {
    let inside = crate::view::shell_quote(inside)?;
    Some(if untracked { format!("git diff --no-index -- /dev/null {inside}\r") } else { format!("git diff HEAD -- {inside}\r") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_shows_a_change_is_typed_for_a_name_that_is_quoted_and_is_not_typed_for_one_with_a_control_character() {
        assert_eq!(changes_line("src/a.rs", false).as_deref(), Some("git diff HEAD -- src/a.rs\r"));
        assert_eq!(changes_line("my notes/it's.txt", false).as_deref(), Some("git diff HEAD -- 'my notes/it'\\''s.txt'\r"));
        assert_eq!(changes_line("new.txt", true).as_deref(), Some("git diff --no-index -- /dev/null new.txt\r"));
        for name in ["a\nb", "a\rb", "a\u{3}b", "\u{1b}[2J", "a\u{7f}", "x y\u{15}"] {
            assert_eq!(changes_line(name, false), None, "{name:?}");
            assert_eq!(changes_line(name, true), None, "{name:?}");
        }
    }

    #[test]
    fn git_is_left_alone_for_three_times_what_the_last_asking_took_and_never_less_than_the_floor() {
        let secs = Duration::from_secs;
        let millis = Duration::from_millis;
        // Never asked: now.
        assert_eq!(changes_held(secs(4), millis(30), None), Duration::ZERO);
        // The timer's look: not before four seconds, whatever was quick.
        assert_eq!(changes_held(secs(4), millis(30), Some(secs(1))), secs(3));
        assert_eq!(changes_held(secs(4), millis(30), Some(secs(4))), Duration::ZERO);
        // What was seen to change: not held to four seconds, but a slow git is left three times as long.
        assert_eq!(changes_held(Duration::ZERO, millis(30), Some(millis(10))), millis(80));
        assert_eq!(changes_held(Duration::ZERO, millis(30), Some(millis(500))), Duration::ZERO);
        assert_eq!(changes_held(Duration::ZERO, secs(2), Some(secs(2))), secs(4));
        // A slow one holds the timer's look as well: three times 3 s is more than the floor.
        assert_eq!(changes_held(secs(4), secs(3), Some(secs(3))), secs(6));
    }
}
