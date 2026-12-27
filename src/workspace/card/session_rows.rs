//! The list of the sessions that are over, the way the person arranges it: the ones they pinned over the others, the ones they
//! archived out of it, a filter by words and by agent, and the folders of all projects when "All folders" is asked for. A row can be
//! named (a double click, or the pencil), and has a menu (the three dots, or the right button).
//!
//! What the person did is in `session_marks` (a file of Cursio's own, never in a folder of an agent); here is what the list
//! makes of it: the pure part first (`arrange`: which rows, in which order, how many archived), and under it what is drawn.

use super::session_buttons::{self, Button};
use super::session_group_rows::{DUMP_GROUP, group_funnel, rows_before};
use super::session_groups::{Entry, GroupBy, HEAD_HEIGHT};
use super::session_marks::{self, Archiving, Edit, GroupEdit, Marks, Standing};
use super::session_note_rows;
use super::session_prs::{self, DUMP_PR, Pick, pick_counts, pr_funnel};
use super::session_select::ChosenRow;
use super::session_stands::Posture;
use crate::session_snooze::Stand as Sleep;
use super::session_show::{self, Piece, quiet_line, quiet_pieces, show_funnel};
use crate::session_notes::Notes;
use super::session_tail::{only_in_archived, tail_of, Tail};
use super::*;
use crate::empty_steps::Empty;
use crate::workspace::next_step::Door;
use std::collections::BTreeSet;
use crate::design::{Form, Lit, Shaped};

/// How many sessions are read of a project, and of all folders (the newest ones): more than the list shows at first, so that
/// a pin or a filter has something to work on.
pub(super) const READ_PROJECT: usize = 200;
pub(super) const READ_ALL: usize = 240;

/// How many sessions a read keeps: the newest `READ_PROJECT` of a project, or the newest `READ_ALL` of all folders (`all`). The line `Newest {cap} shown` takes its number from here.
pub(super) fn read_cap(all: bool) -> usize {
    if all { READ_ALL } else { READ_PROJECT }
}
/// How many of the rows under the days show before "More sessions": a filter looks through all that were read.
const SHOWN: usize = 12;
/// How many rows one press of "More sessions" lists (b3722): Cursor's list lists eight at a time, and a project of two hundred sessions had
/// two hundred rows after one press here.
pub(super) const MORE_STEP: usize = 8;

/// How many of the `rest` rows under the days are listed: the first `SHOWN` and `more` after them (each press of "More sessions" adds `MORE_STEP` to `more`), or all of
/// them while a filter is at work (it looks through all that were read). One row is never left out under a line of its own, as Cursor's list does not leave one: where a
/// single row would stay behind, it is listed.
pub(super) fn rest_shown(more: usize, filter: &Filter, rest: usize) -> usize {
    if filter.narrows() {
        return rest;
    }
    let shown = SHOWN.saturating_add(more).min(rest);
    if rest - shown == 1 { rest } else { shown }
}

/// Whether the list that `More sessions` listed has a way back, `Show fewer` (build164 s4): some presses were made, more than the first `SHOWN` rows are there and no
/// filter is at work, for the filter looks through all of them and there is no shorter list to go back to.
pub(super) fn folds_back(more: usize, filter: &Filter, rest: usize) -> bool {
    more > 0 && !filter.narrows() && rest > SHOWN
}

/// How many rows the next press of "More sessions" lists: what `rest_shown` gives after it, less what it gives now.
pub(super) fn next_batch(more: usize, filter: &Filter, rest: usize) -> usize {
    rest_shown(more.saturating_add(MORE_STEP), filter, rest) - rest_shown(more, filter, rest)
}

/// How many of a project's past sessions the list of tabs lists under its tabs while its `More (N)` is shut: the three newest, the same for every project in the list and not more for
/// the one in front (his A1234b: «почему когда в табе другого проекта - там показывает один таб. а когда на него перехожу - все»).
pub(super) const LIST_SHOWN: usize = 3;

/// How many of the `rest` sessions that a project's heading lists under its tabs: the first `LIST_SHOWN`, or all of them once its `More (N)` was pressed (`open`) or while a filter is at
/// work (it looks through all that were read). One row is never left out under a line of its own, as `rest_shown` has it: where a single row would stay behind, it is listed.
pub(super) fn list_rest_shown(open: bool, filter: &Filter, rest: usize) -> usize {
    if open || filter.narrows() {
        return rest;
    }
    let shown = LIST_SHOWN.min(rest);
    if rest - shown == 1 { rest } else { shown }
}

/// Whether the rows that `More (N)` listed have a way back, `Show fewer`: they are listed, more than the first `LIST_SHOWN` (and the one row that is never left behind) are there, and no
/// filter is at work, for the filter looks through all of them and there is no shorter list to go back to.
pub(super) fn list_folds_back(open: bool, filter: &Filter, rest: usize) -> bool {
    open && !filter.narrows() && rest > LIST_SHOWN + 1
}

/// What the row that lists the rest of a project's past sessions in the list of tabs says: `More (N)`, N being how many it lists. Every count at the foot of a list is written as the window writes a
/// count (`diff::thousands`), so that `1,200` is `1,200` here as it is in the line that brings the rest of an agent.
pub(super) fn list_more_words(count: usize) -> String {
    tr_f!("More ({count})", count = crate::diff::thousands(count))
}
/// How many of them are read for what they used and how they ended: the newest ones, which are the ones that are seen.
pub(super) const DIGESTS: usize = 24;
/// How long a click on a row waits to see whether it is the first of two: a double click names the session, and a click goes back to it.
const DOUBLE: Duration = Duration::from_millis(250);
/// How long what was read of the marks file is believed: another window may have written to it since.
pub(super) const MARKS_FOR: Duration = Duration::from_secs(3);
/// What the window and the banner say when a session is put away from the list: that it is not gone, and where it is. The past rows have no foot, and the switch `Show archived` of the
/// funnel is where they are listed again (`funnel_lines_in_list`, his A904, way C; b3077: the line went on sending a reader to a foot that the rows had not had since).
const ARCHIVED: &str = tr_const!("Archived, not deleted: Show archived in the filter lists it again.");

// ---- the pure part: which rows, in which order ---------------------------------------------------------------------------

/// One row of the list as the arranging sees it: what a session is, whichever way it was told of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Item {
    /// What it is kept under in the marks (`session_marks::key_of`).
    pub key: String,
    /// The agent, as the row calls it ("Claude Code").
    pub agent: String,
    /// What the agent calls it: what was asked first, or the title it gave.
    pub title: String,
    pub cwd: PathBuf,
    pub at: Option<SystemTime>,
    /// The agent gave it no title (`title` is then the agent's own name): it waits behind the row `No title (N)` unless the person pinned or named it
    /// (`design26_sessions_door` s2).
    pub untitled: bool,
    /// Where the pull request of the branch its folder is on stands, when it is known (`session_prs`): the list is made again when what is known changes.
    pub pr: Option<crate::gitops::PullState>,
}

impl Item {
    pub(super) fn of(seen: &Seen) -> Item {
        match seen {
            Seen::File(past) => Item {
                key: sessions::name_key(past.product, &past.id),
                agent: past.product.name().to_string(),
                title: past.title.clone(),
                cwd: past.cwd.clone(),
                at: Some(past.at),
                untitled: false,
                pr: None,
            },
            Seen::Said(said) => Item {
                key: session_marks::key_of(&said.agent, &said.id),
                agent: said.agent.clone(),
                title: said.title_said(),
                cwd: PathBuf::from(&said.cwd),
                at: said.when(),
                untitled: said.is_untitled(),
                pr: None,
            },
        }
    }
}

/// What an agent is told by in the chips and the filter: the same for the names it is known by.
pub(super) fn agent_key(agent: &str) -> String {
    match sessions::Product::named(agent) {
        Some(product) => product.key().to_string(),
        None => agent.trim().to_ascii_lowercase(),
    }
}

/// The place a session's row and its buttons have among the elements of a frame, told by the session and not by the number of the row. What GPUI keeps for an element from one frame to the next (a
/// press that waits for its release, the pointer being on it) goes with the session when a list that was read again moves the rows, and does not fall to the row that comes to stand where the
/// pressed one stood. A title tells nothing of it, for two sessions may have the same one: the key is an agent and an id (`Item::key`).
pub(super) fn element_of(key: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// What the head of the list asks to be shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Filter {
    /// Words that all have to be in the name, the title, the folder or the agent of a session (in any case).
    pub text: String,
    /// The agents that are shown (`agent_key`): none is all of them.
    pub agents: BTreeSet<String>,
    /// The ways an agent stands that are shown (`Posture`): none is all of them. A session that is over stands as the rest.
    pub states: BTreeSet<Posture>,
    /// The sessions that were archived are listed too (the fold at the foot of the list is open).
    pub archived: bool,
    /// The sessions with no title are listed too, among the others by time (the fold `No title (N)` at the foot of the list is open).
    pub untitled: bool,
    /// The states of pull request that are shown (`Pick`): none is every session.
    pub prs: BTreeSet<Pick>,
}

impl Filter {
    /// Whether it leaves some of the sessions out (the archived ones aside).
    pub(super) fn narrows(&self) -> bool {
        !self.text.trim().is_empty() || !self.agents.is_empty() || !self.states.is_empty() || !self.prs.is_empty()
    }
}

/// The rows of the list, by their place in the items: the pinned ones, the others, and how many were archived.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Arranged {
    pub pinned: Vec<usize>,
    pub rest: Vec<usize>,
    /// How many of the sessions that the filter lets through are archived and have not been worked on since: the count of the fold
    /// at the foot. A session that came back (`Standing::Back`) is a row of the list and is not counted.
    pub archived: usize,
    /// How many of the sessions that the filter lets through have no title, are not archived and are neither pinned nor named by the person: the count of the fold
    /// `No title (N)` at the foot. They are not in the run (`design26_sessions_door` s2, reversing the choice of 2026-10-12 that listed some of them under an id).
    pub untitled: usize,
    /// How many of the sessions that the filter lets through are snoozed and still asleep (`session_sleep`): the count of the funnel's line `Snoozed`. They are rows of the list
    /// only while that line is chosen.
    pub snoozed: usize,
}

/// Cached merged, sorted, and filtered sessions list on `Card`.
#[derive(Clone)]
pub(super) struct SessionsCache {
    pub(super) root: PathBuf,
    pub(super) all_folders: bool,
    pub(super) earlier_id: u64,
    /// The read of every folder that the rows were made with, while the words typed look through every project (`session_wide`): the rows are made again when it comes, and when the words are taken back.
    pub(super) wide_id: Option<u64>,
    pub(super) heard_id: Option<u64>,
    pub(super) askers: Vec<String>,
    pub(super) at_work: Vec<String>,
    pub(super) marks_version: u64,
    /// What was known of the pull requests when the items were made (`Prs::version`).
    pub(super) prs_version: u64,
    pub(super) filter: Filter,
    pub(super) rows: std::rc::Rc<Vec<Seen>>,
    pub(super) items: std::rc::Rc<Vec<Item>>,
    pub(super) arranged: std::rc::Rc<Arranged>,
    pub(super) chips: Vec<Chip>,
    pub(super) shown_chips: Vec<Chip>,
    /// What the rows ask of the disk to say the copy that a session was in, kept for as long as this list lives (`Workspace::copy_name_of`).
    pub(super) copy_names: std::rc::Rc<projects::CopyNames>,
}

/// Which of the items are listed and in which order: the pinned ones first, then the others, each group the newest first (the
/// order the items come in is kept for sessions of one time). What the person named is what is looked through, as well as the
/// title the agent gave, the folder and the note the person wrote on the session. The window arranges with `arrange_with_sleep`, which also knows the snoozed sessions; this is the list where none is.
#[cfg(test)]
pub(super) fn arrange_noted(items: &[Item], marks: &Marks, notes: &Notes, machine: Option<&str>, filter: &Filter, home: Option<&Path>) -> Arranged {
    arrange_with_sleep(items, marks, notes, machine, filter, home, &[])
}

/// `arrange_noted` for a list where some sessions may be snoozed: `sleeping` says how each item stands to its snooze, by its place in `items` (an item that it has no place for is awake, so an
/// empty one is a list where nothing is snoozed). A session that is asleep is no row of the list unless the funnel asked for the snoozed ones (`Posture::Snoozed`), and it is then a row like
/// the others, in the place its time gives it. A snooze is no mark of the session: an archived session is in the fold whatever its snooze says, a pin does not keep a session that
/// was put out of the list on purpose, and what the snooze says is never written into the marks.
pub(super) fn arrange_with_sleep(items: &[Item], marks: &Marks, notes: &Notes, machine: Option<&str>, filter: &Filter, home: Option<&Path>, sleeping: &[Sleep]) -> Arranged {
    // The words as they were typed, and the same keys on the other layout (`ыкс` is `src`) as a second form that goes with a row as well (`foot_narrow::forms_of`).
    let forms = crate::workspace::foot_narrow::forms_of(&filter.text);
    let mut out = Arranged::default();
    for (at, item) in items.iter().enumerate() {
        let folded = marks.standing(&item.key, item.at).in_the_fold();
        let asleep = !folded && matches!(sleeping.get(at), Some(Sleep::Asleep { .. }));
        // A pinned session stays whatever the head asks for (b3723; in Cursor's list a row is shown when it is pinned, or passes the filter, or is one that is kept in view): the
        // person put it there to come back to it, and words and chips are for finding the others. One that is snoozed was put out of the list on purpose, and is found like the others.
        let kept = marks.pinned(&item.key) && !asleep;
        if !kept && !filter.agents.is_empty() && !filter.agents.contains(&agent_key(&item.agent)) {
            continue;
        }
        if !kept && !filter.prs.is_empty() && !filter.prs.contains(&Pick::of(item.pr)) {
            continue;
        }
        if !kept && !forms[0].is_empty() {
            let hay = crate::fold::lower(&format!(
                "{} {} {} {} {}",
                marks.name(&item.key).unwrap_or_default(),
                item.title,
                projects::shown(&item.cwd, home),
                item.agent,
                notes.get(machine, &item.key).unwrap_or_default()
            ));
            if !forms.iter().any(|words| words.iter().all(|word| hay.contains(word.as_str()))) {
                continue;
            }
        }
        if asleep {
            // Counted for the funnel's line whatever else is chosen, and listed only where that line is.
            out.snoozed += 1;
            if !filter.states.contains(&Posture::Snoozed) {
                continue;
            }
        } else if !kept && !filter.states.is_empty() && !filter.states.contains(&Posture::Rest) {
            // A session that is over stands as the rest of the ways an agent can stand, and no other. A pinned row stays whatever chip is on (b3723), this one too.
            continue;
        }
        if folded {
            out.archived += 1;
            if !filter.archived {
                continue;
            }
        } else if !asleep && item.untitled && marks.name(&item.key).is_none() && !marks.pinned(&item.key) {
            // A session with no title is no row of the run: all of them wait behind ONE row, as the archived ones do. What the person pinned or named has a
            // title of their own making and stays; an archived one is the archive's.
            out.untitled += 1;
            if !filter.untitled {
                continue;
            }
        }
        if marks.pinned(&item.key) {
            out.pinned.push(at);
        } else {
            out.rest.push(at);
        }
    }
    // Stable: sessions of one time stay as they came.
    out.pinned.sort_by_key(|&at| std::cmp::Reverse(items[at].at));
    out.rest.sort_by_key(|&at| std::cmp::Reverse(items[at].at));
    out
}

/// `arrange_noted` for a list where no session has a note: what the tests of the order of the rows are about.
#[cfg(test)]
pub(super) fn arrange(items: &[Item], marks: &Marks, filter: &Filter, home: Option<&Path>) -> Arranged {
    arrange_noted(items, marks, &Notes::default(), None, filter, home)
}

/// What of a list is on the window, in design points: how far it is scrolled and how tall its box is. The rows that are built are the ones that this shows
/// (`seen_of_section`); the card reads it from its own scroll area and the past rows of the list of tabs tell it from the list's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sight {
    pub scroll_top: f32,
    pub viewport_h: f32,
    /// Which edges of the list's window fade: the rows of the group near such an edge are as clear as the rows of the tabs (`sidebar_fade.rs`).
    pub fade: crate::workspace::sidebar::fade::Fade,
    /// How far down the list's content the first row of the section stands, as far as is known (the least, `above`): the fade and the turn to a row that a key
    /// walked to count the rows from it. Which rows are built goes by `above`, the least, so a measure that is wrong moves a fade and never leaves a gap.
    pub placed: f32,
}

/// The part of the section of the earlier sessions that is seen, as the top and the bottom of it counted from the top of the section, in
/// design points. The list is ONE scroll area and the rows that are at work stand over this section in it, so what the list was scrolled to
/// (`scroll_top`) is `above` too much: how far down the list the section begins. `viewport` is the height of what is seen and `overscan` is the room that
/// is built beyond it on both sides, so that the first turn of a wheel finds rows.
///
/// `None` is a section whose place was not measured (the first frame, or a frame after the rows at work grew or shrank in number): it may
/// begin anywhere from the top of the list down, so everything from its top to the foot of what could be seen is built, which is more than
/// needed for a frame and never less (a guess that is too small leaves an empty gap under the rows at work).
pub(super) fn seen_of_section(scroll_top: f32, viewport: f32, above: Option<f32>, overscan: f32) -> (f32, f32) {
    match above {
        Some(above) => ((scroll_top - above - overscan).max(0.0), scroll_top - above + viewport + overscan),
        None => (0.0, scroll_top + viewport + overscan),
    }
}

/// Where the list is to be scrolled for a row that stands `top` from the top of it and is `height` tall to be seen whole, with the least turn: `None` when it is
/// seen already, the top of the row when it is above what is seen (or taller than the view), and the foot of the row at the foot of the view when it is under. All in one
/// unit (design points); `scroll_top` is how far the list is scrolled and `viewport` how tall what is seen is.
pub(super) fn scroll_to_show(scroll_top: f32, viewport: f32, top: f32, height: f32) -> Option<f32> {
    if height >= viewport || top < scroll_top {
        Some(top)
    } else if top + height > scroll_top + viewport {
        Some(top + height - viewport)
    } else {
        None
    }
}

/// `scroll_to_show` for the list of tabs, whose window fades at its edges (`sidebar_fade.rs`): the row is brought in clear of the ramp and not to the very edge, where the rows are half gone. The
/// same one-unit numbers; the window is taken in by the margin on both sides and the turn is given back as the list's own, never above its top.
pub(super) fn scroll_to_show_clear(scroll_top: f32, viewport: f32, top: f32, height: f32) -> Option<f32> {
    let margin = crate::workspace::sidebar::fade::reveal_margin(viewport, height);
    scroll_to_show(scroll_top + margin, viewport - 2.0 * margin, top, height).map(|to| (to - margin).max(0.0))
}

/// The agents that have a row, for the chips: what each is told by, what the chip says, and how many rows it has.
pub(super) fn agents_of(items: &[Item]) -> Vec<(String, String, usize)> {
    let mut by: std::collections::BTreeMap<String, (String, usize)> = std::collections::BTreeMap::new();
    for item in items {
        by.entry(agent_key(&item.agent)).or_insert_with(|| (item.agent.clone(), 0)).1 += 1;
    }
    by.into_iter().map(|(key, (name, count))| (key, name, count)).collect()
}

/// The agents that have a chip in the head of the list whether or not a session of theirs is in it, in the order the chips stand: a
/// place that does not move while the list is read, and that does not depend on which agents the person has used.
const CHIP_AGENTS: [sessions::Product; 6] = [
    sessions::Product::Claude,
    sessions::Product::Codex,
    sessions::Product::Cursor,
    sessions::Product::Omp,
    sessions::Product::Pi,
    sessions::Product::OpenCode,
];

/// What the chip of an agent says. A chip has little room, and the row names the agent in full ("Claude Code", "Cursor Agent").
fn chip_word(product: sessions::Product) -> &'static str {
    product.spec().chip_label
}

/// A chip of the head of the list: "All", or an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Chip {
    /// What the filter knows the agent by (`agent_key`); none for the chip of all of them.
    pub key: Option<String>,
    /// What it says.
    pub word: String,
    /// How many of the sessions that were read are the agent's (for "All", all of them).
    pub count: usize,
    /// Whether it is chosen: "All" when no agent is, an agent when it is one of those that are.
    pub on: bool,
    /// What the scripted runs call it, after `sessions-filter-` (`ctl sessions-filter-claude`).
    pub slug: String,
}

/// The chips of the head of the list: "All", then each agent Cursio can list sessions of (so that one click is enough to look at
/// one agent's), then any other agent that has a row (one that an ACP agent said it had) or is chosen still, so that it can be let
/// go of. `on` is the agents that are chosen: none is all of them.
pub(super) fn chips_of(items: &[Item], on: &BTreeSet<String>) -> Vec<Chip> {
    let present = agents_of(items);
    let count_of = |key: &str| present.iter().find(|(have, ..)| have == key).map_or(0, |(_, _, count)| *count);
    let slug_of = |word: &str| probe::slug(word, || "agent".to_string());
    let mut chips = vec![Chip { key: None, word: tr!("All").to_string(), count: items.len(), on: on.is_empty(), slug: "all".to_string() }];
    for product in CHIP_AGENTS {
        let (key, word) = (product.key(), chip_word(product));
        chips.push(Chip { key: Some(key.to_string()), word: word.to_string(), count: count_of(key), on: on.contains(key), slug: slug_of(word) });
    }
    let others = present.iter().map(|(key, name, count)| (key.as_str(), name.as_str(), *count));
    let gone = on.iter().map(|key| (key.as_str(), key.as_str(), 0));
    for (key, word, count) in others.chain(gone) {
        if chips.iter().all(|chip| chip.key.as_deref() != Some(key)) {
            chips.push(Chip { key: Some(key.to_string()), word: word.to_string(), count, on: on.contains(key), slug: slug_of(word) });
        }
    }
    chips
}

