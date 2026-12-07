//! The settings that are a choice from a few values, as palette commands: `Change Terminal font weight...`, `Change sound volume...`, `Change notification position...` and `Change
//! Terminal font style...` (the bold and italic faces) each open a page of the values, the one in use ticked, and a pick writes what the control of that setting on its page of Settings writes (`WorkspaceEvent::Setting`), so the file, a Settings page that is open and the
//! panes follow as they do for a press there. A setting that gains a list is a row of `values_of` and a command of the palette that says so (`Command::values_page`), and
//! nothing else: the page, the tick and the pick are the same for every list.

use super::*;
use crate::config::{BoldItalic, CursorShapeSetting, FocusBorderStrength, NoticePosition, PaddingColour, PutAwayAt, QuickEdge, SoundVolume, StrokeWeight, UpdateChannel, line_opacity_of};
use crate::palette::{Command, Entry, Palette, ValuesPage};

/// One value of a list.
pub(super) struct Value {
    /// What the row says: the word the page of Settings has for it.
    pub(super) label: String,
    /// What a pick of it writes.
    pub(super) pick: Pick,
    /// Whether it is the value in use.
    pub(super) on: bool,
    /// The words that find it besides its label; none for a list that is too long to give each its own (the families of the fonts), where only the label finds it.
    pub(super) words: &'static str,
}

