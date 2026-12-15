//! The palette's commands for the look of the terminal that are not a short list of words (b5132, b5138, b5139, b5141, b5143; Rex Beta's palette sets them by words where ours opens Settings): the colours of a
//! selection (`Change selection background colour...`, `Change selection foreground colour...`), the size of the text typed (`Change Terminal font size...`), how far apart the characters are
//! (`Change character spacing...`), the room round the text of a pane typed in points (`Change horizontal padding...`, `Change vertical padding...`) and the family the text is drawn in
//! (`Change Terminal font family...`, a list of the monospaced fonts of this computer that is looked for out of the way of the window) and the time between the cursor's blinks in milliseconds
//! (`Change cursor blink interval...`, b5126: it took Settings to the row of the stepper before, and has no door to it now).
//!
//! Each answer is the pick that the control of that setting on the Terminal page makes (`Pick::SelectionBg`, `Pick::SelectionFg`, `Pick::FontSize`, `Pick::FontCellWidth`, `Pick::TerminalPaddingX`,
//! `Pick::TerminalPaddingY`, `Pick::FontFamily`, `Pick::CursorBlinkInterval`, handed on as `WorkspaceEvent::Setting`), so the file, a Settings page that is open and the panes follow as they do for a press there; no second place keeps
//! what is typed. A text that cannot be read is asked again with what is wrong with it said where the question was, and a number out of the range is never written: the range is the page's own
//! (`TEXT_SIZES`, `CELL_WIDTH_PERCENT`, `PADDING_RANGE`, `BLINK_INTERVALS`).

use super::setting_lists::Value;
use super::*;
use crate::config::{CellWidth, ColourSetting};
use crate::font_cells::CELL_WIDTH_PERCENT;
use crate::palette::{Ask, Palette, ValuesPage};
use crate::selection_look::{self, Keys, LeftOut};
use crate::settings_ui::TEXT_SIZES;

/// Which question an answer of the palette is for.
pub(super) const SELECTION_BACKGROUND: &str = "selection-background-colour";
pub(super) const SELECTION_FOREGROUND: &str = "selection-foreground-colour";
pub(super) const FONT_SIZE: &str = "terminal-font-size";
pub(super) const CHARACTER_SPACING: &str = "character-spacing";
pub(super) const HORIZONTAL_PADDING: &str = "padding-horizontal";
pub(super) const VERTICAL_PADDING: &str = "padding-vertical";
pub(super) const BLINK_INTERVAL: &str = "cursor-blink-interval";

/// The two rooms round the text of a pane, each a number of points of its own: at the two sides (`terminal.padding_x`) and under the last row (`terminal.padding_y`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaddingSide {
    Horizontal,
    Vertical,
}

impl PaddingSide {
    /// The question that an answer of the palette is for.
    fn question(self) -> &'static str {
        match self {
            PaddingSide::Horizontal => HORIZONTAL_PADDING,
            PaddingSide::Vertical => VERTICAL_PADDING,
        }
    }
}

/// The page of the families of the fonts: the words that stand over it and on its chip, and what a pick is told as.
const FONT_PAGE: ValuesPage = ValuesPage { placeholder: tr_const!("Select Terminal font\u{2026}"), chip: tr_const!("Font"), setting: tr_const!("Terminal font") };

/// The two colours of a selection: the fill (`selection_bg`) and the colour of the selected text (`selection_fg`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectionPart {
    Background,
    Foreground,
}

/// What was typed, told back in a line that is asked again, cut where a long one would fill the question.
fn told_back(typed: &str) -> String {
    let shown = crate::graphemes::head(typed, 20);
    let dots = if shown.len() < typed.len() { "\u{2026}" } else { "" };
    format!("{shown}{dots}")
}

/// A number as a person writes it: no point at the end of a whole one, one digit after it otherwise.
fn plain(number: f32) -> String {
    let text = format!("{number:.1}");
    text.strip_suffix(".0").map_or_else(|| text.clone(), str::to_string)
}