/// The chips the head draws: `chips_of`, less the agents that have no session in the list and are not chosen (drawn, they wrapped
/// the row onto a second and a third line of chips that lead to nothing). "All", an agent that has a session and one that is
/// chosen (so that it can be let go of) stay. While nothing is listed (it is still being read, or there is none) every chip is
/// drawn, so that the row is not left with a lone "All".
fn shown_chips(items: &[Item], on: &BTreeSet<String>) -> Vec<Chip> {
    chips_of(items, on).into_iter().filter(|chip| items.is_empty() || chip.key.is_none() || chip.count > 0 || chip.on).collect()
}

/// The agents that are chosen after a click on a chip: "All" (no key) lets go of them, an agent is chosen when it was not, and let
/// go of when it was (so the chips add up, and letting go of the last one is "All" again).
pub(super) fn after_click(on: &BTreeSet<String>, key: Option<&str>) -> BTreeSet<String> {
    let mut on = on.clone();
    match key {
        None => on.clear(),
        Some(key) => {
            if !on.remove(key) {
                on.insert(key.to_string());
            }
        }
    }
    on
}

/// Whether the head has a menu of the agents: the list holds sessions of more than one agent, or a choice is made and is to be let
/// go of. With one agent and no choice there is nothing to choose.
pub(super) fn filter_visible(items: &[Item], on: &BTreeSet<String>) -> bool {
    !on.is_empty() || agents_of(items).len() > 1
}

/// A line of the funnel's menu, top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Funnel {
    /// A place the list can be of: this project (or this folder), or all folders. `on` is the one it is of now.
    Place { every: bool, word: &'static str, on: bool },
    /// The thin rule and the small word under it that tell the agents' lines from the places'.
    Agents,
    /// "All", or an agent, as `shown_chips` has it.
    Agent(Chip),
    /// The thin rule and the small word under it that tell the lines for how an agent stands from the agents' lines.
    States,
    /// A way an agent can stand (`Posture`), with how many agents stand so (the rest has the sessions that are over as well); `on` is whether the list is of it.
    State { posture: Posture, count: usize, on: bool },
    /// The switch `Show archived` with how many there are (`funnel_lines_in_list`): the past rows have no fold of the archived ones at their foot, so this line of the funnel is where
    /// they are listed again. `on` is whether they are listed among the others.
    Archived { count: usize, on: bool },
}

/// What the funnel's menu holds: the two places first, then, where there is a choice of agent (`choice`: `filter_visible`), the small word
/// and the agents' lines. `place` is the word of this place and whether the list is of all folders; it is None on another computer, whose
/// list is of its project and has no question for the others. With one agent and one project the menu is the two places alone; with
/// no place to ask and no agent to choose it is empty, and then the funnel is not drawn.
pub(super) fn funnel_lines(place: Option<(&'static str, bool)>, chips: Vec<Chip>, choice: bool) -> Vec<Funnel> {
    let mut lines = Vec::new();
    if let Some((here, all)) = place {
        lines.extend([false, true].map(|every| Funnel::Place { every, word: if every { tr!("All folders") } else { here }, on: all == every }));
    }
    if choice {
        if place.is_some() {
            lines.push(Funnel::Agents);
        }
        lines.extend(chips.into_iter().map(Funnel::Agent));
    }
    lines
}

/// What the funnel's menu holds where the sessions are the past rows or the card of the strip (`design61_sessions_one_column`, his A904): the lines of `funnel_lines`, the two places among
/// them, and, apart under them, the switch `Show archived` where some sessions are archived or the switch is on (`archived` is how many there are; `on` is whether they are listed).
/// The rows have no foot of their own: what a foot would say of the archived ones, the funnel does.
pub(super) fn funnel_lines_in_list(place: Option<(&'static str, bool)>, chips: Vec<Chip>, choice: bool, archived: usize, on: bool) -> Vec<Funnel> {
    let mut lines = funnel_lines(place, chips, choice);
    if archived > 0 || on {
        lines.push(Funnel::Archived { count: archived, on });
    }
    lines
}

/// The small word of the funnel's menu over the agents' lines: a few words in the faintest ink, as the hand-off door has them.
pub(super) fn funnel_caption(words: &'static str, theme: Theme) -> gpui_kit::Div {
    div().w_full().h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(words)
}

/// A line of the agents' menu: a tick where the agent is chosen (its place is kept where it is not, so that the names line up), its
/// name, and how many rows it has.
pub(super) fn filter_line(word: &str, count: usize, on: bool, theme: Theme) -> gpui_kit::Div {
    div()
        .w_full()
        .h(px(controls::MENU_ROW))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .text_size(px(12.5))
        .text_color(theme.text)
        .child(
            div()
                .size(px(controls::ICON))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when(on, |tick| tick.child(glyph(assets::CHECK, controls::ICON, theme.text))),
        )
        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(word.to_string())))
        .when(count > 0, |line| line.child(controls::menu_aside(count.to_string(), &theme)))
}

/// What the row that lists the rest of the sessions says: `Show N more`, N being what the press lists (`next_batch`). The other lines of the list's foot (the switch for the archived
/// ones, the places) are said as a funnel's switch says them.
pub(super) fn more_words(count: usize) -> String {
    tr_f!("Show {count} more", count = crate::diff::thousands(count))
}

/// What the row at the foot says of the sessions with no title: how many wait behind it, or how to fold them again when they are listed.
pub(super) fn untitled_foot_words(count: usize, shown: bool) -> String {
    let count = crate::diff::thousands(count);
    if shown { tr_f!("Hide no title ({count})", count = count) } else { tr_f!("No title ({count})", count = count) }
}

/// What the line says that stands where the sessions would be when what was searched for is among the archived ones only.
fn only_archived_words(count: usize) -> String {
    tr_f!("Only in Archived ({count})", count = crate::diff::thousands(count))
}

/// A row that has the keyboard's ring: the tone of the row that is picked, and the one ring. It is named so that a script, and a test, can tell
/// which row has it.
pub(super) fn ringed_stop(row: Stateful<gpui_kit::Div>, theme: Theme) -> Stateful<gpui_kit::Div> {
    probe::named(super::picked_row(row, theme).shadow(controls::focus_ring(&theme)), || "session-ringed".to_string())
}

/// What the mark of a session that came back says: the state it is in, and not a way to go (the third audit's S3-13: beside a list, "Back"
/// read like a button that goes back). A session that its agent worked on after it was put away is active again.
pub(super) const BACK_WORD: &str = tr_const!("Active again");

/// What the tip of that mark adds to the word.
const BACK_WHY: &str = tr_const!("Its agent wrote to it after you archived it.");

/// The dot of the mark, in points.
const BACK_DOT: f32 = 5.0;

/// The mark that stands for the time on a session that came back to the list: a small dot and a word, in the ink of the time, so that
/// it is told from the other rows at rest and is no louder than they are. It is shown where the time is, and gives its place to the
/// buttons when the row is pointed at.
fn back_mark(ix: usize, theme: Theme) -> gpui_kit::AnyElement {
    probe::named(
        div()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .text_size(px(11.5))
            .text_color(theme.text_faint)
            .child(div().size(px(BACK_DOT)).flex_none().shaped(Form::Round).bg(theme.text_faint))
            .child(tr!(BACK_WORD)),
        move || format!("session-back-{ix}"),
    )
    .into_any_element()
}

/// How wide the end of a row that came back is at rest: its mark whole.
fn back_slot(window: &Window) -> f32 {
    BACK_DOT + design::XS + calm::text_width(window, tr!(BACK_WORD), 11.5, gpui_kit::FontWeight::NORMAL)
}

/// The mark that stands before the time of a session that is over, where its row stands among the rows of open tabs (the list of tabs): the clock of the strip's door to the Sessions, so
/// that a row that is over is told from a tab at rest, which has no time at its end. In the card of the Sessions every row is over and has none.
fn past_mark(ix: usize, meta: &str, theme: Theme) -> gpui_kit::AnyElement {
    probe::named(
        div()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .child(glyph(assets::HISTORY, controls::ICON_SMALL, theme.text_faint))
            .child(calm::meta_words(meta.to_string(), theme.text_faint)),
        move || format!("session-past-{ix}"),
    )
    .into_any_element()
}

/// How wide the end of a row that wears `past_mark` is at rest: the clock, its gap and the time.
fn past_slot(window: &Window, meta: &str) -> f32 {
    controls::ICON_SMALL + design::XS + calm::slot_width(window, meta)
}

/// What the card of a row says besides its facts (`session_facts`, b3371): the title, whole (every row has a card now, so a title that fits says itself once more
/// and one that was cut short is said in full), and under the facts a line: for a session that came back, why (the mark at the end of the row says only that it is
/// active again), and what else there is to tell (`more`: the recap, what it cost). The folder is a line of the facts, no longer a sentence of this one.
pub(super) fn row_tip(back: bool, title: String, more: &str) -> (String, String) {
    let hint = if back { format!("{}: {} {more}", tr!(BACK_WORD), tr!(BACK_WHY)) } else { more.to_string() };
    (title, hint.trim().to_string())
}

/// The words of a card as it is drawn: `row_tip`, and where the resume of the session reads the whole session again (`cold`, `chat_states::cold`) the one clause
/// of that last, as the thing to know before pressing.
pub(super) fn tip_of_row(back: bool, title: String, more: &str, cold: bool) -> (String, String) {
    let (label, hint) = row_tip(back, title, more);
    (label, crate::chat_states::cold::with_clause(&hint, cold))
}

/// What the card of a session of one of dsh's workers says before a press (b3972): opening it here takes the worker's write lock, and nothing on the disk says whether the
/// superagent that started the worker still runs it, so the card says what it costs that superagent where it does.
const WORKER_OPEN: &str = tr_const!("A superagent that runs this worker waits while it is open here");

/// Whether a row is a session of one of dsh's workers: dsh's own, in a linked worktree of the project, which is where a superagent starts each worker (`card::dsh_worker_rows`).
/// `in_a_copy` is whether the row's folder is such a worktree (`Workspace::copy_name_of`); the list of every folder asks for none, so it has no clause.
pub(super) fn is_worker_row(seen: &Seen, in_a_copy: bool) -> bool {
    in_a_copy
        && match seen {
            Seen::File(past) => past.product == sessions::Product::Dsh,
            Seen::Said(told) => sessions::Product::named(&told.agent) == Some(sessions::Product::Dsh),
        }
}

/// The hint of a card with the clause of a worker's session last, as a sentence, as `chat_states::cold::with_clause` puts its own: the thing to know before pressing. The hint of a
/// row that is no worker's is returned as it is.
pub(super) fn with_worker_clause(hint: &str, worker: bool) -> String {
    if !worker {
        return hint.to_string();
    }
    let clause = format!("{}.", tr!(WORKER_OPEN));
    if hint.is_empty() { clause } else { format!("{hint} {clause}") }
}

impl Workspace {
    /// How long ago the session `session` was last written to, as the Sessions list already knows it (`b1425`, `chat_states::cold`): no file is read for it. None where
    /// the list has not been read, has no such session, or says it was written later than now.
    pub(in crate::workspace) fn session_age_of(&self, session: &str) -> Option<std::time::Duration> {
        let past = self.files.card.earlier.as_ref()?.list.iter().find(|past| past.id == session)?;
        crate::chat_states::cold::age_of(sessions::wall_now(), past.at)
    }

    pub(in crate::workspace) fn thread_pinned(&self, key: &str) -> bool {
        self.files.card.marks.pinned(key)
    }

    pub(in crate::workspace) fn thread_marks(&self, agent: &str, session: &str, at: Option<SystemTime>) -> (String, bool) {
        let key = session_marks::key_of(agent, session);
        let archived = self.files.card.marks.standing(&key, at).in_the_fold();
        (key, archived)
    }

    pub(in crate::workspace) fn edit_thread_marks(&mut self, key: &str, name: Option<&str>, archive: bool, cx: &mut Context<Self>) {
        if let Some(text) = name {
            self.mark_session(key, Edit::Name(crate::tabs::clean_name(text)), cx);
        } else {
            self.set_session_archived(key, archive, cx);
        }
    }

    /// Two agents can use the same conversation id. Only the matching provider can name an assistant's Thread.
    pub(in crate::workspace) fn assistant_session_row(&self, agent: &str, session: &str) -> Option<&sessions::Past> {
        self.assistant_resume_row(agent, session).ok().flatten()
    }

    /// The history can be incomplete. A collision, unlike a missing row, rules out resuming.
    pub(in crate::workspace) fn assistant_resume_row(&self, agent: &str, session: &str) -> Result<Option<&sessions::Past>, ()> {
        let product = sessions::Product::try_from(crate::vendors::by_key(agent).ok_or(())?).map_err(|_| ())?;
        let Some(history) = self.files.card.earlier.as_ref() else { return Ok(None) };
        let rows = history.list.iter().filter(|past| past.product == product && past.id == session);
        crate::workspace::assistant_computer::session_row(rows)
    }
}

/// What the tip of the row `No title (N)` says: they are all there, only not named.
const NO_TITLE_IS_NOT_LOST: &str = tr_const!("The agent gave these no title; a press lists them by time");

/// The picture of the Archive button of a row: the box, or on a session that is put away already the box with an arrow coming out of it,
/// as the pin of a pinned session is a filled one (the third audit's S3-18: the two buttons of one row said "on" in two ways, and the
/// archive one only by a plate that a hover gives too).
pub(super) fn archive_icon(archived: bool) -> &'static str {
    if archived { assets::UNARCHIVE } else { assets::ARCHIVE }
}

/// What the menu line of a row says about its pin, and what the tip of its Pin button says: one word for both, so that they
/// cannot say two things.
fn pin_word(pinned: bool) -> &'static str {
    if pinned { tr!("Unpin") } else { tr!("Pin to the top") }
}

/// What the menu line of a row says about archiving it, and what the tip of its Archive button says (`Standing::in_the_fold`).
fn archive_word(in_the_fold: bool) -> &'static str {
    if in_the_fold { tr!(crate::row_verbs::UNARCHIVE) } else { tr!(crate::row_verbs::ARCHIVE) }
}

/// What the tip of the Archive button of a pointed row says: the verb, and under it that the session is kept, for the button said only `Archive` and nothing said where the row goes (his A1248g,
/// «мне как их убирать? в архив?»). It is made as the tip of the cross of a tab is, a name with a line under it (`row_verbs`); a session that is put away has the verb that takes it back and no
/// line. The line of the menu keeps the one word (`archive_word`), where the funnel's `Show archived` is the next thing in reach.
fn archive_tip(in_the_fold: bool) -> (&'static str, Option<&'static str>) {
    if in_the_fold { (tr!(crate::row_verbs::UNARCHIVE), None) } else { (tr!(crate::row_verbs::ARCHIVE), Some(tr!(crate::row_verbs::ARCHIVE_KEEPS))) }
}

/// What the menu of a session offers: the label, the name the probes know it by, and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SessionDo {
    Resume,
    Chat,
    Rename,
    Pin,
    Archive,
    CopyId,
    CopyCommand,
    Reveal,
    /// Fork it, or hand it to another agent (see `workspace::handoff`).
    Carry(crate::workspace::handoff::Carry),
    /// Write or change the note on it (`session_note_rows`).
    Note,
    /// Take its note away.
    RemoveNote,
    /// Put every session under this one in the list away, with one Undo for them all (`session_bulk`).
    ArchiveOlder,
    /// Put what the session said on the clipboard as a Markdown document, read from the file of its agent (`session_markdown`).
    CopyMarkdown,
    /// Put it in the group of the person's own that stands at this place among them (the menu is made for the groups as they stand).
    Move(usize),
    /// Put it in a group that is made for it, to be named at once.
    MoveNew,
    /// Take it out of its group.
    MoveOut,
    /// Put the branch that its folder is on on the clipboard (`session_prs::copy_where_lines`).
    CopyBranch,
    /// Put the link of the pull request of that branch on the clipboard.
    CopyPull,
    /// Ask the agent to delete the session from its own list (`session_agent`): only a line of an agent that lists `session/delete`.
    Delete,
    /// Put the session out of the list for a while: opens the menu of times (`session_sleep`).
    Snooze,
    /// Bring a snoozed session back to the list.
    Unsnooze,
}

/// The lines of the menu of a session, in order. What a session cannot do is not offered: a chat only where the agent can be
/// gone back to as one, the agent's own screen only where it has one, the command only where there is one to type, and the file
/// only where it is on this computer.
pub(super) fn menu_lines(
    terminal: bool,
    chat: bool,
    command: bool,
    file: bool,
    pinned: bool,
    archived: bool,
) -> Vec<(&'static str, &'static str, SessionDo)> {
    let mut lines = Vec::new();
    // The Thread is the first line, as it is what a click does (`session_route`); the agent's own screen is the other line.
    if chat {
        lines.push((tr!("Open as Thread"), "chat", SessionDo::Chat));
    }
    if terminal {
        lines.push((tr!("Open in Terminal"), "resume", SessionDo::Resume));
    }
    lines.push((tr!("Rename\u{2026}"), "rename", SessionDo::Rename));
    lines.push((pin_word(pinned), "pin", SessionDo::Pin));
    lines.push((archive_word(archived), "hide", SessionDo::Archive));
    lines.push((tr!("Copy session ID"), "copy-id", SessionDo::CopyId));
    if command {
        lines.push((tr!("Copy resume command"), "copy-command", SessionDo::CopyCommand));
    }
    if file {
        lines.push((tr!(crate::os_words::file_words(tr_const!("Show the file in Finder"))), "reveal", SessionDo::Reveal));
    }
    lines
}

/// The group of the menu of a session that a line stands in: where it is opened, what is done to it (its name, its note, its pin), where it goes (the person's own groups, the fork and
/// the hand-off), what is copied of it, the document and the file, and last, apart, what puts it away (`controls::grouped` draws the one line between two groups).
pub(super) fn session_menu_group(what: SessionDo) -> u8 {
    match what {
        SessionDo::Chat | SessionDo::Resume => 0,
        SessionDo::Rename | SessionDo::Note | SessionDo::RemoveNote | SessionDo::Pin => 1,
        SessionDo::Move(_) | SessionDo::MoveNew | SessionDo::MoveOut | SessionDo::Carry(_) => 2,
        SessionDo::CopyId | SessionDo::CopyCommand | SessionDo::CopyBranch | SessionDo::CopyPull => 3,
        SessionDo::CopyMarkdown | SessionDo::Reveal => 4,
        SessionDo::Archive | SessionDo::ArchiveOlder | SessionDo::Snooze | SessionDo::Unsnooze | SessionDo::Delete => 5,
    }
}

/// The agent of a session, when going back to it in the agent's own screen is there to be done: the agent has a screen where the pane
/// would run (`screen` says so: `Product::has_screen`) and the id is one that can be typed (`Product::resume`). What the menu offers as
/// `Open in Terminal` and `Copy resume command`, and what a click does, come from this one answer.
fn own_screen(product: Option<sessions::Product>, id: &str, screen: impl Fn(sessions::Product) -> bool) -> Option<sessions::Product> {
    product.filter(|product| screen(*product) && product.resume(id).is_some())
}

/// What a single click on an earlier session row, and Return on it, does: the Thread, where the agent has a chat form for the session
/// (`Product::resume_as_chat`: the way a new tab goes since `thread_first`, and the way that shows what was said); where it has none, its own screen
/// where `screen` says it has one, and for a said row of an agent that is none of ours (a custom ACP server), the Thread asked for the session.
/// The agent's own screen is the menu's other line, `Open in Terminal` (`menu_lines`). Before `fix419` the click went to the screen, and a person who
/// pressed an OpenCode session got a Terminal and had to look for the way to the Thread.
fn session_route(seen: &Seen, screen: impl Fn(sessions::Product) -> bool) -> Go {
    match seen {
        Seen::File(past) if past.product.resume_as_chat(&past.id).is_some() => Go::Chat(past.clone()),
        Seen::File(past) => Go::Past(past.clone()),
        Seen::Said(told) => {
            let product = sessions::Product::named(&told.agent);
            if product.is_some_and(|product| product.resume_as_chat(&told.id).is_some()) {
                return Go::Asked(told.clone());
            }
            match own_screen(product, &told.id, screen) {
                Some(product) => Go::Past(told.past(product)),
                None => Go::Asked(told.clone()),
            }
        }
    }
}

/// `go`, where the person chose the Terminal for the agent of the session (`choice`) and `screen` says that the session can go back to the agent's own screen (`own_screen`): then the click goes
/// there, as a tile of the new tab's page opens the agent. A session that has no way back to a screen, and an agent that opens as a Thread, go as `go` says.
fn route_chosen(seen: &Seen, go: Go, choice: agents::Form, screen: Option<sessions::Product>) -> Go {
    match (choice, screen, seen) {
        (agents::Form::Terminal, Some(_), Seen::File(past)) => Go::Past(past.clone()),
        (agents::Form::Terminal, Some(product), Seen::Said(told)) => Go::Past(told.past(product)),
        _ => go,
    }
}

// ---- what is drawn -----------------------------------------------------------------------------------------------------

/// The menu of a session, open where it was asked for.
pub(super) struct SessionMenu {
    pub(super) at: (f32, f32),
    pub(super) popup: Entity<PopupMenu>,
    pub(super) _let_go: Subscription,
}

/// Where a click on a row goes.
#[derive(Clone)]
pub(super) enum Go {
    /// A session that has a command of the agent's own: in its terminal.
    Past(sessions::Past),
    /// A session that a file tells of, gone back to as a Thread.
    Chat(sessions::Past),
    /// A session an agent said it had, which goes back as a chat only.
    Asked(asked::Said),
}

impl Workspace {
    // ---- reading the marks ---------------------------------------------------------------------------------------------

