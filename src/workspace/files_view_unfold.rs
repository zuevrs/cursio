//! The rows of a folder that come and go over 200 ms when the folder is opened or shut, the way Cursor's file tree does it: the run of rows under the folder grows from nothing to its
//! height (or goes back to nothing) on the sharp curve, clear to whole as it grows (and the other way), and the rows under the run are carried down with it (or up) so that the tree is one
//! piece all the time. The library's tree is a list of rows of one height, so a move is made of what it can do: the run is given to it a row at a time as the height of the run passes each
//! row, the row that is part-way is drawn with only a part of its height and the rest of the rows stand a part of a row higher than their place.
//!
//! This file is the model of it, with no window in it: which change of the rows is the run of one folder (`run_of`), where the move has got to at a moment (`Unfold`), which rows the list
//! is given then (`rows_at`) and what it is told to draw (`moving`), and what a making of the rows does to the move that is going on (`step`). The Files tab reads it (`sync_files_list`)
//! and `files_list` draws what it says (`Moving`). Where motion is not wanted (a scripted run, Reduce motion) nothing here begins, and the rows are the rows as they always were.

use crate::design::motion::Move;
use crate::files::Row;
use crate::files_list::Moving;
use gpui_kit::SharedString;
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a folder takes to open or to shut, and the curve it takes it on (`Move::OPEN`: 200 ms on the sharp curve).
pub fn time() -> Duration {
    Move::OPEN.time
}

/// How far into its way something is, from how far into its time (0 at the start and exactly 1 at the end).
pub fn way(done: f32) -> f32 {
    Move::OPEN.curve.at(done)
}

/// How many rows stand under row `at` that are deeper than it: its folder's rows, whatever depth they go down to.
fn below(rows: &[Row], at: usize, depth: usize) -> usize {
    rows[at + 1..].iter().take_while(|row| depth_of(row) > depth).count()
}

/// How deep a row is.
fn depth_of(row: &Row) -> usize {
    match row {
        Row::Item { depth, .. } | Row::More { depth, .. } | Row::Waiting { depth } | Row::Shut { depth, .. } => *depth,
    }
}

/// Where the row of the folder `path` is in `rows`, and how deep it is.
fn folder_at(rows: &[Row], path: &Path) -> Option<(usize, usize)> {
    rows.iter().enumerate().find_map(|(at, row)| match row {
        Row::Item { entry, depth, .. } if entry.dir && entry.path == path => Some((at, *depth)),
        _ => None,
    })
}

/// Whether row `i` is a folder that is open and has no row under it: the list shows one row more after it, the note that it is empty (`files_list::items`), which is no row of `rows`.
fn is_empty_open(rows: &[Row], i: usize) -> bool {
    match &rows[i] {
        Row::Item { entry, depth, open: true } if entry.dir => !rows.get(i + 1).is_some_and(|next| depth_of(next) > *depth),
        _ => false,
    }
}

/// Where row `at` of `rows` stands in the list that the library shows: the number of rows before it, and one more for every open folder before it that has nothing in it.
pub fn visible_at(rows: &[Row], at: usize) -> usize {
    at + (0..at.min(rows.len())).filter(|&i| is_empty_open(rows, i)).count()
}

/// The change of the rows that is one folder's run of rows coming or going, and nothing else: where the run is (`at`, the first row under the folder's own), how many rows it had
/// before and how many it has now. A change in which anything else moved (a file that was made while the folder was opened, a second folder that was shut) is none, and is drawn at
/// once, as it always was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub at: usize,
    pub from: usize,
    pub to: usize,
}

