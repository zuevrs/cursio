//! The links that a screen holds, as a list to open one from (`Open a link on the screen...`, b3628): every address, every link that a program marked, and every path that names a file that
//! is there, in the lines that a pane shows, the last one on the screen first and each target once.
//!
//! What is a link is decided as a click on the screen decides it (`link_at` for an address and a marked link, `paths` for a file), so a row of the list is something that a Command-click on
//! the screen would have opened, and what picking it does is what the click does (`TerminalView::open_found`). A screen is read in two steps: the characters and the marks under the screen's
//! lock (`Text::read`), and then the words and the disk (`found_in`), which need no lock.

use super::{FileAt, allowed, apps, find_addresses, local_file, paths};
use crate::lines::{self, Logical};
use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::Term;
use std::collections::HashSet;
use std::ops::Range;
use std::path::Path;

/// The most rows that the list has: a screen holds a few dozen links at the most, and a longer list than this is a listing, not something to choose from.
pub const MOST: usize = 100;

/// One logical line of the screen, as the scan reads it: its characters (one for each character, a wide one counting once) and the runs of them that a program marked as a link (`OSC 8`),
/// each with where it goes.
pub struct Text {
    pub chars: Vec<char>,
    pub marked: Vec<(Range<usize>, String)>,
}

impl Text {
    /// The logical line that begins at row `start`, however many rows the screen wrapped it over.
    pub fn read<T: EventListener>(term: &Term<T>, start: Line) -> Text {
        let mut logical = Logical::default();
        lines::read_line(term, start, &mut logical);
        let grid = term.grid();
        let mut marked = Vec::new();
        let mut at = 0;
        while at < logical.glyphs.len() {
            let Some(mark) = grid[logical.glyphs[at].first].hyperlink() else {
                at += 1;
                continue;
            };
            // The run of cells that carry the same mark, as `link_at` finds it.
            let mut last = at;
            while last + 1 < logical.glyphs.len()
                && grid[logical.glyphs[last + 1].first].hyperlink().is_some_and(|other| other.id() == mark.id() && other.uri() == mark.uri())
            {
                last += 1;
            }
            marked.push((at..last + 1, mark.uri().to_string()));
            at = last + 1;
        }
        Text { chars: logical.chars(), marked }
    }
}

/// A link of the screen: what a pick opens and how the screen has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// What is opened: an address, or for a file its whole path with `:line` when the screen wrote one (the same word `links::file_at` gives).
    pub uri: String,
    /// The file that a path written on the screen names, which the window opens in the viewer at its line: none for an address and for a link that a program marked, which are opened
    /// as the click opens them.
    pub file: Option<FileAt>,
    /// The words as the screen has them: the address, the path as it was written with its `:line:column`, or the text that a program marked as the link.
    pub shown: String,
}

/// What these lines of the screen hold: the links, the one nearest the foot of the screen first and each target once, no more than `MOST`. `folder` is where the pane's program runs, and
/// `project` the root of the repository it is in (as `links::file_at` takes them); with no `folder` a path names no file, which is the case of a pane whose paths are another computer's.
pub fn found_in(lines: &[Text], folder: Option<&Path>, project: Option<&Path>) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    for line in lines {
        found.extend(in_line(line, folder, project));
    }
    found.reverse();
    let mut once = HashSet::new();
    found.retain(|each| once.insert(each.uri.clone()));
    found.truncate(MOST);
    found
}

/// The links of one line, from its left to its right. A word is one link only: a mark is first, an address written inside the marked words is not a second one, and a path that lies
/// over an address or a mark is left out, as a click on the cell meets the mark or the address first.
fn in_line(line: &Text, folder: Option<&Path>, project: Option<&Path>) -> Vec<Found> {
    let text = &line.chars;
    let mut taken = vec![false; text.len()];
    let mut here: Vec<(usize, Found)> = Vec::new();
    let words = |range: &Range<usize>| -> String { text[range.clone()].iter().collect::<String>().trim().to_string() };

    for (range, uri) in &line.marked {
        taken[range.clone()].fill(true);
        // The web, a file that is there, and a link to another program: what `link_at` lets through.
        if allowed(uri) || local_file(uri).is_some() || apps::is_link(uri) {
            let shown = words(range);
            here.push((range.start, Found { uri: uri.clone(), file: None, shown: if shown.is_empty() { uri.clone() } else { shown } }));
        }
    }
    for range in find_addresses(text) {
        if taken[range.clone()].iter().any(|used| *used) {
            continue;
        }
        taken[range.clone()].fill(true);
        let uri: String = text[range.clone()].iter().collect();
        here.push((range.start, Found { shown: uri.clone(), uri, file: None }));
    }
    if let Some(folder) = folder {
        for written in paths::all_written(text) {
            if taken[written.range.clone()].iter().any(|used| *used) {
                continue;
            }
            let Some(path) = paths::resolve(&written.path, Some(folder), project) else { continue };
            taken[written.range.clone()].fill(true);
            let place = |number: Option<u32>| number.map(|number| number as usize);
            let (number, column) = (place(written.line), place(written.column));
            let uri = match number {
                Some(number) => format!("{}:{number}", path.display()),
                None => path.display().to_string(),
            };
            here.push((written.range.start, Found { uri, file: Some(FileAt { path, line: number, column }), shown: words(&written.range) }));
        }
    }
    here.sort_by_key(|(start, _)| *start);
    here.into_iter().map(|(_, found)| found).collect()
}
