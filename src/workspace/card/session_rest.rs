//! The lines at the foot of the list of All folders that bring the rest of an agent's sessions (`sessions::scope`).
//!
//! The list is made of what a person works in: the folders of the Projects and what Cursio began. What an agent has besides is its rest, and it comes only when it is asked for: one line
//! for each agent that keeps files and has some beyond the rows says how many files stand there, a press brings a page of its rows (the newest first) into the same list, and once they
//! are in, another line brings the next page and one puts them away. What was asked for is kept with the layout, for each agent.

use super::session_rows::Filter;
use super::session_tail::Tail;
use super::*;
use crate::sessions::Product;
use crate::sessions::scope::{Behind, PAGE};

/// The most rows of one agent's rest that the presses bring: a person who wants an older session has the search, which asks the rest when it is asked.
const MOST: usize = sessions::scope::MOST_REST;

/// Whether the filter of the list leaves the agent's rest in the list: no words, states or pull requests narrow it, and the agents it is narrowed to (none is all of them) have this one.
fn leaves_rest(filter: &Filter, key: &str) -> bool {
    filter.text.trim().is_empty() && filter.states.is_empty() && filter.prs.is_empty() && (filter.agents.is_empty() || filter.agents.contains(key))
}

/// The stops of the lines of the rest, in the order they are drawn: for each agent the one that brings its sessions (when some stand behind the rows), and, where they were asked for,
/// the one that puts them away.
pub(super) fn stops_of(lines: &[Behind], filter: &Filter) -> Vec<Tail> {
    let mut stops = Vec::new();
    for line in lines.iter().filter(|line| leaves_rest(filter, line.product.key())) {
        if line.left > 0 {
            stops.push(Tail::Rest(line.product.key().to_string()));
        }
        if line.open {
            stops.push(Tail::RestHide(line.product.key().to_string()));
        }
    }
    stops
}

/// A press on the line that brings the sessions of `product`: a page more of them is asked for, to the most there is.
pub(super) fn bring_more(rest: &mut Vec<(Product, usize)>, product: Product) {
    match rest.iter_mut().find(|(asked, _)| *asked == product) {
        Some((_, rows)) => *rows = rows.saturating_add(PAGE).min(MOST),
        None => rest.push((product, PAGE)),
    }
}

/// A press on the line that puts the sessions of `product` away: none of them is asked for.
pub(super) fn put_away(rest: &mut Vec<(Product, usize)>, product: Product) {
    rest.retain(|(asked, _)| *asked != product);
}

/// What the line that brings the sessions says: the agent, and how many files stand behind the rows (a count that a file with nothing asked in it makes a little too high). The count has
/// its thousands told apart as every count of the window has (`diff::thousands`): `5,000` in English and `5 000` in Russian, and not `5000`. The sessions it brings are called the OTHER
/// sessions, as the line that puts them away and the tip of this one call them.
pub(super) fn bring_words(name: &str, left: usize, open: bool) -> String {
    let left = crate::diff::thousands(left);
    if open {
        tr_f!("Show more sessions of {name} ({left})", name = name, left = left)
    } else {
        tr_f!("Show other sessions of {name} ({left})", name = name, left = left)
    }
}

impl Workspace {
    /// What stands behind the rows of the list of All folders that is shown for `root`: none for the list of a project, of a Computer, or while it is not read.
    pub(super) fn rest_lines(&self, root: &Path) -> &[Behind] {
        if self.machine.is_some() || !self.session_all() {
            return &[];
        }
        match &self.files.card.earlier {
            Some(earlier) if earlier.root == root && earlier.all && earlier.trouble.is_none() => &earlier.behind,
            _ => &[],
        }
    }

    /// The stops at the foot of the list of `root` that bring or put away the rest of an agent, as the list is drawn now (`sessions_tail`).
    pub(super) fn rest_stops(&self, root: &Path, filter: &Filter) -> Vec<Tail> {
        stops_of(self.rest_lines(root), filter)
    }

    /// What a press on one of the lines does (`press_tail`): brings a page of the agent's rest, or puts the rest away. The list is read again at once, and the layout keeps which agents.
    pub(super) fn press_rest(&mut self, key: &str, bring: bool, cx: &mut Context<Self>) {
        let Some(product) = sessions::scope::file_agent_of(key) else { return };
        let card = &mut self.files.card;
        if bring {
            bring_more(&mut card.rest, product);
        } else {
            put_away(&mut card.rest, product);
        }
        card.rest_asked = true;
        self.touch(cx);
    }

