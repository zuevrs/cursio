//! The number on a page of the list of pages when something on it needs a look (b3524, after Rex Beta's count badge on a cell of its settings list): the newer versions of Cursio and of the agents on Updates,
//! and what the system said of the keys that work from anywhere on Shortcuts. It is a small round badge in the colour of a thing that waits for a person, at the right end of the row of the page and after
//! the words of its chip in a narrow window. While the fold `Advanced` is shut the fold says the number of the pages behind it. A page with nothing to look at has none, and neither has a page while a search runs:
//! the row says how many settings the search found there.

use super::*;
use crate::design::{Form, Shaped};

/// The across of the badge, in points: it is as high as it is wide, and a number of two figures makes it a little wider.
const ACROSS: f32 = 14.0;

/// The most that a badge counts out: more is told as `9+`, so that it stays a small round thing.
const MOST: usize = 9;

/// What a badge says of `count` things.
pub(super) fn words(count: usize) -> String {
    if count > MOST { format!("{MOST}+") } else { count.to_string() }
}

/// The badge: a round fill of the colour of what waits for a person, with the ink of a fill on it and the number in it.
pub(super) fn badge(count: usize, theme: &Theme) -> Div {
    let said = words(count);
    let wide = said.chars().count() > 1;
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(px(ACROSS))
        .min_w(px(ACROSS))
        .when(wide, |round| round.px(px(3.0)))
        .shaped(Form::Round)
        .bg(theme.waiting)
        .text_color(theme.on_fill)
        .text_size(px(10.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .child(SharedString::from(said))
}

impl SettingsView {
    /// How many things on `page` want a look from the person, from what the window already knows: the newer version of Cursio and the agents that have a newer version out (both only while the daily look for one
    /// is on, as the rows of the Updates page are) and the lines that the system said of the keys that work from anywhere (Shortcuts). One fact is counted in ONE place: the line on General and the block of an agent on
    /// the Agents page say a newer version in a word and open the Updates page, so they carry no number of their own. Every other page has none.
    pub(super) fn looks_wanted(&self, page: Page) -> usize {
        match page {
            Page::Updates => usize::from(self.about_newer().is_some()) + self.updates_wanted_agents(),
            Page::Shortcuts => self.trouble.len(),
            _ => 0,
        }
    }

    /// What the pages behind the fold `Advanced` count together: the fold says it on its own line while it is shut, because its pages are not drawn then and the one place that counts would be hidden.
    pub(super) fn looks_behind_fold(&self) -> usize {
        Page::ALL.iter().filter(|page| page.listed() && page.cluster() == calm::Cluster::Advanced).map(|page| self.looks_wanted(*page)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_badge_counts_out_nine_and_says_more_than_that_as_nine_and_a_plus() {
        for (count, said) in [(1, "1"), (2, "2"), (9, "9"), (10, "9+"), (120, "9+")] {
            assert_eq!(words(count), said, "{count}");
        }
    }
}
