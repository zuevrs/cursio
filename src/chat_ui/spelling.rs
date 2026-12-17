//! The menu of the right button in the field of a Thread (b1695, b2581): a right-click on a word that the system's dictionary calls wrong puts what it would write at the top of the menu, and a press on
//! one writes it in the place of the word, as one step that Undo takes back. The rest of the menu is the field's own (`Cut`, `Copy`, `Paste`, `Select All`, with the same lines greyed as the kit greys
//! them), and the guesses stand over it with a line between, as in the text fields of the system. The menu is there whether the lines under the words (`view_spell`, the switch `spell_check`) are drawn
//! or not. Nothing is changed without a press and no word leaves the computer.
//!
//! The dictionary, the rule for which of its words count, which word a right click means and how much of the text goes to the dictionary with it are `crate::spelling`'s, the same for the lines under the
//! words and for this menu, so that a word has guesses here exactly when it has a line. What is here is what the menu holds, and the press.

use gpui_kit::component::input::{Copy as CopyText, Cut, Paste, SelectAll, TextareaState};
use gpui_kit::component::native_menu::NativeMenu;
use gpui_kit::{Action, App, Context, SharedString, WeakEntity, Window};
use std::ops::Range;

use super::plugin_acts::{ActLine, ActSource, ActWhat, draft_lines};
use crate::plugin_host::actions::OnDraft;
use super::ChatView;
use super::view_spell::chips_of;
use crate::spelling::{self as engine, Dictionary};

/// The line of the menu that says the dictionary has nothing to offer for a word that it does not know.
const NO_GUESSES: &str = tr_const!("No Guesses Found");
const CUT: &str = tr_const!("Cut");
const COPY: &str = tr_const!("Copy");
const PASTE: &str = tr_const!("Paste");
const SELECT_ALL: &str = tr_const!("Select All");

/// A press on a guess: the word `was` stands at `from..to` of the field, and `with` is written in its place. An empty `with` is the line that says there is no guess, which is greyed and
/// never pressed.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub(super) struct Respell {
    pub from: usize,
    pub to: usize,
    pub was: String,
    pub with: String,
}

/// A press on a line that a plugin adds to the menu of the field (`plugin_acts`): whose line it is, and whether it is for the words that are selected in the field (`selection`) or for all of it. The line is
/// looked for again among those that plugins offer now when it is pressed.
#[derive(Clone, Debug, Default, PartialEq, Action)]
#[action(namespace = cursio, no_json)]
pub(super) struct RunDraftTransform {
    pub plugin: String,
    pub line: String,
    pub selection: bool,
}

/// One line of the menu of the field, as a plain value that a test can read (`native` makes the menu of it).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Line {
    Guess(Respell),
    NoGuesses,
    Rule,
    Cut { off: bool },
    Copy { off: bool },
    Paste { off: bool },
    SelectAll,
}

/// What the menu of the field holds now: the guesses for the word under the cursor, or the word that is selected, and the field's own lines. With no dictionary (`None`) the menu is the field's own.
pub(super) fn lines(input: &TextareaState, dictionary: Option<&dyn Dictionary>) -> Vec<Line> {
    lines_of(input.is_editable(), input.is_copyable(), &input.value(), input.selected_range(), input.cursor(), &chips_of(input), dictionary)
}

/// `lines` for what the field says of itself: whether the person may type in it, whether anything that can be copied is selected, its text, the selection, the cursor and the places of its chips.
/// A field that cannot be typed in is offered nothing to change, so it has no guesses and its Cut and Paste are greyed.
pub(super) fn lines_of(
    editable: bool,
    copyable: bool,
    text: &str,
    selected: Range<usize>,
    cursor: usize,
    chips: &[Range<usize>],
    dictionary: Option<&dyn Dictionary>,
) -> Vec<Line> {
    let mut lines = Vec::new();
    if let Some((word, guesses)) = dictionary.filter(|_| editable).and_then(|dictionary| engine::under_the_caret(dictionary, text, &selected, cursor, chips)) {
        let was = text[word.clone()].to_string();
        if guesses.is_empty() {
            lines.push(Line::NoGuesses);
        }
        lines.extend(guesses.into_iter().map(|with| Line::Guess(Respell { from: word.start, to: word.end, was: was.clone(), with })));
        lines.push(Line::Rule);
    }
    lines.extend([
        Line::Cut { off: !(editable && copyable) },
        Line::Copy { off: !copyable },
        Line::Paste { off: !editable },
        Line::Rule,
        Line::SelectAll,
    ]);
    lines
}