/// The unit that may stand after a number of points, taken off: `14pt`, `14 points`, `14px` (a point and a pixel of the window are one).
fn without_unit(typed: &str) -> &str {
    ["points", "point", "pt", "px"].iter().find_map(|unit| typed.strip_suffix(unit)).unwrap_or(typed).trim()
}

/// What a person typed as the size of the text, in points: a number with one place of the decimals at most, with `pt` after it or not, between the least and the most of the stepper on the Terminal
/// page. What is none is told in the words that stand over the question when it is asked again.
pub(super) fn font_size_for(text: &str) -> Result<f32, String> {
    let typed = text.trim().to_lowercase();
    let number = without_unit(&typed);
    if number.is_empty() {
        return Err(tr!("Type a size in points").to_string());
    }
    match number.parse::<f64>() {
        Ok(size) if size.is_finite() => {
            // The file keeps a tenth of a point at the finest (`Step::tenth` of the stepper).
            let size = ((size * 10.0).round() / 10.0) as f32;
            if (TEXT_SIZES.0..=TEXT_SIZES.1).contains(&size) {
                Ok(size)
            } else {
                Err(tr_f!("A font size goes from {least} to {most} points", least = TEXT_SIZES.0, most = TEXT_SIZES.1))
            }
        }
        _ => Err(tr_f!("{typed} is not a size in points", typed = told_back(number))),
    }
}

/// The size as the question has it in its line and as the notice says it: `13`, `13.5`.
pub(super) fn size_words(size: f32) -> String {
    plain(size)
}

/// What a person typed as a room round the text of a pane, in points: a number with one place of the decimals at most, with `pt` after it or not, between the least and the most of the steppers on the
/// Terminal page (`PADDING_RANGE`). What is none is told in the words that stand over the question when it is asked again.
pub(super) fn padding_for(text: &str) -> Result<f32, String> {
    let typed = text.trim().to_lowercase();
    let number = without_unit(&typed);
    if number.is_empty() {
        return Err(tr!("Type a number of points").to_string());
    }
    match number.parse::<f64>() {
        Ok(room) if room.is_finite() => {
            // The file keeps a tenth of a point at the finest, as the size of the text does; `-0.04` is nothing, and the file keeps no `-0`.
            let room = ((room * 10.0).round() / 10.0) as f32 + 0.0;
            let (least, most) = crate::config::PADDING_RANGE;
            if (least..=most).contains(&room) {
                Ok(room)
            } else {
                Err(tr_f!("A padding goes from {least} to {most} points", least = least, most = most))
            }
        }
        _ => Err(tr_f!("{typed} is not a number of points", typed = told_back(number))),
    }
}

/// The room as the question has it in its line and as the notice says it: `10`, `10.5`.
pub(super) fn padding_words(room: f32) -> String {
    plain(room)
}

/// The unit that may stand after a number of milliseconds, taken off: `500ms`, `500 ms`, `500 milliseconds`.
fn without_millis(typed: &str) -> &str {
    ["milliseconds", "millisecond", "msec", "ms"].iter().find_map(|unit| typed.strip_suffix(unit)).unwrap_or(typed).trim()
}

/// What a person typed as the time that a blinking cursor is lit and then dark, in milliseconds: a number with `ms` after it or not, between the least and the most of the stepper on the Terminal page
/// (`BLINK_INTERVALS`). The file keeps whole milliseconds, so a fraction is rounded to the nearest one. What is none is told in the words that stand over the question when it is asked again.
pub(super) fn blink_interval_for(text: &str) -> Result<u32, String> {
    let typed = text.trim().to_lowercase();
    let number = without_millis(&typed);
    if number.is_empty() {
        return Err(tr!("Type a number of milliseconds").to_string());
    }
    match number.parse::<f64>() {
        Ok(ms) if ms.is_finite() => {
            let (least, most) = crate::config::BLINK_INTERVALS;
            let ms = ms.round();
            if (f64::from(least)..=f64::from(most)).contains(&ms) {
                Ok(ms as u32)
            } else {
                Err(tr_f!("A blink interval goes from {least} to {most} milliseconds", least = least, most = most))
            }
        }
        _ => Err(tr_f!("{typed} is not a number of milliseconds", typed = told_back(number))),
    }
}

