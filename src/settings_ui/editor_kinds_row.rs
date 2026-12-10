//! The fold "Editor for a kind of file" of the Projects page (`[editor_kinds]`, pack_wv_set_rest_a item 4): which program opens a Rust file, a Python file, a Markdown file, where the one
//! editor of the row above is not the one a person wants for every kind. It stands after the rows of the page (the Files panel's and the Worktrees'), not in the middle of them, as a fold that is shut while no kind is named (the one
//! editor opens every file, as it always did) and open by itself once one is (`advanced_set`). Each kind has a choice of its own: `Same as Editor` and each editor that is installed, as
//! the Editor row has them; an editor that the file names for a kind and is not here is told under the kind's name, and the one editor opens the file. A folder and a file of no kind
//! here are never asked about: they open in the one editor. What the choice does to a door is `editor::choose` (the kind of the file travels in `editor::Ask`).

use super::editor_row::{choices, found_now, lit_of, word_of_choice};
use super::*;
use crate::editor::{self, FileKind, Word};

/// The name of the fold to the scripts and to `advanced_set`: `settings-advanced-editor-kinds`.
pub(super) const ADVANCED_KINDS: &str = "editor-kinds";

/// The title of the fold and the words under it.
pub(super) const KINDS_TITLE: &str = tr_const!("Editor for a kind of file");
pub(super) const KINDS_ABOUT: &str = tr_const!("A kind of file may open in an editor of its own");

/// What the choice that leaves a kind to the one editor is called.
const SAME: &str = tr_const!("Same as Editor");

/// What a select of a kind is called to the scripts: the chip is `select-NAME` and each of its rows `NAME-WORD`.
fn select_name(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Rust => "editor-kind-rust",
        FileKind::Python => "editor-kind-python",
        FileKind::Script => "editor-kind-script",
        FileKind::Go => "editor-kind-go",
        FileKind::Jvm => "editor-kind-jvm",
        FileKind::Swift => "editor-kind-swift",
        FileKind::C => "editor-kind-c",
        FileKind::Markdown => "editor-kind-markdown",
    }
}

/// The words that find the row of a kind besides its name: what the kind is, as a person who looks for it says it.
fn kind_words(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Rust => "rust rs cargo editor for a kind of file opens in",
        FileKind::Python => "python py pyi editor for a kind of file opens in",
        FileKind::Script => "javascript typescript js ts jsx tsx node editor for a kind of file opens in",
        FileKind::Go => "go golang editor for a kind of file opens in",
        FileKind::Jvm => "java kotlin scala gradle jvm editor for a kind of file opens in",
        FileKind::Swift => "swift xcode editor for a kind of file opens in",
        FileKind::C => "c cpp cplusplus header objective editor for a kind of file opens in",
        FileKind::Markdown => "markdown md mdx docs readme editor for a kind of file opens in",
    }
}

impl SettingsView {
    /// What stands under the name of a kind: nothing while the file names no editor for it or names one that is here (the choice says which); where it names one that is not installed
    /// (the file came from another Mac, or the editor was taken off) or a word that is no editor's, that and who opens the kind then.
    fn editor_kind_line(&self, kind: FileKind, found: &[editor::Found]) -> Option<String> {
        let word = kind.word_in(&self.config.editor_kinds);
        match editor::word_of(word) {
            Word::Named(named) if !found.iter().any(|have| have.editor == named) => {
                Some(tr_f!("{} is not installed here; the Editor above opens these files", named.name()))
            }
            Word::Other => Some(tr_f!("\u{201c}{}\u{201d} is not one of these editors; the Editor above opens these files", word.unwrap_or_default().trim())),
            Word::Named(_) | Word::Auto => None,
        }
    }

    /// The choice of one kind: the select of `Same as Editor` and the editors that are installed. A press on a row writes the editor's word, and `Same as Editor` takes the key out
    /// (`Pick::EditorKind`).
    fn editor_kind_row(&self, kind: FileKind, found: &[editor::Found], cx: &mut Context<Self>) -> Item {
        let choices = choices(found);
        let lit = lit_of(kind.word_in(&self.config.editor_kinds), &choices);
        let labels: Vec<SharedString> = choices.iter().map(|choice| SharedString::from(choice.map_or(tr!(SAME), |editor| editor.name()))).collect();
        let picks: Vec<Pick> = choices.iter().map(|choice| Pick::EditorKind(kind.word(), word_of_choice(*choice))).collect();
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(pick) = picks.get(at) {
                let pick = pick.clone();
                this.update(cx, |this, cx| this.pick(pick, cx));
            }
        };
        let name = select_name(kind);
        let select = controls::select(name, labels, Some(lit), self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop(name, cx));
        let line = self.editor_kind_line(kind, found).map(|line| (SharedString::from(line), self.theme.text_dim));
        drawn(self.row_told(tr!(kind.name()), line, kind_words(kind), div().flex_none().child(select)))
    }

    /// The fold, after the rows of the page: none where no editor is installed (the Editor row says what to install, and a kind has nothing to choose between).
    pub(super) fn editor_kinds_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let found = found_now();
        if found.is_empty() {
            return Vec::new();
        }
        let rows: Vec<Item> = FileKind::ALL.iter().map(|kind| self.editor_kind_row(*kind, &found, cx)).collect();
        vec![self.advanced_titled(ADVANCED_KINDS, tr!(KINDS_TITLE), tr!(KINDS_ABOUT), rows, cx)]
    }

    /// The rows as the search reads them, in the order of `project_items`: those inside the fold.
    pub(super) fn editor_kinds_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let found = found_now();
        if found.is_empty() {
            return Vec::new();
        }
        FileKind::ALL
            .iter()
            .map(|kind| (tr!(kind.name()), self.editor_kind_line(*kind, &found).unwrap_or_default(), kind_words(*kind), Some(ADVANCED_KINDS)))
            .collect()
    }

    /// The line a script reads: the kinds that the file names an editor for, and which.
    pub(super) fn editor_kinds_describe(&self) -> String {
        let named: Vec<String> =
            FileKind::ALL.iter().filter_map(|kind| kind.word_in(&self.config.editor_kinds).map(|word| format!("{} {word}", kind.word()))).collect();
        if named.is_empty() { "  editor kinds: none\n".to_string() } else { format!("  editor kinds: {}\n", named.join(", ")) }
    }
}

/// Whether the file names an editor for any kind, which is what opens the fold by itself (`advanced_set`).
pub(super) fn kinds_are_set(config: &Config) -> bool {
    !config.editor_kinds.is_empty()
}