/// The menu that the system shows for `lines`.
pub(super) fn native(lines: Vec<Line>) -> NativeMenu {
    lines.into_iter().fold(NativeMenu::new(), |menu, line| match line {
        Line::Guess(respell) => menu.menu(SharedString::from(respell.with.clone()), Box::new(respell)),
        Line::NoGuesses => menu.menu_with_disabled(SharedString::from(tr!(NO_GUESSES).to_string()), true, Box::new(Respell::default())),
        Line::Rule => menu.separator(),
        Line::Cut { off } => menu.menu_with_disabled(SharedString::from(tr!(CUT).to_string()), off, Box::new(Cut)),
        Line::Copy { off } => menu.menu_with_disabled(SharedString::from(tr!(COPY).to_string()), off, Box::new(CopyText)),
        Line::Paste { off } => menu.menu_with_disabled(SharedString::from(tr!(PASTE).to_string()), off, Box::new(Paste)),
        Line::SelectAll => menu.menu(SharedString::from(tr!(SELECT_ALL).to_string()), Box::new(SelectAll)),
    })
}

/// The menu with the lines that plugins add for the draft after the field's own, a line between: each is a rewrite that a person asks for by name, and does nothing until it is pressed.
pub(super) fn native_with(lines: Vec<Line>, transforms: Vec<ActLine>) -> NativeMenu {
    let menu = native(lines);
    if transforms.is_empty() {
        return menu;
    }
    transforms.into_iter().fold(menu.separator(), |menu, line| {
        let selection = matches!(line.what, ActWhat::Draft(OnDraft::Selection));
        let press = RunDraftTransform { plugin: line.offer.provider.plugin.clone(), line: line.offer.provider.id.clone(), selection };
        menu.menu(SharedString::from(line.label), Box::new(press))
    })
}

/// What the field's right-click asks for its menu: the field is read when the menu is asked for, because the cursor has been put at the click by then. The field is held weakly: the kit keeps
/// this builder inside the field's own state, so a strong handle here would be the field holding itself, and a Thread that was closed would leave its field, with the timers in it, behind for good.
/// A field that is gone has nothing to say, and the menu is given back as it came. `acts` is how the window is asked for the lines of plugins (none where the Thread has none).
pub(super) fn menu_of(composer: WeakEntity<TextareaState>, acts: Option<ActSource>) -> impl Fn(NativeMenu, &mut Window, &mut App) -> NativeMenu + 'static {
    move |menu, _, cx| {
        let Some(composer) = composer.upgrade() else { return menu };
        let dictionary = engine::dictionary();
        let field = composer.read(cx);
        let transforms = acts.as_ref().map(|source| draft_lines(source, !field.selected_range().is_empty(), cx)).unwrap_or_default();
        native_with(lines(field, dictionary.as_deref()), transforms)
    }
}

impl ChatView {
    /// A press on a line that a plugin added to the menu of the field: the line is looked for among those that plugins offer now for those words, and where it is not there any more (the plugin was turned off
    /// while the menu stood open) nothing is asked and one quiet line says so.
    pub(super) fn run_draft_transform(&mut self, press: &RunDraftTransform, cx: &mut Context<Self>) {
        let on = if press.selection { OnDraft::Selection } else { OnDraft::Draft };
        let line = self.act_lines(ActWhat::Draft(on), cx).into_iter().find(|line| line.offer.provider.plugin == press.plugin && line.offer.provider.id == press.line);
        match line {
            Some(line) => self.begin_draft_act(&line, cx),
            None => self.quiet_once(&crate::plugin_action::bind::Stale::Plugin.words(), cx),
        }
    }

    /// The same press for a script (`plugindraft`): the menu of the field is the system's, so no script can press a line of it.
    #[cfg(feature = "offscreen")]
    pub fn press_draft_transform(&mut self, plugin: &str, line: &str, selection: bool, cx: &mut Context<Self>) {
        self.run_draft_transform(&RunDraftTransform { plugin: plugin.to_string(), line: line.to_string(), selection }, cx);
    }

    /// A press on a guess of the menu: the word is written over, if it still stands where the menu saw it.
    pub(super) fn respell(&mut self, respell: &Respell, window: &mut Window, cx: &mut Context<Self>) {
        if respell.with.is_empty() {
            return;
        }
        self.composer.update(cx, |input, cx| {
            if input.value().get(respell.from..respell.to) != Some(respell.was.as_str()) {
                return;
            }
            input.set_selected_range(respell.from..respell.to, cx);
            input.replace(respell.with.clone(), window, cx);
        });
    }
}