    /// What the person named a session, when they did: the marks first, and the names an older layout kept for a session that
    /// has none there (they are moved to the file the first time it is read).
    pub(in crate::workspace) fn session_given(&self, key: &str) -> Option<String> {
        let card = &self.files.card;
        tabs::non_empty(card.marks.name(key))
            .or_else(|| tabs::non_empty(card.names.get(key).map(String::as_str)))
            .map(str::to_string)
    }

    /// Whether the session is in the fold at the foot of the list: the person put it away and its agent has not worked on it since (`at`
    /// is when it did last). The one search asks too, to say so.
    pub(in crate::workspace) fn session_archived(&self, key: &str, at: SystemTime) -> bool {
        self.files.card.marks.standing(key, Some(at)).in_the_fold()
    }

    /// `session_archived` for the one search to ask of the Threads it finds, out of the way of the window (`session_index::Scope::archived`): the marks as they stand now, asked by agent, id and the
    /// second that the Thread was last written to.
    pub(in crate::workspace) fn archived_by_marks(&self) -> Arc<dyn Fn(crate::sessions::Product, &str, u64) -> bool + std::marker::Send + std::marker::Sync> {
        let marks = self.files.card.marks.clone();
        Arc::new(move |product, id, at| marks.standing(&crate::sessions::name_key(product, id), crate::asked::time_of_secs(at)).in_the_fold())
    }

    /// Whether the list is of all folders. A project on another computer is of that computer's folder only: it has no question
    /// for the others.
    pub(super) fn session_all(&self) -> bool {
        self.files.card.all_folders && self.machine.is_none()
    }

    /// Reads the marks file again when what was read is old, and takes the names of an older layout into it (once). Called
    /// where the panels are kept up to date.
    pub(super) fn card_read_marks(&mut self, cx: &mut Context<Self>) {
        if self.files.card.marks_at.is_some_and(|at| at.elapsed() < MARKS_FOR) {
            return;
        }
        let (marks, safe) = session_marks::import(&session_marks::path(), &self.files.card.names, session_marks::now_ms());
        // The notes are kept in a file beside the marks and are read on the same turn: another window may have written one.
        let notes = crate::session_notes::load(&crate::session_notes::path());
        // So are the snoozes (`session_sleep`): another window may have made, ended or woken one.
        let snoozes = crate::session_snooze::load(&crate::session_snooze::path());
        let changed = self.files.card.marks != marks || self.files.card.notes != notes || self.files.card.snoozes != snoozes;
        // What another window pinned, archived or snoozed moves the rows: the ring of the keys stays on the session it is on (`ring_keeps`).
        let ring = if changed { self.ring_was(cx) } else { None };
        let card = &mut self.files.card;
        card.marks = marks;
        card.notes = notes;
        card.snoozes = snoozes;
        card.marks_at = Some(Instant::now());
        if changed {
            card.marks_version = card.marks_version.wrapping_add(1);
            card.arrivals = card.arrivals.wrapping_add(1);
        }
        if safe && !card.names.is_empty() {
            card.names.clear();
            card.marks_version = card.marks_version.wrapping_add(1);
            self.touch(cx);
        }
        self.ring_stays(ring, cx);
        if changed {
            cx.notify();
        }
        // A snooze that has come to its time is brought back on this read (a window that was closed over the moment, or a Mac that slept through it), and the timer is set for the next one.
        self.wake_snoozes(cx);
    }

    /// Changes one mark of one session, on what the file says now (see `session_marks::edit_all`).
    pub(super) fn mark_session(&mut self, key: &str, edit: Edit, cx: &mut Context<Self>) {
        self.mark_sessions(vec![(key.to_string(), edit)], cx);
    }

    /// Changes marks of several sessions in ONE write of the file (see `session_marks::edit_all`): what a press that takes a run of the list does.
    pub(super) fn mark_sessions(&mut self, edits: Vec<(String, Edit)>, cx: &mut Context<Self>) {
        self.mark_all(Vec::new(), edits, cx);
    }

    /// `mark_sessions` that changes the groups of the person's own as well, in the same write: a group is made and a session put in it, or a group goes, as one change.
    pub(super) fn mark_all(&mut self, groups: Vec<GroupEdit>, edits: Vec<(String, Edit)>, cx: &mut Context<Self>) {
        let (marks, saved) = session_marks::edit_all(&session_marks::path(), &groups, &edits, session_marks::now_ms());
        // A press that moves rows (a pin, an archive, a group) leaves the ring of the keys on the session it was on; one whose session leaves the list leaves it at its number (`ring_keeps`).
        let ring = if marks.is_some() { self.ring_was(cx) } else { None };
        let card = &mut self.files.card;
        if let Some(marks) = marks {
            card.marks = marks;
            card.marks_at = Some(Instant::now());
            card.marks_version = card.marks_version.wrapping_add(1);
            // A name an older layout kept is not the name any more, whatever the file says.
            for (key, edit) in &edits {
                if matches!(edit, Edit::Name(_)) {
                    card.names.remove(key);
                }
            }
        }
        self.ring_stays(ring, cx);
        if let Err(why) = saved {
            cx.emit(WorkspaceEvent::Tell(tr_f!("What was done to the sessions could not be saved: {why}", why = crate::io_words::why(&why))));
        }
        // A session that is put in the fold is in the fold and no more snoozed (the snooze is another file, and archiving never reads it: `session_sleep`).
        for (key, edit) in &edits {
            if matches!(edit, Edit::Archive(true)) {
                self.snooze_over(key, cx);
            }
        }
        cx.notify();
    }

    /// Pins the session, or lets go of its pin: what the menu line and the hover button of a row both do.
    pub(in crate::workspace) fn toggle_session_pin(&mut self, key: &str, cx: &mut Context<Self>) {
        let pinned = self.files.card.marks.pinned(key);
        self.mark_session(key, Edit::Pin(!pinned), cx);
    }

    /// Archives the session, or takes it out of the fold when it is in it: what the menu line and the hover button of a row both
    /// do. A session that came back (`Standing::Back`) is archived again, from now: its agent's work up to now is put away with it.
    /// Putting it away says so, in the window and in the banner of the system, and the line in the window has an Undo that is for THIS
    /// press: how the session stood before it is kept in the button (`Edit::Archiving`), so that the next press has a line of its own.
    pub(super) fn toggle_session_archive(&mut self, item: &Item, cx: &mut Context<Self>) {
        let archive = !self.files.card.marks.standing(&item.key, item.at).in_the_fold();
        self.set_session_archived(&item.key, archive, cx);
    }

    /// Puts the session `key` in the fold, with the line that says so and its Undo, or takes it out of it: what a press of Archive on a row does (`toggle_session_archive`), and what the key and the
    /// palette's lines do for the session of the pane that has the keyboard (`archive_open_session`).
    fn set_session_archived(&mut self, key: &str, archive: bool, cx: &mut Context<Self>) {
        // Putting a session away asks first where the person turned that on, by whichever way it is put away; taking it out of the fold never does.
        if archive && !self.archive_goes(key, cx) {
            return;
        }
        let before = self.files.card.marks.archiving(key);
        self.mark_session(key, Edit::Archive(archive), cx);
        if archive {
            // What the agent of its open Thread left going in the background ends with it, on purpose (`session_stop.rs`); the line says how many.
            let stopped = self.stop_background_of(&[key.to_string()], cx);
            let said = super::session_stop::with_stopped(tr!(ARCHIVED), stopped);
            self.notice_offering(&said, notice::Action::UndoArchive { key: key.to_string(), before }, cx);
            // The key that takes it back (Command-Z, `undo_last_archive`) has it for seven seconds, two more than the line.
            self.files.card.archived_lately.pressed(session_archive_history::Pressed { key, before }, widgets::now());
            cx.emit(WorkspaceEvent::Tell(said));
        }
    }

    /// The key `Archive session` and the palette's lines ask the same thing (`Command::ArchiveSession`, `Command::UnarchiveSession`).
    pub(in crate::workspace) fn on_archive_session(&mut self, _: &ArchiveSession, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(crate::palette::Command::ArchiveSession, window, cx);
    }

    /// The session of the pane that has the keyboard is put in the fold (`archive`) or taken out of it, as a press on its row does (b3700; Cursor's `archiveActiveAgent` and `unarchiveActiveAgent`). The pane
    /// is not closed, and the Worktree is not touched: `Archive task` is another command. A pane whose agent has not said its session yet has none to put away, and the window says so.
    pub(in crate::workspace) fn archive_open_session(&mut self, archive: bool, cx: &mut Context<Self>) {
        match self.focused_session_key(cx) {
            Some(key) => self.set_session_archived(&key, archive, cx),
            None => {
                let words = if archive { tr!("This pane has no session yet to put away") } else { tr!("This pane has no session yet to take out of the fold") };
                cx.emit(WorkspaceEvent::Tell(words.to_string()));
            }
        }
    }

    /// Whether the session of the pane that has the keyboard is archived, or none while the pane has no session: what the palette offers `Archive session` and `Unarchive session` by.
    pub(in crate::workspace) fn focused_session_archived(&self, cx: &gpui_kit::App) -> Option<bool> {
        let key = self.focused_session_key(cx)?;
        Some(self.files.card.marks.archived(&key))
    }

    /// The Undo of the line that follows a press of Archive: the session stands as it did before that press, its row in the place that
    /// its agent's time and its pin give it, the fold counts one less, and what was done to its pin and its name since is left. It says
    /// nothing more: the row coming back is the answer. The key has nothing to take back for that press afterwards.
    pub(in crate::workspace) fn undo_session_archive(&mut self, key: &str, before: Archiving, cx: &mut Context<Self>) {
        self.files.card.archived_lately.taken_by_the_button(session_archive_history::Pressed { key, before }, widgets::now());
        self.mark_session(key, Edit::Archiving(before), cx);
    }

    /// Command-Z within seven seconds of a press of Archive (b3724): the newest press that put something in the fold is taken back as the Undo of its
    /// line takes it back (a press of `Archive all` or `Archive older sessions` is ONE press: every session of it, in one write), and the seven seconds
    /// begin again for the ones before it. Whether it did anything is told, so that a key that has no archive to take back goes on to whatever would
    /// have had it (a pane, the field of a Thread). A session that was taken out of the fold by hand since is passed over, and a press whose sessions
    /// all were is passed over whole: the key is not spent on a row that is in the list already.
    pub(in crate::workspace) fn undo_last_archive(&mut self, cx: &mut Context<Self>) -> bool {
        let now = widgets::now();
        while let Some(group) = self.files.card.archived_lately.take_back(now) {
            let still: Vec<(String, Archiving)> = group.iter().filter(|(key, _)| self.files.card.marks.archived(key)).cloned().collect();
            if still.is_empty() {
                continue;
            }
            self.mark_sessions(still.iter().cloned().map(|(key, before)| (key, Edit::Archiving(before))).collect(), cx);
            // What was put back is what Shift-Command-Z puts away again (`session_redo.rs`).
            self.files.card.archived_lately.took_back(still);
            // The line of that press is for the press that is gone: it goes with it, as it does when its own button is pressed.
            let line = if group.len() == 1 {
                notice::Action::UndoArchive { key: group[0].0.clone(), before: group[0].1 }
            } else {
                notice::Action::UndoArchiveMany { entries: group }
            };
            self.notices.withdraw(&line);
            return true;
        }
        false
    }

    /// Whether the buttons of the rows are held back now (`session_buttons::held`): a press of Archive or Pin moved the rows a moment ago
    /// and the pointer is still on the spot. Asked where a row is drawn and where a button is pressed, so that what is not shown is not
    /// pressed either: the one rule, and the one place it is read.
    fn row_buttons_held(&self, window: &Window) -> bool {
        let Some((moved, from)) = self.files.card.rows_moved.get() else { return false };
        let at = window.mouse_position();
        let drifted = (f32::from(at.x) - from.0).hypot(f32::from(at.y) - from.1);
        session_buttons::held(widgets::now().saturating_duration_since(moved), drifted)
    }

    /// A press of Archive or Pin took a row out of its place, so the rows under the pointer are others now. The buttons are held back
    /// from here (`row_buttons_held`), and a frame is asked for when the hold ends: they come back by themselves then.
    fn rows_have_moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        let at = window.mouse_position();
        self.files.card.rows_moved.set(Some((widgets::now(), (f32::from(at.x), f32::from(at.y)))));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(session_buttons::HOLD).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// The pointer moved over the list: once it has left the spot where the rows moved, or has rested there for the hold, the buttons
    /// are not held back any more, and the frame says so.
    pub(super) fn pointer_over_rows(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        let Some((moved, from)) = self.files.card.rows_moved.get() else { return };
        let drifted = (f32::from(at.x) - from.0).hypot(f32::from(at.y) - from.1);
        if !session_buttons::held(widgets::now().saturating_duration_since(moved), drifted) {
            self.files.card.rows_moved.set(None);
            cx.notify();
        }
    }

    /// The pointer came onto the row `ix` of the earlier sessions, or left it (`on` says which). A row keeps the time of its arrival while
    /// the pointer stays on it.
    fn row_pointed(&self, ix: usize, on: bool) {
        let arrived = &self.files.card.arrived;
        match (on, arrived.get()) {
            (true, Some((at, _))) if at == ix => {}
            (true, _) => arrived.set(Some((ix, widgets::now()))),
            (false, Some((at, _))) if at == ix => arrived.set(None),
            (false, _) => {}
        }
    }

    /// Whether a press on a button of the row `ix` does what the button says. A press that comes while the buttons are held back (a press of
    /// Archive has just moved the rows) is swallowed here, so that it does not fall to the row that slid under it and start naming it; and a
    /// press that comes with the pointer onto the row (`session_buttons::meant_for_the_row`) is left to the row, which opens its session (the
    /// third audit's S3-11: a click where the time of the row was opened the menu). The two are one place because they ask for opposite
    /// things of the press: the first stops it, the second lets it go on.
    fn button_takes_press(&self, ix: usize, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.row_buttons_held(window) {
            cx.stop_propagation();
            return false;
        }
        if self.press_is_for_the_row(ix) {
            return false;
        }
        cx.stop_propagation();
        true
    }

    /// Whether the hand has come to the row `ix` just now (`button_takes_press`).
    fn press_is_for_the_row(&self, ix: usize) -> bool {
        let scripted = std::env::var_os("CURSIO_SCRIPT").is_some();
        self.files
            .card
            .arrived
            .get()
            .is_some_and(|(at, since)| at == ix && session_buttons::meant_for_the_row(widgets::now().saturating_duration_since(since), scripted))
    }

    /// A session that was gone back to is taken up again: it is no longer put away, and has no "Back" mark to say that it came back.
    /// Whatever opens a session (a click, a key, a line of the menu, "Open as thread" too) comes here by `resume_session` and `resume_asked`.
    pub(in crate::workspace) fn session_taken_up(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.files.card.marks.archived(key) {
            self.mark_session(key, Edit::Archive(false), cx);
        }
        // And one that was snoozed is no longer put away, nor marked as back.
        self.snooze_over(key, cx);
    }

    // ---- the head: the filter, the scope, the agents ---------------------------------------------------------------------

    /// What was typed to filter the sessions.
    pub(super) fn session_query(&self, cx: &gpui_kit::App) -> String {
        self.files.card.filter.as_ref().map(|field| field.read(cx).text().trim().to_string()).unwrap_or_default()
    }

    /// What the sessions in view ask for. The card of the strip asks for the words of its own field and the words typed in the foot of the tab list (`foot_narrow::joined`), both of which every
    /// session has to have, and for what its funnel chose (agents, states, the archived and the untitled, pull requests). The past rows of the list of tabs ask for the words of the foot and
    /// the switch `Show archived` of the foot's funnel (his A1089a): the rest is what the card's funnel chose, and a list that was narrowed by a choice it has no sign of would hide
    /// sessions with no way to say why.
    pub(super) fn session_filter(&self, cx: &gpui_kit::App) -> Filter {
        if self.sessions_are_rows() {
            return Filter { text: self.with_foot_words(String::new(), cx), archived: self.files.card.show_archived, ..Filter::default() };
        }
        let card = &self.files.card;
        Filter { text: self.with_foot_words(self.session_query(cx), cx), agents: card.chips.clone(), states: card.states.clone(), archived: card.show_archived, untitled: card.show_untitled, prs: card.pr_picks.clone() }
    }

