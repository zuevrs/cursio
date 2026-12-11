//! The "Editor" row of the Projects page: which editor "Open in Editor" means, in the palette, in the menu of the Files panel and in the
//! head of a file. Its first choice is Auto, which is lit while the config says nothing, and the line under its name says which editor
//! Auto takes and why (`Auto: Cursor, the one you opened last`, `Auto: Cursor, the first found`). The others are the editors that are
//! installed, and only those: one that is not installed is not a choice (`Not installed here` says which they are, when there are few,
//! or when the person asks). With one installed there is nothing to choose between, so the row has a button, `Choose another…`, that
//! opens the choice and the whole of that line; with none it says what to install and has a link to get the first of the table. A project
//! on another computer has its line under the row, only where the config has a computer.

use super::*;
use crate::editor::{self, Editor, Word};

/// What the Editor row says when none is installed: it has nothing to pick from, so this line stands where a control would, and tells what to do.
pub(super) const NO_EDITOR: &str = tr_const!("No editor found. Install VS Code, Cursor or Zed.");

/// What the row says under its name when a named editor is the choice: what the choice is for.
pub(super) const EDITOR_SAYS: &str = tr_const!("Open in Editor uses this one.");

/// The words that find the row, which it does not say itself.
pub(super) const EDITOR_WORDS: &str = "editor open in cursor zed vs code vscode ide folder file project ssh remote computer auto";

/// The most editors that are not installed whose names the row lists by itself; more are a wall of names that is no help, and the button that
/// opens the choice lists them all.
const MOST_NOT_INSTALLED_LISTED: usize = 5;

/// The most choices that stand as a pill, and the most letters in their names together. A control at the right of a title is no wider than 260
/// points (`window_tests/row_kit.rs`), and the kit gives a choice of four words or more a list that opens (`controls::select`): Auto and three short
/// names were 262 points in the test renderer (Auto, Cursor, VS Code and Zed), and three long names are as wide as four short ones.
const MOST_IN_A_PILL: usize = 3;
const MOST_LETTERS_IN_A_PILL: usize = 20;

/// Whether the choices fit in a pill; with more of them, or with longer names, they are a list that opens.
fn fits_a_pill(choices: &[Option<Editor>]) -> bool {
    choices.len() <= MOST_IN_A_PILL && choices.iter().map(|choice| label_of(*choice).chars().count()).sum::<usize>() <= MOST_LETTERS_IN_A_PILL
}

/// What the row has where its control is.
#[derive(Debug, PartialEq, Eq)]
enum Stands {
    /// None is installed: the line that says what to do, and a link to get the first editor of the table.
    Nothing,
    /// One is installed: there is nothing to choose between, only what Auto takes and the button that opens the rest.
    One,
    /// Two or more are installed: Auto and each of them.
    Many,
}

/// What the Editor row stands at, given the editors that are installed.
fn stands(found: &[editor::Found]) -> Stands {
    match found.len() {
        0 => Stands::Nothing,
        1 => Stands::One,
        _ => Stands::Many,
    }
}

/// The editors that are installed, as the row asks. A test says its own (`set_test_editors`): which editors a Mac has is whose Mac it is
/// (a runner has none that the `PATH` finds), and a test of the page must not depend on it.
pub(super) fn found_now() -> Vec<editor::Found> {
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

/// What the row says under its name. With none installed, what to install. Where Auto is the choice, which editor it takes and why. Where an editor is
/// named and installed, what the choice is for; named and gone (the file came from another Mac, or the editor was taken off), that it is gone and
/// what Auto takes instead, once, and the file is left as it is. Another word (an app, a program of a terminal) is not one of these editors; the
/// head of a file still takes it, and the doors go by Auto.
fn line_of(ask: &editor::Ask, found: &[editor::Found]) -> String {
    let Some((auto, why)) = editor::auto(ask, found) else { return tr!(NO_EDITOR).to_string() };
    let takes = editor::auto_line(auto.editor, why);
    match editor::word_of(ask.word) {
        Word::Auto => takes,
        Word::Named(named) if found.iter().any(|have| have.editor == named) => tr!(EDITOR_SAYS).to_string(),
        Word::Named(named) => tr_f!("{} is not installed here; {takes}", named.name(), takes = takes),
        Word::Other => tr_f!("\u{201c}{}\u{201d} is not one of these editors; {takes}", ask.word.unwrap_or_default().trim(), takes = takes),
    }
}

/// What the row offers: Auto (`None`) and then each installed editor, in the order of the table.
pub(super) fn choices(found: &[editor::Found]) -> Vec<Option<Editor>> {
    std::iter::once(None).chain(found.iter().map(|have| Some(have.editor))).collect()
}

/// Which of the choices is lit: the editor the config names when it is one of them, else Auto (the key left out, `auto`, a word that is no
/// editor's, or an editor that is gone).
pub(super) fn lit_of(word: Option<&str>, choices: &[Option<Editor>]) -> usize {
    match editor::word_of(word) {
        Word::Named(named) => choices.iter().position(|choice| *choice == Some(named)).unwrap_or(0),
        Word::Auto | Word::Other => 0,
    }
}

/// What a choice is called, and the word a press on it writes.
fn label_of(choice: Option<Editor>) -> &'static str {
    choice.map_or(tr!("Auto"), Editor::name)
}

