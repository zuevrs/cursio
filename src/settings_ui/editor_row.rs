//! The "Editor" row of the Projects page: which of Cursor, Zed and VS Code "Open in Editor" means, in the palette, in the menu of
//! the Files panel and in the head of a file. The ones that are not installed are there, greyed, and say so; when none is
//! installed there is nothing to pick, so the row has no control and says what to install.

use super::*;
use crate::editor::{self, Editor};

/// What the Editor row says when none of the three is installed: it has nothing to pick from, so this line stands where a control
/// would, and tells what to do.
pub(super) const NO_EDITOR: &str = "No editor found. Install VS Code, Cursor or Zed.";

/// The words that find the row, which it does not say itself.
const EDITOR_WORDS: &str = "editor open in cursor zed vs code vscode ide folder file project ssh remote computer";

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

impl SettingsView {
    /// The row, and under it, at the width of the page and not in the column of the row's words, what a project on another computer
    /// needs. The row is the three, as words in a pill. The one that is lit is the one that is chosen, or, when none is named, the one
    /// that is taken (the first that is installed); what the config names that is none of the three (an app or a program of a terminal,
    /// as the head of a file still takes) lights none. An editor that is not installed cannot be picked. With none installed the row
    /// has no control at all (`NO_EDITOR`).
    pub(super) fn editor_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let found = editor::found();
        if let Stands::Line(said) = stands(&found) {
            let line = Some((SharedString::from(said), self.theme.text_dim));
            let nothing = named(div().flex_none(), || "editor-none".to_string());
            return vec![self.row_told("Editor", line, EDITOR_WORDS, nothing), Item::About(editor::REMOTE_LINE)];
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
        vec![self.row("Editor", "", EDITOR_WORDS, control), Item::About(editor::REMOTE_LINE)]
    }

    /// What the Editor row stands at, for a script: that none is installed, or which are and which is lit.
    pub(super) fn editor_describe(&self) -> String {
        let found = editor::found();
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