    /// The place the filter is typed in, made the first time the panel is drawn; and the keyboard is given back from a menu
    /// that is not there any more. Called with every frame.
    pub(in crate::workspace) fn session_tend(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.sessions.open {
            self.ensure_session_filter(window, cx);
        }
        let card = &mut self.files.card;
        if card.menu.is_none() && card.menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            card.menu_focus = None;
            self.focus_current(window, cx);
        }
    }

    /// The place the filter is typed in, made when there is none: `session_tend` makes it at the first frame the sessions are open, and a key that opens the group and
    /// puts the keyboard in it (`focus_sessions_panel`) makes it first, so that there is a field to give the keyboard to.
    pub(in crate::workspace) fn ensure_session_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.filter.is_some() {
            return;
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(tr!("Filter sessions"), theme, 12.5, window, cx));
        cx.subscribe_in(&field, window, |_, _, _: &FieldEvent, _, cx| cx.notify()).detach();
        // The ends and the pages of the rows under the line are the keys of the list, which the line has no use for (`Field::list_keys`).
        let this = cx.weak_entity();
        field.update(cx, |field, _| field.list_keys(move |key, window, cx| this.update(cx, |this, cx| this.rows_key_from_filter(key, window, cx)).unwrap_or(false)));
        self.files.card.filter = Some(field);
    }

    /// The keyboard goes to the filter (the command Sessions does it, wherever the window keeps the sessions).
    pub(in crate::workspace) fn session_filter_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.card.filter.clone() {
            let focus = field.read(cx).focus.clone();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// What is typed in the filter is taken back, and the keyboard is the pane's again.
    fn session_filter_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(field) = self.files.card.filter.clone() {
            field.update(cx, |field, cx| field.clear(window, cx));
        }
        self.focus_current(window, cx);
        cx.notify();
    }

    /// The list is of this project, or of all folders.
    fn set_session_scope(&mut self, all: bool, cx: &mut Context<Self>) {
        if self.files.card.all_folders == all {
            return;
        }
        self.files.card.all_folders = all;
        self.files.card.more = 0;
        self.touch(cx);
        self.card_follow(cx);
        cx.notify();
    }

    /// A chip was clicked: an agent is shown, or not shown, in the list; "All" (no key) shows every agent again. What is chosen is
    /// kept with the other choices of the window.
    fn choose_session_agent(&mut self, key: Option<&str>, cx: &mut Context<Self>) {
        let chosen = after_click(&self.files.card.chips, key);
        if chosen == self.files.card.chips {
            return;
        }
        self.files.card.chips = chosen;
        self.touch(cx);
        cx.notify();
    }

    /// The head of the list: ONE row, drawn always: the
    /// place to filter, a well with no label, and at its end the funnel, whose menu holds what else narrows the list, the choice between
    /// this project and all folders and the agents (`open_filter_menu`). Where accounts are set up their chips stand under it. The
    /// funnel's menu has the switch `Show archived` as well (`archived_for_funnel`), and the funnel is lit while it is on. The well is the part of the row that gives way
    /// when the column is narrow, the funnel is the last to be cut.
    pub(super) fn sessions_head(&self, _items: &[Item], window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = &self.files.card;
        let field = card.filter.clone();
        let typed = !self.session_query(cx).is_empty();
        let has_field = field.is_some();
        let search = probe::named(
            // The place to type is a flat row with its glyph, as the project switcher's and the model menu's are: a well drawn inside the card's own edge is a second edge.
            div()
                .h(px(controls::CONTROL))
                .px(px(controls::MD))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .text_size(px(12.5))
                .id("session-filter")
                .flex_1()
                .min_w_0()
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.session_filter_focus(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
                .child(match field {
                    Some(field) => div()
                        .flex_1()
                        .min_w_0()
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            if matches!(event.keystroke.key.as_str(), "escape" | "enter") {
                                cx.stop_propagation();
                                if event.keystroke.key != "escape" {
                                    // Return goes on to the rows that the words let through.
                                    let _ = this.enter_session_rows(window, cx);
                                } else {
                                    // The card has no word to give the keyboard to: Escape shuts it, and what was typed stays for the next time.
                                    this.hide_sessions(window, cx);
                                }
                            }
                        }))
                        .child(field)
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .text_color(theme.text_faint)
                        .child(tr!("Filter sessions"))
                        .into_any_element(),
                })
                .when(typed, |row| {
                    row.child(probe::named(
                        controls::small_button("session-filter-clear", assets::CLOSE, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.session_filter_clear(window, cx))),
                        || "session-filter-clear".to_string(),
                    ))
                }),
            || "session-filter".to_string(),
        );
        let search = if has_field {
            search.into_any_element()
        } else {
            self.card_stop(
                "session-filter",
                search,
                Form::Chip.corner(),
                window,
                cx,
                |this, window, cx| this.session_filter_focus(window, cx),
            )
            .flex_1()
            .min_w_0()
            .into_any_element()
        };
        // One click on the funnel opens what narrows the list besides the words: the choice between this project and all folders, and the
        // agents (`open_filter_menu`: the lines of the old chips, `shown_chips`, keep their names), and the ways to put the list in groups
        // (`group_funnel`), which is why it is always there. The switch `Show archived` is there where some are archived, and where it is on so
        // that it can be turned off (`funnel_lines_in_list`). It is lit while the list is not as it begins (an agent is chosen, all folders
        // are asked for, or it is in groups).
        let all = self.session_all();
        let menu_open = self.files.card.has_menu();
        let tip = tr!("Filter or group sessions");
        let funnel = self.card_stop(
            "sessions-filter",
            probe::named(
                controls::icon_button("sessions-filter", assets::FILTER, theme)
                    .selected(!card.chips.is_empty() || !card.states.is_empty() || all || card.show_archived || card.groups.by != GroupBy::Off || !card.pr_picks.is_empty())
                    .opens_list(menu_open)
                    .when(!menu_open, |button| button.tooltip(widgets::tip_for_icon(tip, None, theme)))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| this.open_filter_menu(event.position(), window, cx))),
                || "sessions-filter".to_string(),
            ),
            Form::Chip.corner(),
            window,
            cx,
            |this, window, cx| this.open_filter_menu(window.mouse_position(), window, cx),
        );
        let accounts = (self.machine.is_none() && crate::accounts::any_configured())
            .then(|| {
                let account_chips: Vec<_> = crate::accounts::PRODUCTS
                    .into_iter()
                    .filter_map(|product| {
                        let profiles = crate::accounts::list(Some(product));
                        if profiles.is_empty() {
                            return None;
                        }
                        let current = profiles.iter().find(|p| p.active).unwrap_or(&profiles[0]);
                        let slug = crate::accounts::product_slug(product);
                        let label = format!("{slug}: {}", current.profile);
                        let tone = match current.status {
                            crate::accounts::QuotaStatus::Exhausted { .. } => theme.danger,
                            crate::accounts::QuotaStatus::Warning => theme.warn,
                            crate::accounts::QuotaStatus::Ok => theme.text_dim,
                        };
                        let probe_name = format!("account-switch-{slug}");
                        Some(probe::named(
                            controls::chip(SharedString::from(probe_name.clone()), SharedString::from(label), theme).tint(tone).on_click(
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    let _ = crate::accounts::cycle_profile(product);
                                    this.files.card.earlier = None;
                                    cx.notify();
                                }),
                            ),
                            move || probe_name,
                        ))
                    })
                    .collect();
                account_chips
            })
            .filter(|chips| !chips.is_empty())
            .map(|chips| div().flex().flex_wrap().gap(px(design::XS)).children(chips));
        // The one row is as tall as the field and the air under it, which the head over it (36 points) does not have on its own; one hairline under it parts it from the rows.
        let row = div()
            .flex_none()
            .w_full()
            .px(px(design::SM))
            .pb(px(design::XS))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .child(search)
            .child(funnel);
        let accounts = accounts.map(|chips| div().px(px(design::SM)).pb(px(design::SM)).child(chips));
        let rule = div().flex_none().mx(px(design::SM)).h(px(1.0)).bg(design::row_rule(&theme, Tone::Floating));
        div().flex_none().w_full().flex().flex_col().child(row).child(rule).children(accounts).into_any_element()
    }

    /// Returns the cached merged, sorted, and arranged sessions list for `root`, rebuilding it only when its inputs change.
    pub(super) fn cached_sessions(&self, root: &Path, cx: &gpui_kit::App) -> Option<SessionsCache> {
        let card = &self.files.card;
        let all_folders = self.session_all();
        let earlier = card.earlier.as_ref().filter(|earlier| earlier.root == root && earlier.all == all_folders)?;
        let askers: Vec<String> = self.card_askers().into_iter().map(|asker| asker.name).collect();
        let heard_id = if askers.is_empty() {
            None
        } else {
            Some(card.heard.as_ref().filter(|heard| heard.root == root)?.id)
        };
        let mut at_work: Vec<String> = self.sessions_at_work(cx).into_iter().map(str::to_string).collect();
        // The sessions of the group `Running` are no earlier ones (`earlier_all`): the list is made again when they change.
        at_work.extend(self.running_ids(root, cx));
        at_work.sort();
        let filter = self.session_filter(cx);
        let wide_id = self.wide_sessions(root, cx).map(|wide| wide.id);
        let marks_version = card.marks_version;
        let prs_version = card.prs.version;

        {
            let guard = card.sessions_cache.borrow();
            if let Some(cached) = guard.as_ref()
                && cached.root == root
                && cached.all_folders == all_folders
                && cached.earlier_id == earlier.id
                && cached.wide_id == wide_id
                && cached.heard_id == heard_id
                && cached.askers == askers
                && cached.at_work == at_work
                && cached.marks_version == marks_version
                && cached.prs_version == prs_version
            {
                if cached.filter == filter {
                    return Some(cached.clone());
                }
                // Only the filter (query text, chosen agent chips, or show_archived) changed: reuse `rows` and `items`.
                let rows = cached.rows.clone();
                let items = cached.items.clone();
                let copy_names = cached.copy_names.clone();
                drop(guard);
                card.sessions_rebuilds.set(card.sessions_rebuilds.get() + 1);
                let home = crate::procinfo::home();
                let sleeping = self.sleeps_of(&rows, &items);
                let arranged = std::rc::Rc::new(arrange_with_sleep(&items, &card.marks, &card.notes, self.machine.as_deref(), &filter, home.as_deref(), &sleeping));
                let chips = chips_of(&items, &filter.agents);
                let shown_chips = shown_chips(&items, &filter.agents);
                let next = SessionsCache {
                    root: root.to_path_buf(),
                    all_folders,
                    earlier_id: earlier.id,
                    wide_id,
                    heard_id,
                    askers,
                    at_work,
                    marks_version,
                    prs_version,
                    filter,
                    rows,
                    items,
                    arranged,
                    chips,
                    shown_chips,
                    copy_names,
                };
                *card.sessions_cache.borrow_mut() = Some(next.clone());
                return Some(next);
            }
        }

        let rows = std::rc::Rc::new(self.earlier_all(root, cx)?);
        let items: std::rc::Rc<Vec<Item>> = std::rc::Rc::new(rows.iter().map(Item::of).map(|item| Item { pr: self.session_pr(&item.cwd), ..item }).collect());
        card.sessions_rebuilds.set(card.sessions_rebuilds.get() + 1);
        let home = crate::procinfo::home();
        let sleeping = self.sleeps_of(&rows, &items);
        let arranged = std::rc::Rc::new(arrange_with_sleep(&items, &card.marks, &card.notes, self.machine.as_deref(), &filter, home.as_deref(), &sleeping));
        let chips = chips_of(&items, &filter.agents);
        let shown_chips = shown_chips(&items, &filter.agents);
        let next = SessionsCache {
            root: root.to_path_buf(),
            all_folders,
            earlier_id: earlier.id,
            wide_id,
            heard_id,
            askers,
            at_work,
            marks_version,
            prs_version,
            filter,
            rows,
            items,
            arranged,
            chips,
            shown_chips,
            copy_names: std::rc::Rc::new(projects::CopyNames::new(root)),
        };
        *card.sessions_cache.borrow_mut() = Some(next.clone());
        Some(next)
    }

    /// The place the list is of, for the funnel's menu: the word of this place (a project where a repository is, a folder where there is
    /// none) and whether the list is of all folders. None on another computer, whose list is of its project.
    fn funnel_place(&self) -> Option<(&'static str, bool)> {
        self.machine.is_none().then(|| (self.place().map_or(tr!("This project"), |place| place.this()), self.session_all()))
    }

    /// How many sessions are archived, as the funnel's switch `Show archived` says it (`funnel_lines_in_list`), for the root the list reads: zero while the sessions are not read.
    /// The head's funnel and its menu take it from here, so that they agree.
    fn archived_for_funnel(&self, cx: &gpui_kit::App) -> usize {
        let cached = self.sessions_root().and_then(|root| self.cached_sessions(&root, cx));
        cached.map_or(0, |cached| cached.arranged.archived)
    }

    /// Opens the menu of the funnel where it was asked for (`funnel_lines`): the two places the list can be of, with a tick before the one
    /// it is of; and, where there is a choice, the small word and "All" and each agent that has a row or is chosen (`shown_chips`), with
    /// a tick before those that are chosen and how many rows each has; in the open group of the list of tabs, apart under them, the switch
    /// `Show archived` (`funnel_lines_in_list`). A line chooses, and closes the menu. The sessions are read for the root the list itself reads them for
    /// (`sessions_root`: a pane in a copy of the project reads the main project's), so what the menu counts is the list's own.
    fn open_filter_menu(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let root = self.sessions_root();
        let cached = root.as_deref().and_then(|root| self.cached_sessions(root, cx));
        let choice = cached.as_ref().map_or_else(|| !self.files.card.chips.is_empty(), |cached| filter_visible(&cached.items, &self.files.card.chips));
        let archived = self.archived_for_funnel(cx);
        let (pr_counts, pr_known, pr_on) = (cached.as_ref().map_or([0; 5], |cached| pick_counts(&cached.items)), self.files.card.prs.known(), self.files.card.pr_picks.clone());
        // How many agents stand each way, and how many sessions are over: what the lines for how an agent stands count.
        let counts = root.as_deref().map(|root| self.posture_counts(root, cached.as_ref().map_or(0, |cached| cached.items.len()), cx)).unwrap_or_default();
        let snoozed = cached.as_ref().map_or(0, |cached| cached.arranged.snoozed);
        let chips = cached.map(|cached| cached.shown_chips).unwrap_or_else(|| shown_chips(&[], &self.files.card.chips));
        let mut lines = funnel_lines_in_list(self.funnel_place(), chips, choice, archived, self.files.card.show_archived);
        // The lines for how an agent stands come after the agents' and before the switch that stands apart at the foot.
        let chosen = &self.files.card.states;
        // The line for the snoozed sessions is there while some are asleep, and while it is chosen (so that it can be let go of): where nothing is snoozed it would be a line that does nothing.
        let on_snoozed = chosen.contains(&Posture::Snoozed);
        let snoozed_line = (snoozed > 0 || on_snoozed).then_some(Funnel::State { posture: Posture::Snoozed, count: snoozed, on: on_snoozed });
        let stands = std::iter::once(Funnel::States)
            .chain(Posture::ALL.map(|posture| Funnel::State { posture, count: counts[posture as usize], on: chosen.contains(&posture) }))
            .chain(snoozed_line);
        let at_foot = lines.iter().position(|line| matches!(line, Funnel::Archived { .. })).unwrap_or(lines.len());
        lines.splice(at_foot..at_foot, stands);
        // The two runs of the list: how many rows `Archive all` would put away and how many `Mark all as read` would take the mark from.
        let (archive_all, mark_read) = self.bulk_counts(cx);
        let had_lines = !lines.is_empty();
        let (by, by_hand, show) = (self.files.card.groups.by, self.files.card.groups.by_hand, self.files.card.groups.show);
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(176.0));
            for (n, line) in lines.into_iter().enumerate() {
                let this = this.clone();
                match line {
                    Funnel::Place { every, word, on } => {
                        let name = if every { "session-scope-all" } else { "session-scope-project" };
                        menu = menu.item(
                            crate::controls::menu_item(move |_, _| probe::named(filter_line(word, 0, on, theme), move || name.to_string())).on_click(
                                move |_, window, cx| {
                                    this.update(cx, |this, cx| {
                                        this.files.card.menu = None;
                                        this.focus_current(window, cx);
                                        this.set_session_scope(every, cx);
                                    })
                                    .ok();
                                },
                            ),
                        );
                    }
                    Funnel::Agents => {
                        menu = menu.separator();
                        menu = menu.item(
                            crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Agents"), theme), || "sessions-funnel-agents".to_string()))
                                .disabled(true),
                        );
                    }
                    Funnel::Agent(chip) => {
                        let key = chip.key.clone();
                        let (word, count, on, slug) = (chip.word.clone(), chip.count, chip.on, chip.slug.clone());
                        menu = menu.item(
                            crate::controls::menu_item(move |_, _| {
                                let slug = slug.clone();
                                probe::named(filter_line(&word, count, on, theme), move || format!("sessions-filter-{slug}"))
                            })
                            .on_click(move |_, window, cx| {
                                let key = key.clone();
                                this.update(cx, |this, cx| {
                                    this.files.card.menu = None;
                                    this.focus_current(window, cx);
                                    this.choose_session_agent(key.as_deref(), cx);
                                })
                                .ok();
                            }),
                        );
                    }
                    Funnel::States => {
                        menu = menu.separator();
                        menu = menu.item(
                            crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Status"), theme), || "sessions-funnel-states".to_string()))
                                .disabled(true),
                        );
                    }
                    Funnel::State { posture, count, on } => {
                        menu = menu.item(
                            crate::controls::menu_item(move |_, _| probe::named(filter_line(posture.words(), count, on, theme), move || format!("sessions-state-{}", posture.slug())))
                                .on_click(move |_, window, cx| {
                                    this.update(cx, |this, cx| {
                                        this.files.card.menu = None;
                                        this.focus_current(window, cx);
                                        this.choose_session_posture(posture, cx);
                                    })
                                    .ok();
                                }),
                        );
                    }
                    Funnel::Archived { count, on } => {
                        // Apart from the lines above it, and no hairline where it is the only line.
                        if n > 0 {
                            menu = menu.separator();
                        }
                        menu = menu.item(
                            crate::controls::menu_item(move |_, _| probe::named(filter_line(tr!("Show archived"), count, on, theme), || "session-show-archived".to_string()))
                                .on_click(move |_, window, cx| {
                                    this.update(cx, |this, cx| {
                                        this.files.card.menu = None;
                                        this.focus_current(window, cx);
                                        this.toggle_show_archived(cx);
                                    })
                                    .ok();
                                }),
                        );
                    }
                }
            }
            // The states of pull request, where GitHub has told some, and the ways to put the list in groups, each apart under what is above it (`session_prs`,
            // `session_group_rows`).
            if pr_known {
                menu = pr_funnel(menu, this.clone(), theme, pr_counts, pr_on, had_lines);
            }
            menu = group_funnel(menu, this.clone(), theme, by, by_hand, had_lines || pr_known);
            // What the rows say, apart under the ways to group (`session_show`).
            menu = show_funnel(menu, this.clone(), theme, show);
            // The two runs of the list, apart under the rest: the rows that are not pinned put away, and the mark `Active again` taken from the rows that came back. A line is there only
            // where it has something to do.
            let mut apart = false;
            for (name, word, count) in [("session-archive-all", tr!("Archive all"), archive_all), ("session-mark-all-read", tr!("Mark all as read"), mark_read)] {
                if count == 0 {
                    continue;
                }
                if !std::mem::replace(&mut apart, true) {
                    menu = menu.separator();
                }
                let this = this.clone();
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| probe::named(filter_line(word, count, false, theme), move || name.to_string())).on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| {
                            this.files.card.menu = None;
                            this.focus_current(window, cx);
                            if name == "session-archive-all" {
                                this.archive_all_listed(cx);
                            } else {
                                this.mark_all_read(cx);
                            }
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    // ---- the section: the rows of the sessions that are over ---------------------------------------------------------------

    /// The sessions that are over, as the list shows them: one list with no word over a part of it, the pinned ones first and then the
    /// others, the newest first, and at the foot the archived ones, and what the agents that are asked have to say. The rows are what
    /// was read (`earlier_all`) arranged by the marks and the filter.
    ///
    /// `sight` is what the list shows when the section is not the panel's own scroll area (the past rows of the list of tabs, `past_rows.rs`). They have no
    /// fold of the archived ones at their foot and say the rest of the list as `Show N more`: the funnel has the switch.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn earlier_section(
        &self,
        mut list: Stateful<gpui_kit::Div>,
        root: &Path,
        rect: Rect,
        running_len: usize,
        above: Option<f32>,
        ringed: bool,
        sight: Option<Sight>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> (Stateful<gpui_kit::Div>, std::rc::Rc<Vec<Item>>) {
        let theme = self.theme;
        let card = &self.files.card;
        let Some(cached) = self.cached_sessions(root, cx) else {
            card.sessions_rows_drawn.set(0);
            card.rows_seen.set(None);
            // A read that stands still (a disk that does not answer) says so after a while and has `Try again`, which lets it go and asks once more.
            let again = || Way::retry("sessions-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.card_again(cx)));
            let watch = card.reading_watch.as_ref().filter(|_| card.reading.is_some());
            let looking = waiting_block(watch, Room::Panel, tr!("Reading sessions\u{2026}"), again, &theme).named("state-sessions-loading");
            return (list.child(looking), std::rc::Rc::new(Vec::new()));
        };
        // Nothing tells the panel that a Task made or archived a copy: the entries that git keeps for the copies are looked at once for this frame, and the words kept for the rows go when they differ.
        cached.copy_names.refresh();
        let rows = &cached.rows;
        let items = &cached.items;
        let filter = &cached.filter;
        let arranged = &cached.arranged;
        // The sentence that says the search lets no session through is drawn: it has its own button, and a count of what was left out is not said again under it.
        let mut none_match = false;
        if let Some(trouble) = self.earlier_trouble(root) {
            // What the reading said is the line under the sentence, and the button asks again.
            let why = Why::said(&trouble, SharedString::from(self.config.font.family.clone()));
            let again = Way::retry("sessions-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.card_again(cx)));
            list = list.child(StateBlock::failed(Room::Panel, tr!("The earlier sessions did not load"), why, again, &theme).named("state-sessions-failed"));
        } else if rows.is_empty() && !card.asking.iter().any(|asking| asking.root == root) {
            let others = !self.card_askers().is_empty();
            let state = match (self.session_all(), others) {
                // The sessions of the other folders stand behind the lines under this one: the list is empty of the projects' sessions, and not of every session there is.
                (true, _) if !self.rest_lines(root).is_empty() => Empty::SessionsInProjects,
                (true, _) => Empty::SessionsAnywhere,
                (false, true) => self.place().map_or(Empty::SessionsInProject, |place| place.empty()),
                (false, false) => Empty::SessionsHere,
            };
            // The one thing to do from an empty list is the plus of the head and the key of a new Thread: the chip is that command.
            list = list.child(self.next_step(state, &[], None, cx));
        } else if arranged.pinned.is_empty() && arranged.rest.is_empty() && !items.is_empty() {
            list = list.child(if only_in_archived(filter, arranged) {
                // What was searched for is among the archived sessions only: a line that says so, and a press of it lists them. "No session
                // goes with that" would read as gone, with the fold under it counting exactly that session.
                self.only_in_archived_row(arranged.archived, ringed && card.session_pick == running_len, cx)
            } else if arranged.snoozed > 0 && !filter.narrows() {
                // A snooze can take the last visible row out of the list without archiving anything.
                // Match the funnel count. Any archived and untitled rows still have their folds below.
                probe::named(filter_line(Posture::Snoozed.words(), arranged.snoozed, false, theme), || "state-sessions-snoozed".into()).into_any_element()
            } else if arranged.untitled > 0 && arranged.archived == 0 {
                // Every session here is behind `No title (N)`, the row under: it says it, so no line does (design26 s2).
                div().into_any_element()
            } else {
                match (filter.narrows(), arranged.untitled > 0) {
                    (true, _) => {
                        none_match = true;
                        self.next_step(Empty::SessionsNoMatch, &[], Some(Self::session_filter_clear as Door), cx).into_any_element()
                    }
                    (false, true) => self.next_step(Empty::SessionsArchivedOrUntitled, &[], None, cx).into_any_element(),
                    (false, false) => self.next_step(Empty::SessionsArchived, &[], None, cx).into_any_element(),
                }
            });
        }
        let now = sessions::wall_now();
        let row_h = calm::session_row_height();
        // What the window says (the scroll, the box of the list) is in real points; the rows are counted in design points. The list of tabs says its own
        // (`Sight`): the section is a part of its scroll area there, and the panel's scroll area is not drawn.
        let (mut scroll_top, viewport_h) = match sight {
            Some(sight) => (sight.scroll_top, sight.viewport_h),
            None => {
                let scroll_top = crate::scale::design((-f32::from(card.scroll_sessions.offset().y)).max(0.0));
                let bound_h = f32::from(card.scroll_sessions.bounds().size.height);
                let viewport_h = if bound_h > 0.0 {
                    crate::scale::design(bound_h)
                } else {
                    rect.h.max(crate::scale::design(f32::from(window.viewport_size().height))).max(400.0)
                };
                (scroll_top, viewport_h)
            }
        };
        let overscan = 2.0 * row_h;
        // The pinned ones first (a quiet pin stands before their title), then the others newest first, as one run of rows of one height, or, where the list is in
        // groups, a head over each group with its rows under it (`earlier_layout`): the rows out of sight are a space, not rows. Only the first of the others show until
        // more are asked for, unless the filter is at work: it looks through all.
        let layout = self.earlier_layout(&cached);
        let entries = &layout.entries;
        let count = entries.len();
        let row_total = layout.rows.len();
        // A row that has a note, or whose note is being typed, is taller than the others by its line, and the head of a group is not as tall as a row, so the entries are
        // counted by their own heights; with none of that in the list they are all one height and are counted as they always were.
        let quiet_room = self.session_quiet_room();
        let heights: Option<Vec<f32>> = (layout.grouped() || layout.rows.iter().any(|&at| self.note_room(&items[at].key) > 0.0 || quiet_room > 0.0)).then(|| {
            entries
                .iter()
                .map(|entry| match *entry {
                    Entry::Head(_) => HEAD_HEIGHT,
                    Entry::Row(at) => row_h + quiet_room + self.note_room(&items[at].key),
                })
                .collect()
        });
        let room_of = |from: usize, to: usize| match &heights {
            Some(heights) => session_note_rows::run_height(heights, from, to),
            None => (to - from) as f32 * row_h,
        };
        // Rows that land above a list that is scrolled down (a read that found newer sessions, what the agents told, the marks of another window) would carry the rows in view away from under the
        // pointer: the list is turned by what the rows that were drawn first have moved (`session_anchor`), unless a key has walked to a row this frame, which turns it its own way.
        if above.is_some() && scroll_top >= session_anchor::AWAY && card.bring_pick.get().is_none() {
            let place = |key: &str| {
                entries.iter().enumerate().find_map(|(entry_ix, entry)| match *entry {
                    Entry::Row(at) if items[at].key == key => Some(room_of(0, entry_ix)),
                    _ => None,
                })
            };
            if let Some(turn) = card.view_held.borrow().turn(card.arrivals, place) {
                let to = (scroll_top + turn).max(0.0);
                let offset = gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-to * crate::scale::factor()));
                if sight.is_some() {
                    self.sidebar.scroll.set_offset(offset);
                } else {
                    card.scroll_sessions.set_offset(offset);
                }
                scroll_top = to;
            }
        }
        // The row that a key walked to is turned into view, by the least that shows it whole. The rows out of sight are a space and not rows, so the list cannot be asked
        // for the child as it is for a row at work (`card_sessions`): the place of the row is worked out here, from the heights that are laid out below, and the rows that are
        // built are the ones of the place the list is turned to. The scroll area is the panel's own, or the list of tabs' (`Sight`) where the sessions are its open group: the list of tabs fades
        // at its edges, so the row is brought in clear of the fade (`scroll_to_show_clear`) and the panel's own list has none.
        let turn_to = if sight.is_some() { scroll_to_show_clear } else { scroll_to_show };
        if let Some(pick) = card.bring_pick.take()
            && let Some(row_ix) = pick.checked_sub(running_len).filter(|row_ix| *row_ix < row_total)
            && let Some(entry_ix) = layout.entry_of_row(row_ix)
            && let Some(above) = above
            && let Some(to) = turn_to(scroll_top, viewport_h, sight.map_or(above, |sight| sight.placed) + room_of(0, entry_ix), room_of(entry_ix, entry_ix + 1))
        {
            let offset = gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(-to * crate::scale::factor()));
            if sight.is_some() {
                self.sidebar.scroll.set_offset(offset);
            } else {
                card.scroll_sessions.set_offset(offset);
            }
            scroll_top = to;
        }
        // The list is ONE scroll area and the rows that are at work stand over this section in it, so the part that is seen is `above` less
        // than what the list was scrolled to, counted from the top of the section (`seen_of_section`).
        let (vis_top, vis_bottom) = seen_of_section(scroll_top, viewport_h, above, overscan);
        let (first, last) = match &heights {
            Some(heights) => session_note_rows::visible_run(heights, vis_top, vis_bottom),
            None => ship_view::visible_group_rows(vis_top, vis_bottom, row_h, count),
        };
        if first > 0 {
            list = list.child(div().h(px(room_of(0, first))).flex_none());
        }
        let mut built_rows = 0usize;
        let mut row_ix = rows_before(entries, first);
        let first_row = row_ix;
        for (local, entry) in entries[first..last].iter().enumerate() {
            match *entry {
                Entry::Head(place) => list = list.child(self.group_head(place, &layout.sections[place], cx)),
                Entry::Row(at) => {
                    built_rows += 1;
                    let entry_ix = first + local;
                    let row_focused = ringed && card.session_pick == running_len + row_ix;
                    let row = self.session_row(row_ix, &items[at], &rows[at], now, rect, row_focused, window, cx);
                    // The group of the list of tabs fades its rows at an edge of the list as the rows of the tabs do. `sight.placed` is where the first row stands, and the place
                    // and the height of a row are counted by the entries (`room_of`), so the head of a group and the line of a note are in the sum.
                    list = list.child(match (sight, above) {
                        (Some(sight), Some(_)) => sight.fade.wrap(sight.placed + room_of(0, entry_ix), room_of(entry_ix, entry_ix + 1), row),
                        _ => row,
                    });
                    row_ix += 1;
                }
            }
        }
        if last < count {
            list = list.child(div().h(px(room_of(last, count))).flex_none());
        }
        let ix = row_total;
        card.sessions_rows_drawn.set(built_rows);
        // The rows that were drawn first are what the list is held by when rows land above it next (`session_anchor`).
        let held_rows: Vec<(&str, f32)> = entries[first..last]
            .iter()
            .enumerate()
            .filter_map(|(local, entry)| match *entry {
                Entry::Row(at) => Some((items[at].key.as_str(), room_of(0, first + local))),
                Entry::Head(_) => None,
            })
            .take(session_anchor::HELD)
            .collect();
        card.view_held.borrow_mut().keep(card.arrivals, &held_rows);
        // The rows that are in view are the ones whose files are read for their previews first. When the last asking was for another list or for other rows, it is asked for again after this frame:
        // a frame has the list to draw and no business with a read (`card_read_digests`). The files of another computer are asked for with its list.
        let in_view = Some((first_row, row_ix));
        card.rows_seen.set(in_view);
        if self.far.is_none() && card.digesting.is_none() && card.earlier.as_ref().is_some_and(|earlier| card.digests_for != Some((earlier.id, in_view))) {
            let this = cx.entity().downgrade();
            window.defer(cx, move |_, cx| {
                this.update(cx, |this, cx| this.card_read_digests(cx)).ok();
            });
        }
        // The rows under the last session that a key stops at, and the one that has the ring: they come after the sessions in the walk
        // (`sessions_list_key`), in the order that they are drawn here.
        let folds = folds_back(card.more, filter, arranged.rest.len());
        // The funnel has the switch for the archived ones, so the foot has no row of them and no stop (`sessions_tail`).
        let hidden = layout.hidden;
        let tail = tail_of(hidden > 0 || folds, only_in_archived(filter, arranged), self.asked_stops(root), self.rest_stops(root, filter), arranged.untitled > 0);
        let ring_on = |stop: &Tail| ringed && tail.iter().position(|one| one == stop).is_some_and(|at| card.session_pick == running_len + ix + at);
        let ask_ring = tail.iter().find(|stop| matches!(stop, Tail::Ask(_)) && ring_on(stop)).and_then(|stop| match stop {
            Tail::Ask(name) => Some(name.clone()),
            _ => None,
        });
        if hidden > 0 {
            // The row says `Show N more`, and N is what the press lists.
            let said = next_batch(card.more, filter, arranged.rest.len());
            list = list.child(self.more_row(said, ring_on(&Tail::More), cx));
        } else if folds {
            list = list.child(self.fewer_row(ring_on(&Tail::More), cx));
        }
        list = list.children(self.asked_notes(root, ask_ring.as_deref(), cx));
        // The agents' other sessions are brought one agent at a time (`session_rest.rs`).
        let rest_ring = tail.iter().find(|stop| matches!(stop, Tail::Rest(_) | Tail::RestHide(_)) && ring_on(stop)).cloned();
        list = list.children(self.rest_rows(root, filter, rest_ring.as_ref(), cx));
        if arranged.untitled > 0 {
            list = list.child(self.untitled_row(arranged.untitled, filter.untitled, ring_on(&Tail::Untitled), cx));
        }
        // What the field, the chips and the funnel leave out is said under the rows, so that a list that looks short is not taken for all there is.
        let hidden = self.sessions_hidden(&cached);
        if hidden > 0 && !none_match {
            list = list.child(self.hidden_row(hidden));
        }
        (list, cached.items)
    }

    /// The row that stands for the sessions that are not listed until it is pressed (`more_words`).
    pub(super) fn more_row(&self, count: usize, focused: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let words = more_words(count);
        probe::named(
            div()
                .id("session-more")
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .when(focused, |row| ringed_stop(row, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.press_tail(&Tail::More, cx)))
                .child(fold_row(words, theme)),
            || "session-more".to_string(),
        )
        .into_any_element()
    }

    /// The row that folds the list back to its first rows once `More sessions` listed the rest (build164 s4): the same stop and the same look.
    pub(super) fn fewer_row(&self, focused: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .id("session-fewer")
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .when(focused, |row| ringed_stop(row, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.press_tail(&Tail::More, cx)))
                .child(fold_row(tr!("Show fewer"), theme)),
            || "session-fewer".to_string(),
        )
        .into_any_element()
    }

    /// The line that stands where the sessions would be when what was searched for is among the archived ones only: a press of it lists
    /// them, as the fold at the foot does.
    fn only_in_archived_row(&self, count: usize, focused: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .id("session-only-archived")
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .when(focused, |row| ringed_stop(row, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.press_tail(&Tail::OnlyArchived, cx)))
                .child(fold_row(only_archived_words(count), theme)),
            || "session-only-archived".to_string(),
        )
        .into_any_element()
    }

    /// The row for the sessions with no title (`design26_sessions_door` s2, his A668 and A682): ONE row, as the archived ones have, so that twenty-five sessions that an
    /// agent never named are not twenty-five rows that say nothing. A press lists them among the others by time (each called by its agent), a press on it again folds them.
    fn untitled_row(&self, count: usize, shown: bool, focused: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let row = probe::named(
            div()
                .id("session-untitled")
                .cursor_pointer()
                .lit(&theme, Lit::Row)
                .when(focused, |row| ringed_stop(row, theme))
                .tooltip(widgets::tip(tr!("Sessions with no title"), Some(tr!(NO_TITLE_IS_NOT_LOST)), None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.press_tail(&Tail::Untitled, cx)))
                .child(fold_row(untitled_foot_words(count, shown), theme)),
            || "session-untitled".to_string(),
        );
        div().flex_none().w_full().flex().flex_col().child(row).into_any_element()
    }

    // ---- a row -------------------------------------------------------------------------------------------------------------

    /// The copy of the project that a session was in, as its row says it: the words that the list kept for the folder (`CopyNames`), so that the disk is asked once for the list and
    /// not at each frame for each row; where no list stands, what `copy_name_in` says.
    fn copy_name_of(&self, cwd: &Path) -> Option<String> {
        let kept = self.files.card.sessions_cache.borrow().as_ref().map(|cached| cached.copy_names.clone());
        match kept {
            Some(names) => names.name_in(cwd),
            None => self.sessions_root().and_then(|root| projects::copy_name_in(&root, cwd)),
        }
    }

    /// A session of an agent that is over: its tile, its title in one line (or the name it was given), and, at the end, one meta: how
    /// long ago it was, or, in the list of all folders, which folder it was in; or, for a session that its agent worked on again after
    /// it was archived, a quiet "Back". Among the rows of open tabs (the list of tabs) the meta has the clock before it (`past_mark`),
    /// which an open tab at rest does not have. The whole row goes back to it. While it is pointed at (or a key has it), the buttons lie over the
    /// end of the row as one piece with nothing of its own under it, and the age gives way to them: Archive, Pin
    /// and the menu (the three dots, which the right button opens too), as many as the panel has room for (`session_buttons`); the rest,
    /// "Open as thread" and the name among them, are in that menu. The title's last letters fade out where the buttons begin (`calm::title_gives_way`). No tooltip lies on the row
    /// unless its title is cut short by the buttons, or the session is back and says why: then it says the title whole, beside the
    /// panel, with what else there is to tell of the session.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn session_row(&self, ix: usize, item: &Item, seen: &Seen, now: SystemTime, rect: Rect, row_focused: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = &self.files.card;
        let name = item.agent.as_str();
        // The row and its buttons are elements of the session they show: a press that began on one of them is not taken by the row that comes to stand there when the list is read again.
        let element = element_of(&item.key);
        let face = match crate::mark::auto_logo(name) {
            Some(path) => widgets::Face::Logo(path),
            None => widgets::Face::Initials(rail::monogram(name)),
        };
        let given = self.session_given(&item.key);
        // A row that was chosen with others (`session_select`) wears the tone of the row in front, as a chosen tab does.
        let chosen_row = ChosenRow::Session(item.key.clone());
        let chosen = self.row_chosen(&chosen_row);
        let pinned = card.marks.pinned(&item.key);
        let standing = card.marks.standing(&item.key, item.at);
        let (archived, back) = (standing.in_the_fold(), standing == Standing::Back);
        let target = NameFor::Session(item.key.clone());
        let field = self.naming_field(&target, cx);
        let naming = field.is_some();
        let title = tabs::first_non_empty([given.as_deref(), Some(item.title.as_str())], &item.agent);
        let home = crate::procinfo::home();
        // What was read of the session's file, when it has been: it comes a little after the list, and an agent that keeps no
        // file of its own (Cursor Agent, OpenCode) has none.
        let digest = match seen {
            Seen::File(past) => card.earlier.as_ref().and_then(|earlier| earlier.digests.get(&past.id)),
            Seen::Said(_) => None,
        };
        // For `list_rows = "with_model"`: the agent and the model that used most, as one quiet line under the title (the row is taller by its room whether or
        // not the title is being typed, as the list counted it).
        let model_words = self.session_model_words(&item.agent, digest).filter(|_| !naming);
        // What the person switched on under `Show` (b3720) stands in the same line, before the model's words: the folder, the branch, the agent. A row has the room of the line
        // whether or not it has anything to say in it (`session_quiet_room`), so that the rows are of one height; a row with nothing to say has its title alone in that room, as
        // a row of the model's words with none to say always had.
        let show = card.groups.show;
        let under = (self.session_quiet_room() > 0.0 && !naming)
            .then(|| {
                let branch = if show.has(Piece::Branch) { self.session_branch(&item.cwd) } else { None };
                let pieces = quiet_pieces(show, &self.folder_label(&item.cwd), branch.as_deref(), &item.agent, model_words.is_some());
                quiet_line(&pieces, model_words.as_deref())
            })
            .flatten();
        // The one thing besides the title: when, or in the list of all folders where (no word of a day stands over the rows any more: the
        // list is one run, newest first). A session that was in a copy of the project (a task's) says which copy, before when.
        let when = item.at.map(|at| crate::elapsed::short_at(now, at)).unwrap_or_default();
        // The copy it was in is asked for once for the row: its meta says it, and so does the card (`session_facts`). The list of every folder asks for none, for
        // what finds it reads the project's folders from the disk and a row is drawn at every frame; there the row says the folder and the card has no line for a copy.
        // The words are the ones that the list kept for the folder (`copy_name_of`, b3763), so the disk is asked once for the list and not at each frame for each row.
        let copy = if self.session_all() { None } else { self.copy_name_of(&item.cwd) };
        // The end of the row (b3720): the state of the pull request of the branch it ran on, then where, then when: `Open · fix-loader · 3m`. Each is said only where its switch is
        // on (`Show`). In the list of every folder the folder has the place of the time, as it always had, unless its switch puts the folder under the title.
        let folder = self.folder_label(&item.cwd);
        let (place, when) = if self.session_all() && !show.has(Piece::Folder) {
            (Some(folder.as_str()), "")
        } else if !show.has(Piece::Folder) && self.session_of_another(&item.cwd) {
            // A session that the words typed found in another project says which one, before when, as a session that was in a copy says the copy (`session_wide`).
            (Some(folder.as_str()), when.as_str())
        } else {
            (copy.as_deref(), when.as_str())
        };
        let meta = session_show::end_words(show, item.pr.map(session_prs::state_word).map(|word| tr!(word)), place, when);
        // A session that is asleep says until when, and one that came back says so, in the place of the time (`session_sleep`).
        let meta = self.snooze_meta(item, seen, meta);
        // What a click does: from the file, the agent's own screen; from an agent's answer, a Thread (or the agent's own screen, where it has
        // one here). Which of the two is asked when the click is made (`session_default_go`): a screen is a fact of the disk, and a row is drawn
        // at every frame. Going back as a Thread from a row that has a screen is the line "Open as thread" of the menu (`menu_lines`).
        let click_seen = seen.clone();
        // What the tooltip of a cut title says, and under it what there is more to tell.
        let (tip, hint) = match seen {
            Seen::File(past) => {
                let used = digest.and_then(|digest| digest.usage).filter(|usage| usage.total() > 0);
                let recap = digest.and_then(|digest| digest.recap.clone());
                earlier_tip(&title, &past.title, given.is_some(), recap.as_deref(), used)
            }
            Seen::Said(told) => {
                let first = if given.is_some() { tr_f!("First called: {title}.", title = told.title_said()) } else { String::new() };
                (title.clone(), first)
            }
        };
        // What the card on the row lists besides the title (`session_facts`, b3371): where it was (the folder, the computer, the copy), which agent and model, and
        // where it was read from.
        let computer = self.machine.clone().unwrap_or_else(|| self.this_mac_label());
        let facts = session_facts::rows(&session_facts::Facts {
            folder: &projects::shown(&item.cwd, home.as_deref()),
            computer: &computer,
            worktree: copy.as_deref(),
            agent: crate::model_line::line(&item.agent, digest.and_then(|digest| crate::model_line::used_model(&digest.models)).as_deref()).as_deref(),
            kept: match seen {
                Seen::File(_) => session_facts::Kept::Files,
                Seen::Said(_) => session_facts::Kept::Asked,
            },
        });
        // What stands before the title (a pin), and what the slot at the end has at rest (the room of the time, or of the "Back" that
        // stands for it). A pointed row has the buttons that the panel has room for (`session_buttons`), which lie over the end of the
        // title: `room` is what stays in view of it before they begin, the room it has to fit in, and a title that is wider has its tooltip.
        let lead = if pinned { controls::ICON_SMALL + design::XS } else { 0.0 };
        // Among the rows of open tabs a session that is over has the clock before its time (`past_mark`); one that came back has its own mark, and a row with no time has none.
        let marked = !back && !meta.is_empty() && self.sessions_are_rows();
        let rest = if back {
            back_slot(window)
        } else if marked {
            past_slot(window, &meta)
        } else {
            calm::slot_width(window, &meta)
        };
        let buttons = session_buttons::row_buttons(rect.w, rest, lead);
        let slot_pointed = session_buttons::pointed_slot(rest, buttons.len());
        let room = calm::title_room(rect.w, slot_pointed, lead);
        // The title is as big as the list's own rows say (`sidebar_text_size`).
        let (title_size, line_size) = self.list_text();
        let title_width = calm::text_width(window, &title, title_size, crate::theme::medium());
        let cut = title_width > room;
        let group: SharedString = format!("session-row-{ix}").into();
        let row_buttons_held = self.row_buttons_held(window);
        // How far the buttons of a pointed row reach beyond the slot at rest: the title's box is that much shorter while they are shown (`calm::title_gives_way`), and not while they are held back.
        let reach_beyond_rest = if row_buttons_held { 0.0 } else { (slot_pointed - rest).max(0.0) };
        let words = match field {
            Some(field) => field,
            None => {
                // A past row of the list of tabs is dimmer than a live one (a live agent's row is `text_dim`), as the archived ones always were (his A1089a).
                let ink = if archived || self.sessions_are_rows() { theme.text_faint } else { theme.text };
                let title_line = div()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(design::XS))
                    .when(pinned, |line| line.child(div().flex_none().child(glyph(assets::PIN, controls::ICON_SMALL, theme.text_faint))))
                    .child(probe::named(
                        // A title that does not fit its box fades out over its last letters, as the title of a tab's row does: the same cut for both rows of the list, and the cut that the
                        // buttons make when they come over the end of the row (`calm::title_gives_way`), where nothing is laid over the words.
                        div().min_w_0().overflow_hidden().whitespace_nowrap().child(super::super::tab_title::faded(
                            SharedString::from(title.clone()),
                            title_size,
                            crate::theme::medium(),
                            ink,
                        )),
                        move || format!("session-title-{ix}"),
                    ));
                let subtitle = show.subtitle();
                match under {
                    None => calm::title_gives_way(title_line.flex_1(), ix, group.clone(), reach_beyond_rest, row_focused).into_any_element(),
                    // The title and, under it, the quiet line in the ink of the row's other words: what the person switched on, and the agent and the model.
                    Some(said) => calm::title_gives_way(div().flex_1().min_w_0(), ix, group.clone(), reach_beyond_rest, row_focused)
                        .flex()
                        .flex_col()
                        .child(title_line)
                        .child(probe::named(
                            div().min_w_0().truncate().text_size(px(line_size)).line_height(px(15.0)).text_color(theme.text_faint).child(SharedString::from(said)),
                            move || if subtitle { format!("session-sub-{ix}") } else { format!("session-model-{ix}") },
                        ))
                        .into_any_element(),
                }
            }
        };
        let current = given.clone().unwrap_or_default();
        let key = item.key.clone();
        let (menu_item, menu_seen) = (item.clone(), seen.clone());
        let menu_open = self.files.card.has_menu() || self.pane_menu.is_some();
        // In the slot of the meta, while the row is pointed at: the buttons that the panel has room for. Pin and Archive do what the lines of
        // the menu do (`toggle_session_pin`, `toggle_session_archive`).
        let mut actions: Vec<gpui_kit::AnyElement> = Vec::new();
        // The tip of a button is the one of every icon button (`IconButton::tip`): 8 points from the button, where the button is. A tip that
        // stood at the edge of the panel, at the height of the pointer, stood beside the row under this one and read as its label.
        for button in &buttons {
            actions.push(match button {
                Button::Archive => probe::named(
                    controls::icon_button(("session-archive", element), archive_icon(archived), theme)
                        .lifted()
                        .selected(archived)
                        .when(!menu_open, |btn| {
                            let (name, kept) = archive_tip(archived);
                            btn.tip_hint(name, kept)
                        })
                        .on_click({
                            let item = item.clone();
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                if !this.button_takes_press(ix, window, cx) {
                                    return;
                                }
                                this.toggle_session_archive(&item, cx);
                                this.rows_have_moved(window, cx);
                            })
                        }),
                    move || format!("session-archive-{ix}"),
                )
                .into_any_element(),
                Button::Pin => probe::named(
                    controls::icon_button(("session-pin", element), if pinned { assets::PINNED } else { assets::PIN }, theme)
                        .lifted()
                        .when(!menu_open, |btn| btn.tip(pin_word(pinned), None))
                        .on_click({
                            let key = item.key.clone();
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                if !this.button_takes_press(ix, window, cx) {
                                    return;
                                }
                                this.toggle_session_pin(&key, cx);
                                this.rows_have_moved(window, cx);
                            })
                        }),
                    move || format!("session-pin-{ix}"),
                )
                .into_any_element(),
                Button::More => probe::named(
                    controls::icon_button(("session-menu", element), assets::MORE, theme)
                        .lifted()
                        .opens_list(menu_open)
                        .when(!menu_open, |btn| btn.tip(tr!("More"), None))
                        .on_click({
                            let (item, seen) = (menu_item.clone(), menu_seen.clone());
                            cx.listener(move |this, event: &ClickEvent, window, cx| {
                                if !this.button_takes_press(ix, window, cx) {
                                    return;
                                }
                                this.open_session_menu(item.clone(), seen.clone(), event.position(), window, cx);
                            })
                        }),
                    move || format!("session-menu-{ix}"),
                )
                .into_any_element(),
            });
        }
        // The fill of a row that is picked or has the ring is said before the wash, which the pointer then lays nothing over (`Lit::has_pick`): the row is the one fill, the pick's, and the
        // buttons come over its end with nothing of their own under them.
        let row = calm::row_frame(("session-earlier", element), calm::session_row_height() + self.session_quiet_room())
            .when(chosen, |row| super::picked_row(row, theme))
            .when(row_focused, |row| ringed_stop(row, theme))
            .lit_shaped(&theme, Lit::Row)
            .group(group.clone())
            .on_hover(cx.listener(move |this, on: &bool, _, _| this.row_pointed(ix, *on)))
            .child(super::session_badge(crate::mark::auto_rgb(name), face, None, theme))
            .child(words)
            .when(!naming, |row| {
                let meta_at_rest = if back {
                    back_mark(ix, theme)
                } else if marked {
                    past_mark(ix, &meta, theme)
                } else {
                    calm::meta_words(meta.clone(), theme.text_faint)
                };
                // The slot keeps the width it has at rest: the buttons of a pointed row (or of one that a key has) lie over the end of the
                // title as one piece with nothing of its own under it (`calm::slot_over_title`), and the title gives way to them. While the buttons are held
                // back (`row_buttons_held`) the pointed row keeps its meta, and the buttons are there and clear.
                let slot = if row_buttons_held {
                    calm::slot_held(meta_at_rest, actions)
                } else {
                    calm::slot_over_title(meta_at_rest, actions, group.clone(), ix, row_focused)
                };
                let row = row
                    .child(slot)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.open_session_menu(menu_item.clone(), menu_seen.clone(), event.position, window, cx);
                        }),
                    )
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        // A click that holds the secondary key or Shift chooses the row with others and goes nowhere; one with no key lets a choice go.
                        if this.click_chooses(chosen_row.clone(), event.modifiers(), cx) {
                            return;
                        }
                        // Two clicks name it; one goes back to it, when it is seen to be one.
                        if event.click_count() >= 2 {
                            this.files.card.pending = None;
                            this.start_naming(NameFor::Session(key.clone()), &current, window, cx);
                        } else {
                            this.session_go_soon(click_seen.clone(), window, cx);
                        }
                    }));
                // Carried over a pane, the row goes back to its session in that pane (`session_drop`).
                let row = self.session_carry(row, seen, SharedString::from(title.clone()), cx);
                // A session that is back says why, whether or not its title was cut: the mark at the end of the row is a word and a dot
                // (never while a menu of the panel is open: the menu and the tooltip are never up together).
                // A Claude session that has been quiet for an hour or more is read whole when it is resumed: the card says so, last and dim (`tip_of_row`,
                // `chat_states::cold`). Every row has the card (b3371), the facts under its title; it is not up while a menu of the panel is.
                let cold = match seen {
                    Seen::File(past) => crate::chat_states::cold::cold_resume(crate::chat_states::cold::age_of(now, past.at), past.product),
                    Seen::Said(_) => false,
                };
                if menu_open {
                    row
                } else {
                    let (label, hint) = tip_of_row(back, tip, &hint, cold);
                    let hint = with_worker_clause(&hint, is_worker_row(seen, copy.is_some()));
                    let card = widgets::tip_facts_of(label, facts, Some(hint).filter(|hint| !hint.is_empty()), cut, theme);
                    row.tooltip(calm::beside(rect.x + rect.w, card))
                }
            });
        let shown = probe::named(probe::named(row, move || format!("session-earlier-{ix}")), move || format!("session-row-{ix}"));
        // The note stands under the row, in the list and not in the row: the row's own buttons, tip and clicks are as they were.
        match self.note_under_row(ix, item, rect, window, cx) {
            Some(note) => div().w_full().flex_none().flex().flex_col().child(shown).child(note).into_any_element(),
            None => shown.into_any_element(),
        }
    }

    /// A click on a row goes back to its session when no second click came to make it a double one.
    fn session_go_soon(&mut self, seen: Seen, window: &mut Window, cx: &mut Context<Self>) {
        self.files.card.pending = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(DOUBLE).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.files.card.pending = None;
                let go = this.session_default_go(&seen);
                this.session_go(&go, window, cx);
            });
        }));
    }

    /// Goes back to the session.
    pub(super) fn session_go(&mut self, go: &Go, window: &mut Window, cx: &mut Context<Self>) {
        match go {
            Go::Past(past) => self.resume_session(past, false, window, cx),
            Go::Chat(past) => self.resume_session(past, true, window, cx),
            Go::Asked(said) => self.resume_asked(said, window, cx),
        }
    }

    /// What a single click on an earlier session row does, for this window: the agent's own screen only where the agent has one here (a dsh
    /// that has no `tui` profile has none, and a computer far away is not looked into: its row opens the Thread), and where the person chose the Terminal for the agent
    /// (`agents::opens_in`, the row `Opens as` of its page in Settings) and the session can go back to its screen, that is where the click goes (`route_chosen`).
    pub(super) fn session_default_go(&self, seen: &Seen) -> Go {
        let local = self.machine.is_none();
        let go = session_route(seen, |product| product.has_screen(local));
        let (product, id) = match seen {
            Seen::File(past) => (Some(past.product), past.id.as_str()),
            Seen::Said(told) => (sessions::Product::named(&told.agent), told.id.as_str()),
        };
        // The window of a Computer keeps what a click did: the choice is for the agents of this Mac.
        let choice = product.filter(|_| local).map_or(agents::Form::Chat, |product| agents::opens_in(&self.config, product.name()));
        route_chosen(seen, go, choice, self.own_screen_of(product, id))
    }

    /// The agent of a session, when going back to it in the agent's own screen can be done from this window (`own_screen`).
    fn own_screen_of(&self, product: Option<sessions::Product>, id: &str) -> Option<sessions::Product> {
        let local = self.machine.is_none();
        own_screen(product, id, |product| product.has_screen(local))
    }

    /// The earlier session rows in the order they are drawn (pinned first, then shown rest; in the card, in groups, group by group, and none of a group that is folded; in the list of tabs
    /// always one run, as the past rows are).
    pub(super) fn shown_earlier_rows(&self, root: &Path, cx: &gpui_kit::App) -> Vec<(Item, Seen)> {
        let Some(cached) = self.cached_sessions(root, cx) else {
            return Vec::new();
        };
        // The rows that the line over them has put away are no stops of the walk.
        if self.history_folded(root, &cached) {
            return Vec::new();
        }
        let (rows, items) = (&cached.rows, &cached.items);
        self.earlier_layout(&cached).rows.iter().filter_map(|&at| Some((items.get(at)?.clone(), rows.get(at)?.clone()))).collect()
    }

    /// Opens the sessions where this window keeps them (`show_sessions`: the past rows of the list of tabs, the same list as the drawer where it is put away or hides, the card of
    /// the strip where the tabs are along the top) and puts the keyboard in the FILTER: the foot's own where the sessions are rows of the list (its words find them, as they find a tab), the
    /// card's head where they are a card. The rows are walked from the filter with Down in the list and with Return in the card (`enter_session_rows`). This is the command `Sessions`,
    /// ⌥⌘S and the chip's line `Past sessions…`.
    pub(in crate::workspace) fn focus_sessions_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_sessions(window, cx);
        if self.sessions_are_rows() {
            self.foot_focus(window, cx);
        } else {
            self.ensure_session_filter(window, cx);
            self.session_filter_focus(window, cx);
        }
    }

    /// The keyboard goes to the rows of the Sessions list (the panel's, or the open group's body in the list of tabs), on the active pane's running row or the current pick.
    pub(in crate::workspace) fn focus_session_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(root) = self.sessions_root() {
            let running = self.running_shown(&root, cx);
            let earlier = self.shown_earlier_rows(&root, cx);
            let total = running.len() + earlier.len() + self.sessions_tail(&root, cx).len();
            if total > 0 {
                if let Some(active_id) = self.tabs.get(self.active).map(|tab| tab.focused)
                    && let Some(pos) = running.iter().position(|line| line.agent.key.1 == active_id)
                {
                    self.files.card.session_pick = pos;
                } else if self.files.card.session_pick >= total {
                    self.files.card.session_pick = 0;
                }
            } else {
                self.files.card.session_pick = 0;
            }
        }
        // The ring is on a stop that the keyboard was brought to: a list that lands after this keeps it on that session (`ring_keeps`).
        self.files.card.ring_engaged = true;
        let handle = self.card_stop_handle("sessions-list", cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// The walk of the keys went to stop `next` (`sessions` is how many stops are sessions: the stops after them are the foot's). The first stop is the top of the list and a
    /// stop of the foot is its bottom, as far as the list goes; a session in between is brought into view by the frame that draws its row (`bring_pick`), because only that
    /// frame knows where the row is. Where the sessions are the past rows of the list of tabs the scroll area is the list's own (`Sight`), the rows are in the middle of it and the foot's
    /// stop (`Show N more`) is no end of it, so the frame that draws them brings every stop into view, and the same frame turns that area.
    fn walked_to(&mut self, next: usize, sessions: usize) {
        self.files.card.session_pick = next;
        self.files.card.ring_engaged = true;
        if self.sessions_are_rows() {
            self.files.card.bring_pick.set(Some(next));
            return;
        }
        if next >= sessions {
            self.sidebar.scroll.scroll_to_bottom();
        } else {
            self.files.card.bring_pick.set(Some(next));
        }
    }

    /// The end or a page of the rows, asked of a filter that stands above them (`Field::list_keys`): the keyboard goes into the rows as the arrow down puts it there, and to the stop that the key
    /// names. Where no row is listed the answer is no, and the key is the filter's.
    pub(in crate::workspace) fn rows_key_from_filter(&mut self, key: &'static str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.enter_session_rows(window, cx) {
            return false;
        }
        let Some(root) = self.sessions_root() else {
            return true;
        };
        let sessions = self.running_shown(&root, cx).len() + self.shown_earlier_rows(&root, cx).len();
        let total = sessions + self.sessions_tail(&root, cx).len();
        let next = controls::step(0, key, total, controls::PAGE);
        self.walked_to(next, sessions);
        cx.notify();
        true
    }

    /// Handles keyboard navigation inside the Sessions panel list (`Up`/`Down`/`Home`/`End`/`PageUp`/`PageDown`, `Left`/`Right` fold, `Return`/`Space` open, `Esc` back to pane).
    pub(super) fn sessions_list_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let m = &event.keystroke.modifiers;
        if m.control || m.alt || m.platform || m.function {
            return;
        }
        if key == "escape" {
            cx.stop_propagation();
            // The first Escape lets the rows that were chosen go (`session_select`), and the next one gives the keyboard back to the pane (and shuts the card of the strip).
            if !self.rows_let_go(cx) {
                if self.sessions_card_open() {
                    self.hide_sessions(window, cx);
                } else {
                    self.focus_current(window, cx);
                }
            }
            return;
        }
        let Some(root) = self.sessions_root() else {
            return;
        };
        let running = self.running_shown(&root, cx);
        let earlier = self.shown_earlier_rows(&root, cx);
        // The rows under the last session that are a press and no session (More, Load, Archived) are stops of the walk after it.
        let tail = self.sessions_tail(&root, cx);
        let sessions = running.len() + earlier.len();
        let total = sessions + tail.len();
        if matches!(key, "up" | "down" | "home" | "end")
            && let Some(next) = controls::walk(key, self.files.card.session_pick, total, event.is_held)
        {
            cx.stop_propagation();
            self.walked_to(next, sessions);
            cx.notify();
            return;
        }
        if matches!(key, "pageup" | "pagedown") {
            cx.stop_propagation();
            if let Some(next) = controls::walk_page(key, self.files.card.session_pick, total, controls::PAGE) {
                self.walked_to(next, sessions);
                cx.notify();
            }
            return;
        }
        if total == 0 {
            return;
        }
        let pick = self.files.card.session_pick.min(total - 1);
        self.files.card.session_pick = pick;
        match key {
            "left" | "right" => {
                if let Some(line) = running.get(pick) {
                    cx.stop_propagation();
                    match &line.role {
                        super::family_rows::Role::Head { folded, .. } => {
                            let want_folded = key == "left";
                            if *folded != want_folded {
                                self.toggle_family(line.agent.key.clone(), !want_folded, cx);
                            }
                        }
                        super::family_rows::Role::Kid { head, .. } if key == "left" => {
                            if let Some(head_ix) = running.iter().position(|item| &item.agent.key == head) {
                                self.walked_to(head_ix, sessions);
                            }
                            self.toggle_family(head.clone(), false, cx);
                        }
                        _ => {}
                    }
                }
            }
            "enter" | "space" => {
                cx.stop_propagation();
                // A held key repeats, and a repeat is nobody's second press: an Enter held on `More sessions` listed another batch at every repeat, and opened what was under it.
                if event.is_held {
                    return;
                }
                if let Some(line) = running.get(pick) {
                    if key == "space"
                        && let super::family_rows::Role::Head { folded, .. } = &line.role
                    {
                        self.toggle_family(line.agent.key.clone(), *folded, cx);
                    } else {
                        self.reveal(line.agent.key.1, window, cx);
                    }
                } else if let Some((_, seen)) = earlier.get(pick - running.len()) {
                    let go = self.session_default_go(seen);
                    self.session_go(&go, window, cx);
                } else if let Some(stop) = tail.get(pick - sessions) {
                    self.press_tail(stop, cx);
                    if matches!(stop, Tail::More) && self.more_is_shut(&root) {
                        // `Show fewer` was pressed: the rows it folded away were under the ring, and `More sessions` is where they began.
                        self.ring_follows(&root, running.len(), &Tail::More, cx);
                    }
                }
            }
            _ => {}
        }
    }

    /// Opens the right-click menu of the currently picked row in the Sessions panel (`ContextMenu` / `Shift-F10` / `Menu`).
    pub(in crate::workspace) fn open_focused_session_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.sessions_root() else { return };
        let running = self.running_shown(&root, cx);
        let earlier = self.shown_earlier_rows(&root, cx);
        // A stop of the foot of the list (`Tail`) has no menu, and a pick on it is not the last session's.
        let total = running.len() + earlier.len() + self.sessions_tail(&root, cx).len();
        if total == 0 {
            return;
        }
        let pick = self.files.card.session_pick.min(total - 1);
        self.files.card.session_pick = pick;
        if let Some(line) = running.get(pick) {
            let pane = line.agent.key.1;
            let in_family = !matches!(line.role, super::family_rows::Role::Alone);
            let probe_name = format!("session-running-{pick}");
            let spot = probe::context_menu_at(&probe_name, (60.0, 120.0), window);
            if in_family {
                self.open_family_menu(pane, spot, window, cx);
            } else {
                self.open_head_menu(pane, spot, window, cx);
            }
        } else if let Some((item, seen)) = earlier.get(pick - running.len()).cloned() {
            let ix = pick - running.len();
            let probe_name = format!("session-row-{ix}");
            let spot = probe::context_menu_at(&probe_name, (60.0, 160.0), window);
            self.open_session_menu(item, seen, spot, window, cx);
        }
    }

    // ---- the menu of a row ---------------------------------------------------------------------------------------------------

    /// The session of this agent that has this id, when the list of sessions has read it: where a hand-off from a pane finds the file.
    pub(in crate::workspace) fn listed_session(&self, product: sessions::Product, id: &str) -> Option<sessions::Past> {
        self.files.card.earlier.as_ref()?.list.iter().find(|past| past.product == product && past.id == id).cloned()
    }

    /// Opens the menu of a session where it was asked for. The keyboard goes to it, to be given back when it is closed.
    pub(super) fn open_session_menu(&mut self, item: Item, seen: Seen, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let card = &self.files.card;
        let (pinned, archived) = (card.marks.pinned(&item.key), card.marks.standing(&item.key, item.at).in_the_fold());
        let (product, id, file) = match &seen {
            Seen::File(past) => (Some(past.product), past.id.clone(), past.file.clone()),
            Seen::Said(told) => (sessions::Product::named(&told.agent), told.id.clone(), None),
        };
        // The screen only where the agent has one here: a dsh with no profile for it has the Thread and nothing to type.
        let own = self.own_screen_of(product, &id);
        let terminal = own.is_some();
        let chat = match &seen {
            Seen::File(past) => past.product.resume_as_chat(&past.id).is_some(),
            Seen::Said(_) => true,
        };
        let local = self.machine.is_none();
        let mut lines: Vec<(String, String, SessionDo)> =
            menu_lines(terminal, chat, own.is_some(), file.is_some() && local, pinned, archived).into_iter().map(|(label, key, what)| (label.to_string(), key.to_string(), what)).collect();
        // What is written about the session stands together: its note under its name.
        let after_rename = lines.iter().position(|line| line.1 == "rename").map_or(lines.len(), |at| at + 1);
        let note_lines = session_note_rows::note_lines(self.session_note(&item.key).is_some());
        lines.splice(after_rename..after_rename, note_lines.into_iter().map(|(label, key, what)| (label.to_string(), key.to_string(), what)));
        // What puts the rows under this one away stands with the line that puts this one away, and only where there is a row under it to put away.
        if self.older_count(&item.key, cx) > 0 {
            let after_archive = lines.iter().position(|line| line.1 == "hide").map_or(lines.len(), |at| at + 1);
            lines.insert(after_archive, (tr!("Archive older sessions").to_string(), "archive-older".to_string(), SessionDo::ArchiveOlder));
        }
        // What puts the session out of the list for a while stands with what puts it away (`session_sleep`).
        let after_away = lines.iter().position(|line| line.1 == "archive-older").or_else(|| lines.iter().position(|line| line.1 == "hide")).map_or(lines.len(), |at| at + 1);
        lines.insert(after_away, self.snooze_line(&item, &seen));
        // The groups of the person's own stand under the pin: where the session goes is decided with how it is kept.
        let after_pin = lines.iter().position(|line| line.1 == "pin").map_or(lines.len(), |at| at + 1);
        lines.splice(after_pin..after_pin, self.session_group_lines(&item.key));
        // The words of the session as a document stand with the lines that copy: only for a session whose file is on this computer and of an agent whose files are read.
        if session_markdown::offered(&seen, local) {
            let after_copy = lines.iter().position(|line| line.1 == "copy-command").or_else(|| lines.iter().position(|line| line.1 == "copy-id")).map_or(lines.len(), |at| at + 1);
            lines.insert(after_copy, (tr!("Copy session as Markdown").to_string(), "copy-markdown".to_string(), SessionDo::CopyMarkdown));
        }
        // Where its work stands: the branch its folder is on and the link of that branch's pull request, each only where there is one to copy, among the lines that copy
        // (before the session as a document, which is the last of them).
        let (has_branch, has_link) = (self.session_branch(&item.cwd).is_some(), self.session_pull(&item.cwd).is_some_and(|pull| pull.url.is_some()));
        if has_branch || has_link {
            let after_copy = lines.iter().position(|line| line.1 == "copy-command").or_else(|| lines.iter().position(|line| line.1 == "copy-id")).map_or(lines.len(), |at| at + 1);
            lines.splice(after_copy..after_copy, session_prs::copy_where_lines(has_branch, has_link));
        }
        // What carries the session on (a fork, a hand-off to another agent) stands with what moves it.
        if let Some(product) = product {
            lines.extend(self.row_carry_lines(product, &id, file.is_some()).into_iter().map(|(label, key, what)| (label, key, SessionDo::Carry(what))));
        }
        // What the agent says it can do with the session it keeps (`session_agent`): the last line, apart, and only where it lists a delete of its own. `Archive` says that it is Cursio's
        // record only, and so does `Rename…` where the agent lists no title.
        let reach = self.row_reach(product);
        if reach.delete && self.session_can_be_asked(product) {
            lines.push((session_agent::delete_words().to_string(), "delete".to_string(), SessionDo::Delete));
        }
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(216.0));
            let mut rows: Vec<(u8, gpui_kit::component::menu::PopupMenuItem)> = Vec::new();
            for (label, key, what) in lines {
                let (this, item, seen) = (this.clone(), item.clone(), seen.clone());
                rows.push((
                    session_menu_group(what),
                    crate::controls::menu_item(move |_, _| {
                        let key = key.clone();
                        let look = controls::MenuLook { icon: Some(session_agent::session_icon(what, pinned, archived)), ..session_agent::line_look(what, reach) };
                        probe::named(controls::menu_line(label.clone(), look, true, theme), move || {
                            format!("session-menu-{key}")
                        })
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.session_do(what, &item, &seen, window, cx)).ok();
                    }),
                ));
            }
            controls::grouped(menu, rows)
        });
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        // When the press is over: the panel takes the keyboard on a press that is on it, and the menu is to have it, for Esc and the arrows.
        Self::focus_popup_menu_first_item(&focus, window, cx);
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }

    pub(in crate::workspace) fn close_session_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.menu.take().is_some() {
            self.restore_menu_return_focus(window, cx);
            cx.notify();
        }
    }

    /// The menu of a session, drawn over the window when it is open.
    pub(in crate::workspace) fn session_menu_layer(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let menu = self.files.card.menu.as_ref()?;
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_session_menu(window, cx));
        });
        Some(popover_kit::layer("session-menu", &menu.popup, menu.at, away))
    }

    /// Does what was picked in the menu of a session, and closes the menu.
    fn session_do(&mut self, what: SessionDo, item: &Item, seen: &Seen, window: &mut Window, cx: &mut Context<Self>) {
        // Where the menu was: the door of a hand-off opens there.
        let at = self.files.card.menu.as_ref().map_or((0.0, 0.0), |menu| menu.at);
        self.files.card.menu = None;
        self.focus_current(window, cx);
        let (product, id) = match seen {
            Seen::File(past) => (Some(past.product), past.id.clone()),
            Seen::Said(told) => (sessions::Product::named(&told.agent), told.id.clone()),
        };
        match what {
            SessionDo::Resume => match seen {
                Seen::File(past) => self.resume_session(past, false, window, cx),
                Seen::Said(told) => match product {
                    Some(product) => self.resume_session(&told.past(product), false, window, cx),
                    None => self.resume_asked(told, window, cx),
                },
            },
            SessionDo::Chat => match seen {
                Seen::File(past) => self.resume_session(past, true, window, cx),
                Seen::Said(told) => self.resume_asked(told, window, cx),
            },
            SessionDo::Rename => {
                let current = self.session_given(&item.key).unwrap_or_default();
                self.start_naming(NameFor::Session(item.key.clone()), &current, window, cx);
            }
            SessionDo::Note => self.start_session_note(&item.key, window, cx),
            SessionDo::RemoveNote => self.write_session_note(&item.key, None, cx),
            SessionDo::Pin => self.toggle_session_pin(&item.key, cx),
            SessionDo::Archive => self.toggle_session_archive(item, cx),
            SessionDo::ArchiveOlder => self.archive_older_than(&item.key, cx),
            SessionDo::CopyId => {
                cx.write_to_clipboard(ClipboardItem::new_string(id));
                cx.emit(WorkspaceEvent::Tell(tr!("Copied the session id").to_string()));
            }
            SessionDo::CopyCommand => {
                if let Some(command) = product.and_then(|product| product.resume(&id)) {
                    cx.write_to_clipboard(ClipboardItem::new_string(command));
                    cx.emit(WorkspaceEvent::Tell(tr!("Copied the command that resumes it").to_string()));
                }
            }
            SessionDo::CopyBranch => {
                if let Some(branch) = self.session_branch(&item.cwd) {
                    cx.write_to_clipboard(ClipboardItem::new_string(branch));
                    cx.emit(WorkspaceEvent::Tell(tr!("Branch copied").to_string()));
                }
            }
            SessionDo::CopyPull => {
                if let Some(link) = self.session_pull(&item.cwd).and_then(|pull| pull.url.clone()) {
                    cx.write_to_clipboard(ClipboardItem::new_string(link));
                    cx.emit(WorkspaceEvent::Tell(tr!("Pull request link copied").to_string()));
                }
            }
            SessionDo::Carry(carry) => {
                if let Seen::File(past) = seen {
                    match carry {
                        crate::workspace::handoff::Carry::Fork => self.fork_row(past, window, cx),
                        crate::workspace::handoff::Carry::HandOff(to) => self.hand_off_row(past, to, window, cx),
                        crate::workspace::handoff::Carry::Door => {
                            self.open_hand_off_door_of_session(past.clone(), gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1)), window, cx)
                        }
                    }
                }
            }
            SessionDo::Reveal => {
                if let Seen::File(past) = seen
                    && let Some(file) = &past.file
                {
                    files::open(file, files::Open::Show);
                }
            }
            SessionDo::CopyMarkdown => self.copy_session_markdown(seen, cx),
            SessionDo::Move(n) => self.move_session_to_group(&item.key, n, cx),
            SessionDo::MoveNew => self.move_session_to_new_group(&item.key, window, cx),
            SessionDo::MoveOut => self.mark_session(&item.key, Edit::Group(None), cx),
            SessionDo::Delete => self.ask_to_delete_session(item, seen, at, window, cx),
            SessionDo::Snooze => self.open_snooze_menu(item.clone(), seen.clone(), gpui_kit::point(gpui_kit::px(at.0), gpui_kit::px(at.1)), window, cx),
            SessionDo::Unsnooze => self.unsnooze_session(item, seen, cx),
        }
        cx.notify();
    }

    // ---- for the scripted runs ---------------------------------------------------------------------------------------------

    /// What the list of sessions is, in words, for the harness: how it is asked to be (scope, words, agents), how many rows
    /// are listed, pinned and archived, and a line for each row with what was done to it.
    pub(in crate::workspace) fn sessions_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        let card = &self.files.card;
        let show = card.groups.show;
        let filter = self.session_filter(cx);
        out.push_str(&format!(
            "sessions list: scope {}; filter \"{}\"; agents {}; archived {}\n",
            if self.session_all() { "all folders" } else { "this project" },
            filter.text,
            if filter.agents.is_empty() { "all".to_string() } else { filter.agents.iter().cloned().collect::<Vec<_>>().join(",") },
            if filter.archived { "listed" } else { "not listed" },
        ));
        // How the agents stand that the list is of, said only when some are asked for, so that every other report is what it was.
        if !filter.states.is_empty() {
            out.push_str(&format!("sessions states: {}\n", filter.states.iter().map(|posture| posture.slug()).collect::<Vec<_>>().join(",")));
        }
        // Who else is attached to the server (b3716), said only where another window is, so that every other report is what it was.
        if let Some(told) = &card.attached {
            out.push_str(&told.describe());
        }
        // What the rows say (b3720), said only where it is not as it begins.
        if !show.is_default() {
            out.push_str(&format!("sessions show: {}\n", show.said()));
        }
        let Some(cached) = self.cached_sessions(&root, cx) else { return };
        let items = &cached.items;
        // Every chip there is, also those the head leaves out while their agent has no session (`shown_chips`): a star after the
        // ones that are chosen, and how many sessions each has.
        let chips = cached
            .chips
            .iter()
            .map(|chip| format!("{}{} {}", chip.word, if chip.on { "*" } else { "" }, chip.count))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("sessions chips: {chips}\n"));
        if !filter.prs.is_empty() {
            out.push_str(&format!("sessions pr filter: {}\n", filter.prs.iter().map(|pick| pick.key()).collect::<Vec<_>>().join(",")));
        }
        let arranged = &cached.arranged;
        out.push_str(&format!(
            "sessions listed: {} ({} pinned, {} more archived)\n",
            arranged.pinned.len() + arranged.rest.len(),
            arranged.pinned.len(),
            arranged.archived
        ));
        if only_in_archived(&filter, arranged) {
            out.push_str(&format!("sessions search: {}\n", only_archived_words(arranged.archived)));
        }
        self.snoozes_describe(&cached, &filter, out);
        if arranged.archived > 0 {
            // The past rows have no foot: the funnel's switch says how many are archived and whether they are listed (`funnel_lines_in_list`).
            out.push_str(&format!("sessions switch: Show archived ({}) {}\n", arranged.archived, if filter.archived { "on" } else { "off" }));
        }
        // The row for the sessions with no title, said only where there are some, so that every other report is what it was.
        if arranged.untitled > 0 {
            out.push_str(&format!("sessions no title: {}\n", untitled_foot_words(arranged.untitled, filter.untitled)));
        }
        // The word under the list, said only while some are left out.
        let hidden = self.sessions_hidden(&cached);
        if hidden > 0 {
            out.push_str(&format!("sessions hidden: {hidden}\n"));
        }
        self.chosen_describe(&root, out, cx);
        // The groups, said only where the list is in groups, so that every other report is what it was. In groups the rows are told in the order they are drawn
        // (so that a number is the number of the row's probe), and the ones that are not drawn (a folded group, the rest behind `More sessions`) after them.
        let layout = self.earlier_layout(&cached);
        self.describe_groups(out, &layout);
        let flat = arranged.pinned.iter().chain(arranged.rest.iter()).copied();
        let told: Vec<usize> = if layout.grouped() { layout.rows.iter().copied().chain(flat.filter(|at| !layout.rows.contains(at))).collect() } else { flat.collect() };
        for (ix, &at) in told.iter().enumerate() {
            let item = &items[at];
            let mark = card.marks.get(&item.key);
            let noted = self.session_note(&item.key).map(|note| format!(" note \"{note}\"")).unwrap_or_default();
            let group = card.marks.group_of(&item.key).map(|group| format!(" {DUMP_GROUP} \"{}\"", group.name)).unwrap_or_default();
            let pr = Pick::of(item.pr);
            let pr = if pr == Pick::Without { String::new() } else { format!(" {DUMP_PR} {}", pr.key()) };
            // The line under the title for `list_rows = "with_model"` (`model_rows.rs`), said only then so that every other report is what it was.
            let model_line = if self.config.list_rows.shows_model() {
                let digest = match &cached.rows[at] {
                    Seen::File(past) => card.earlier.as_ref().and_then(|earlier| earlier.digests.get(&past.id)),
                    Seen::Said(_) => None,
                };
                self.session_model_words(&item.agent, digest).map(|line| format!(" [model line: {line}]")).unwrap_or_default()
            } else {
                String::new()
            };
            // The pieces of the quiet line that the person switched on (b3720), said only where one is on, so that every other report is what it was.
            let subtitle = if show.subtitle() {
                let branch = if show.has(Piece::Branch) { self.session_branch(&item.cwd) } else { None };
                let pieces = quiet_pieces(show, &self.folder_label(&item.cwd), branch.as_deref(), &item.agent, self.config.list_rows.shows_model());
                if pieces.is_empty() { String::new() } else { format!(" [{}: {}]", session_show::DUMP_SUBTITLE, pieces.join(session_show::SEP)) }
            } else {
                String::new()
            };
            out.push_str(&format!(
                "session {ix}: {}{}{}{} \"{}\" ({}, {}){group}{pr}{noted}{model_line}{subtitle}\n",
                self.snooze_dump_word(item, &cached.rows[at]),
                if mark.is_some_and(|mark| mark.pinned) { "pinned " } else { "" },
                match card.marks.standing(&item.key, item.at) {
                    Standing::Archived => "archived ",
                    Standing::Back => "back ",
                    Standing::Listed => "",
                },
                if mark.is_some_and(|mark| mark.name.is_some()) { "named " } else { "" },
                tabs::first_non_empty([self.session_given(&item.key).as_deref(), Some(item.title.as_str())], &item.agent),
                item.agent,
                self.folder_label(&item.cwd),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn item(agent: &str, id: &str, title: &str, cwd: &str, secs: u64) -> Item {
        Item {
            key: session_marks::key_of(agent, id),
            agent: agent.to_string(),
            title: title.to_string(),
            cwd: PathBuf::from(cwd),
            at: Some(UNIX_EPOCH + Duration::from_secs(secs)),
            untitled: false,
            pr: None,
        }
    }

    /// A session that its agent gave no title: it is called by the agent.
    fn untitled_item(agent: &str, id: &str, cwd: &str, secs: u64) -> Item {
        Item { untitled: true, ..item(agent, id, agent, cwd, secs) }
    }

    fn items() -> Vec<Item> {
        vec![
            item("Claude Code", "c1", "Fix the loader", "/work/api", 900),
            item("Codex", "x1", "Write the changelog", "/work/api", 800),
            item("Claude Code", "c2", "Add the cache", "/work/web", 700),
            item("omp", "o1", "Tune the build", "/work/web", 600),
        ]
    }

    /// The time (ms) the edits of `marked` are made at: later than every session of `items()`, so an archived one stays archived.
    const MADE_AT: u64 = 1_000_000_000;

    fn marked(edits: &[(&Item, Edit)]) -> Marks {
        let mut marks = Marks::default();
        for (item, edit) in edits {
            marks.apply(&item.key, edit, MADE_AT);
        }
        marks
    }

    fn ids(items: &[Item], at: &[usize]) -> Vec<String> {
        at.iter().map(|&at| items[at].title.clone()).collect()
    }

    #[test]
    fn the_menu_of_agents_is_there_when_there_is_a_choice_to_make_or_one_to_let_go_of() {
        let items = items();
        let none = BTreeSet::new();
        assert!(filter_visible(&items, &none), "three agents have rows: there is a choice");
        assert!(!filter_visible(&items[..1], &none), "one agent has nothing to choose");
        assert!(!filter_visible(&[], &none), "nor has an empty list");
        let chosen: BTreeSet<String> = ["codex".to_string()].into();
        assert!(filter_visible(&items[..1], &chosen), "a choice that was made can be let go of, whatever the list shows now");
    }

    #[test]
    fn with_no_marks_and_no_filter_the_rows_are_the_newest_first() {
        let items = items();
        let out = arrange(&items, &Marks::default(), &Filter::default(), None);
        assert!(out.pinned.is_empty());
        assert_eq!(out.rest, vec![0, 1, 2, 3]);
        assert_eq!(out.archived, 0);
    }

    #[test]
    fn the_pinned_come_first_each_group_newest_first() {
        let items = items();
        let marks = marked(&[(&items[3], Edit::Pin(true)), (&items[1], Edit::Pin(true))]);
        let out = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(ids(&items, &out.pinned), ["Write the changelog", "Tune the build"]);
        assert_eq!(ids(&items, &out.rest), ["Fix the loader", "Add the cache"]);
    }

    #[test]
    fn what_comes_in_another_order_is_put_in_the_order_of_time() {
        let mut items = items();
        items.reverse();
        let out = arrange(&items, &Marks::default(), &Filter::default(), None);
        assert_eq!(ids(&items, &out.rest), ["Fix the loader", "Write the changelog", "Add the cache", "Tune the build"]);
    }

    #[test]
    fn an_archived_session_is_out_of_the_list_and_counted_until_the_archived_are_asked_for() {
        let items = items();
        let marks = marked(&[(&items[0], Edit::Archive(true)), (&items[2], Edit::Archive(true)), (&items[2], Edit::Pin(true))]);
        let out = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(ids(&items, &out.rest), ["Write the changelog", "Tune the build"]);
        assert!(out.pinned.is_empty(), "archiving a pinned session takes it out of the list with its pin");
        assert_eq!(out.archived, 2, "the foot counts the archived");
        // Asked for, they are in their places (a pinned one keeps its pin) and are still counted.
        let all = arrange(&items, &marks, &Filter { archived: true, ..Filter::default() }, None);
        assert_eq!(ids(&items, &all.pinned), ["Add the cache"]);
        assert_eq!(ids(&items, &all.rest), ["Fix the loader", "Write the changelog", "Tune the build"]);
        assert_eq!(all.archived, 2);
    }

    /// `design26_sessions_door` s2 (A668, A682): a session with no title is no row of the run: all of them wait behind ONE count, `No title (N)`, and are listed among
    /// the others by time, each called by its agent, once the fold is asked for; the pinned and the named stay in the run, and an archived one is the archive's.
    #[test]
    fn the_sessions_with_no_title_are_counted_and_out_of_the_run_until_the_fold_is_asked_for() {
        let mut items = items();
        items.push(untitled_item("Cursor Agent", "u1", "/work/api", 950));
        items.push(untitled_item("Cursor Agent", "u2", "/work/api", 750));
        items.push(untitled_item("OpenCode", "u3", "/work/api", 650));
        let out = arrange(&items, &Marks::default(), &Filter::default(), None);
        assert_eq!(ids(&items, &out.rest), ["Fix the loader", "Write the changelog", "Add the cache", "Tune the build"], "the run is the four that have a title");
        assert_eq!((out.untitled, out.archived), (3, 0), "the three wait behind one row");
        assert_eq!(untitled_foot_words(out.untitled, false), "No title (3)");
        // Asked for, they are among the others by time, and the row that did it says how to fold them again.
        let all = arrange(&items, &Marks::default(), &Filter { untitled: true, ..Filter::default() }, None);
        assert_eq!(
            ids(&items, &all.rest),
            ["Cursor Agent", "Fix the loader", "Write the changelog", "Cursor Agent", "Add the cache", "OpenCode", "Tune the build"]
        );
        assert_eq!(all.untitled, 3, "and they are still counted");
        assert_eq!(untitled_foot_words(all.untitled, true), "Hide no title (3)");
        // The person pinned one and named another: each has a title of the person's making and stays in the run; the count is of the one left.
        let marks = marked(&[(&items[4], Edit::Pin(true)), (&items[5], Edit::Name(Some("The cache work".to_string())))]);
        let kept = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(kept.pinned, vec![4], "the pinned one stays, in the pinned");
        assert!(kept.rest.contains(&5), "the named one stays");
        assert_eq!(kept.untitled, 1);
        // An archived one is the archive's: counted there and not here.
        let marks = marked(&[(&items[6], Edit::Archive(true))]);
        let archived = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!((archived.archived, archived.untitled), (1, 2));
        // A filter by words counts what it lets through: the agent's name is a word of each of them.
        let by_agent = arrange(&items, &Marks::default(), &Filter { text: "opencode".into(), ..Filter::default() }, None);
        assert_eq!((by_agent.rest.len(), by_agent.untitled), (0, 1));
    }

    #[test]
    fn an_archived_session_comes_back_when_its_agent_works_on_it_again() {
        let mut items = items();
        let marks = marked(&[(&items[0], Edit::Archive(true)), (&items[1], Edit::Archive(true))]);
        let out = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(ids(&items, &out.rest), ["Add the cache", "Tune the build"]);
        assert_eq!(out.archived, 2);
        // The agent worked on the first one after it was archived: the file says a later time, and the row is in the list again,
        // newest first, and the foot counts one less. The other one, not touched, stays where it was put.
        items[0].at = Some(UNIX_EPOCH + Duration::from_millis(MADE_AT + 1));
        let back = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(ids(&items, &back.rest), ["Fix the loader", "Add the cache", "Tune the build"]);
        assert_eq!(back.archived, 1, "a session that came back is not counted by the foot");
        assert_eq!(marks.standing(&items[0].key, items[0].at), Standing::Back);
        assert_eq!(marks.standing(&items[1].key, items[1].at), Standing::Archived);
        // Archived again, it is put away from that moment on.
        let mut marks = marks;
        marks.apply(&items[0].key, &Edit::Archive(true), MADE_AT + 2);
        let again = arrange(&items, &marks, &Filter::default(), None);
        assert_eq!(ids(&items, &again.rest), ["Add the cache", "Tune the build"]);
        assert_eq!(again.archived, 2);
    }

    #[test]
    fn the_foot_counts_only_the_archived_of_the_agents_the_panel_shows() {
        let items = items();
        let marks = marked(&[(&items[0], Edit::Archive(true)), (&items[1], Edit::Archive(true))]);
        let only = |keys: &[&str]| Filter { agents: keys.iter().map(|key| key.to_string()).collect(), ..Filter::default() };
        assert_eq!(arrange(&items, &marks, &Filter::default(), None).archived, 2);
        assert_eq!(arrange(&items, &marks, &only(&["claude"]), None).archived, 1, "one Claude Code session and one Codex session");
        assert_eq!(arrange(&items, &marks, &only(&["omp"]), None).archived, 0, "no foot at all where none is archived");
        // Words narrow it the same way.
        let words = Filter { text: "changelog".into(), ..Filter::default() };
        assert_eq!(arrange(&items, &marks, &words, None).archived, 1);
    }

    #[test]
    fn the_filter_looks_for_every_word_in_the_name_the_title_the_folder_and_the_agent() {
        let items = items();
        let by = |text: &str| arrange(&items, &Marks::default(), &Filter { text: text.into(), ..Filter::default() }, None);
        assert_eq!(ids(&items, &by("CACHE").rest), ["Add the cache"]);
        assert_eq!(ids(&items, &by("web").rest), ["Add the cache", "Tune the build"]);
        assert_eq!(ids(&items, &by("web tune").rest), ["Tune the build"]);
        assert_eq!(ids(&items, &by("codex").rest), ["Write the changelog"]);
        assert!(by("no such thing").rest.is_empty());
        // Words are not a phrase, and spaces around them do not count.
        assert_eq!(ids(&items, &by("  tune   build ").rest), ["Tune the build"]);
        // A name that was given is looked through, and the title it replaced still is.
        let marks = marked(&[(&items[1], Edit::Name(Some("the release notes".into())))]);
        let filter = |text: &str| Filter { text: text.into(), ..Filter::default() };
        assert_eq!(ids(&items, &arrange(&items, &marks, &filter("release"), None).rest), ["Write the changelog"]);
        assert_eq!(ids(&items, &arrange(&items, &marks, &filter("changelog"), None).rest), ["Write the changelog"]);
    }

    #[test]
    fn the_chips_leave_the_agents_that_are_not_chosen_out_and_an_archived_session_stays_archived_through_them() {
        let items = items();
        let marks = marked(&[(&items[0], Edit::Archive(true))]);
        let only = |keys: &[&str]| Filter { agents: keys.iter().map(|key| key.to_string()).collect(), ..Filter::default() };
        let out = arrange(&items, &marks, &only(&["claude"]), None);
        assert_eq!(ids(&items, &out.rest), ["Add the cache"]);
        assert_eq!(out.archived, 1);
        let two = arrange(&items, &marks, &only(&["claude", "omp"]), None);
        assert_eq!(ids(&items, &two.rest), ["Add the cache", "Tune the build"]);
        // Only the agents that have a row get a chip, each with its count.
        assert_eq!(
            agents_of(&items),
            vec![
                ("claude".to_string(), "Claude Code".to_string(), 2),
                ("codex".to_string(), "Codex".to_string(), 1),
                ("omp".to_string(), "omp".to_string(), 1),
            ]
        );
        assert!(agents_of(&[]).is_empty());
    }

    /// The chips as (what it says, how many, whether it is chosen).
    fn seen(chips: &[Chip]) -> Vec<(&str, usize, bool)> {
        chips.iter().map(|chip| (chip.word.as_str(), chip.count, chip.on)).collect()
    }

    fn chosen(keys: &[&str]) -> BTreeSet<String> {
        keys.iter().map(|key| key.to_string()).collect()
    }

    #[test]
    fn the_chips_are_all_and_every_agent_cursio_lists_in_one_order_each_with_how_many_sessions_it_has() {
        let chips = chips_of(&items(), &chosen(&[]));
        assert_eq!(
            seen(&chips),
            [
                ("All", 4, true),
                ("Claude", 2, false),
                ("Codex", 1, false),
                ("Cursor", 0, false),
                ("omp", 1, false),
                ("pi", 0, false),
                ("OpenCode", 0, false),
            ]
        );
        // The scripts click them by these names, and the list is filtered by these keys.
        let slugs: Vec<&str> = chips.iter().map(|chip| chip.slug.as_str()).collect();
        assert_eq!(slugs, ["all", "claude", "codex", "cursor", "omp", "pi", "opencode"]);
        let keys: Vec<Option<&str>> = chips.iter().map(|chip| chip.key.as_deref()).collect();
        assert_eq!(keys, [None, Some("claude"), Some("codex"), Some("cursor-agent"), Some("omp"), Some("pi"), Some("opencode")]);
        // With no session at all (the list is still being read) the row of chips is the same, with nothing counted.
        let empty = chips_of(&[], &chosen(&[]));
        assert_eq!(empty.len(), 7);
        assert!(empty.iter().all(|chip| chip.count == 0));
        assert!(empty[0].on, "no agent chosen is All");
    }

    #[test]
    fn a_chip_is_the_one_the_filter_knows_its_agent_by() {
        for product in CHIP_AGENTS {
            assert_eq!(agent_key(product.name()), product.key(), "{}", product.name());
            assert_eq!(agent_key(product.key()), product.key(), "{}", product.key());
        }
        let mut keys: Vec<&str> = CHIP_AGENTS.iter().map(|product| product.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), CHIP_AGENTS.len());
        // A session that an agent said it had is counted under the chip of that agent, whichever way it names itself.
        let said = vec![item("Cursor Agent", "u1", "Tidy the docs", "/work/api", 5), item("OpenCode", "u2", "Port the cli", "/work/api", 4)];
        assert_eq!(seen(&chips_of(&said, &chosen(&[])))[3..], [("Cursor", 1, false), ("omp", 0, false), ("pi", 0, false), ("OpenCode", 1, false)]);
    }

    #[test]
    fn the_agents_that_are_chosen_are_on_and_all_is_on_only_when_none_is() {
        let some = chips_of(&items(), &chosen(&["codex", "omp"]));
        assert_eq!(seen(&some)[..5], [("All", 4, false), ("Claude", 2, false), ("Codex", 1, true), ("Cursor", 0, false), ("omp", 1, true)]);
    }

    #[test]
    fn an_agent_that_is_not_one_of_the_six_has_a_chip_after_them_while_it_has_a_row_or_is_chosen() {
        let mut items = items();
        items.push(item("Gemini CLI", "g1", "Plan the release", "/work/api", 500));
        let listed = chips_of(&items, &chosen(&[]));
        assert_eq!(seen(&listed)[7..], [("Gemini CLI", 1, false)]);
        // Gemini CLI is a `Product` since `fix16_agent_dsh_gemini`, so the filter knows it by the key of the Product; it has no chip of the six.
        assert_eq!(listed[7].key.as_deref(), Some("gemini"));
        assert_eq!(listed[7].slug, "gemini-cli");
        // One that was chosen and has no row any more (the setting is kept between runs) still has its chip, to be let go of: else
        // the list would be empty and nothing in the head would say why.
        let stale = chips_of(&items[..4], &chosen(&["gemini"]));
        assert_eq!(seen(&stale)[7..], [("gemini", 0, true)]);
        assert!(!stale[0].on);
        assert_eq!(chips_of(&items[..4], &chosen(&[])).len(), 7);
    }

    #[test]
    fn the_head_draws_all_and_the_agents_that_have_a_session_or_are_chosen_and_all_of_them_while_nothing_is_listed() {
        let words = |chips: Vec<Chip>| chips.into_iter().map(|chip| chip.word).collect::<Vec<_>>();
        // Four sessions of three agents: one row of chips, and not seven that wrap onto three lines.
        let listed = items();
        assert_eq!(words(shown_chips(&listed, &chosen(&[]))), ["All", "Claude", "Codex", "omp"]);
        // The counts and the choice are the ones of `chips_of`.
        assert_eq!(seen(&shown_chips(&listed, &chosen(&["codex"]))), [("All", 4, false), ("Claude", 2, false), ("Codex", 1, true), ("omp", 1, false)]);
        // An agent that is chosen stays though it has no session, so that it can be let go of.
        assert_eq!(words(shown_chips(&listed, &chosen(&["pi"]))), ["All", "Claude", "Codex", "omp", "pi"]);
        // One of another agent that has a row is after them, and a chosen one that has none any more is there too.
        let mut more = items();
        more.push(item("Gemini CLI", "g1", "Plan the release", "/work/api", 500));
        assert_eq!(words(shown_chips(&more, &chosen(&[]))), ["All", "Claude", "Codex", "omp", "Gemini CLI"]);
        assert_eq!(words(shown_chips(&listed, &chosen(&["gemini cli"]))), ["All", "Claude", "Codex", "omp", "gemini cli"]);
        // Nothing listed (it is still being read, or there is none): every chip, as `chips_of` makes them.
        assert_eq!(words(shown_chips(&[], &chosen(&[]))), ["All", "Claude", "Codex", "Cursor", "omp", "pi", "OpenCode"]);
        assert_eq!(seen(&shown_chips(&[], &chosen(&["pi"])))[5], ("pi", 0, true));
        // `chips_of` itself is not cut: the harness and the scripts read all of them.
        assert_eq!(chips_of(&listed, &chosen(&[])).len(), 7);
    }

    #[test]
    fn a_click_on_a_chip_chooses_its_agent_or_lets_go_of_it_and_all_lets_go_of_every_one() {
        let none = chosen(&[]);
        let claude = after_click(&none, Some("claude"));
        assert_eq!(claude, chosen(&["claude"]), "one click on an agent shows only its sessions");
        let both = after_click(&claude, Some("omp"));
        assert_eq!(both, chosen(&["claude", "omp"]), "the chips add up");
        assert_eq!(after_click(&both, Some("claude")), chosen(&["omp"]));
        assert_eq!(after_click(&claude, Some("claude")), none, "letting go of the last one is All again");
        assert_eq!(after_click(&both, None), none, "All lets go of every agent");
        assert_eq!(after_click(&none, None), none, "and is not a change when none is chosen");
    }

    #[test]
    fn the_list_follows_the_chips_one_click_on_an_agent_leaves_the_others_out_and_all_brings_them_back() {
        let items = items();
        let list = |on: &BTreeSet<String>| {
            let filter = Filter { agents: on.clone(), ..Filter::default() };
            ids(&items, &arrange(&items, &Marks::default(), &filter, None).rest)
        };
        let mut on = chosen(&[]);
        assert_eq!(list(&on).len(), 4);
        on = after_click(&on, Some("codex"));
        assert_eq!(list(&on), ["Write the changelog"]);
        on = after_click(&on, Some("claude"));
        assert_eq!(list(&on), ["Fix the loader", "Write the changelog", "Add the cache"]);
        // An agent without a session is a click that shows an empty list, which the list says (`Filter::narrows`).
        let pi = after_click(&chosen(&[]), Some("pi"));
        assert!(list(&pi).is_empty());
        assert!(Filter { agents: pi, ..Filter::default() }.narrows());
        on = after_click(&on, None);
        assert_eq!(list(&on).len(), 4);
        assert!(!Filter { agents: on, ..Filter::default() }.narrows());
    }


    #[test]
    fn a_folder_is_looked_through_as_the_row_shows_it() {
        let items = vec![item("Codex", "x9", "Something", "/Users/me/code/app", 5)];
        let home = Path::new("/Users/me");
        let by = |text: &str| arrange(&items, &Marks::default(), &Filter { text: text.into(), ..Filter::default() }, Some(home));
        assert_eq!(by("~/code").rest, vec![0]);
        assert_eq!(by("app").rest, vec![0]);
        assert!(by("other").rest.is_empty());
    }

    #[test]
    fn the_menu_lines_of_a_row_follow_what_was_done_to_it_pinned_or_not_archived_or_back() {
        // What the row is (a pin, and where it stands in the list that the person keeps) -> the words of its pin line and its
        // archive line. A session that came back is in the list, so it offers Archive again, and a session that is in the fold
        // offers Unarchive. A running session is a row of the pane and not of this list: it has no such lines at all.
        let table = [
            (false, Standing::Listed, "Pin to the top", "Archive"),
            (true, Standing::Listed, "Unpin", "Archive"),
            (false, Standing::Archived, "Pin to the top", "Unarchive"),
            (true, Standing::Archived, "Unpin", "Unarchive"),
            (false, Standing::Back, "Pin to the top", "Archive"),
            (true, Standing::Back, "Unpin", "Archive"),
        ];
        for (pinned, standing, pin, archive) in table {
            let lines = menu_lines(true, true, true, true, pinned, standing.in_the_fold());
            let word = |key: &str| lines.iter().find(|line| line.1 == key).map(|line| line.0);
            assert_eq!((word("pin"), word("hide")), (Some(pin), Some(archive)), "{pinned} {standing:?}");
            // The same line, in the same place, whatever else the agent can do.
            let asked = menu_lines(false, true, false, false, pinned, standing.in_the_fold());
            assert!(asked.iter().any(|line| line.0 == pin && line.1 == "pin") && asked.iter().any(|line| line.0 == archive && line.1 == "hide"));
        }
        // The one word the hover buttons read is the word of the line.
        assert_eq!((pin_word(false), pin_word(true), archive_word(false), archive_word(true)), ("Pin to the top", "Unpin", "Archive", "Unarchive"));
    }

    #[test]
    fn the_menu_offers_what_the_session_can_do_and_says_what_it_would_undo() {
        let all = menu_lines(true, true, true, true, false, false);
        let keys: Vec<&str> = all.iter().map(|line| line.1).collect();
        // Mended to the new fact of fix419: the Thread is the first line (it is what a click does), the agent's own screen the second.
        assert_eq!(keys, ["chat", "resume", "rename", "pin", "hide", "copy-id", "copy-command", "reveal"]);
        // Going back as a thread is no button of the row any more: this line is the one way to it from there, in the words the button's
        // tip had (Thread has its capital: fix6_thread_capital).
        assert_eq!(all.iter().find(|line| line.1 == "chat").map(|line| line.0), Some("Open as Thread"));
        assert!(matches!(all.iter().find(|line| line.1 == "chat").map(|line| &line.2), Some(SessionDo::Chat)));
        let marked = menu_lines(true, true, true, true, true, true);
        assert_eq!(marked.iter().find(|line| line.1 == "pin").map(|line| line.0), Some("Unpin"));
        assert_eq!(marked.iter().find(|line| line.1 == "hide").map(|line| line.0), Some("Unarchive"));
        // An agent that has to be asked has no screen of its own, no command to type and no file.
        let asked = menu_lines(false, true, false, false, false, false);
        let keys: Vec<&str> = asked.iter().map(|line| line.1).collect();
        assert_eq!(keys, ["chat", "rename", "pin", "hide", "copy-id"]);
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_perf_tests.rs"]
mod session_perf_tests;

// What the rows ask of the disk to say the copy of a session (b3763).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_copy_reads_tests.rs"]
mod session_copy_reads_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_scroll_tests.rs"]
mod session_scroll_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_press_tests.rs"]
mod session_press_tests;

// A press that began on a session is not taken by the row that comes to stand under it when the list is read again.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_press_identity_tests.rs"]
mod session_press_identity_tests;

// The ring of the keys stays on its session while a read lands above it, and a read for a project that is not in front is let go.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_arrival_tests.rs"]
mod session_arrival_tests;

// The files that are read for the previews are the ones of the rows in view, wherever the list is scrolled to, then the row that has the ring.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_previews_tests.rs"]
mod session_previews_tests;

// A list that is scrolled down keeps its rows where they are when newer sessions land above them.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_anchor_tests.rs"]
mod session_anchor_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_goto_tests.rs"]
mod session_goto_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_keys_tests.rs"]
mod session_keys_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_hand_tests.rs"]
mod session_hand_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_cold_tests.rs"]
mod session_cold_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "empty_sessions_tests.rs"]
mod empty_sessions_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_archive_tests.rs"]
mod session_archive_tests;

// Archive asks first where the switch of `Ask first` (Settings, General) says so (`workspace/ask_first.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "ask_archive_tests.rs"]
mod ask_archive_tests;
// The session of the pane that has the keyboard, put in the fold and taken out by the key and the palette's two lines (b3700).
#[cfg(all(test, feature = "offscreen"))]
#[path = "archive_open_session_tests.rs"]
mod archive_open_session_tests;
// What Archive does to the background commands of a Thread: asked to end with the session, counted in the line, and no other Thread touched (`session_stop.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "archive_stops_commands_tests.rs"]
mod archive_stops_commands_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "escape_layers_tests.rs"]
mod escape_layers_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_undo_tests.rs"]
mod session_undo_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_flat_tests.rs"]
mod session_flat_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_head_tests.rs"]
mod session_head_tests;

#[cfg(test)]
#[path = "session_dsh_tests.rs"]
mod session_dsh_tests;

// Which rows the list has when some sessions are snoozed, and whose a snooze is (`session_sleep.rs`, `session_snooze`).
#[cfg(test)]
#[path = "session_sleep_tests.rs"]
mod session_sleep_tests;

// The same in a window: the menu of times, the funnel's line, a row that comes back by the timer, by a look and by what its agent says, and what ends a snooze.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_sleep_window_tests.rs"]
mod session_sleep_window_tests;

#[cfg(test)]
#[path = "session_open_in_tests.rs"]
mod session_open_in_tests;

// The groups of the menu of a session: the lines that put it away stand last and alone, and a group has one to four lines.
#[cfg(test)]
#[path = "session_menu_group_tests.rs"]
mod session_menu_group_tests;

// The card of a dsh worker's session says what an open here costs the superagent that may still run it (b3972).
#[cfg(test)]
#[path = "session_worker_clause_tests.rs"]
mod session_worker_clause_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_resume_tests.rs"]
mod session_resume_tests;

// The one search goes back to a session as the card's row does: as a Thread, with the other key in the agent's own screen, and not a second time.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_search_route_tests.rs"]
mod session_search_route_tests;

// The group `Running` over the earlier sessions: its place, its rows, its press, what a pane holds and the six cases of a reader, at the three widths of the panel
// (180, 244 and 420 points; design41, build272).
#[cfg(all(test, feature = "offscreen"))]
#[path = "running_group_tests.rs"]
mod running_group_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "past_rows_tests.rs"]
mod past_rows_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "sessions_card_tests.rs"]
mod sessions_card_tests;

