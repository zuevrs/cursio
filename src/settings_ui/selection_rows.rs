//! The Selection rows of the Terminal page (`selection_look`, build108 t3): the switch for round corners, and the two fields for the colour of the
//! fill and of the selected text, each as `#rrggbb`. A colour that is typed is used when Use is pressed (or Return): empty is the look's own, a text
//! that is no colour is told and written nowhere. A colour that is in the file and is not used (it cannot be told from the pane, or the words cannot
//! be read on it) says so under its field, with how it read and what it had to be.

use super::*;
use crate::selection_look::{self, Keys, LeftOut};

/// What the round row says under its title, and the words a search for it goes by: the page and its search read the same ones.
pub(super) const SELECTION_ROUND: (&str, &str) = (
    tr_const!("Round where the outline of the selection turns"),
    "selection round rounded corners highlight selected text copy terminal pane square outline",
);

/// What the row `Reversed selection` says under its title (`selection_reverse`, b3361), one sentence with no full stop, and what a search for it goes by: the page's row and the
/// search's table share them. The selection is drawn in the colours of the cells under it, each cell reversed, where a colour of the person's own (the two fields below) is not given.
pub(super) const SELECTION_REVERSE_ABOUT: &str = tr_const!("The fill is the color of the text and the text is the color behind it");
pub(super) const SELECTION_REVERSE_WORDS: &str =
    "selection reverse reversed invert swap colours colors cell cells text fill ground background highlight selected terminal pane reverse video";

/// The words a search for the colours goes by.
pub(super) const SELECTION_COLOURS_WORDS: &str =
    "selection colours colour color fill background text foreground highlight selected hex rrggbb contrast read terminal pane look own";

/// The two fields: the fill (`selection_bg`) and the colour of the selected text (`selection_fg`).
pub(super) struct Fields {
    pub(super) bg: Entity<Field>,
    pub(super) fg: Entity<Field>,
}

impl Fields {
    /// The fields, with what the config says in them.
    pub(super) fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Fields {
        let mut make = |hint: &'static str, colour: Option<config::ColourSetting>| {
            cx.new(|cx| {
                let mut field = Field::new(hint, theme, 13.0, window, cx);
                field.preset(&colour.map(config::ColourSetting::hex).unwrap_or_default(), window, cx);
                field
            })
        };
        let bg = make(tr!("The look's own, or like #264f78"), config.terminal.selection_bg);
        let fg = make(tr!("The text's own, or like #ffffff"), config.terminal.selection_fg);
        Fields { bg, fg }
    }

    pub(super) fn all(&self) -> [&Entity<Field>; 2] {
        [&self.bg, &self.fg]
    }

    /// Whether one of the two has the keyboard.
    pub(super) fn has_keyboard(&self, window: &Window, cx: &Context<SettingsView>) -> bool {
        self.all().iter().any(|field| field.read(cx).focus.is_focused(window))
    }
}

/// What a text in one of the fields comes to: nothing typed is the look's own, a colour is that colour, and anything else is no colour.
fn read_colour(typed: &str) -> Option<Option<config::ColourSetting>> {
    if typed.trim().is_empty() { Some(None) } else { config::ColourSetting::from_text(typed).map(Some) }
}