/// The time as the question has it in its line: `530`.
pub(super) fn blink_words(ms: u32) -> String {
    ms.to_string()
}

/// The least and the most that points of spacing may be: the file's own bound (`CellWidth::within`, a dozen).
fn points_bound() -> f32 {
    match CellWidth::Points(f32::MAX).within() {
        CellWidth::Points(limit) => limit,
        CellWidth::Percent(_) => 12.0,
    }
}

/// The least and the most that the spacing may be moved in percent of the width the font gives: 80 to 130 percent of it is -20 and +30.
fn spacing_bounds() -> (i32, i32) {
    ((CELL_WIDTH_PERCENT.0 - 100.0).round() as i32, (CELL_WIDTH_PERCENT.1 - 100.0).round() as i32)
}

/// The least and the most that the width may be, in percent of the width the font gives, as the Terminal page counts it: 80 and 130.
fn share_bounds() -> (i32, i32) {
    (CELL_WIDTH_PERCENT.0.round() as i32, CELL_WIDTH_PERCENT.1.round() as i32)
}

/// What a person typed as the spacing, as the width it makes: the percentage of the width the font gives that the Terminal page shows (`110%`: 100 is the font's own), or by how much it is moved
/// from that (`+10%`, `-5%`), or points (`1`, `1pt`, `-0.5pt`), as Rex Beta's command takes them. A percentage without a sign is read as the page counts it, and as a move where it is too small to be
/// that (`10%` was always a move, and a share is 80 to 130, a move -20 to +30, so the two cannot be taken for each other). A percentage is rounded to a whole one, as the page's stepper counts, and
/// points to a tenth.
pub(super) fn spacing_for(text: &str) -> Result<CellWidth, String> {
    // The minus that a keyboard layout or a paste may give is the sign, not a letter.
    let typed = text.trim().replace('\u{2212}', "-").to_lowercase();
    if typed.is_empty() {
        return Err(tr!("Type a spacing in percent, such as 110%").to_string());
    }
    let (number, percent) = match typed.strip_suffix('%') {
        Some(number) => (number.trim(), true),
        None => (without_unit(&typed), false),
    };
    let Some(typed_number) = number.parse::<f64>().ok().filter(|number| number.is_finite()) else {
        return Err(tr_f!("{typed} is not a spacing", typed = told_back(&typed)));
    };
    if percent {
        let said = typed_number.round() as i64;
        let (fewest, widest) = share_bounds();
        let (narrower, wider) = spacing_bounds();
        let share = if !typed.starts_with(['+', '-']) && (i64::from(fewest)..=i64::from(widest)).contains(&said) {
            said
        } else if (i64::from(narrower)..=i64::from(wider)).contains(&said) {
            100 + said
        } else {
            return Err(tr_f!("A character spacing goes from {least} to {most} percent", least = fewest, most = widest));
        };
        return Ok(CellWidth::Percent(share as f32));
    }
    let points = ((typed_number * 10.0).round() / 10.0) as f32;
    let limit = points_bound();
    if !(-limit..=limit).contains(&points) {
        return Err(tr_f!("A character spacing moves from {least} to {most} points", least = -limit, most = limit));
    }
    // Nothing moved is the font's own, however it was typed: the file keeps no `+0pt`.
    Ok(if points == 0.0 { CellWidth::default() } else { CellWidth::Points(points) })
}

