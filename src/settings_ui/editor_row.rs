//! The "Editor" row of the Projects page: which of Cursor, Zed and VS Code "Open in Editor" means, in the palette, in the menu of
//! the Files panel and in the head of a file. The ones that are not installed are there, greyed, and say so.

use super::*;
use crate::editor::{self, Editor};

impl SettingsView {
    /// The three, as words in a pill. The one that is lit is the one that is chosen, or, when none is named, the one that is
    /// taken (the first that is installed); what the config names that is none of the three (an app or a program of a terminal,
    /// as the head of a file still takes) lights none. An editor that is not installed cannot be picked.
    pub(super) fn editor_item(&self, cx: &mut Context<Self>) -> Item {
        let found = editor::found();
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
        let control = div().flex_none().child(
            TabBar::new("editor")
                .segmented()
                .with_size(Size::Small)
                .when_some(lit.and_then(|lit| Editor::ALL.iter().position(|editor| *editor == lit)), |bar, at| bar.selected_index(at))
                .on_click(cx.listener(move |this, ix: &usize, _, cx| {
                    if let Some(editor) = Editor::ALL.get(*ix).filter(|_| installed.get(*ix).copied().unwrap_or(false)) {
                        this.pick(Pick::Editor(editor.word().to_string()), cx);
                    }
                }))
                .children(tabs),
        );
        self.row("Editor", editor::REMOTE_LINE, "editor open in cursor zed vs code vscode ide folder file project ssh remote computer", control)
    }
}