pub(super) fn word_of_choice(choice: Option<Editor>) -> String {
    choice.map_or(editor::AUTO, Editor::word).to_string()
}

/// The names of the editors that are not installed, in the order of the table.
fn not_installed(found: &[editor::Found]) -> Vec<&'static str> {
    Editor::ALL.iter().filter(|editor| !found.iter().any(|have| have.editor == **editor)).map(|editor| editor.name()).collect()
}

/// The line `Not installed here: ...` under the row, or none: with few of them it is listed by itself, with many only when the button that
/// opens the choice was pressed (`everything`).
fn not_installed_line(found: &[editor::Found], everything: bool) -> Option<String> {
    let names = not_installed(found);
    let few = names.len() <= MOST_NOT_INSTALLED_LISTED;
    (!names.is_empty() && (few || everything) && !found.is_empty()).then(|| tr_f!("Not installed here: {}", names.join(", ")))
}

/// A line that depends on what is installed, as the `&'static str` that `Item::About` takes: kept once for each text that was asked for (the
/// set of editors a Mac has changes only with an install, so there are few).
fn kept(text: String) -> &'static str {
    static KEPT: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut kept) = KEPT.lock() else { return "" };
    if let Some(known) = kept.iter().find(|known| **known == text) {
        return known;
    }
    let leaked: &'static str = Box::leak(text.into_boxed_str());
    kept.push(leaked);
    leaked
}