/// The run of `folder` that turns `old` into `new`, when that is all that differs between them: the rows over the folder and the folder's own row are the same in both (but for whether
/// it is open), and so are the rows after its run. A folder that is read for the first time has one row, the note that it is being read, before its files come: that is a run too.
pub fn run_of(folder: &Path, old: &[Row], new: &[Row]) -> Option<Run> {
    let (at_old, depth) = folder_at(old, folder)?;
    let (at_new, depth_new) = folder_at(new, folder)?;
    if at_old != at_new || depth != depth_new || old[..at_old] != new[..at_new] {
        return None;
    }
    let same_folder = match (&old[at_old], &new[at_new]) {
        (Row::Item { entry: before, .. }, Row::Item { entry: after, .. }) => before == after,
        _ => false,
    };
    if !same_folder {
        return None;
    }
    let (from, to) = (below(old, at_old, depth), below(new, at_new, depth));
    if from == to || old[at_old + 1 + from..] != new[at_new + 1 + to..] {
        return None;
    }
    // An open folder inside the run with nothing in it is a row of the list that the rows do not count: the move would not add up, and the run comes at once.
    if (at_old + 1..at_old + 1 + from).any(|i| is_empty_open(old, i)) || (at_new + 1..at_new + 1 + to).any(|i| is_empty_open(new, i)) {
        return None;
    }
    Some(Run { at: at_old + 1, from, to })
}

/// A folder opening or shutting at a moment, and the rows the list is made from while it goes on.
#[derive(Clone, Debug)]
pub struct Unfold {
    /// The path of the folder, as the list tells its row.
    folder: String,
    run: Run,
    /// Where the height of the run (in rows) was when this move began, and where it is going.
    start: f32,
    end: f32,
    began: Instant,
    /// The rows that the list is made of at the end of the move, and the rows of the run when it was at its most (what is shown while it goes: the rows of the run that is leaving, or
    /// the rows of the run that is coming).
    after: Vec<Row>,
    content: Vec<Row>,
    /// Whether the folder is being opened (true), shut (false) or only had its files come (none).
    opening: Option<bool>,
    /// Where the folder's arrow was (0 shut, 1 open) when this move began and where it is going: it turns on the same curve and in the same time as the run goes.
    turn_start: f32,
    turn_end: f32,
}

impl Unfold {
    /// A move that starts now: the run `run` of the folder `folder` (the id of its row in the list), from the rows `old` to the rows `new`.
    pub fn begin(folder: String, run: Run, old: &[Row], new: &[Row], opening: Option<bool>, now: Instant) -> Unfold {
        let growing = run.to > run.from;
        let content = if growing { new[run.at..run.at + run.to].to_vec() } else { old[run.at..run.at + run.from].to_vec() };
        let (turn_start, turn_end) = match opening {
            Some(true) => (0.0, 1.0),
            Some(false) => (1.0, 0.0),
            None => (1.0, 1.0),
        };
        Unfold { folder, run, start: run.from as f32, end: run.to as f32, began: now, after: new.to_vec(), content, opening, turn_start, turn_end }
    }

    /// The same folder was changed again while the move was going on (its files came, or it was turned round): the move goes on from the height it has now, so that nothing jumps.
    pub fn go_on(&mut self, run: Run, old: &[Row], new: &[Row], opening: Option<bool>, now: Instant) {
        let height = self.rows(now);
        let growing = run.to as f32 > height;
        let content = if growing { new[run.at..run.at + run.to].to_vec() } else { old[run.at..run.at + run.from].to_vec() };
        // The arrow goes on from where it has turned to: to open when the folder is opened or its files came, to shut when it is shut.
        let turn_start = self.turn(now);
        let turn_end = match opening {
            Some(true) => 1.0,
            Some(false) => 0.0,
            None => self.turn_end,
        };
        let opening = opening.or(self.opening);
        *self = Unfold { folder: std::mem::take(&mut self.folder), run, start: height, end: run.to as f32, began: now, after: new.to_vec(), content, opening, turn_start, turn_end };
    }

    /// The id of the folder's row in the list.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// The rows that the list is made of when the move is over: a change of the rows that is not these ends the move.
    pub fn after(&self) -> &[Row] {
        &self.after
    }

    /// Whether the folder is open as the files have it (the move is for the folder to be shown so, or to go away): a folder that only had its files come is open.
    pub fn open_after(&self) -> bool {
        self.opening.unwrap_or(true)
    }

    /// Where the first row of the run stands in the list that the library shows.
    pub fn first_visible(&self) -> usize {
        visible_at(&self.after, self.run.at)
    }

    /// How far into its time the move is, 0 to 1.
    pub fn done(&self, now: Instant) -> f32 {
        let total = time().as_secs_f32();
        if total <= 0.0 {
            return 1.0;
        }
        (now.saturating_duration_since(self.began).as_secs_f32() / total).clamp(0.0, 1.0)
    }