// The list follows the person: the agent in front is marked and brought into view, and the ring is never walked out of the list.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_follow_tests.rs"]
mod session_follow_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_model_tests.rs"]
mod session_model_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_note_tests.rs"]
mod session_note_tests;


#[cfg(test)]
#[path = "text_folding_sessions_tests.rs"]
mod text_folding_sessions_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_block_tests.rs"]
mod session_block_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "past_rows_archived_tests.rs"]
mod past_rows_archived_tests;

// What a door to the sessions does to the past rows (his A1089a; the tests of way C's group `Earlier`, mended): the flag of a window that was left, no group `Running`, and the card's funnel.
#[cfg(all(test, feature = "offscreen"))]
#[path = "past_rows_door_tests.rs"]
mod past_rows_door_tests;

// The line under the past rows that says the read stopped at its cap.
#[cfg(all(test, feature = "offscreen"))]
#[path = "past_rows_cut_tests.rs"]
mod past_rows_cut_tests;
// The list of tabs asks the agents that keep no file of their sessions when a project comes up, and says so in a quiet line (his A1248f).
#[cfg(all(test, feature = "offscreen"))]
#[path = "past_ask_tests.rs"]
mod past_ask_tests;
// `Archive these N` at the end of a project's `More (N)` line (his A1248g).
#[cfg(all(test, feature = "offscreen"))]
#[path = "past_archive_these_tests.rs"]
mod past_archive_these_tests;
// The arrow of a project's heading folds its past sessions with its tabs, and every project lists the same under its tabs (his A1234b).
#[cfg(all(test, feature = "offscreen"))]
#[path = "past_fold_tests.rs"]
mod past_fold_tests;
// The sign of the border between the tabs of a group and its past rows (his A1396): where it stands and how often.
#[cfg(all(test, feature = "offscreen"))]
#[path = "past_sign_tests.rs"]
mod past_sign_tests;
// The two verbs that take a row out of the list, said by every surface from one table (his A1396).
#[cfg(all(test, feature = "offscreen"))]
#[path = "verbs_tests.rs"]
mod verbs_tests;
// The palette lines of his b4163 in a window: the keyboard to the foot's filter, the sessions read again, the lists of the updates and the report of Diagnostics.
#[cfg(all(test, feature = "offscreen"))]
#[path = "palette_words_tests.rs"]
mod palette_words_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_no_title_tests.rs"]
mod session_no_title_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "wake_chip_tests.rs"]
mod wake_chip_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "session_drop_tests.rs"]
mod session_drop_tests;