/// How a spacing is told, in the one unit of the Terminal page's row (`Cell width`): the percentage of the width the font gives, `110%`, `100%` for the font's own. A width that the file keeps in
/// points is told as the nearest percentage at this size of the text, as the page tells it. Typed again, it is the same width in percent.
pub(super) fn spacing_words(width: CellWidth, font_size: f32) -> String {
    format!("{:.0}%", width.approx_percent(font_size).round())
}

/// What a person typed as a colour: nothing is the look's own, `#rrggbb` (or `#rgb`) is that colour, and anything else is no colour.
pub(super) fn colour_for(text: &str) -> Result<Option<ColourSetting>, String> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    ColourSetting::from_text(text).map(Some).ok_or_else(|| tr!("Not a color: write it as #rrggbb").to_string())
}

/// The sentence that says what a colour came to, once it is written: the colour, or the look's own where it was left empty, and, where it will not be used (it cannot be told from the pane, or the
/// words cannot be read on it), how it read and what is used instead, in the words of the Terminal page.
pub(super) fn selection_said(part: SelectionPart, colour: Option<ColourSetting>, left_out: Option<LeftOut>) -> String {
    let said = match (part, colour) {
        (SelectionPart::Background, Some(colour)) => tr_f!("Selection background is now {colour}", colour = colour.hex()),
        (SelectionPart::Background, None) => tr!("Selection background is the look\u{2019}s own").to_string(),
        (SelectionPart::Foreground, Some(colour)) => tr_f!("Selection foreground is now {colour}", colour = colour.hex()),
        (SelectionPart::Foreground, None) => tr!("Selection foreground is the cells\u{2019} own").to_string(),
    };
    match left_out {
        Some(left) => format!("{said}. {}", left.words()),
        None => said,
    }
}

/// The families the list of `Change Terminal font family...` has, from the monospaced ones that were found: the one that is set whatever it is (so that what is in use can be seen and kept, as the chips of the
/// page keep it), and the family of the system's own Terminal first where the machine has it, as Settings does.
pub(super) fn family_values(set: &str, found: Vec<String>) -> Vec<Value> {
    let set = set.trim();
    let mut names = found;
    if !set.is_empty() && !names.iter().any(|name| name.eq_ignore_ascii_case(set)) {
        names.insert(0, set.to_string());
    }
    // The same order as the chips of the Terminal page: `own_mono_first` of `settings_ui.rs`, a private function of that window.
    if let Some(own) = crate::os_fonts::fonts().mono.first()
        && let Some(at) = names.iter().position(|name| name.eq_ignore_ascii_case(own))
    {
        let own = names.remove(at);
        names.insert(0, own);
    }
    names.into_iter().map(|name| Value { on: name.eq_ignore_ascii_case(set), pick: Pick::FontFamily(name.clone()), label: name, words: "" }).collect()
}

impl Workspace {
    /// The question that `what` is for, with `preset` already in the line and `hint` under it.
    fn ask_terminal_look(&mut self, what: &'static str, preset: String, hint: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask { what, state: String::new(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// `Change Terminal font size...`: the size now is in the line.
    pub(super) fn ask_font_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hint = tr_f!("Font size in points, from {least} to {most}", least = TEXT_SIZES.0, most = TEXT_SIZES.1);
        self.ask_terminal_look(FONT_SIZE, size_words(self.font_size), hint, window, cx);
    }

