//! The listening strip over a Thread's field (b3286). While dictation is on, the card of the field has a strip over it, as Cursor's voice input has: a live chart of the
//! microphone, the words heard so far, and the buttons that end the talk (`Cancel recording`, `Stop recording`, `Send voice input`); while the last words are awaited it says
//! `Processing voice input…`, and where there was no way to listen it says `Voice input unavailable` and why. The talk itself is the window's (`voice.rs`, `dictation.rs`): this
//! only shows what is pushed to the Thread that has the keyboard (`Workspace::dictation_bar`), and a press on a button is a command of the window (`summon::Command`), as the
//! microphone's own press is.

use super::*;
use crate::dictation::{Bar, Stage};
use crate::summon::{Command, send};

/// The chart: how many bars it draws, how wide each is, how far apart two are, and how high the least and the most of them are.
const BARS: usize = 30;
const BAR_WIDTH: f32 = 2.0;
const BAR_GAP: f32 = 2.0;
const BAR_LEAST: f32 = 2.0;
const BAR_MOST: f32 = 16.0;
/// The size of the strip's words.
const STRIP_TEXT: f32 = 12.0;

/// How high a bar is for a level of the microphone (from 0 to 1, which `speech` has already stretched to what a voice reaches): a quiet room is still seen to move.
fn height(level: f32) -> f32 {
    BAR_LEAST + (BAR_MOST - BAR_LEAST) * level.clamp(0.0, 1.0)
}

/// The bars of the chart, `BARS` of them and oldest first: the last levels, and in front of them, while a talk is young, the least bar, so that the chart is as wide at the
/// first word as at the last and the buttons beside it do not move.
pub(super) fn chart(levels: &[f32]) -> Vec<f32> {
    let kept = &levels[levels.len().saturating_sub(BARS)..];
    let mut bars = vec![BAR_LEAST; BARS - kept.len()];
    bars.extend(kept.iter().map(|level| height(*level)));
    bars
}

impl ChatView {
    /// The strip follows dictation: it is shown while the talk is on (or could not begin) and none when it is over. The window pushes it to the Thread that has the keyboard and
    /// to no other.
    pub fn set_dictation(&mut self, bar: Option<Bar>, cx: &mut Context<Self>) {
        if self.dictation != bar {
            self.dictation = bar;
            cx.notify();
        }
    }

    /// What the strip shows now, for a test of the window that pushes it.
    #[cfg(test)]
    pub fn dictation(&self) -> Option<&Bar> {
        self.dictation.as_ref()
    }

    /// The strip over the card while dictation is on, or nothing.
    pub(super) fn dictation_strip(&self) -> Option<AnyElement> {
        // The names of one frame: a strip that is gone leaves none of them.
        for name in ["chat-dictation", "chat-dictation-cancel", "chat-dictation-stop", "chat-dictation-send", "chat-dictation-chart", "chat-dictation-words"] {
            crate::probe::forget_exact(name);
        }
        let bar = self.dictation.as_ref()?;
        let theme = self.theme;
        let button = |id: &'static str, icon: &'static str, tip: &'static str, command: Command| {
            crate::probe::named(
                crate::controls::icon_button(id, icon, theme).tip(tip, None).on_click(move |_: &ClickEvent, _, _| send(command)),
                move || id.to_string(),
            )
        };
        let words = |text: SharedString, id: &'static str| {
            crate::probe::named(div().flex_1().min_w_0().truncate().text_color(dim(theme)).child(text), move || id.to_string())
        };
        let strip = div()
            .w_full()
            .min_w_0()
            .mb(px(S1))
            .px(px(S2))
            .py(px(2.0))
            .flex()
            .items_center()
            .gap(px(S2))
            .rounded(px(crate::design::R_SMALL))
            .bg(field_ground(theme))
            .text_size(px(STRIP_TEXT))
            .text_color(theme.text.opacity(0.9));
        let strip = match bar.stage {
            Stage::Listening => {
                let heard = if bar.words.is_empty() { SharedString::from(tr!("Listening…")) } else { SharedString::from(bar.words.clone()) };
                let bars = div().flex_none().h(px(BAR_MOST)).flex().items_center().gap(px(BAR_GAP)).children(
                    chart(&bar.levels).into_iter().map(|high| div().w(px(BAR_WIDTH)).h(px(high)).flex_none().bg(dim(theme))),
                );
                strip
                    .child(button("chat-dictation-cancel", assets::CLOSE, tr!("Cancel recording"), Command::DictateCancel))
                    .child(crate::probe::named(bars, || "chat-dictation-chart".to_string()))
                    .child(words(heard, "chat-dictation-words"))
                    // The stop of a recording keeps the words in the field: a check. (The one square is what stops a turn, `controls::stop_mark`.)
                    .child(button("chat-dictation-stop", assets::CHECK, tr!("Stop recording"), Command::Dictate))
                    .child(button("chat-dictation-send", assets::SEND, tr!("Send voice input"), Command::DictateSend))
            }
            Stage::Processing => strip
                .child(button("chat-dictation-cancel", assets::CLOSE, tr!("Cancel recording"), Command::DictateCancel))
                .child(words(SharedString::from(tr!("Processing voice input…")), "chat-dictation-words")),
            Stage::Unavailable => {
                let title = div().flex_none().child(tr!("Voice input unavailable"));
                strip
                    .child(title)
                    .child(words(SharedString::from(bar.words.clone()), "chat-dictation-words"))
                    .child(button("chat-dictation-cancel", assets::CLOSE, tr!("Close"), Command::DictateCancel))
            }
        };
        Some(crate::probe::named(strip, || "chat-dictation".to_string()).into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chart_is_always_as_many_bars_and_the_last_levels_are_at_its_end() {
        assert_eq!(chart(&[]), vec![BAR_LEAST; BARS], "a talk that has not made a sound is a flat chart of the whole width");
        let young = chart(&[0.5]);
        assert_eq!(young.len(), BARS);
        assert!(young[..BARS - 1].iter().all(|bar| *bar == BAR_LEAST), "the room in front is the least bar");
        assert_eq!(young[BARS - 1], height(0.5));
        let long: Vec<f32> = (0..BARS * 3).map(|step| step as f32 / (BARS * 3) as f32).collect();
        let kept = chart(&long);
        assert_eq!(kept.len(), BARS);
        assert_eq!(kept[BARS - 1], height(long[long.len() - 1]), "the newest is last");
        assert_eq!(kept[0], height(long[long.len() - BARS]), "and the oldest of those kept is first");
    }

    #[test]
    fn a_bar_is_between_the_least_and_the_most_whatever_the_microphone_says() {
        assert_eq!(height(0.0), BAR_LEAST);
        assert_eq!(height(1.0), BAR_MOST);
        assert_eq!((height(-3.0), height(7.0)), (BAR_LEAST, BAR_MOST));
        assert!(height(0.25) < height(0.5) && height(0.5) < height(0.75), "louder is higher");
    }
}