// Command-Z within seven seconds of a press of Archive (b3724): the key takes the archive back, newest first, and a field that has the keyboard keeps its own.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_undo_keys_tests.rs"]
mod session_undo_keys_tests;

// Shift-Command-Z after an undo of an archive puts it away again (b3604): newest undone first, only straight after an undo, and the row `Redo` of the palette is listed by the same rule.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_redo_tests.rs"]
mod session_redo_tests;

// The card on every row of an earlier session lists its facts (b3371): the folder, the computer, the worktree, the agent with its model and where it was read from.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_card_tests.rs"]
mod session_card_tests;

// `Archive older sessions` in the menu of an earlier row (b3704): every row under it goes away in one press, with one line and one Undo.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_older_tests.rs"]
mod session_older_tests;

// `Archive all` and `Mark all as read` in the funnel's menu (b3703).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_bulk_tests.rs"]
mod session_bulk_tests;

// `Copy session as markdown` in the menu of an earlier row (b3702).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_markdown_tests.rs"]
mod session_markdown_tests;

// The list in groups (`Group by` in the funnel): a head over each group, a fold, and the order of the groups.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_grouping_tests.rs"]
mod session_grouping_tests;

// The groups that a person makes himself: from the menu of a row, in the head, by dragging a row onto a head.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_mine_tests.rs"]
mod session_mine_tests;

