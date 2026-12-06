//! The look into the TEXT of the files that the one search makes for the words typed after `%` (his A994, b1620): `text_find` finds the
//! lines, and this is what the palette does with them.
//!
//! The palette asks for the look itself and not the window: it is the palette that knows when the words have rested, and a look that
//! was begun belongs to the field that is typed in, which goes away with it. The window gives only where the files are (`Sources::text_in`:
//! the root of the project, and the connection of the Computer it is on when it is not this one). The files are read out of the way of the
//! window, here or there, and while they are read the list says so.
//!
//! The rows are grouped by file: the file's own row (its name, quietly its folder, and how many of its lines say the words), then its
//! lines, each as the file has it with the words lit and its number at the right. A row cannot carry a heading of its own that changes
//! with the file (`Row::group` is one of a few fixed words), so the file's row is the heading, and it is a row that can be picked too: it
//! opens the file at the first of the lines.

use super::*;
use crate::far::Question;
use crate::text_find::{self, Found};
use std::sync::atomic::{AtomicBool, Ordering};

/// How long the words rest in the field before the files are read: a person who types on would make a look for each letter.
const REST: Duration = Duration::from_millis(200);
/// How long a Computer has to look through its files.
const FAR_PATIENCE: Duration = Duration::from_secs(15);

/// Where the words are looked for.
#[derive(Clone)]
pub struct TextIn {
    /// The folder of the project, as the computer it is on writes it.
    pub root: PathBuf,
    /// The Computer the project is on, when it is not this one.
    pub far: Option<Arc<crate::far::Far>>,
}

impl TextIn {
    /// Looks through the files of the project for `words`, here or on the Computer. It waits for the files, so it is for a thread of its own;
    /// `stop` is set when the answer is not wanted any more.
    fn look(&self, words: &str, stop: &AtomicBool) -> Outcome {
        match &self.far {
            None => Outcome::Found(Arc::new(text_find::find(&self.root, words, &|| stop.load(Ordering::Relaxed)))),
            Some(far) => {
                let asked = Question::Text { root: crate::far::text_of(&self.root), words: words.to_string() };
                match far.ask_within(asked, FAR_PATIENCE) {
                    Ok(told) => Outcome::Found(Arc::new(told.text.unwrap_or_default())),
                    // A Cursio there that is older than this one does not know the question, and is told so in words (`explained`).
                    Err(why) => Outcome::Failed(crate::far::explained(&why, far.host())),
                }
            }
        }
    }
}

/// What came of a look.
pub(super) enum Outcome {
    /// The files are being read.
    Reading,
    Found(Arc<Found>),
    /// The look could not be made: what the Computer said, as a line.
    Failed(String),
}

/// The look that was asked for last, and what came of it. It tells the thread that reads the files to leave the rest when it is let go of
/// (the words moved on, or the palette went away).
pub(super) struct Look {
    /// The words it was asked for, trimmed.
    words: String,
    outcome: Outcome,
    stop: Arc<AtomicBool>,
}

impl Drop for Look {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Look {
    /// What the list says while it has no rows: the files are being read, or the look failed, or no file says the words.
    pub(super) fn said(&self) -> (String, Option<String>) {
        match &self.outcome {
            Outcome::Reading => (tr!("Looking through the files\u{2026}").to_string(), None),
            Outcome::Failed(why) => (tr_f!("The files could not be looked through: {why}", why = why), None),
            Outcome::Found(found) if found.files.is_empty() && found.cut => (
                tr!("The look took too long, and no file said these words yet").to_string(),
                Some(tr!("Type more of the words to narrow it").to_string()),
            ),
            Outcome::Found(_) => (tr!("No file says these words").to_string(), None),
        }
    }
}

impl Palette {
    /// The words typed after `%` are looked for in the text of the files, when they have rested. The same words as the look that is there
    /// are not looked for again, and a look for other words is let go of (it stops). Called whenever what is typed, or what the window gave,
    /// has changed; where the words are not in the text of the files the look is let go of.
    pub(super) fn look_in_text(&mut self, cx: &mut Context<Self>) {
        let query = self.query(cx);
        let (narrow, rest) = goto::split(&query);
        let words = if narrow == Narrow::Text { rest.trim().to_string() } else { String::new() };
        let place = self.one.as_ref().and_then(|one| one.sources.text_in.clone()).filter(|_| text_find::Needle::new(&words).is_some());
        if place.is_some() && self.look.as_ref().is_some_and(|look| look.words == words) {
            return;
        }
        let Some(place) = place else {
            self.look = None;
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        // The look that was there is let go of here, and stops.
        self.look = Some(Look { words: words.clone(), outcome: Outcome::Reading, stop: stop.clone() });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(REST).await;
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let outcome = {
                let (words, stop) = (words.clone(), stop.clone());
                cx.background_executor().spawn(async move { place.look(&words, &stop) }).await
            };
            let _ = this.update(cx, |palette, cx| palette.looked(&words, &stop, outcome, cx));
        })
        .detach();
    }

