//! The "Editor" row of the Projects page: which of Cursor, Zed and VS Code "Open in Editor" means, in the palette, in the menu of
//! the Files panel and in the head of a file. The ones that are not installed are there, greyed, and say so; when none is
//! installed there is nothing to pick, so the row has no control and says what to install. Under its name it says what it is for
//! (the calm Projects page), and the line about a project on another computer comes under it only where the config has a computer.

use super::*;
use crate::editor::{self, Editor};

/// What the Editor row says when none of the three is installed: it has nothing to pick from, so this line stands where a control
/// would, and tells what to do.
pub(super) const NO_EDITOR: &str = "No editor found. Install VS Code, Cursor or Zed.";

/// What the row says under its name when there is something to pick: what the choice is for.
pub(super) const EDITOR_SAYS: &str = "Open in Editor uses this one.";

/// The words that find the row, which it does not say itself.
pub(super) const EDITOR_WORDS: &str = "editor open in cursor zed vs code vscode ide folder file project ssh remote computer";

/// What the row has where its control is: the three to pick from, or, with none installed, only the line that says what to do.
#[derive(Debug, PartialEq, Eq)]
enum Stands {
    Pick,
    Line(&'static str),
}

/// What the Editor row stands at, given the editors that are installed: a control that picks is only for a row that has something to pick.
fn stands(found: &[editor::Found]) -> Stands {
    if found.is_empty() { Stands::Line(NO_EDITOR) } else { Stands::Pick }
}

/// The editors that are installed, as the row asks. A test says its own (`set_test_editors`): which editors a Mac has is whose Mac it is
/// (a runner has none that the `PATH` finds), the row is its three or one line by that, and a test of the page must not depend on it.
fn found_now() -> Vec<editor::Found> {
    #[cfg(test)]
    if let Some(found) = TEST_EDITORS.with(|slot| slot.borrow().clone()) {
        return found;
    }
    editor::found()
}

#[cfg(test)]
thread_local! {
    static TEST_EDITORS: std::cell::RefCell<Option<Vec<editor::Found>>> = const { std::cell::RefCell::new(None) };
}

/// What `found_now` says for the test that is running, instead of what the Mac says (none: ask the Mac).
#[cfg(test)]
pub(super) fn set_test_editors(found: Option<Vec<editor::Found>>) {
    TEST_EDITORS.with(|slot| *slot.borrow_mut() = found);
}

/// What the row says under its name: what to install when there is nothing to pick, and what the choice is for when there is. The
/// table a search reads says the same words (it builds no control), so both ask here.
pub(super) fn editor_detail() -> &'static str {
    match stands(&found_now()) {
        Stands::Line(said) => said,
        Stands::Pick => EDITOR_SAYS,
    }
}

impl SettingsView {
    /// The row, and under it, at the width of the page and not in the column of the row's words, what a project on another computer
    /// needs, said only where the config names a computer (with none it is a line about nothing the person has). The row is the three, as words in a pill. The one that is lit is the one that is chosen, or, when none is named, the one
    /// that is taken (the first that is installed); what the config names that is none of the three (an app or a program of a terminal,
    /// as the head of a file still takes) lights none. An editor that is not installed cannot be picked. With none installed the row
    /// has no control at all (`NO_EDITOR`).
    pub(super) fn editor_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let found = found_now();
        let remote = (!self.config.machines.is_empty()).then_some(Item::About(editor::REMOTE_LINE));
        if let Stands::Line(said) = stands(&found) {
            let line = Some((SharedString::from(said), self.theme.text_dim));
            let nothing = named(div().flex_none(), || "editor-none".to_string());
            return std::iter::once(self.row_told("Editor", line, EDITOR_WORDS, nothing)).chain(remote).collect();
        }
        let installed: Vec<bool> = Editor::ALL.iter().map(|editor| found.iter().any(|have| have.editor == *editor)).collect();
        let lit = match self.config.editor.as_deref() {
            Some(word) => Editor::from_word(word),
            None => found.first().map(|have| have.editor),
        };
        let theme = self.theme;
        let tabs = Editor::ALL.iter().zip(installed.clone()).map(|(editor, here)| {
            let slug = probe::slug(editor.name(), || editor.word().to_string());
            let tab = Tab::new().label(editor.name()).disabled(!here).when(!here, |tab| {
                tab.suffix(div().text_size(px(11.0)).text_color(theme.text_faint).child("Not found"))
            });
            named(tab, move || format!("editor-{slug}"))
        });
        let lit_at = lit.and_then(|lit| Editor::ALL.iter().position(|editor| *editor == lit));
        let (installed_keys, installed_click) = (installed.clone(), installed);
        let bar = TabBar::new("editor")
            .segmented()
            .with_size(Size::Small)
            .when_some(lit_at, |bar, at| bar.selected_index(at))
            .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                if let Some(editor) = Editor::ALL.get(*ix).filter(|_| installed_click.get(*ix).copied().unwrap_or(false)) {
                    this.pick(Pick::Editor(editor.word().to_string()), cx);
                }
            }))
            .children(tabs);
        // One stop of the Tab key for the row, and the arrows go by the one rule (`controls::walk`), over the editors that are not found.
        let control = div().flex_none().child(self.stop_of(
            "editor",
            controls::RADIUS_CARD,
            move |this, event, _, cx| {
                let key = event.keystroke.key.as_str();
                let Some(mut to) = keys::choice_key(key, lit_at.unwrap_or(0), Editor::ALL.len(), event.is_held) else { return false };
                for _ in 0..Editor::ALL.len() {
                    if installed_keys.get(to).copied().unwrap_or(false) {
                        break;
                    }
                    match keys::choice_key(key, to, Editor::ALL.len(), event.is_held) {
                        Some(next) if next != to => to = next,
                        _ => return true,
                    }
                }
                if let Some(editor) = Editor::ALL.get(to).filter(|_| Some(to) != lit_at && installed_keys.get(to).copied().unwrap_or(false)) {
                    this.pick(Pick::Editor(editor.word().to_string()), cx);
                }
                true
            },
            bar,
            cx,
        ));
        std::iter::once(self.row("Editor", EDITOR_SAYS, EDITOR_WORDS, control)).chain(remote).collect()
    }

    /// What the Editor row stands at, for a script: that none is installed, or which are and which is lit.
    pub(super) fn editor_describe(&self) -> String {
        let found = found_now();
        if found.is_empty() {
            return "  editor: none found\n".to_string();
        }
        let names: Vec<&str> = found.iter().map(|have| have.editor.name()).collect();
        let lit = match self.config.editor.as_deref() {
            Some(word) => Editor::from_word(word),
            None => found.first().map(|have| have.editor),
        };
        format!("  editor: found {}; lit {}\n", names.join(", "), lit.map_or("none", |editor| editor.name()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_row_with_none_installed_has_no_control_and_says_what_to_install_in_one_line() {
        assert_eq!(stands(&[]), Stands::Line("No editor found. Install VS Code, Cursor or Zed."));
        let one = [editor::Found { editor: Editor::Zed, launcher: "/usr/local/bin/zed".into() }];
        assert_eq!(stands(&one), Stands::Pick, "one that is installed is something to pick");
        // The line names the three that the control would have offered, and nothing else is on it.
        for editor in Editor::ALL {
            assert!(NO_EDITOR.contains(editor.name()), "{NO_EDITOR} does not name {}", editor.name());
        }
        assert!(!NO_EDITOR.contains('\n') && !NO_EDITOR.contains("ssh"), "the ssh help is a line of its own, under the row");
    }
}