/// The values of the list that `command` opens, as the settings are now; none for a command that opens no list of values.
pub(super) fn values_of(command: Command, config: &Config) -> Option<Vec<Value>> {
    match command {
        // How thick the strokes of the terminal's text are (`font.stroke_weight`): the three words of the row `Stroke weight` of Settings (his A1163d: the weight, thicker text and thinner text were one row's work).
        Command::ChangeFontWeight => {
            let stroke = config.font.stroke();
            let words = [
                (tr!("Thinner"), StrokeWeight::Thinner, tr_const!("thinner thin light lighter fine")),
                (tr!("Normal"), StrokeWeight::Normal, tr_const!("normal regular usual default")),
                (tr!("Thicker"), StrokeWeight::Thicker, tr_const!("thicker thick heavy heavier bolder medium")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::StrokeWeight(value), on: stroke == value, words }).collect())
        }
        Command::ChangeSoundVolume => {
            let volume = config.notifications.sound_volume;
            let words = [
                (tr!("Quiet"), SoundVolume::Quiet, tr_const!("quiet softer low")),
                (tr!("Normal"), SoundVolume::Normal, tr_const!("normal default")),
                (tr!("Loud"), SoundVolume::Loud, tr_const!("loud louder high")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::SoundVolume(value), on: volume == value, words }).collect())
        }
        Command::ChangeNoticePosition => {
            let place = config.notifications.position;
            let words = [
                (tr!("Top left"), NoticePosition::TopLeft, tr_const!("top left corner")),
                (tr!("Top center"), NoticePosition::TopCenter, tr_const!("top center middle")),
                (tr!("Top right"), NoticePosition::TopRight, tr_const!("top right corner")),
                (tr!("Bottom left"), NoticePosition::BottomLeft, tr_const!("bottom left corner foot")),
                (tr!("Bottom center"), NoticePosition::BottomCenter, tr_const!("bottom center middle foot default")),
                (tr!("Bottom right"), NoticePosition::BottomRight, tr_const!("bottom right corner foot")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::NoticePosition(value), on: place == value, words }).collect())
        }
        // The faces of bold and italic text, with the ones a font lacks drawn by hand where it is said: the three words of the row `Bold and italic` of Settings (his A1163d: a switch of forcing stood beside it).
        Command::ChangeFontStyle => {
            let faces = config.font.faces().0;
            let words = [
                (tr!("Font\u{2019}s own"), BoldItalic::Both, tr_const!("own both bold italic all font faces")),
                (tr!("Drawn by hand"), BoldItalic::Drawn, tr_const!("drawn hand force forced faux fake synthetic missing bold italic")),
                (tr!("Regular only"), BoldItalic::Neither, tr_const!("regular only plain neither none no bold no italic")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::FontBoldItalic(value), on: faces == value, words }).collect())
        }
        // What the cursor looks like (`terminal.cursor_shape`, b5133): the five words of the row `Shape` of Settings, in its order.
        Command::ChangeCursorStyle => {
            let shape = config.terminal.cursor_shape;
            let words = [
                (tr!("Auto"), CursorShapeSetting::Auto, tr_const!("auto automatic program asks default usual")),
                (tr!("Block"), CursorShapeSetting::Block, tr_const!("block box square filled")),
                (tr!("Rounded"), CursorShapeSetting::Rounded, tr_const!("rounded soft round corners block")),
                (tr!("Bar"), CursorShapeSetting::Bar, tr_const!("bar beam line vertical caret ibeam")),
                (tr!("Underline"), CursorShapeSetting::Underline, tr_const!("underline underscore under line horizontal")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::CursorShape(value), on: shape == value, words }).collect())
        }
        // What the band round the cells of a pane is painted with (`terminal.padding_colour`, b5144): the three words of the row `Padding color` of Settings, in its order; Rex Beta's off, automatic and always are words
        // that find them.
        Command::ChangePaddingFill => {
            let fill = config.terminal.padding_colour;
            let words = [
                (tr!("Background"), PaddingColour::Background, tr_const!("background off none plain pane own usual default")),
                (tr!("Extend"), PaddingColour::Extend, tr_const!("extend automatic auto edge program colors cells carry")),
                (tr!("Extend always"), PaddingColour::ExtendAlways, tr_const!("extend always every all cells carry full screen")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::PaddingColour(value), on: fill == value, words }).collect())
        }
        // How thick the line round the pane in front is (`focus_border_strength`, b5130): the three words of the row `Strength of the line` of Settings, in its order.
        Command::ChangeActivePaneHighlightStrength => {
            let strength = config.focus_border_strength;
            let words = |value: FocusBorderStrength| match value {
                FocusBorderStrength::Thin => tr_const!("thin thinner fine light narrow hairline"),
                FocusBorderStrength::Normal => tr_const!("normal medium usual default"),
                FocusBorderStrength::Strong => tr_const!("strong stronger thick thicker heavy bold wide"),
            };
            Some(
                FocusBorderStrength::ALL
                    .into_iter()
                    .map(|value| Value { label: tr!(value.label()).to_string(), pick: Pick::FocusBorderStrength(value), on: strength == value, words: words(value) })
                    .collect(),
            )
        }
        // How much of its colour that line keeps (`focus_border_opacity`, b5130): the ten tenths that the arrows of the row `Opacity of the line` of Settings step through, the whole colour first and the
        // one nearest to what the file says ticked (the file may say any number of the range).
        Command::ChangeActivePaneHighlightOpacity => {
            let nearest = (line_opacity_of(config.focus_border_opacity) * 10.0).round() as u32;
            Some((1..=10u32).rev().map(|tenths| Value { label: format!("{}%", tenths * 10), pick: Pick::FocusBorderOpacity(tenths as f32 / 10.0), on: tenths == nearest, words: "" }).collect())
        }
        Command::SetUpdateChannel => {
            let channel = config.update_channel();
            let words = [
                (tr!("Stable"), UpdateChannel::Stable, tr_const!("stable release latest default")),
                (tr!("Preview"), UpdateChannel::Preview, tr_const!("preview beta pre-release prerelease early next")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::UpdateChannel(value), on: channel == value, words }).collect())
        }
        // The three switches of the updates are one ladder of steps (`update_levels.rs`).
        Command::SetUpdateAutomation => Some(super::update_levels::values(config)),
        // The corner of the panes that the strip of the windows that are put away stands in (`put_away_at`, b4149): the four of the choice that the row `Put-away windows` of Settings has.
        Command::MovePutAwayWindows => {
            let at = config.put_away_at;
            let words = [
                (tr!("Bottom left"), PutAwayAt::BottomLeft, tr_const!("bottom left corner foot")),
                (tr!("Top left"), PutAwayAt::TopLeft, tr_const!("top left corner")),
                (tr!("Top right"), PutAwayAt::TopRight, tr_const!("top right corner")),
                (tr!("Bottom right"), PutAwayAt::BottomRight, tr_const!("bottom right corner foot")),
            ];
            Some(words.into_iter().map(|(label, value, words)| Value { label: label.to_string(), pick: Pick::PutAwayAt(value), on: at == value, words }).collect())
        }
        // The edge the Quick Terminal sits against (`[quick_terminal] edge`): the five of the row `Pinned to` of Settings, in its order.
        Command::PinQuickTerminalTo => {
            let edge = config.quick_terminal.edge;
            let words = |value: QuickEdge| match value {
                QuickEdge::Off => (tr!("Off"), tr_const!("off none floating centre center middle")),
                QuickEdge::Top => (tr!("Top"), tr_const!("top dropdown quake")),
                QuickEdge::Left => (tr!("Left"), tr_const!("left side")),
                QuickEdge::Right => (tr!("Right"), tr_const!("right side")),
                QuickEdge::Bottom => (tr!("Bottom"), tr_const!("bottom foot")),
            };
            Some(
                QuickEdge::ALL
                    .into_iter()
                    .map(|value| {
                        let (label, words) = words(value);
                        Value { label: label.to_string(), pick: Pick::QuickEdge(value), on: edge == value, words }
                    })
                    .collect(),
            )
        }
        _ => None,
    }
}

