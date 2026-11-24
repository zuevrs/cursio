//! `Change line height...`: the one setting of the Terminal page that a number is typed for. The palette asks for the adjustment in percent, from -25 to 100 (0 is the
//! spacing the font gives), as Rex Beta's command of the same name does, and the answer is the pick that the page's own stepper makes
//! (`Pick::FontLineHeight`), so the file, a Settings page that is open and the panes follow as they do for a press on the stepper. What cannot be read is asked
//! again with what was typed and what is wrong with it said where the question was; a number out of the range is never written (the file's own bound is the same,
//! `config::LINE_HEIGHTS`, and says "0.75 to 2.0 times": the adjustment is that times 100, less 100).

use super::*;
use crate::config::LINE_HEIGHTS;
use crate::palette::{Ask, Palette};

/// Which question an answer of the palette is for.
pub(super) const LINE_HEIGHT: &str = "line-height-adjustment";

/// The least and the most that the line height may be moved, in percent: `font.line_height` goes from 0.75 to 2.0 times the spacing the font gives, which is -25 and +100.
pub(super) fn adjustment_bounds() -> (i32, i32) {
    (adjustment_of(LINE_HEIGHTS.0), adjustment_of(LINE_HEIGHTS.1))
}

/// The adjustment, in whole percent, that a line height stands for: 1.25 is 25 and 0.9 is -10.
pub(super) fn adjustment_of(line_height: f32) -> i32 {
    ((line_height - 1.0) * 100.0).round() as i32
}

/// What a person typed as an adjustment, as the line height it makes: a number of percent, with a sign or without and with a `%` after it or not (`25`, `+25`, `-10`,
/// `25 %`); a fraction is rounded to a whole percent, as the file keeps no finer step. What is none is told in the words that stand over the question when it is asked
/// again.
pub(super) fn line_height_for(text: &str) -> Result<f32, String> {
    // The minus that a keyboard layout or a paste may give is the sign, not a letter.
    let typed = text.trim().replace('\u{2212}', "-");
    let typed = typed.strip_suffix('%').unwrap_or(&typed).trim();
    if typed.is_empty() {
        return Err(tr!("Type a number of percent").to_string());
    }
    let percent = match typed.parse::<f64>() {
        Ok(percent) if percent.is_finite() => percent.round(),
        _ => {
            // What was typed is told back, cut where a long line would fill the question.
            let shown = crate::graphemes::head(typed, 20);
            let dots = if shown.len() < typed.len() { "\u{2026}" } else { "" };
            return Err(tr_f!("{typed} is not a number of percent", typed = format!("{shown}{dots}")));
        }
    };
    let (least, most) = adjustment_bounds();
    if !(f64::from(least)..=f64::from(most)).contains(&percent) {
        return Err(tr_f!("A line height moves from {least} to {most} percent", least = least, most = most));
    }
    Ok((100.0 + percent as f32) / 100.0)
}

/// How an adjustment is told: `+25%`, `-10%` and `0%`.
fn percent_words(adjustment: i32) -> String {
    if adjustment == 0 { "0%".to_string() } else { format!("{adjustment:+}%") }
}

impl Workspace {
    /// The command: the question, with the adjustment that is in use now already in the line.
    pub(super) fn ask_line_height(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (least, most) = adjustment_bounds();
        let hint = tr_f!(
            "Type a line height adjustment in percent, from {least} to {most} (0 is the spacing the font gives). Enter sets it, Esc leaves.",
            least = least,
            most = most
        );
        self.ask_adjustment(adjustment_of(self.config.font.line_height).to_string(), hint, window, cx);
    }

    fn ask_adjustment(&mut self, preset: String, hint: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask { what: LINE_HEIGHT, state: String::new(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// An answer of the palette that was one of this file's questions: whether it was.
    pub(super) fn setting_asks_answered(&mut self, what: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if what != LINE_HEIGHT {
            return false;
        }
        match line_height_for(text) {
            Ok(height) => {
                cx.emit(WorkspaceEvent::Setting(Pick::FontLineHeight(height)));
                self.notice(tr_f!("Line height is now {percent}", percent = percent_words(adjustment_of(height))), false, cx);
            }
            // Asked again, with what was typed and what is wrong with it said where the question was.
            Err(why) => {
                let hint = tr_f!("{why}. Type it again, or press Esc to leave.", why = why);
                self.ask_adjustment(text.trim().to_string(), hint, window, cx);
            }
        }
        true
    }
}