// The state of the pull request of a session's branch: the word on its row and the funnel's lines that list the sessions in a state.
// The `gh` that the window asks is a program that the test makes: a shell script on a Unix, and a `.cmd` on a Windows, which has no `sh`.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_prs_tests.rs"]
mod session_prs_tests;
// The three dots at the end of a row at work that stands alone (b3706).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_dots_tests.rs"]
mod session_dots_tests;

// Mark as read and Mark as unread in the menu of a row at work (b3705).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_read_tests.rs"]
mod session_read_tests;

// The past rows of the list of tabs follow the key ring (b3725).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_group_follow_tests.rs"]
mod session_group_follow_tests;

// The funnel's lines for how an agent stands (b3710).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_doing_tests.rs"]
mod session_doing_tests;

// The word under the list that says how many rows the filter leaves out (b3712).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_hidden_tests.rs"]
mod session_hidden_tests;

// Go to the next agent and the one before it, with a key (b3590).
#[cfg(all(test, feature = "offscreen"))]
#[path = "next_agent_tests.rs"]
mod next_agent_tests;

// Choosing several rows of the list with a click that holds the secondary key or Shift, and the bar that does one thing to all of them (b3713).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_chosen_tests.rs"]
mod session_chosen_tests;

// Who else is attached to the server that holds this window's panes: the quiet line under the sessions (b3716).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_presence_tests.rs"]
mod session_presence_tests;