    /// `Change character spacing...`: the spacing now is in the line.
    pub(super) fn ask_character_spacing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (least, most) = share_bounds();
        let hint = tr_f!("Character spacing in percent, {least} to {most}; 100 is the font\u{2019}s own", least = least, most = most);
        let (width, size) = (self.config.font.cell_width, self.config.font.size);
        self.ask_terminal_look(CHARACTER_SPACING, spacing_words(width, size), hint, window, cx);
    }

    /// `Change horizontal padding...` and `Change vertical padding...` (b5143): the room now is in the line, with the least, the most and the usual one under it.
    pub(super) fn ask_padding(&mut self, side: PaddingSide, window: &mut Window, cx: &mut Context<Self>) {
        let (least, most) = crate::config::PADDING_RANGE;
        let (now, hint) = match side {
            PaddingSide::Horizontal => (
                self.config.terminal.room_x(),
                tr_f!(
                    "Horizontal padding in points, {least} to {most}; {usual} is usual",
                    least = least,
                    most = most,
                    usual = crate::config::PADDING_USUAL
                ),
            ),
            PaddingSide::Vertical => (
                self.config.terminal.room_y(),
                tr_f!(
                    "Vertical padding in points, {least} to {most}; {usual} is usual",
                    least = least,
                    most = most,
                    usual = crate::config::PADDING_Y_USUAL
                ),
            ),
        };
        self.ask_terminal_look(side.question(), padding_words(now), hint, window, cx);
    }

    /// `Change cursor blink interval...` (b5126): the time now is in the line, with the least, the most and the usual one under it.
    pub(super) fn ask_blink_interval(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (least, most) = crate::config::BLINK_INTERVALS;
        let hint = tr_f!(
            "Blink interval in milliseconds, {least} to {most}; {usual} is usual",
            least = least,
            most = most,
            usual = crate::config::BLINK_USUAL_MS
        );
        self.ask_terminal_look(BLINK_INTERVAL, blink_words(self.config.terminal.blink_half_ms()), hint, window, cx);
    }

    /// `Change selection background colour...` and `Change selection foreground colour...`: the colour now is in the line, nothing where the look's own is used.
    pub(super) fn ask_selection_colour(&mut self, part: SelectionPart, window: &mut Window, cx: &mut Context<Self>) {
        let (what, now) = match part {
            SelectionPart::Background => (SELECTION_BACKGROUND, self.config.terminal.selection_bg),
            SelectionPart::Foreground => (SELECTION_FOREGROUND, self.config.terminal.selection_fg),
        };
        let hint = tr!("A color such as #264f78, or nothing for the look\u{2019}s own").to_string();
        self.ask_terminal_look(what, now.map(ColourSetting::hex).unwrap_or_default(), hint, window, cx);
    }

    /// An answer of the palette that was one of this file's questions: whether it was. What cannot be read is asked again, in the words that say what is wrong.
    pub(super) fn terminal_look_answered(&mut self, what: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match what {
            FONT_SIZE => match font_size_for(text) {
                Ok(size) => {
                    // The default is what the page's stepper writes; the window that was zoomed away from it is brought to it at once, as `Actual size` does, and the other computers follow.
                    cx.emit(WorkspaceEvent::Setting(Pick::FontSize(size)));
                    self.apply_font_size(size, cx);
                    self.notice(tr_f!("Font size is now {size} points", size = size_words(size)), false, cx);
                }
                Err(why) => self.ask_again(FONT_SIZE, text, why, window, cx),
            },
            CHARACTER_SPACING => match spacing_for(text) {
                Ok(width) => {
                    cx.emit(WorkspaceEvent::Setting(Pick::FontCellWidth(width)));
                    let said = if width.is_usual() {
                        tr!("Character spacing is the width the font gives").to_string()
                    } else {
                        tr_f!("Character spacing is now {spacing}", spacing = spacing_words(width, self.config.font.size))
                    };
                    self.notice(said, false, cx);
                }
                Err(why) => self.ask_again(CHARACTER_SPACING, text, why, window, cx),
            },
            HORIZONTAL_PADDING => self.padding_answered(PaddingSide::Horizontal, text, window, cx),
            VERTICAL_PADDING => self.padding_answered(PaddingSide::Vertical, text, window, cx),
            BLINK_INTERVAL => match blink_interval_for(text) {
                Ok(ms) => {
                    // The pick that the stepper of the same row on the Terminal page makes: the time alone is written, and the older word of the speed goes out of the file with it.
                    cx.emit(WorkspaceEvent::Setting(Pick::CursorBlinkInterval(ms)));
                    self.notice(tr_f!("Cursor blink interval is now {time}", time = crate::elapsed::millis(ms)), false, cx);
                }
                Err(why) => self.ask_again(BLINK_INTERVAL, text, why, window, cx),
            },
            SELECTION_BACKGROUND => self.selection_answered(SelectionPart::Background, text, window, cx),
            SELECTION_FOREGROUND => self.selection_answered(SelectionPart::Foreground, text, window, cx),
            _ => return false,
        }
        true
    }

    /// The room that was typed is the one that is used: the pick that the stepper of the same room on the Terminal page makes, so that the file, a page of Settings that is open and the panes follow.
    fn padding_answered(&mut self, side: PaddingSide, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        match padding_for(text) {
            Ok(room) => {
                let (pick, said) = match side {
                    PaddingSide::Horizontal => (Pick::TerminalPaddingX(room), tr_f!("Horizontal padding is now {room}pt", room = padding_words(room))),
                    PaddingSide::Vertical => (Pick::TerminalPaddingY(room), tr_f!("Vertical padding is now {room}pt", room = padding_words(room))),
                };
                cx.emit(WorkspaceEvent::Setting(pick));
                self.notice(said, false, cx);
            }
            Err(why) => self.ask_again(side.question(), text, why, window, cx),
        }
    }

    /// The colour that was typed is the one that is used. The notice asks the look what it makes of the colour with the other one as it is now (the window's config is still the old one until the pick
    /// has gone round), so that a colour that cannot be read on the pane says so at once and not only on the page.
    fn selection_answered(&mut self, part: SelectionPart, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let what = match part {
            SelectionPart::Background => SELECTION_BACKGROUND,
            SelectionPart::Foreground => SELECTION_FOREGROUND,
        };
        match colour_for(text) {
            Ok(colour) => {
                let mut terminal = self.config.terminal.clone();
                let pick = match part {
                    SelectionPart::Background => {
                        terminal.selection_bg = colour;
                        Pick::SelectionBg(colour)
                    }
                    SelectionPart::Foreground => {
                        terminal.selection_fg = colour;
                        Pick::SelectionFg(colour)
                    }
                };
                let verdict = selection_look::verdict(&Keys::of(&terminal), &self.theme.term);
                let left_out = match part {
                    SelectionPart::Background => verdict.fill_left_out,
                    SelectionPart::Foreground => verdict.text_left_out,
                };
                cx.emit(WorkspaceEvent::Setting(pick));
                self.notice(selection_said(part, colour, left_out), left_out.is_some(), cx);
            }
            Err(why) => self.ask_again(what, text, why, window, cx),
        }
    }

    /// The question again, with what was typed in the line and what is wrong with it said where the question was.
    fn ask_again(&mut self, what: &'static str, typed: &str, why: String, window: &mut Window, cx: &mut Context<Self>) {
        let hint = tr_f!("{why}. Type it again", why = why);
        self.ask_terminal_look(what, typed.trim().to_string(), hint, window, cx);
    }

    /// `Change Terminal font family...`: the monospaced fonts of this computer are looked for out of the way of the window (the first time it takes a while: every family is measured, as Settings does for its
    /// chips), and the list opens when they are found, the family in use ticked. A palette that was opened meanwhile is left as the person has it.
    pub(super) fn open_font_families(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text_system = cx.text_system().clone();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx.background_executor().spawn(async move { crate::termfont::discover_monospace(&text_system) }).await;
            let _ = this.update_in(cx, |this, window, cx| this.show_font_families(found, window, cx));
        })
        .detach();
    }

    /// The list of the families that were found.
    fn show_font_families(&mut self, found: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        let values = family_values(&self.config.font.family, found);
        if values.is_empty() {
            self.notice(tr!("No monospaced fonts were found on this computer"), true, cx);
            return;
        }
        self.open_value_page(values, FONT_PAGE, false, window, cx);
    }
}