    /// The lines under the rows of the list of All folders (and the agents' own lines) that bring the rest of each agent that keeps files; `ringed` is the stop that a key stands on.
    pub(super) fn rest_rows(&self, root: &Path, filter: &Filter, ringed: Option<&Tail>, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let mut rows = Vec::new();
        for (ix, stop) in self.rest_stops(root, filter).into_iter().enumerate() {
            let (key, bring) = match &stop {
                Tail::Rest(key) => (key.clone(), true),
                Tail::RestHide(key) => (key.clone(), false),
                _ => continue,
            };
            let Some(line) = self.rest_lines(root).iter().find(|line| line.product.key() == key).copied() else { continue };
            let name = line.product.name();
            let words = if bring { bring_words(name, line.left, line.open) } else { tr_f!("Hide other sessions of {name}", name = name) };
            let (id, probe_name) = if bring { ("session-rest", format!("session-rest-{key}")) } else { ("session-rest-hide", format!("session-rest-hide-{key}")) };
            let pressed = stop.clone();
            let row = div()
                .id((id, ix))
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .when(ringed == Some(&stop), |row| session_rows::ringed_stop(row, theme))
                .when(bring && !line.open, |row| {
                    row.tooltip(widgets::tip_with(tr_f!("Other sessions of {name}", name = name), tr!("Sessions in folders outside your projects that Cursio did not start.").to_string(), theme))
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.press_tail(&pressed, cx)))
                .child(fold_row(words, theme));
            rows.push(probe::named(row, move || probe_name.clone()).into_any_element());
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(product: Product, left: usize, open: bool) -> Behind {
        Behind { product, left, open }
    }

    #[test]
    fn a_line_stands_for_each_agent_that_has_sessions_behind_the_rows_and_one_to_put_them_away_where_they_were_brought() {
        let lines = [line(Product::Claude, 12, false), line(Product::Codex, 7, true), line(Product::Omp, 0, true)];
        assert_eq!(
            stops_of(&lines, &Filter::default()),
            [Tail::Rest("claude".into()), Tail::Rest("codex".into()), Tail::RestHide("codex".into()), Tail::RestHide("omp".into())],
            "what is brought can be put away, and an agent whose rest is all in the list has no line to bring more"
        );
        assert!(stops_of(&[], &Filter::default()).is_empty());
    }

    #[test]
    fn the_lines_follow_what_the_list_is_narrowed_to() {
        let lines = [line(Product::Claude, 12, false), line(Product::Codex, 7, false)];
        let words = Filter { text: "parser".into(), ..Filter::default() };
        assert!(stops_of(&lines, &words).is_empty(), "words search every folder by themselves, and the lines of the rest are not under what they found");
        let one = Filter { agents: ["codex".to_string()].into(), ..Filter::default() };
        assert_eq!(stops_of(&lines, &one), [Tail::Rest("codex".into())], "an agent that the list is narrowed to keeps its line and the others lose theirs");
        let states = Filter { states: [session_stands::Posture::Works].into(), ..Filter::default() };
        assert!(stops_of(&lines, &states).is_empty());
    }

    #[test]
    fn the_count_of_the_files_behind_the_rows_has_its_thousands_told_apart_as_every_count_of_the_window_has() {
        assert!(bring_words("Claude Code", 5000, false).contains("(5,000)"));
        assert!(bring_words("Claude Code", 1234, true).contains("(1,234)"));
        assert!(bring_words("Claude Code", 80, false).contains("(80)"), "a count under a thousand stays as it was");
    }

    #[test]
    fn each_press_brings_a_page_more_of_the_agent_to_the_most_and_a_press_to_put_away_takes_it_out() {
        let mut rest = Vec::new();
        bring_more(&mut rest, Product::Claude);
        assert_eq!(rest, [(Product::Claude, PAGE)]);
        bring_more(&mut rest, Product::Omp);
        bring_more(&mut rest, Product::Claude);
        assert_eq!(rest, [(Product::Claude, 2 * PAGE), (Product::Omp, PAGE)], "the pages are counted for each agent");
        for _ in 0..(MOST / PAGE + 5) {
            bring_more(&mut rest, Product::Claude);
        }
        assert_eq!(rest[0], (Product::Claude, MOST), "and stop at the most");
        put_away(&mut rest, Product::Claude);
        assert_eq!(rest, [(Product::Omp, PAGE)]);
    }
}
