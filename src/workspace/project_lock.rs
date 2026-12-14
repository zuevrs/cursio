//! The lock of a project (`build75`, b252; Tern's "Lock session"): every tab of a locked project is closed as a pinned tab is, with ONE ask
//! first ("Close locked tab? Close it again to confirm"). It is no refusal: the same press again, after the pause to read it, closes.
//!
//! The person sets it in the menu that a right click opens on the project's name (the chip in the bar, the group's name in the sidebar)
//! and in the palette. It is kept for the project's folder (`State::locked`) whether or not a tab of the project is open, and shown by a
//! small padlock beside the project's name in the chip and in the group. Nothing else about the project changes.

use super::*;
use super::tab_ops::Held;

/// The row of the project's menu: what pressing it does now.
pub(super) fn row_words(locked: bool) -> &'static str {
    if locked { tr!("Unlock tabs") } else { tr!("Lock tabs") }
}

/// What the window says when the lock of a project was set or taken off: the one line that tells what a lock is.
pub(super) fn said_when(name: &str, locked: bool) -> String {
    if locked {
        tr_f!("Locked {name}: its tabs ask before they close", name = name)
    } else {
        tr_f!("Unlocked {name}: its tabs close as any tab does", name = name)
    }
}

/// What a close of several tabs at once asks (Close Other Tabs, Close Tabs Below) when `locked` of the `total` that would close are of a
/// locked project and no agent in them is busy; nothing when none is. The ask is one for the lot: the same press again closes them all.
pub(super) fn bulk_asks(locked: usize, total: usize) -> Option<String> {
    match (locked, total) {
        (0, _) => None,
        (locked, total) if locked >= total => Some(tr_n!(total, "Close {n} locked tab? Do it again to confirm", "Close {n} locked tabs? Do it again to confirm")),
        // Two or more tabs here: some of them are locked, and the tabs are counted once, in the first number.
        (locked, total) => Some(tr_n!(total, "Close {n} tab, {locked} of them locked? Do it again to confirm", "Close {n} tabs, {locked} of them locked? Do it again to confirm", locked = locked)),
    }
}

/// What closing all the tabs of a project asks, once: how many it holds, and, for a locked project, that it is locked.
pub(super) fn project_asks(count: usize, name: &str, locked: bool) -> String {
    if locked {
        tr_n!(count, "Close the {n} tabs of {name}? They are locked. Do it again to confirm", "Close the {n} tabs of {name}? They are locked. Do it again to confirm", name = name)
    } else {
        tr_n!(count, "Close the {n} tabs of {name}? Do it again to confirm", "Close the {n} tabs of {name}? Do it again to confirm", name = name)
    }
}

/// The locks that stand: a project whose folder is gone (it was removed, or renamed, and the name that was locked has nothing behind it) takes
/// its lock with it. `there` says whether a folder is there.
pub(super) fn kept(saved: &[PathBuf], there: impl Fn(&Path) -> bool) -> HashSet<PathBuf> {
    saved.iter().filter(|root| there(root)).cloned().collect()
}

impl Workspace {
    /// Whether the project with this root is locked.
    pub(super) fn is_project_locked(&self, root: &Path) -> bool {
        self.locked.contains(root)
    }

    /// Whether the tab is of a locked project: the one it is grouped under (`tab_group`), which is the group the sidebar draws it in.
    pub(super) fn is_locked(&self, tab: &Tab) -> bool {
        self.tab_group(tab).is_some_and(|root| self.locked.contains(root))
    }

    /// What keeps the tab from closing on one press when no agent in it is busy: its pin first, else the lock of its project.
    pub(super) fn held_of(&self, tab: &Tab) -> Held {
        if tab.pinned {
            Held::Pinned
        } else if self.is_locked(tab) {
            Held::Locked
        } else {
            Held::Free
        }
    }