// The ring round the dot of a running row that says how far the agent has come (b3717).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_ring_tests.rs"]
mod session_ring_tests;

// The two lines of a session's menu that copy where its work stands: the branch and the link of its pull request (b3718).
// The `gh` that the window asks is a program that the test makes, as in `session_prs_tests`.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_copy_where_tests.rs"]
mod session_copy_where_tests;

// `More sessions` lists a batch of rows at a time and a key presses it (b3722).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_more_tests.rs"]
mod session_more_tests;

// What a search or a chosen agent leaves in the list: the pinned rows and the agent in front (b3723).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_keep_tests.rs"]
mod session_keep_tests;

// The words typed in the panel look through every project: the sessions they find in the others' folders join the rows and say which project they were in (`session_wide.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_wide_tests.rs"]
mod session_wide_tests;

// A session that a tab carries (the Thread was continued there with another agent) is no earlier one while the tab is open (his A1156c).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_carried_tests.rs"]
mod session_carried_tests;

// The five switches `Show` of the funnel and the line they put under a row's title (b3720).
// The `gh` that the window asks is a program that the test makes, as in `session_prs_tests`.
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_show_tests.rs"]
mod session_show_tests;

// The Running rows and the project list of the palette ask the disk about the copies of the project once for the pass, not once for each pane.
#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_project_reads_tests.rs"]
mod pane_project_reads_tests;
// A window test begins with none of the marks that the one before it left in the folder that the process shares (`probe::lock_window`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_marks_home_tests.rs"]
mod session_marks_home_tests;
// The head of the group of a project in the Sessions says the name and the logo that the file gives the project (b3901).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_group_name_tests.rs"]
mod session_group_name_tests;
// The line `Move to window` of the menu that a running row opens takes its agent out into a window of its own (`agent_window.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "family_window_tests.rs"]
mod family_window_tests;
// `Delete…` on a row, asked of the agent that keeps the session, and the words of the lines that are Cursio's record only (`session_agent.rs`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_agent_tests.rs"]
mod session_agent_tests;
// A key that is held repeats and a repeat is nobody's second press: an Enter held on `More sessions` lists one batch (b5259).
#[cfg(all(test, feature = "offscreen"))]
#[path = "held_key_tests.rs"]
mod held_key_tests;
// The ends and the pages of the rows, asked of the filter above them: the chord of the end of the text goes into the rows (`rows_key_from_filter`).
#[cfg(all(test, feature = "offscreen"))]
#[path = "session_filter_ends_tests.rs"]
mod session_filter_ends_tests;
// How long the window's thread is held by five thousand Sessions in the list (a tool for the tables, nothing is asserted).
#[cfg(all(test, feature = "offscreen"))]
#[path = "big_cases_sessions_tests.rs"]
mod big_cases_sessions_tests;