impl SettingsView {
    /// The Selection rows: round corners and the two colours.
    pub(super) fn selection_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let round = self.switch("selection-round", self.config.terminal.selection_round, Pick::SelectionRound, cx);
        let reverse = self.switch("selection-reverse", self.config.terminal.selection_reverse, Pick::SelectionReverse, cx);
        let mut items = vec![
            Item::Heading(tr!("Selection")),
            self.row(tr!("Round selection corners"), tr!(SELECTION_ROUND.0), SELECTION_ROUND.1, round),
            self.row(tr!("Reversed selection"), tr!(SELECTION_REVERSE_ABOUT), SELECTION_REVERSE_WORDS, reverse),
        ];
        items.extend(self.selection_colour_items(window, cx));
        items
    }

    /// What the selection rows say, for the tests: the corners, and each colour as the file has it.
    pub(super) fn describe_selection(&self) -> String {
        let terminal = &self.config.terminal;
        let colour = |colour: Option<config::ColourSetting>, own: &str| colour.map(config::ColourSetting::hex).unwrap_or_else(|| own.to_string());
        let mut said = format!(
            "  selection: corners {}, fill {}, text {}\n",
            if terminal.selection_round { "round" } else { "square" },
            colour(terminal.selection_bg, "the look's own"),
            colour(terminal.selection_fg, "the cells' own"),
        );
        // The line above is the one that a script reads, as it always was; a file that reverses the selection adds a line of its own, so that no script that reads the first has to know.
        if terminal.selection_reverse {
            said.push_str("  selection: reversed\n");
        }
        said
    }

    /// The two colours: a row for each, with what is said of it as the line under its name and its field under that, and at the foot the two words that keep what was typed (`Reset`, `Use`).
    fn selection_colour_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let theme = self.theme;
        let verdict = selection_look::verdict(&Keys::of(&self.config.terminal), &theme.term);
        let (typed_bg, typed_fg) = (self.selection.bg.read(cx).text().to_string(), self.selection.fg.read(cx).text().to_string());
        let note = |typed: &str, left_out: Option<LeftOut>| -> Option<SharedString> {
            match read_colour(typed) {
                None => Some(tr!("Not a color: write it as #rrggbb").into()),
                Some(_) => left_out.map(|left| SharedString::from(left.words())),
            }
        };
        let (bg_note, fg_note) = (note(&typed_bg, verdict.fill_left_out), note(&typed_fg, verdict.text_left_out));
        let live = read_colour(&typed_bg).is_some_and(|colour| colour != self.config.terminal.selection_bg) || read_colour(&typed_fg).is_some_and(|colour| colour != self.config.terminal.selection_fg);
        let bg_well = self.form_well("selection-bg-field", &self.selection.bg, bg_note.is_some(), Vec::new(), window, cx);
        let fg_well = self.form_well("selection-fg-field", &self.selection.fg, fg_note.is_some(), Vec::new(), window, cx);
        // What is wrong with a colour, or what the look does with it, is the line under its name. The words of the two fields (`The look's own, or like #264f78`) say the form and what empty means, so
        // no sentence stands under them to say it again.
        let hint = |note: Option<SharedString>| note.map(|note| (note.to_string(), theme.danger));
        let fill = form::of_form(words_named(self.field_row(tr!("Fill"), hint(bg_note), SELECTION_COLOURS_WORDS, bg_well), "selection-bg-note"));
        let text = form::of_form(words_named(self.field_row(tr!("Text"), hint(fg_note), SELECTION_COLOURS_WORDS, fg_well), "selection-fg-note"));
        let acts = vec![
            self.form_act("selection-colours-reset", tr!("Reset"), form::Act::Reset, false, Self::reset_selection, cx),
            self.form_act("selection-colours-use", tr!("Use"), form::Act::Use, live, Self::use_selection, cx),
        ];
        vec![
            calm::part_head(tr!("Selection colors"), SELECTION_COLOURS_WORDS, &theme),
            fill,
            text,
            self.form_foot(acts),
        ]
    }

    /// The colours that were typed are the ones that are used. A field that is empty gives its key back to the look; a field that holds no colour
    /// writes nothing (the page says so under it), and the other is still used.
    pub(super) fn use_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (bg, fg) = (self.selection.bg.read(cx).text().to_string(), self.selection.fg.read(cx).text().to_string());
        window.focus(&self.focus, cx);
        if let Some(bg) = read_colour(&bg)
            && bg != self.config.terminal.selection_bg
        {
            self.pick(Pick::SelectionBg(bg), cx);
        }
        if let Some(fg) = read_colour(&fg)
            && fg != self.config.terminal.selection_fg
        {
            self.pick(Pick::SelectionFg(fg), cx);
        }
        cx.notify();
    }

    /// Back to the look's own selection: both fields are emptied and both keys are taken out of the file.
    pub(super) fn reset_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in self.selection.all() {
            field.update(cx, |field, cx| field.preset("", window, cx));
        }
        window.focus(&self.focus, cx);
        for pick in [Pick::SelectionBg(None), Pick::SelectionFg(None)] {
            self.pick(pick, cx);
        }
        cx.notify();
    }
}