    /// Whether the move is over.
    pub fn ended(&self, now: Instant) -> bool {
        self.done(now) >= 1.0
    }

    /// How tall the run is now, in rows (a part of a row where a row is part-way): from where it was to where it is going on the curve.
    pub fn rows(&self, now: Instant) -> f32 {
        self.start + (self.end - self.start) * way(self.done(now))
    }

    /// How many rows of the run the list is given now: the rows that the height has reached, and the one that it is in the middle of.
    pub fn fed(&self, now: Instant) -> usize {
        ((self.rows(now) - 1e-4).ceil().max(0.0) as usize).min(self.content.len())
    }

    /// How clear the run is now: the share of its greatest height that it has (clear to whole as it grows, and the other way as it goes).
    pub fn clear(&self, now: Instant) -> f32 {
        let most = self.start.max(self.end);
        if most <= 0.0 { 1.0 } else { (self.rows(now) / most).clamp(0.0, 1.0) }
    }

    /// How far, in rows, the rows under the run stand above their place in the list now: the list holds whole rows of the run and the height is a part of a row less than that.
    pub fn lift(&self, now: Instant) -> f32 {
        (self.fed(now) as f32 - self.rows(now)).max(0.0)
    }

    /// How far the arrow of the folder has turned towards open, 0 to 1: with the move for a folder that is opened or shut, and all the way for one that only had its files come.
    pub fn turn(&self, now: Instant) -> f32 {
        self.turn_start + (self.turn_end - self.turn_start) * way(self.done(now))
    }

    /// What the list needs to draw the move at `now` (`files_list::Moving`): where the run is, how tall it is, how far the rows under it are lifted and how clear it is, and what the folder's arrow is doing.
    pub fn moving(&self, now: Instant) -> Moving {
        Moving {
            folder: SharedString::from(self.folder.clone()),
            open: self.open_after(),
            first: self.first_visible(),
            fed: self.fed(now),
            rows: self.rows(now),
            lift: self.lift(now),
            clear: self.clear(now),
            turn: self.turn(now),
        }
    }

    /// The rows the list is made of at `now`: the rows that were there before the run, the folder (open for as long as any row of the run shows, and not otherwise: a folder that is open
    /// and has no row under it is one row more in the list, the note that it is empty), as many rows of the run as the height has reached and the rows that were there after it.
    pub fn rows_at(&self, now: Instant) -> Vec<Row> {
        let fed = self.fed(now).min(self.content.len());
        let tail = self.run.at + self.run.to;
        let mut rows = Vec::with_capacity(self.run.at + fed + self.after.len().saturating_sub(tail));
        rows.extend_from_slice(&self.after[..self.run.at]);
        if let Some(Row::Item { open, .. }) = rows.last_mut() {
            *open = fed > 0;
        }
        rows.extend_from_slice(&self.content[..fed]);
        rows.extend_from_slice(&self.after[tail..]);
        rows
    }
}

