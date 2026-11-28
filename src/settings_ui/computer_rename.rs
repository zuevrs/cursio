//! Calling a computer of the list by another name (`Rename` under its line, once the line is pressed open): the box takes the new name, Return or `Save` makes the change and Escape leaves the name as it
//! was. The change is `Pick::RenameMachine`: the file follows (the entry, its forwards, the schedules that run on it and its place in the order), and the window that has the computer open opens it
//! again under the new name, with the layout it had.

use super::computers::{NAME_TAKEN, Refused, UNDER_NAME, cut_name};
use super::*;

/// Why a computer that something is running on keeps its name for now.
const BUSY: &str = tr_const!("Wait until it is done, then rename it");

/// What the box of a computer makes of what was typed in it: the new name; `None` where there is nothing to change (nothing was typed, or it is the name the computer has); or why the name is
/// not taken (`NAME_TAKEN`: another computer has it, in whatever letters, and a space is a dash to the file, as it is to every other change that names a computer).
pub(super) fn machine_to_rename(from: &str, typed: &str, existing: &[MachineConfig]) -> Result<Option<String>, Refused> {
    let word = |text: &str| crate::fold::lower(&text.split_whitespace().collect::<Vec<_>>().join("-"));
    let name = cut_name(typed.trim());
    if name.is_empty() || name == from {
        return Ok(None);
    }
    if existing.iter().any(|one| one.name != from && word(&one.name) == word(&name)) {
        return Err(Refused { note: tr!(NAME_TAKEN).to_string(), name_made: false });
    }
    Ok(Some(name))
}

impl SettingsView {
    /// `Rename` under a line: the box opens with the name the computer has, and the keyboard is in it. Pressed again, the box closes.
    pub(super) fn toggle_renaming(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.computers.renaming.as_deref() == Some(name) {
            self.stop_renaming(window, cx);
            return;
        }
        self.computers.renaming = Some(name.to_string());
        self.computers.rename_note = None;
        let field = self.computers.rename.clone();
        field.update(cx, |field, cx| field.preset(name, window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The box is closed and empty, and the keyboard is back on the page.
    pub(super) fn stop_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.computers.renaming = None;
        self.computers.rename_note = None;
        self.computers.rename.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Return in the box, or `Save`: the name that was typed is taken, or the box says why it is not.
    pub(super) fn rename_machine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.computers.renaming.clone() else { return };
        let typed = self.computers.rename.read(cx).text().to_string();
        match machine_to_rename(&from, &typed, &self.config.machines) {
            Ok(None) => self.stop_renaming(window, cx),
            Err(refused) => {
                self.computers.rename_note = Some(refused.note);
                cx.notify();
            }
            Ok(Some(to)) => {
                if self.computers.is_busy(&from) {
                    self.computers.rename_note = Some(tr!(BUSY).to_string());
                    cx.notify();
                    return;
                }
                self.stop_renaming(window, cx);
                self.machine_renamed(&from, &to);
                self.pick(Pick::RenameMachine { from, to }, cx);
            }
        }
    }

    /// What the window keeps of a computer by its name (how it answered, what it was told of its builds, its line pressed open) goes under the new name.
    fn machine_renamed(&mut self, from: &str, to: &str) {
        fn moved<V>(map: &mut HashMap<String, V>, from: &str, to: &str) {
            if let Some(kept) = map.remove(from) {
                map.insert(to.to_string(), kept);
            }
        }
        moved(&mut self.standing, from, to);
        moved(&mut self.builds, from, to);
        moved(&mut self.there, from, to);
        moved(&mut self.there_said, from, to);
        if self.agents_there.as_deref() == Some(from) {
            self.agents_there = Some(to.to_string());
        }
        if self.connecting.as_deref() == Some(from) {
            self.connecting = Some(to.to_string());
        }
        self.computers.renamed(from, to);
    }

    /// The box under the line of the computer that is being renamed, with the one sentence that says why a name is not taken under it.
    pub(super) fn rename_row(&self, ix: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .flex()
            .flex_col()
            .pl(px(UNDER_NAME))
            .pr(px(controls::MD))
            .pb(px(controls::SM))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(self.text_box("rename-name", &self.computers.rename, self.computers.rename_note.is_some(), window, cx).flex_1())
                    .child(named(
                        widgets::button(("rename-save", ix), tr!("Save"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.rename_machine(window, cx))),
                        move || format!("rename-save-{ix}"),
                    )),
            )
            .child(named(self.note_under_field(self.computers.rename_note.clone().map(SharedString::from)), move || format!("rename-note-{ix}")))
    }
}