    /// The files were read for `words`: the rows are made of what came, when it is the answer to what is typed still.
    fn looked(&mut self, words: &str, stop: &Arc<AtomicBool>, outcome: Outcome, cx: &mut Context<Self>) {
        let Some(look) = self.look.as_mut().filter(|look| Arc::ptr_eq(&look.stop, stop) && look.words == words) else { return };
        look.outcome = outcome;
        let chosen = self.rows.get(self.selected).map(|row| row.entry.choice.clone());
        self.rank_with(&self.query(cx));
        self.selected = chosen.and_then(|chosen| self.rows.iter().position(|row| row.entry.choice == chosen)).unwrap_or(0);
        self.keep_selected_in_view();
        cx.notify();
    }

    /// What the list says when it has no rows under `%`, for the words `rest`: where the files are not known, or what to type, or how the
    /// look stands.
    pub(super) fn text_said(&self, one: &One, rest: &str) -> (String, Option<String>) {
        if one.sources.text_in.is_none() {
            return (one.sources.no_files.clone(), None);
        }
        if rest.trim().is_empty() {
            return (
                tr!("Type words to look for in the files of this project").to_string(),
                Some(tr!("Two letters or more, found as they are written in a line").to_string()),
            );
        }
        if text_find::Needle::new(rest).is_none() {
            return (tr!("Words of two letters or more are looked for in the files").to_string(), None);
        }
        self.look.as_ref().map_or_else(|| (tr!("No file says these words").to_string(), None), Look::said)
    }
}

/// The path of a file of a look as the list opens it. A Computer writes its paths its own way: the names of the path are put in its folder as it does (`join_git`).
fn path_of(place: Option<&TextIn>, name: &str) -> PathBuf {
    place.map_or_else(|| PathBuf::from(name), |place| crate::far_path::join_git(&place.root, name))
}

/// The lines that F4 and Shift-F4 walk after a pick of a line of the list: the `listed` lines (the ones that the list has a row for), and after the last listed line of each file the
/// numbers of the lines of it that say the words and have no row (`Hits::more_at`), so that a file that says them in eight lines is walked in eight stops and the list still shows five.
/// With no look that came, or one that has no such lines, it is the listed lines as they were.
pub(super) fn walked(listed: Vec<(PathBuf, usize)>, look: Option<&Look>, place: Option<&TextIn>) -> Vec<(PathBuf, usize)> {
    let Some(Look { outcome: Outcome::Found(found), .. }) = look else { return listed };
    let mut places = Vec::with_capacity(listed.len());
    let mut rest = listed.into_iter().peekable();
    while let Some((path, line)) = rest.next() {
        // The rows of a file stand together, so the last of them is the one that the next row is not of its file.
        let last = rest.peek().is_none_or(|(next, _)| *next != path);
        if last && let Some(file) = found.files.iter().find(|file| path_of(place, &file.path) == path) {
            places.push((path.clone(), line));
            places.extend(file.more_at.iter().map(|number| (path.clone(), *number)));
        } else {
            places.push((path, line));
        }
    }
    places
}

/// The rows of the look that came, for `words`: for each file its own row and under it its lines. None while the files are read, and for
/// words that the look was not made for (a look that is behind what is typed has no rows to show). A list that was cut (the look stopped at
/// thirty files or after four seconds, or the list has no room for more files) ends with a row that says there may be more (b2656): a person
/// who read it as the whole of what the project says would have no reason to type more of the words.
pub(super) fn rows(look: Option<&Look>, place: Option<&TextIn>, words: &str) -> Vec<Row> {
    let words = words.trim();
    let Some(Look { outcome: Outcome::Found(found), words: asked, .. }) = look else { return Vec::new() };
    if asked != words {
        return Vec::new();
    }
    let mut rows = Vec::new();
    let mut shown = 0;
    let mut left_out = false;
    for file in &found.files {
        let Some(first) = file.lines.first() else { continue };
        // Whole files only, and a row of the list is kept for the one that says that the others were left out.
        if rows.len() + 1 + file.lines.len() >= goto::NARROWED_MOST {
            left_out = true;
            break;
        }
        shown += 1;
        let path = path_of(place, &file.path);
        let dir = file.path.rsplit_once('/').map_or("", |(dir, _)| dir);
        rows.push(Row::plain(Entry::text_file(&path, dir, first.number, file.lines.len() + file.more)));
        for line in &file.lines {
            rows.push(Row { entry: Entry::text_line(&path, line.number, &line.text), matched: text_find::marks(words, &line.text), matched_detail: Vec::new(), group: "", pinned: false });
        }
    }
    // With no file to list the list says how the look stands (`Look::said`: it took too long, and no file said the words yet), and has no row for it.
    if shown > 0 && (found.cut || left_out) {
        rows.push(Row::plain(Entry::text_more(shown)));
    }
    rows
}

#[cfg(test)]
#[path = "text_look_tests.rs"]
mod tests;