/// The sentence that stands under the name of a value where the row of that setting on its page of Settings says one under its title: the channel's, from the same place, so that the two
/// cannot say different things. A list whose page of Settings says nothing under its row has none here.
pub(super) fn sentence_of(pick: &Pick) -> Option<&'static str> {
    match pick {
        Pick::UpdateChannel(channel) => Some(crate::settings_ui::update_channel_sentence(*channel)),
        _ => None,
    }
}

impl Workspace {
    /// The command: the page of the values of that setting, with the one in use lit.
    pub(super) fn open_values(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(values), Some(page)) = (values_of(command, &self.config), command.values_page()) else {
            return;
        };
        // The line round the pane in front can be switched off, and then its strength and its opacity are kept and not seen: the row of Settings is dimmed for it, and the word that a pick says is the
        // palette's way of telling it.
        let line_is_off = matches!(command, Command::ChangeActivePaneHighlightStrength | Command::ChangeActivePaneHighlightOpacity) && !self.config.focus_border;
        self.open_value_page(values, page, line_is_off, window, cx);
    }

    /// The page of `values` under the words of `page`, with the one in use ticked: the page of every list of this file and of the families of the fonts, which `terminal_look.rs` finds out of the way
    /// of the window. `unseen` says that what is picked will not show until something else is switched on, which the line that a pick says adds.
    pub(super) fn open_value_page(&mut self, values: Vec<Value>, page: ValuesPage, unseen: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        let entries = values
            .into_iter()
            .map(|value| {
                // What the window says once one is picked: the setting and the value, as the page of Settings would show it.
                let said = if unseen {
                    tr_f!("{setting}: {value} (the line round the pane in front is off)", setting = tr!(page.setting), value = value.label)
                } else {
                    tr_f!("{setting}: {value}", setting = tr!(page.setting), value = value.label)
                };
                let sentence = sentence_of(&value.pick);
                let mut entry =
                    if value.words.is_empty() { Entry::value_plain(&value.label, value.pick, said, value.on) } else { Entry::value(&value.label, value.pick, said, value.on, value.words) };
                entry.detail = sentence.map(str::to_string);
                entry
            })
            .collect();
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::values(entries, page, theme, window, cx));
        self.show_palette(palette, window, cx);
    }
}
