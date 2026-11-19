//! The switch `Draw visuals in replies` of the settings, as a Thread that is open takes it up: a block whose language is `visual` is the card of a page where the switch is on and the
//! code that it was written as where it is off, with no restart (`visual::Visual::of_fence_in`).

use super::*;

impl ChatView {
    /// Tells the Thread whether it draws the visuals of its replies (`Config::draw_visuals`). A block that was code becomes a card, or the other way round, so the rows whose words may
    /// have such a block are measured again and the others are as they were.
    pub fn set_draws_visuals(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.draws_visuals == on {
            return;
        }
        self.draws_visuals = on;
        let rows: Vec<usize> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Said(text) if may_have_a_visual(text))).map(|(ix, _)| ix).collect())
            .unwrap_or_default();
        for ix in rows {
            self.remeasure_message(ix, cx);
        }
        cx.notify();
    }
}

/// Whether the words of a reply may have a block whose language is `visual`: a look that costs nothing, and is only a reason to measure a row again.
fn may_have_a_visual(text: &str) -> bool {
    text.to_ascii_lowercase().contains("visual")
}

#[cfg(test)]
mod tests {
    use super::may_have_a_visual;

    #[test]
    fn only_a_reply_that_names_a_visual_is_measured_again() {
        assert!(may_have_a_visual("Here:\n\n```visual\n<b>hi</b>\n```\n"));
        assert!(may_have_a_visual("```Visual\n<b>hi</b>\n```"));
        assert!(!may_have_a_visual("Here is a plain answer with ```html\n<b>hi</b>\n``` in it."));
        assert!(!may_have_a_visual(""));
    }
}