/// What a making of the rows does to the move that is going on, and the rows that the list is made of for it. `target` is the rows as the files have them now, `last` the rows that were
/// the target when the rows were last made (it is made `target` here), `hint` the folder that was opened or shut by a person, or whose files came, since then (its path, and whether
/// it was opened, shut or neither) and `moves` whether motion is wanted.
///
/// A folder that was asked for and whose change of the rows is its run (`run_of`) begins a move, or, where the same folder is moving already, goes on from the height it is at. A change of
/// the rows that nobody asked for (a refresh found a new file) while a move is going on ends the move, and the list is the target at once, for a move is of rows that are no longer the
/// rows. A move that is over is let go of, and the list is the target.
pub fn step(unfold: &mut Option<Unfold>, last: &mut Vec<Row>, hint: Option<(&Path, Option<bool>)>, target: Vec<Row>, now: Instant, moves: bool) -> Vec<Row> {
    if unfold.as_ref().is_some_and(|live| live.ended(now) || (hint.is_none() && live.after() != target.as_slice())) {
        *unfold = None;
    }
    if let Some((folder, opening)) = hint
        && moves
    {
        let id = crate::files_list::id_of(folder).to_string();
        match run_of(folder, last, &target) {
            Some(run) => match unfold.as_mut() {
                Some(live) if live.folder() == id => live.go_on(run, last, &target, opening, now),
                _ => *unfold = Some(Unfold::begin(id, run, last, &target, opening, now)),
            },
            None => *unfold = None,
        }
    }
    let rows = match unfold.as_ref() {
        Some(live) => live.rows_at(now),
        None => target.clone(),
    };
    *last = target;
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Entry;
    use std::path::PathBuf;

    fn item(path: &str, depth: usize, dir: bool, open: bool) -> Row {
        let name = path.rsplit('/').next().unwrap().to_string();
        Row::Item { entry: Entry { path: PathBuf::from(path), name, dir, link: false, ignored: false }, depth, open }
    }

    /// A tree of `/p`: `a` (a folder with three files), `b` (a folder, a file after it) and `c.txt`.
    fn tree(a_open: bool) -> Vec<Row> {
        let mut rows = vec![item("/p/a", 0, true, a_open)];
        if a_open {
            rows.extend([item("/p/a/1", 1, false, false), item("/p/a/2", 1, false, false), item("/p/a/3", 1, false, false)]);
        }
        rows.extend([item("/p/b", 0, true, false), item("/p/c.txt", 0, false, false)]);
        rows
    }

    fn at(ms: u64, from: Instant) -> Instant {
        from + Duration::from_millis(ms)
    }

    #[test]
    fn opening_a_folder_is_the_run_of_its_files() {
        let run = run_of(Path::new("/p/a"), &tree(false), &tree(true)).expect("a run");
        assert_eq!(run, Run { at: 1, from: 0, to: 3 });
        let back = run_of(Path::new("/p/a"), &tree(true), &tree(false)).expect("a run");
        assert_eq!(back, Run { at: 1, from: 3, to: 0 });
    }

    #[test]
    fn the_files_that_come_after_the_note_that_they_are_being_read_are_a_run() {
        let waiting = vec![item("/p/a", 0, true, true), Row::Waiting { depth: 1 }, item("/p/b", 0, true, false)];
        let came = vec![item("/p/a", 0, true, true), item("/p/a/1", 1, false, false), item("/p/a/2", 1, false, false), item("/p/b", 0, true, false)];
        assert_eq!(run_of(Path::new("/p/a"), &waiting, &came), Some(Run { at: 1, from: 1, to: 2 }));
    }

    #[test]
    fn a_change_that_is_anything_but_the_run_is_none() {
        // A file that was made at the same time as the folder was opened.
        let mut more = tree(true);
        more.push(item("/p/d.txt", 0, false, false));
        assert_eq!(run_of(Path::new("/p/a"), &tree(false), &more), None);
        // A second folder shut at the same time.
        let mut other = tree(true);
        other[4] = item("/p/b", 0, true, true);
        assert_eq!(run_of(Path::new("/p/a"), &tree(false), &other), None);
        // The folder is not there, or the rows are the same.
        assert_eq!(run_of(Path::new("/p/zzz"), &tree(false), &tree(true)), None);
        assert_eq!(run_of(Path::new("/p/a"), &tree(true), &tree(true)), None);
    }

    #[test]
    fn an_open_folder_with_nothing_in_it_is_one_row_more_in_the_list_than_in_the_rows() {
        let rows = vec![item("/p/a", 0, true, true), item("/p/b", 0, true, true), item("/p/b/1", 1, false, false), item("/p/c", 0, true, true)];
        // `a` and `c` are open and have nothing under them, `b` has a file.
        assert_eq!([0, 1, 2, 3].map(|at| visible_at(&rows, at)), [0, 2, 3, 4]);
        assert!(is_empty_open(&rows, 0) && !is_empty_open(&rows, 1) && is_empty_open(&rows, 3));
    }

    #[test]
    fn a_run_with_an_empty_open_folder_in_it_is_not_a_run() {
        let shut = vec![item("/p/a", 0, true, false), item("/p/b", 0, true, false)];
        let open = vec![item("/p/a", 0, true, true), item("/p/a/x", 1, true, true), item("/p/a/y", 1, false, false), item("/p/b", 0, true, false)];
        // `x` is open with nothing in it: the list shows a row for the note that says so, and the move would count one row too few.
        assert_eq!(run_of(Path::new("/p/a"), &shut, &open), None);
    }

    #[test]
    fn a_folder_inside_the_run_goes_with_it() {
        let inner_open = vec![
            item("/p/a", 0, true, true),
            item("/p/a/x", 1, true, true),
            item("/p/a/x/1", 2, false, false),
            item("/p/a/y", 1, false, false),
            item("/p/b", 0, true, false),
        ];
        let shut = vec![item("/p/a", 0, true, false), item("/p/b", 0, true, false)];
        assert_eq!(run_of(Path::new("/p/a"), &shut, &inner_open), Some(Run { at: 1, from: 0, to: 3 }));
    }

    #[test]
    fn the_height_goes_from_nothing_to_the_run_on_the_sharp_curve_in_200_ms() {
        let now = Instant::now();
        let (old, new) = (tree(false), tree(true));
        let run = run_of(Path::new("/p/a"), &old, &new).unwrap();
        let unfold = Unfold::begin("/p/a".into(), run, &old, &new, Some(true), now);
        assert_eq!(unfold.rows(now), 0.0);
        assert_eq!(unfold.rows(at(200, now)), 3.0);
        assert!(unfold.ended(at(200, now)) && !unfold.ended(at(199, now)));
        // Quick at first: a third of the time has brought it past half of the way, and it never turns back.
        assert!(unfold.rows(at(66, now)) > 1.5, "{}", unfold.rows(at(66, now)));
        let mut last = 0.0;
        for ms in (0..=200).step_by(10) {
            let rows = unfold.rows(at(ms, now));
            assert!(rows >= last, "{ms} ms: {rows} < {last}");
            last = rows;
        }
    }

    #[test]
    fn the_list_is_given_the_rows_that_the_height_has_reached_and_the_one_it_is_in() {
        let now = Instant::now();
        let (old, new) = (tree(false), tree(true));
        let run = run_of(Path::new("/p/a"), &old, &new).unwrap();
        let unfold = Unfold::begin("/p/a".into(), run, &old, &new, Some(true), now);
        // At the start the folder is shut and has nothing under it, and at the end the list is the one that the folder's opening made.
        assert_eq!(unfold.rows_at(now), old);
        assert_eq!(unfold.rows_at(at(200, now)), new);
        // Part-way: the folder is open, the rows of the run that the height has reached are there, and the rows after the run are what they were.
        let mid = unfold.rows_at(at(40, now));
        let fed = unfold.fed(at(40, now));
        assert!((1..=3).contains(&fed), "{fed}");
        assert_eq!(mid.len(), 3 + fed);
        assert!(matches!(mid[0], Row::Item { open: true, .. }));
        assert_eq!(mid[1 + fed..], new[4..]);
    }

    #[test]
    fn a_folder_that_is_shut_goes_the_way_it_came() {
        let now = Instant::now();
        let (old, new) = (tree(true), tree(false));
        let run = run_of(Path::new("/p/a"), &old, &new).unwrap();
        let unfold = Unfold::begin("/p/a".into(), run, &old, &new, Some(false), now);
        // It starts as it was (open, with its three files) and ends as the model has it (shut), and the folder stays open while a row of its files shows.
        assert_eq!(unfold.rows_at(now), old);
        assert_eq!(unfold.rows_at(at(200, now)), new);
        let mid = unfold.rows_at(at(40, now));
        assert!(matches!(mid[0], Row::Item { open: true, .. }), "{mid:?}");
        assert!(mid.len() < old.len() && mid.len() > new.len(), "{}", mid.len());
        let mut last = f32::MAX;
        for ms in (0..=200).step_by(10) {
            let rows = unfold.rows(at(ms, now));
            assert!(rows <= last, "{ms} ms: {rows} > {last}");
            last = rows;
        }
        assert_eq!(last, 0.0);
    }

    #[test]
    fn the_part_of_a_row_that_shows_and_how_far_the_rest_is_lifted_are_one_height() {
        let now = Instant::now();
        let (old, new) = (tree(false), tree(true));
        let run = run_of(Path::new("/p/a"), &old, &new).unwrap();
        let unfold = Unfold::begin("/p/a".into(), run, &old, &new, Some(true), now);
        for ms in (0..=200).step_by(5) {
            let t = at(ms, now);
            let (rows, fed, lift) = (unfold.rows(t), unfold.fed(t), unfold.lift(t));
            // The rows of the list are whole rows, the height is a part of a row less than them, and what is lifted is that part.
            assert!((fed as f32 - rows - lift).abs() < 1e-3, "{ms} ms: fed {fed}, rows {rows}, lift {lift}");
            assert!((0.0..1.0).contains(&lift), "{ms} ms: lift {lift}");
            // The rows of the list that show add up to the height, and only the rows after the run are lifted.
            let moving = unfold.moving(t);
            let list = unfold.rows_at(t).len();
            assert_eq!(moving.first, 1);
            let shown: f32 = (0..list).filter_map(|ix| moving.share(ix)).sum();
            assert!((shown - rows).abs() < 1e-3, "{ms} ms: {shown} against {rows}");
            assert_eq!((0..list).filter(|&ix| moving.lift_of(ix) > 0.0).count(), if lift > 0.0 { list - 1 - fed } else { 0 }, "{ms} ms");
        }
    }

    #[test]
    fn the_run_is_clear_to_whole_as_it_grows_and_the_arrow_turns_with_it() {
        let now = Instant::now();
        let (old, new) = (tree(false), tree(true));
        let run = run_of(Path::new("/p/a"), &old, &new).unwrap();
        let opening = Unfold::begin("/p/a".into(), run, &old, &new, Some(true), now);
        assert_eq!((opening.clear(now), opening.turn(now)), (0.0, 0.0));
        assert_eq!((opening.clear(at(200, now)), opening.turn(at(200, now))), (1.0, 1.0));
        let shutting = Unfold::begin("/p/a".into(), run_of(Path::new("/p/a"), &new, &old).unwrap(), &new, &old, Some(false), now);
        assert_eq!((shutting.clear(now), shutting.turn(now)), (1.0, 1.0));
        assert_eq!((shutting.clear(at(200, now)), shutting.turn(at(200, now))), (0.0, 0.0));
        // A folder that only had its files come is turned all the way, all the while.
        let waiting = vec![item("/p/a", 0, true, true), Row::Waiting { depth: 1 }];
        let came = vec![item("/p/a", 0, true, true), item("/p/a/1", 1, false, false), item("/p/a/2", 1, false, false)];
        let filled = Unfold::begin("/p/a".into(), run_of(Path::new("/p/a"), &waiting, &came).unwrap(), &waiting, &came, None, now);
        assert_eq!((filled.turn(now), filled.turn(at(100, now))), (1.0, 1.0));
        // Its first row is the one the note stood in: the run does not start at nothing.
        assert_eq!(filled.rows(now), 1.0);
        assert_eq!(filled.rows(at(200, now)), 2.0);
    }

    #[test]
    fn a_folder_turned_round_half_way_goes_on_from_the_height_it_had_reached() {
        let now = Instant::now();
        let (shut, open) = (tree(false), tree(true));
        let mut unfold = Unfold::begin("/p/a".into(), run_of(Path::new("/p/a"), &shut, &open).unwrap(), &shut, &open, Some(true), now);
        let half = at(40, now);
        let height = unfold.rows(half);
        assert!(height > 0.0 && height < 3.0);
        unfold.go_on(run_of(Path::new("/p/a"), &open, &shut).unwrap(), &open, &shut, Some(false), half);
        assert!((unfold.rows(half) - height).abs() < 1e-4, "it began again from where it was: {} against {height}", unfold.rows(half));
        assert_eq!(unfold.rows(at(240, now)), 0.0);
        // The rows it shows while it goes back are the ones that were on show: the files of the run that was coming.
        let back = unfold.rows_at(at(60, now));
        assert!(matches!(back[0], Row::Item { open: true, .. }));
        assert_eq!(back[1], open[1]);
    }

    #[test]
    fn a_folder_that_a_person_opened_is_moved_and_the_rows_are_the_target_when_it_is_over() {
        let now = Instant::now();
        let (shut, open) = (tree(false), tree(true));
        let (mut unfold, mut last) = (None, shut.clone());
        let rows = step(&mut unfold, &mut last, Some((Path::new("/p/a"), Some(true))), open.clone(), now, true);
        assert!(unfold.is_some(), "a move began");
        assert_eq!(rows, shut, "it is shut to begin with");
        assert_eq!(last, open, "what the rows were made of is the target now");
        // A tenth of its time in: the sharp curve has the run at a row or two of its three, so the folder is open and some of its files, not all, are in the list.
        let mid = step(&mut unfold, &mut last, None, open.clone(), at(20, now), true);
        assert!(mid.len() > shut.len() && mid.len() < open.len(), "{} rows", mid.len());
        // Over: the target, and no move.
        let done = step(&mut unfold, &mut last, None, open.clone(), at(200, now), true);
        assert_eq!(done, open);
        assert!(unfold.is_none());
    }

    #[test]
    fn where_motion_is_not_wanted_nothing_moves() {
        let now = Instant::now();
        let (mut unfold, mut last) = (None, tree(false));
        let rows = step(&mut unfold, &mut last, Some((Path::new("/p/a"), Some(true))), tree(true), now, false);
        assert_eq!(rows, tree(true));
        assert!(unfold.is_none());
    }

    #[test]
    fn a_change_that_nobody_asked_for_ends_the_move_and_a_change_that_is_not_the_folders_run_is_none() {
        let now = Instant::now();
        let (mut unfold, mut last) = (None, tree(false));
        step(&mut unfold, &mut last, Some((Path::new("/p/a"), Some(true))), tree(true), now, true);
        // A file turned up while it was moving: the rows are what they are, at once.
        let mut more = tree(true);
        more.push(item("/p/d.txt", 0, false, false));
        let rows = step(&mut unfold, &mut last, None, more.clone(), at(40, now), true);
        assert_eq!(rows, more);
        assert!(unfold.is_none());
        // A folder that was asked for and whose change is more than its run (a second folder went with it) is none.
        let mut both = tree(true);
        both[4] = item("/p/b", 0, true, true);
        let (mut unfold, mut last) = (None, tree(false));
        let rows = step(&mut unfold, &mut last, Some((Path::new("/p/a"), Some(true))), both.clone(), now, true);
        assert_eq!(rows, both);
        assert!(unfold.is_none());
    }

    #[test]
    fn a_folder_turned_round_while_it_moves_goes_on_from_where_it_was() {
        let now = Instant::now();
        let (shut, open) = (tree(false), tree(true));
        let (mut unfold, mut last) = (None, shut.clone());
        step(&mut unfold, &mut last, Some((Path::new("/p/a"), Some(true))), open.clone(), now, true);
        let half = at(40, now);
        let height = unfold.as_ref().unwrap().rows(half);
        step(&mut unfold, &mut last, Some((Path::new("/p/a"), Some(false))), shut.clone(), half, true);
        let live = unfold.as_ref().expect("still moving");
        assert!((live.rows(half) - height).abs() < 1e-4, "{} against {height}", live.rows(half));
        assert!(!live.open_after());
        let done = step(&mut unfold, &mut last, None, shut.clone(), at(40 + 200, now), true);
        assert_eq!(done, shut);
        assert!(unfold.is_none());
    }

    #[test]
    fn the_arrow_does_not_jump_back_when_the_files_come_while_it_turns() {
        let now = Instant::now();
        // The folder is opened before it was read: one row, the note that it is being read, and then the files come.
        let mut waiting = tree(false);
        waiting[0] = item("/p/a", 0, true, true);
        waiting.insert(1, Row::Waiting { depth: 1 });
        let read = tree(true);
        let (mut unfold, mut last) = (None, tree(false));
        step(&mut unfold, &mut last, Some((Path::new("/p/a"), Some(true))), waiting, now, true);
        let came = at(80, now);
        let turned = unfold.as_ref().unwrap().turn(came);
        assert!(turned > 0.0 && turned < 1.0, "{turned}");
        step(&mut unfold, &mut last, Some((Path::new("/p/a"), None)), read.clone(), came, true);
        let live = unfold.as_ref().expect("the files go on coming in");
        assert!((live.turn(came) - turned).abs() < 1e-4, "{} against {turned}", live.turn(came));
        assert!(live.turn(at(80 + 200, now)) > 0.999, "all the way open in the end");
    }
}