    /// The locks as they are written down: in order, so that the same locks are the same file.
    pub(super) fn locked_saved(&self) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = self.locked.iter().cloned().collect();
        roots.sort();
        roots
    }

    /// Lets go of the locks of the folders that are gone, on this Mac (a Computer's folders cannot be looked at from here).
    ///
    /// The folders are asked of the disk together, on a thread of its own and waited for a blink (`stuck_disk`), when the layout is written: a folder on a mount that does not answer is not known to be gone, so its
    /// lock stays for this write.
    pub(super) fn drop_gone_locks(&mut self) {
        if self.machine.is_some() {
            return;
        }
        let roots: Vec<PathBuf> = self.locked.iter().cloned().collect();
        let Some(there) = crate::stuck_disk::dirs_among("layout", &roots) else { return };
        let gone: HashSet<PathBuf> = roots.into_iter().zip(there).filter(|(_, there)| !there).map(|(root, _)| root).collect();
        if !gone.is_empty() {
            self.locked.retain(|root| !gone.contains(root));
        }
    }

    /// Locks the project with this root, or takes its lock off. A question that was open (a tab asked to close) is not the answer to what
    /// the tab is now, so it is let go. False when the project was in that state already.
    pub(super) fn set_project_locked(&mut self, root: PathBuf, locked: bool, cx: &mut Context<Self>) -> bool {
        let changed = if locked { self.locked.insert(root) } else { self.locked.remove(&root) };
        if changed {
            self.question_over(cx);
            self.closing_project.forget();
            self.touch(cx);
            cx.notify();
        }
        changed
    }

    /// The palette's Lock Project Tabs and Unlock Project Tabs: the project the tab in front is grouped under, as the other commands of a
    /// project take it.
    pub(super) fn lock_front_project(&mut self, lock: bool, cx: &mut Context<Self>) {
        let Some(root) = self.tab_root_at(self.active) else {
            self.say_here(tr!("This tab is not in a project: there is nothing to lock").to_string(), true, cx);
            return;
        };
        let name = self.config.project_label(&root);
        self.set_project_locked(root, lock, cx);
        self.say_here(said_when(&name, lock), false, cx);
    }

    /// Opens the menu of a project where it was asked for (a right click on its name): a row to lock its tabs or to unlock them, and a row of
    /// colours to give it one (`project_colour.rs`).
    pub(super) fn open_project_menu(&mut self, root: PathBuf, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let locked = self.is_project_locked(&root);
        let colour = self.project_colour(&root);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |menu, _, _| {
            let (this, root) = (this.clone(), root.clone());
            let (colour_this, colour_root) = (this.clone(), root.clone());
            let (row_this, row_root) = (this.clone(), root.clone());
            menu.min_w(px(236.0))
                .item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(assets::LOCK), ..Default::default() };
                        probe::named(controls::menu_line(row_words(locked), look, true, theme), || "project-menu-lock".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        let root = root.clone();
                        this.update(cx, |this, cx| this.project_menu_do(root, window, cx)).ok();
                    }),
                )
                // The swatches take their own presses; the row itself, reached with the keys of the menu, gives the next colour.
                .item(
                    crate::controls::menu_item(move |_, _| {
                        probe::named(Self::project_colour_row(colour_root.clone(), colour, theme, colour_this.clone()), || "project-menu-colour".to_string())
                    })
                    .on_click(move |_, window, cx| {
                        let root = row_root.clone();
                        let next = project_colour::next_after(colour);
                        row_this.update(cx, |this, cx| this.project_colour_pick(root, next, window, cx)).ok();
                    }),
                )
        });
        self.show_tab_menu("project-menu", None, at, popup, window, cx);
    }

    /// The row of the project's menu was picked: the menu goes, and the lock is turned the other way.
    pub(super) fn project_menu_do(&mut self, root: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let (name, lock) = (self.config.project_label(&root), !self.is_project_locked(&root));
        if self.set_project_locked(root, lock, cx) {
            self.say_here(said_when(&name, lock), false, cx);
        }
        cx.notify();
    }
}

// What the third slice of the Workspace files says in the language of the window (`i18n_workspace_c`): a counted noun, a sentence with a hole and a text that a `const` keeps,
// and that no name that a machine reads is behind the language.
#[cfg(test)]
#[path = "language_c_tests.rs"]
mod language_c_tests;