impl SettingsView {
    /// What decides which editor Auto takes here: the config's word, the editor that a door started last (the window says it when it opens the
    /// settings), and the editor that `$VISUAL` or `$EDITOR` names.
    fn editor_ask(&self) -> editor::Ask<'_> {
        let env = match editor::environment() {
            editor::Environment::Is(editor, name) => Some((editor, name)),
            _ => None,
        };
        editor::Ask { word: self.config.editor.as_deref(), last: self.last_editor, env, ..editor::Ask::default() }
    }

    /// The editor that a door started last, as the window knows it.
    pub fn set_last_editor(&mut self, last: Option<Editor>, cx: &mut Context<Self>) {
        if self.last_editor != last {
            self.last_editor = last;
            cx.notify();
        }
    }

    /// What the row says under its name: the table that a search reads says the same words (it builds no control), so both ask here.
    pub(super) fn editor_detail(&self) -> String {
        line_of(&self.editor_ask(), &found_now())
    }

    /// The row, and under it the row that points to the computers, only where the config names one (with none it is a row about nothing the person has). The choice is Auto and the editors that are
    /// installed, as words in a pill while they fit in one (`fits_a_pill`), else a list that opens. With none installed the row has a link and
    /// no choice.
    pub(super) fn editor_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let found = found_now();
        let theme = self.theme;
        let line = Some((SharedString::from(line_of(&self.editor_ask(), &found)), theme.text_dim));
        // A project on another computer is opened over ssh: where the config names a computer, a row says so and is the way to the page where the computers are.
        let remote = (!self.config.machines.is_empty()).then(|| {
            let door = self.pointer(tr!("Other computers"), tr!(editor::REMOTE_LINE), "link-computers", tr!("Open Computers"), Page::Computers, cx);
            calm::drawn(vec![door]).remove(0)
        });
        let opened = self.editor_more;
        let mut items = Vec::new();
        match stands(&found) {
            Stands::Nothing => {
                let first = Editor::ALL[0];
                let url = first.download();
                let get = widgets::button(SharedString::from("editor-get"), tr_f!("Get {}", first.name()), Kind::Quiet, theme)
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| cx.open_url(url)));
                let control = named(div().flex_none().child(named(get, || "editor-get".to_string())), || "editor-none".to_string());
                items.push(self.row_told(tr!("Editor"), line, EDITOR_WORDS, control));
            }
            Stands::One if !opened => {
                let more = widgets::button(SharedString::from("editor-choose-another"), tr!("Choose another\u{2026}"), Kind::Quiet, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.editor_more = true;
                        cx.notify();
                    }));
                let control = div().flex_none().child(named(more, || "editor-choose-another".to_string()));
                items.push(self.row_told(tr!("Editor"), line, EDITOR_WORDS, control));
            }
            Stands::One | Stands::Many => {
                let choices = choices(&found);
                let lit = lit_of(self.config.editor.as_deref(), &choices);
                let control = if fits_a_pill(&choices) { self.editor_pill(&choices, lit, cx) } else { self.editor_select(&choices, lit, cx) };
                items.push(self.row_told(tr!("Editor"), line, EDITOR_WORDS, control));
            }
        }
        items.extend(remote);
        items.extend(not_installed_line(&found, opened).map(|line| Item::About(kept(line))));
        items
    }

    /// The choices as words in a pill: Auto, then each editor that is installed. One stop of the Tab key for it, and the arrows go by the one rule
    /// (`controls::walk`).
    fn editor_pill(&self, choices: &[Option<Editor>], lit: usize, cx: &mut Context<Self>) -> AnyElement {
        let picks: Vec<Pick> = choices.iter().map(|choice| Pick::Editor(word_of_choice(*choice))).collect();
        let theme = self.theme;
        let words = choices
            .iter()
            .map(|choice| {
                let slug = probe::slug(crate::i18n::source(label_of(*choice)), || "editor".to_string());
                controls::Word { label: SharedString::from(label_of(*choice)), probe: format!("editor-{slug}"), tip: None }
            })
            .collect();
        let for_clicks = picks.clone();
        let this = cx.entity();
        let bar = controls::words_track("editor", words, Some(lit), theme, move |ix, _, cx| {
            if let Some(pick) = for_clicks.get(ix) {
                let pick = pick.clone();
                this.update(cx, |this, cx| this.pick(pick, cx));
            }
        });
        let count = choices.len();
        div()
            .flex_none()
            .child(self.stop_of(
                "editor",
                Form::Control.corner(),
                move |this, event, _, cx| {
                    let Some(to) = keys::choice_key(event.keystroke.key.as_str(), lit, count, event.is_held) else { return false };
                    if to != lit
                        && let Some(pick) = picks.get(to)
                    {
                        this.pick(pick.clone(), cx);
                    }
                    true
                },
                bar,
                cx,
            ))
            .into_any_element()
    }

    /// The choices as a list that opens, for a Mac with more editors than a pill holds: the chip (`select-editor`) says the one that is lit, and
    /// each row of the list is named `editor-WORD` (`controls::select`).
    fn editor_select(&self, choices: &[Option<Editor>], lit: usize, cx: &mut Context<Self>) -> AnyElement {
        let labels: Vec<SharedString> = choices.iter().map(|choice| SharedString::from(label_of(*choice))).collect();
        let picks: Vec<Pick> = choices.iter().map(|choice| Pick::Editor(word_of_choice(*choice))).collect();
        let this = cx.entity();
        let on_pick = move |at: usize, _: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(pick) = picks.get(at) {
                let pick = pick.clone();
                this.update(cx, |this, cx| this.pick(pick, cx));
            }
        };
        let select = controls::select("editor", labels, Some(lit), self.theme, on_pick).within(self.scroll.bounds()).stop(self.stop("editor", cx));
        div().flex_none().child(select).into_any_element()
    }

    /// What the Editor row stands at, for a script: that none is installed, or which are, which is lit and what Auto takes.
    pub(super) fn editor_describe(&self) -> String {
        let found = found_now();
        if found.is_empty() {
            return "  editor: none found\n".to_string();
        }
        let ask = self.editor_ask();
        let names: Vec<&str> = found.iter().map(|have| have.editor.name()).collect();
        let lit = label_of(choices(&found)[lit_of(ask.word, &choices(&found))]);
        let auto = editor::auto(&ask, &found).map_or_else(String::new, |(have, why)| format!("; {}", editor::auto_line(have.editor, why)));
        format!("  editor: found {}; lit {lit}{auto}\n", names.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn have(editors: &[Editor]) -> Vec<editor::Found> {
        editors.iter().map(|&editor| editor::Found { editor, launcher: "/bin/true".into() }).collect()
    }

    fn ask(word: Option<&str>) -> editor::Ask<'_> {
        editor::Ask { word, ..editor::Ask::default() }
    }

    #[test]
    fn the_row_stands_by_how_many_editors_are_installed() {
        assert_eq!(stands(&[]), Stands::Nothing, "none: a line and a link, no choice");
        assert_eq!(stands(&have(&[Editor::Zed])), Stands::One, "one: nothing to choose between");
        assert_eq!(stands(&have(&[Editor::Zed, Editor::Cursor])), Stands::Many);
        assert!(!NO_EDITOR.contains('\n') && !NO_EDITOR.contains("ssh"), "the ssh help is a line of its own, under the row");
        for named in ["VS Code", "Cursor", "Zed"] {
            assert!(NO_EDITOR.contains(named), "{NO_EDITOR} does not name {named}");
        }
    }

    #[test]
    fn the_line_says_what_auto_takes_and_why_and_what_a_named_editor_that_is_gone_comes_to() {
        let found = have(&[Editor::Cursor, Editor::Zed]);
        assert_eq!(line_of(&ask(None), &found), "Auto: Cursor, the first found");
        assert_eq!(line_of(&ask(Some("auto")), &found), "Auto: Cursor, the first found");
        let last = editor::Ask { last: Some(Editor::Zed), ..ask(None) };
        assert_eq!(line_of(&last, &found), "Auto: Zed, the one you opened last");
        assert_eq!(line_of(&ask(Some("zed")), &found), EDITOR_SAYS);
        assert_eq!(line_of(&ask(Some("vscode")), &found), "VS Code is not installed here; Auto: Cursor, the first found", "said once, in one line");
        assert_eq!(line_of(&ask(Some("CotEditor")), &found), "\u{201c}CotEditor\u{201d} is not one of these editors; Auto: Cursor, the first found");
        assert_eq!(line_of(&ask(None), &[]), NO_EDITOR);
        for line in [line_of(&last, &found), line_of(&ask(Some("vscode")), &found)] {
            assert!(!line.contains('\n') && line.chars().count() < 70, "{line}");
        }
    }

    #[test]
    fn auto_is_lit_where_the_key_is_left_out_and_for_a_word_that_is_gone_and_an_editor_that_is_named_is_lit_where_it_stands() {
        let found = have(&[Editor::Cursor, Editor::Zed]);
        let all = choices(&found);
        assert_eq!(all, [None, Some(Editor::Cursor), Some(Editor::Zed)], "Auto is the first choice and only what is installed follows");
        assert_eq!(lit_of(None, &all), 0);
        assert_eq!(lit_of(Some("auto"), &all), 0);
        assert_eq!(lit_of(Some("zed"), &all), 2);
        assert_eq!(lit_of(Some("vscode"), &all), 0, "gone: Auto is lit, and the line says so");
        assert_eq!(lit_of(Some("nvim"), &all), 0);
        assert_eq!(word_of_choice(None), "auto");
        assert_eq!(word_of_choice(Some(Editor::VsCode)), "vscode");
    }

    #[test]
    fn the_choices_are_a_pill_while_they_fit_in_260_points_and_a_list_that_opens_when_they_do_not() {
        let of = |editors: &[Editor]| choices(&have(editors));
        assert!(fits_a_pill(&of(&[Editor::Zed])), "Auto and one");
        assert!(fits_a_pill(&of(&[Editor::Cursor, Editor::VsCode])), "Auto, Cursor and VS Code: 17 letters");
        assert!(fits_a_pill(&of(&[Editor::SublimeText, Editor::Zed])), "Auto, Sublime Text and Zed: 19 letters");
        // Mended to the new fact: Auto, Cursor, VS Code and Zed are four choices and 262 points in the test renderer, over the 260 that row_kit allows.
        assert!(!fits_a_pill(&of(&[Editor::Cursor, Editor::VsCode, Editor::Zed])), "four choices are a list");
        assert!(!fits_a_pill(&of(&[Editor::Cursor, Editor::VsCodeInsiders])), "Auto, Cursor and VS Code Insiders: 26 letters");
        assert!(!fits_a_pill(&of(&Editor::ALL)));
    }

    #[test]
    fn the_names_of_the_editors_that_are_not_here_are_listed_when_they_are_few_or_when_they_are_asked_for() {
        let every = have(&Editor::ALL);
        assert_eq!(not_installed_line(&every, false), None, "all are installed: nothing to say");
        let most = have(&Editor::ALL[..Editor::ALL.len() - 3]);
        let line = not_installed_line(&most, false).expect("three are missing, which is few");
        assert!(line.starts_with("Not installed here: ") && line.matches(", ").count() == 2, "{line}");
        let one = have(&[Editor::Cursor]);
        assert_eq!(not_installed_line(&one, false), None, "all but one are not here: a wall of names that is no help");
        let all = not_installed_line(&one, true).expect("asked for");
        assert!(all.starts_with("Not installed here: VS Code, ") && all.contains("Xcode") && !all.contains("Cursor"), "{all}");
        assert_eq!(not_installed_line(&[], true), None, "with none installed the row says what to install, not what is missing");
    }
}
