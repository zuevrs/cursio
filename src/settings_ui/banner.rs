//! The banner at the top of a page (b3525, the way Rex Beta's pages open with one): a title, the words under it and the acts that mend it at its end. A page that has something
//! to say about itself as a whole (the file it reads has a key that cannot be used) says it once, before its rows, here, and not as a quiet line of red of its own: `Item::Trouble`
//! stays for the lines that are one fault each.
//!
//! The strip is plain, as the words of a row are: no fill and no edge. The title is 13 over 18 in the ink of what it says, the words under it are 13 over 18 in the quiet ink with
//! 8 points between them and the title, the acts stand at its end with 8 points between them, and where the window is narrow the acts go under the words (the strip wraps), so that
//! none is cut.

use super::*;

/// One banner, as a page builds it.
pub(super) struct Banner {
    /// What a test or a script calls it: the strip is `settings-banner-NAME`.
    pub(super) name: &'static str,
    /// The ink of the title: what a fault says is `danger`, and a thing that is only to be known is `warn`; the words under it are always the quiet ink.
    pub(super) ink: Hsla,
    pub(super) title: SharedString,
    /// The lines under the title, one each.
    pub(super) words: Vec<SharedString>,
    /// Lines under the words that are drawn already (a list whose parts stand in columns, `shortcut_change.rs`), one row each.
    pub(super) rows: Vec<AnyElement>,
    /// What can be done about it, each made already (a button, a link), in the order they stand at the end of the strip.
    pub(super) actions: Vec<AnyElement>,
}

/// The least that the words of a banner keep before its acts go under them, in design points.
const WORDS_LEAST: f32 = 240.0;

/// The most lines of what is wrong that the banner of the Keyboard page lists; the rest is counted, so that a file with forty slips does not make a page of red.
const KEYS_LINES_MOST: usize = 4;

/// What the banner of the Keyboard page says: the title for `count` problems of the `[keys]` table and of the prefix, and the lines under it (the first of them, and how many more
/// there are). A pure function, so that a test reads the words and not the strip.
pub(super) fn keys_banner_words(problems: &[String]) -> (String, Vec<String>) {
    let count = problems.len();
    let title = tr_n!(count, "{n} problem with the keys in the settings file", "{n} problems with the keys in the settings file");
    let mut lines: Vec<String> = problems.iter().take(KEYS_LINES_MOST).cloned().collect();
    if count > KEYS_LINES_MOST {
        lines.push(tr_f!("and {} more", count - KEYS_LINES_MOST));
    }
    (title, lines)
}

impl SettingsView {
    /// A banner as it is drawn (see the head of the file).
    pub(super) fn banner(&self, banner: Banner) -> AnyElement {
        let theme = self.theme;
        let (name, ink) = (banner.name, banner.ink);
        let words = div()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            .flex_1()
            .min_w(px(WORDS_LEAST))
            .child(div().text_size(px(13.0)).line_height(px(18.0)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(ink).child(banner.title))
            // The lines of what is wrong stand one under the other with no gap (they are one text of 18 high lines); the 8 is between them and the title.
            .children((!banner.words.is_empty()).then(|| {
                div().flex().flex_col().children(banner.words.into_iter().map(|line| div().text_size(px(13.0)).line_height(px(18.0)).text_color(theme.text_dim).child(line)))
            }))
            .children((!banner.rows.is_empty()).then(|| div().flex().flex_col().children(banner.rows)));
        let acts = (!banner.actions.is_empty()).then(|| div().flex_none().flex().flex_wrap().items_center().gap(px(controls::SM)).children(banner.actions));
        named(
            div().w_full().flex_none().mt(px(controls::SM)).flex().flex_wrap().items_start().justify_between().gap(px(controls::SM)).child(words).children(acts),
            move || format!("settings-banner-{name}"),
        )
        .into_any_element()
    }

    /// The banner at the top of the Keyboard page while the file has a problem with its keys: what is wrong under the title, and the way to the file at its end. None while the table is right.
    pub(super) fn keys_banner(&self, problems: &[String], cx: &mut Context<Self>) -> Option<Item> {
        if problems.is_empty() {
            return None;
        }
        let (title, lines) = keys_banner_words(problems);
        Some(Item::Banner(Banner {
            name: "keys",
            ink: self.theme.danger,
            title: title.into(),
            words: lines.into_iter().map(SharedString::from).collect(),
            rows: Vec::new(),
            actions: vec![self.config_link("keys-banner-config", Tone::Ground, false, None, cx)],
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slips(count: usize) -> Vec<String> {
        (0..count).map(|at| format!("keys.slip{at} is not a command: it is left out")).collect()
    }

    #[test]
    fn the_title_counts_the_problems_and_the_lines_are_the_first_few_and_how_many_more() {
        let (one, lines) = keys_banner_words(&slips(1));
        assert_eq!(lines.len(), 1);
        let (two, _) = keys_banner_words(&slips(2));
        assert!(one.contains('1') && two.contains('2'), "the title says how many: {one:?}, {two:?}");
        assert_ne!(one.replace('1', "#"), two.replace('2', "#"), "one problem is said in the singular and two in the plural");
        let (_, lines) = keys_banner_words(&slips(KEYS_LINES_MOST));
        assert_eq!(lines.len(), KEYS_LINES_MOST, "all of them fit");
        let (title, lines) = keys_banner_words(&slips(KEYS_LINES_MOST + 3));
        assert!(title.contains(&(KEYS_LINES_MOST + 3).to_string()), "the title counts them all: {title:?}");
        assert_eq!(lines.len(), KEYS_LINES_MOST + 1, "the first lines and one that counts the rest");
        assert!(lines.last().is_some_and(|last| last.contains('3')), "the last line counts what is left out: {lines:?}");
        assert_eq!(lines[0], "keys.slip0 is not a command: it is left out", "what the file got wrong is said as it is");
    }
}
