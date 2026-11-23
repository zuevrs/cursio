//! Going through what the search of the text of the files found: F4 opens the next line that the list showed and Shift-F4 the one before it, round the ends, each one in
//! the viewer at its line as a pick of its row opens it.
//!
//! The one search is a list that goes away when a row is picked, and its lines go with it. What a pick of a found line keeps is the places that the list showed and the
//! one that was opened (`TextHits`, held by `Goto`), until the next pick of a found line replaces them. The palette offers the two commands only while there are some, and
//! where there are none the keys say so in the corner of the pane.

use super::*;
use crate::palette::{Choice, Palette};
use std::path::{Path, PathBuf};

/// A line that the search found: the file, as the project names it, and the line of it from 1.
pub(super) type Place = (PathBuf, usize);

/// The lines that the list of the text of the files showed when one of them was picked, in the order the list showed them, and the one that was opened last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct TextHits {
    places: Vec<Place>,
    at: usize,
}

impl TextHits {
    /// What a pick of the line `picked` keeps of the `places` that the list showed. None when the list showed no line or the pick is none of them: what is not kept is not
    /// walked, and an older list is never walked in its place.
    pub(super) fn kept(places: Vec<Place>, picked: (&Path, usize)) -> Option<TextHits> {
        let at = places.iter().position(|(path, line)| path == picked.0 && *line == picked.1)?;
        Some(TextHits { places, at })
    }

    /// Goes on to the next place, or back to the one before it, and round the end: the last is followed by the first and the first is preceded by the last. The place it
    /// stands at now.
    pub(super) fn step(&mut self, forward: bool) -> &Place {
        let count = self.places.len();
        self.at = if forward { (self.at + 1) % count } else { (self.at + count - 1) % count };
        &self.places[self.at]
    }
}

impl Workspace {
    /// F4 and Shift-F4 (`NextSearchResult`, `PreviousSearchResult`): the next line that the last search of the text of the files found, or the one before it, opened in the
    /// viewer and picked in it. Where no line was picked yet there is nothing to go through, and the corner of the pane says so.
    pub(super) fn step_search_result(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hits) = self.goto.text_hits.as_mut() else {
            self.say_here(tr!("No search results to go through yet: search the text of the files first").to_string(), false, cx);
            return;
        };
        let (path, line) = hits.step(forward).clone();
        self.preview_open_found_line(&path, line, window, cx);
    }

    /// A row of the one search is picked: when it is a line of the text of the files, the lines that the list shows now are kept with the one that was picked, for F4 and
    /// Shift-F4. A pick of anything else leaves what was kept alone.
    pub(super) fn keep_text_hits(&mut self, palette: &Entity<Palette>, choice: &Choice, cx: &mut Context<Self>) {
        let Choice::Text { path, line, .. } = choice else { return };
        self.goto.text_hits = TextHits::kept(palette.read(cx).text_places(), (path, *line));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(lines: &[(&str, usize)]) -> Vec<Place> {
        lines.iter().map(|(path, line)| (PathBuf::from(path), *line)).collect()
    }

    fn at(path: &str, line: usize) -> Place {
        (PathBuf::from(path), line)
    }

    #[test]
    fn a_pick_keeps_the_lines_that_were_shown_and_the_walk_goes_on_from_the_line_that_was_picked() {
        let list = shown(&[("a.txt", 1), ("a.txt", 3), ("b.txt", 1)]);
        let mut hits = TextHits::kept(list.clone(), (Path::new("a.txt"), 3)).expect("a line of the list");
        assert_eq!(hits.step(true), &at("b.txt", 1), "the next one after the line that was picked");
        let mut again = TextHits::kept(list.clone(), (Path::new("a.txt"), 3)).expect("the same pick");
        assert_eq!(again.step(false), &at("a.txt", 1), "and the one before it");
        // The same number of line in another file is another line: a pick that is none of the shown lines keeps nothing.
        assert_eq!(TextHits::kept(list, (Path::new("b.txt"), 3)), None);
        assert_eq!(TextHits::kept(Vec::new(), (Path::new("a.txt"), 1)), None, "a list that showed no line has nothing to go through");
    }

    #[test]
    fn the_walk_goes_round_the_ends_both_ways() {
        let mut hits = TextHits::kept(shown(&[("a.txt", 1), ("a.txt", 3), ("b.txt", 1)]), (Path::new("b.txt"), 1)).unwrap();
        let forward: Vec<Place> = (0..4).map(|_| hits.step(true).clone()).collect();
        assert_eq!(forward, [at("a.txt", 1), at("a.txt", 3), at("b.txt", 1), at("a.txt", 1)], "the last is followed by the first");
        let back: Vec<Place> = (0..4).map(|_| hits.step(false).clone()).collect();
        assert_eq!(back, [at("b.txt", 1), at("a.txt", 3), at("a.txt", 1), at("b.txt", 1)], "the first is preceded by the last");
    }

    #[test]
    fn a_single_line_is_its_own_next_and_its_own_previous() {
        let mut hits = TextHits::kept(shown(&[("only.txt", 7)]), (Path::new("only.txt"), 7)).unwrap();
        assert_eq!(hits.step(true), &at("only.txt", 7));
        assert_eq!(hits.step(false), &at("only.txt", 7));
    }
}
