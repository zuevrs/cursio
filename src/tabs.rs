//! What the row of tabs needs that has nothing to do with a window: putting
//! the tabs in a new order, naming them, and the picture of one being carried.

use crate::config::ClosedTab;
use crate::design::{self, Surface, Tone};
use crate::theme::Theme;
use crate::scale::px;
use gpui_kit::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, };
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use crate::design::{Form, Shaped};

/// The longest name a tab is given; a tab shows far less, but the name is
/// the user's.
pub const MAX_NAME: usize = 60;

/// The longest title a program may set for its pane (`clean_title`).
pub const MAX_TITLE: usize = 200;

/// Moves the item at `from` to the place `to`, the others making room.
/// Whether anything changed.
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let item = items.remove(from);
    items.insert(to, item);
    true
}

/// Where the item that was at `ix` is once the one at `from` has been moved
/// to `to`: the tab that was in front stays in front, wherever it went.
pub fn follow(ix: usize, from: usize, to: usize) -> usize {
    if ix == from {
        to
    } else if from < ix && ix <= to {
        ix - 1
    } else if to <= ix && ix < from {
        ix + 1
    } else {
        ix
    }
}

/// The colour (an index into `mark::TINTS`) of each project that has a tab
/// open. A project has the colour its folder hashes to, so it looks the same
/// from one day to the next; two open projects never share one while there
/// are colours enough, the later of them (in the order of their names) going
/// to the next one that is free.
pub fn project_tints(roots: &[&Path]) -> HashMap<PathBuf, usize> {
    let colours = crate::mark::TINTS.len();
    let mut roots: Vec<&Path> = roots.to_vec();
    roots.sort();
    roots.dedup();
    let mut taken = vec![false; colours];
    let mut tints = HashMap::new();
    for root in roots {
        if taken.iter().all(|used| *used) {
            // More projects than colours: the colours are shared.
            taken.fill(false);
        }
        let mut ix = fnv(&root.to_string_lossy()) as usize % colours;
        while taken[ix] {
            ix = (ix + 1) % colours;
        }
        taken[ix] = true;
        tints.insert(root.to_path_buf(), ix);
    }
    tints
}

/// FNV-1a: small, and the same everywhere, which is what a colour that must
/// not change needs.
fn fnv(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5_u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193))
}

/// Where a new tab of `project` goes among the tabs of these projects: after
/// the last tab of the same project, so that they stand together; at the end
/// when there is none, or when the project is not known.
pub fn place_for(projects: &[Option<&Path>], project: Option<&Path>) -> usize {
    let Some(project) = project else {
        return projects.len();
    };
    projects.iter().rposition(|other| *other == Some(project)).map_or(projects.len(), |last| last + 1)
}

/// The project a tab is grouped under: the one it was pinned to, or else the one it is in.
pub fn group_of<'a>(pinned: Option<&'a Path>, natural: Option<&'a Path>) -> Option<&'a Path> {
    pinned.or(natural)
}

/// What a tab is pinned to once it was carried onto a tab of `target`'s project. A tab that was dropped among the
/// tabs of its own project is only moved. Among those of another it is pinned to that one, so that it stays there
/// whatever its shell does: unless that is the project it is in anyway, when it is let go of, being at home. And among
/// tabs that are in no project it is let go of too: there is nothing to be pinned to.
pub fn pin_after_drop(pinned: Option<&Path>, natural: Option<&Path>, target: Option<&Path>) -> Option<PathBuf> {
    if group_of(pinned, natural) == target {
        return pinned.map(Path::to_path_buf);
    }
    match target {
        Some(target) if Some(target) != natural => Some(target.to_path_buf()),
        _ => None,
    }
}

/// What a drop on a project needs to know of a tab: whether it is pinned, whether the person put it in a section of their own (the list shows it there and not with its project), the project it is
/// grouped under (`group_of`), the project its shell is in, and the one it was kept with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing<'a> {
    pub pinned: bool,
    pub sectioned: bool,
    pub group: Option<&'a Path>,
    pub natural: Option<&'a Path>,
    pub kept: Option<&'a Path>,
}

/// What a drop on a project does to the tabs it brings in (`join_project`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Joining {
    /// The order the tabs stand in afterwards: the old place of each, in the new order (`block_order`). The order they have when nothing moves.
    pub order: Vec<usize>,
    /// The tabs that come into the project, by their old place, in the order they stand in.
    pub joined: Vec<usize>,
    /// The tabs whose link with a project changes, by their old place, and what each is kept with from then on (`pin_after_drop`).
    pub kept: Vec<(usize, Option<PathBuf>)>,
}

/// What a tab, or a block of tabs carried together (`carried`, their places), let go on a project does: the tabs that are not in that project join it, after its last tab that is not
/// pinned, together and in the order they had, and each is kept with it as a tab dropped among its rows is (`pin_after_drop`). A tab that is in it already stays where it stands, so a
/// block that holds one has the others come to it; a pinned tab stays among the pinned and takes no project from a heading, as one carried among the rest only moves. A tab that stands in
/// a section of the person's own is not with its project as far as the list shows, so it joins even its own, and leaves the section as a tab dropped among the rows of a project does.
/// None when nothing would change: that is how a heading knows it is no place for the tabs that are carried, and how the palette knows a project is no place to move a tab to.
pub fn join_project(tabs: &[Standing], carried: &[usize], project: &Path) -> Option<Joining> {
    let in_it = |tab: &Standing| tab.group == Some(project) && !tab.sectioned;
    let mut joined: Vec<usize> = carried.iter().copied().filter(|at| tabs.get(*at).is_some_and(|tab| !tab.pinned && !in_it(tab))).collect();
    joined.sort_unstable();
    joined.dedup();
    if joined.is_empty() {
        return None;
    }
    let others: Vec<usize> = (0..tabs.len()).filter(|at| !joined.contains(at)).collect();
    // With no tab of the project to stand after (it is a name that only the pinned tabs have, or none) the tabs keep their places and only take the link.
    let order = match others.iter().rposition(|at| !tabs[*at].pinned && in_it(&tabs[*at])) {
        Some(last) => block_order(tabs.len(), &joined, last + 1),
        None => (0..tabs.len()).collect(),
    };
    let kept: Vec<(usize, Option<PathBuf>)> = joined
        .iter()
        .filter_map(|at| {
            let tab = &tabs[*at];
            let pin = pin_after_drop(tab.kept, tab.natural, Some(project));
            (pin.as_deref() != tab.kept).then_some((*at, pin))
        })
        .collect();
    let moves = order.iter().enumerate().any(|(now, was)| now != *was);
    let leaves_a_section = joined.iter().any(|at| tabs[*at].sectioned);
    (moves || !kept.is_empty() || leaves_a_section).then_some(Joining { order, joined, kept })
}

/// The order the tabs of these projects would have with the tabs of each
/// project together: the projects in the order their first tab is in, the
/// tabs of one in the order they were in; a tab without a project stays
/// where it was among them. The old position of each, in the new order.
pub fn grouped_order(projects: &[Option<&Path>]) -> Vec<usize> {
    let mut order = Vec::with_capacity(projects.len());
    for (ix, project) in projects.iter().enumerate() {
        match project {
            None => order.push(ix),
            Some(project) => {
                // Only the first tab of a project brings the others along.
                if projects[..ix].contains(&Some(*project)) {
                    continue;
                }
                order.extend(
                    projects.iter().enumerate().filter(|(_, other)| **other == Some(*project)).map(|(at, _)| at),
                );
            }
        }
    }
    order
}

/// How wide the chip of the ONE tab of a strip that floats in a capsule is where the strip has the room: Rex Beta's own width of a tab (0x100688604: 240 while the tabs fit, shared down to 64 from there), so
/// that the capsule of the one tab is the long pill of its toolbar and not a chip hugging its title. The strip gives up the rest down to what the name needs (`lone_need`); the tabs of a crowd
/// keep the rule of `cell_width` and `fill_width`.
pub const LONE_WIDTH: f32 = 240.0;

/// The least a tab is wide, and the gap between two (the table's own, `design::rhythm::BETWEEN_TABS`).
pub const MIN_WIDTH: f32 = 92.0;
pub const GAP: f32 = crate::design::rhythm::BETWEEN_TABS;
/// The least a tab is wide once there are more of them than fit, so that they share the room and the strip moves (`cell_width`).
/// At 92 a tab kept two or three letters of its name beside its tile and the room of the close, so that twelve tabs of a
/// project read `cl...` and could not be told apart without resting on each; at 120 it keeps about nine. Tabs that all fit keep
/// the width their names need, which for a short name is less.
pub const CROWDED_WIDTH: f32 = 120.0;

/// How high a control of the bar is (`design::rhythm::CONTROL`, 28; build133 t3): the list of all tabs, the project's chip and the icon buttons. A tab's chip, and the chip of folded tabs,
/// is the height of its row's place (`design::top_row`: 30, or 28 in the compact look, in the bar's strip and at the foot alike; `Workspace::chip_height`), and stands on the same centre line as these do.
pub const HEIGHT: f32 = crate::design::rhythm::CONTROL;
/// The tile of a pane in a tab: the strip draws ONE for a tab (the pane in front), whole.
pub const DISC: f32 = 20.0;

/// What the list of all tabs takes of the bar when it stands by itself: the chip, with one digit in it (40 points), and the gap
/// before it (`controls::SM`, 8). A lone tab with no room is told by that chip alone, so the room it gave up is added back when the
/// room is judged (`strip_is_folded`): the pill then comes back at the width it went at, and not 48 points of window later.
pub const ALL_TABS_ROOM: f32 = 48.0;

/// Whether the strip is wide enough for a tab to be drawn: one that keeps about nine letters of its name (`CROWDED_WIDTH`, the least
/// a tab has when they are crowded, so that the strip has ONE least for a tab; a lone tab asks for more, `lone_least`, and that is `least`). Under it a tab is a pill that says `Clau...` beside
/// its tile (at 92, which is what 520 points gave a lone tab), or a piece of one cut off at the strip's edge in a seam of tone, with
/// nothing in it to read or to hit. So the strip then draws no tab, and the list of all tabs (`1 v`, `3 v`) is the way to them. A
/// room that is not known yet (nothing is laid out before the first frame) is not too small.
pub fn strip_fits_a_tab(room: f32, least: f32) -> bool {
    room <= 0.0 || room >= least
}

/// The width that the chip of a LONE tab needs to read its name whole, in design points: what the chip is made of besides its name (`chrome`: the room before its tile, the stack of cards, the
/// gap after it, the x and the room after the x) and the name, which is the tab's own words or, if those are longer, the longest name that an agent has by default (`longest`). The name of a
/// session that the agent gave is the person's, and the fade cuts it as it cuts every name; the name of the agent is ours to keep whole: at 520 points the buttons at the right of `Claude Code`
/// left it 69 points and the chip said `Claude Cod` (b4345).
pub fn lone_need(chrome: f32, title: f32, longest: f32) -> f32 {
    (chrome + title.min(longest)).ceil()
}

/// What a lone tab asks of the strip before it is drawn at all: what its chip needs (`lone_need`), and never less than the least of a tab in a crowd (`CROWDED_WIDTH`).
pub fn lone_least(chrome: f32, title: f32, longest: f32) -> f32 {
    lone_need(chrome, title, longest).max(CROWDED_WIDTH)
}

/// Whether the strip is folded to no width in this frame, judged from the room the last frame measured for it (the strip and the free
/// space after it together, in the window's own points; `factor` is the interface scale) and from whether that frame had folded it.
///
/// A strip that stands is judged by its room as it is (`strip_fits_a_tab`). A folded one has made the room look different, and the
/// two ways must be taken out, or the strip would stand and fold on every other frame for ever (the window draws again whenever
/// the room changes, and the pictures of a script never ended): it took one gap back (`gap`, the bar's `ml(-SM)`), which the
/// free space then has, and a lone tab's chip, which was not there while the tab stood, has taken `chip` of it. A folded
/// strip has been measured too, so a room of nothing is no room, and not an unknown one: it stands again only when the window has
/// the width at which it would have stood.
///
/// `gap` and `chip` are in the window's own points like `measured`, and at an interface scale that is not 100 per cent they are not
/// `controls::SM` and `ALL_TABS_ROOM`, which are design points (b382: at 140 per cent the gap is 11 and not 8, so a strip that took 8 back
/// stood and folded on every other frame for ever, in a band of 3 points; a chip that is 55 and not 48 wide, with ten tabs, does the same).
///
/// `least` is what a tab asks of the strip: `CROWDED_WIDTH`, or `lone_least` for a lone tab.
pub fn strip_is_folded(least: f32, was_folded: bool, lone: bool, measured: f32, factor: f32, gap: f32, chip: f32) -> bool {
    if !was_folded {
        return !strip_fits_a_tab(measured / factor, least);
    }
    let standing = measured - gap + if lone { chip } else { 0.0 };
    standing / factor < least
}

/// How wide each tab is when there are more of them than the row shows, so
/// that the row shows whole tabs and not a piece of one at its edge: as many
/// as fit, each of the same width, which is at least `CROWDED_WIDTH`. A row that
/// is moved a tab at a time (by going to a tab) then stands at a place
/// between two. The width is a whole number of points: the layout rounds each cell to one, and seven cells of
/// 96.57 became seven of 97, which is three points more than the row, so the last tab was cut at its edge.
/// `None` while they all fit, or when the room is not known yet.
pub fn cell_width(room: f32, count: usize) -> Option<f32> {
    if count < 2 || room < CROWDED_WIDTH {
        return None;
    }
    let needed = count as f32 * CROWDED_WIDTH + (count - 1) as f32 * GAP;
    if needed <= room {
        return None;
    }
    let shown = ((room + GAP) / (CROWDED_WIDTH + GAP)).floor().max(1.0);
    Some(((room + GAP) / shown - GAP).floor())
}

/// The most a tab is wide when the strip stretches the tabs to fill its room (`tabs_fill`, `build117` t4): what a tab with a name and a tile has
/// at most today, so that no tab is wider than it could be and its text and close button stand as they stand.
pub const FILL_MOST: f32 = 200.0;
/// What a strip that fills keeps free after its last tab, so that there is still a place in the bar to take the window by.
pub const FILL_KEEPS: f32 = 24.0;

/// How wide each of `count` tabs is when the strip stretches them to fill `room` (`tabs_fill`): all of one width, from the least a tab has in the
/// strip (`CROWDED_WIDTH`) to its most (`FILL_MOST`), a whole number of points as `cell_width` makes them, with `FILL_KEEPS` left over. `None`
/// where there is nothing to stretch: no tab, no room measured yet, or tabs that do not fit at the least, which `cell_width` shares the room
/// out to (the strip's own rule for crowded tabs is not touched).
pub fn fill_width(room: f32, count: usize) -> Option<f32> {
    let room = room - FILL_KEEPS;
    if count == 0 || room < CROWDED_WIDTH {
        return None;
    }
    let needed = count as f32 * CROWDED_WIDTH + (count - 1) as f32 * GAP;
    if needed > room {
        return None;
    }
    Some((((room + GAP) / count as f32 - GAP).floor()).clamp(CROWDED_WIDTH, FILL_MOST))
}

/// The tab that key `key` goes to (0 for ⌘1 up to 8 for ⌘9), of `shown`: the tabs in the order the keys count them. The last tab
/// answers to the highest number, as in browsers, so ⌘9 does not stop at the ninth of twelve. `Go to tab N` and the numbers that
/// `tab_numbers` shows both ask this.
pub fn tab_for_key<T: Copy>(shown: &[T], key: usize) -> Option<T> {
    if key == 8 { shown.last().copied() } else { shown.get(key).copied() }
}

/// The number each tab is shown with while ⌘ is held (`tab_numbers`, `build117` t6): the key that goes to it (`tab_for_key`), one to nine,
/// as pairs of the tab and its number. With nine tabs or fewer every tab has its place; with more, the first eight have theirs, the last tab
/// has 9, and the tabs between have none, because no key goes to them.
pub fn key_numbers<T: Copy>(shown: &[T]) -> Vec<(T, u8)> {
    let last = shown.len().saturating_sub(1);
    shown
        .iter()
        .enumerate()
        .filter_map(|(place, tab)| {
            if shown.len() <= 9 || place < 8 {
                Some((*tab, place as u8 + 1))
            } else if place == last {
                Some((*tab, 9))
            } else {
                None
            }
        })
        .collect()
}

/// `cell_width` for the room that the last frame measured for the strip (`measured`: the strip and the free space after it, in design points),
/// judged as the strip will stand once the list of all tabs beside it has taken its room (`chip`: what it takes while it stands, the gap
/// before it too, as it was measured the last time it was drawn; `ALL_TABS_ROOM` before that). `taken` is what the list took of `measured`
/// in the last frame: `chip` when it stood, and nothing when it did not.
///
/// The list stands when the strip runs over, and the strip runs over when the tabs are in cells, and the tabs are in cells when they do not
/// fit the room: what is in the bar decided the room, and the room decided what is in the bar, one frame late. Where the room with the list
/// is too small for the tabs and the room without it is not, that never settled (b382: five pinned tabs and two more, an interface at 125
/// per cent, a window about 1,100 points wide): the small room made cells, the cells ran over, the list stood, and the next room was the
/// large one, so the tabs were let be, did not run over, the list went, and the room was small again, one frame and the other for ever, and
/// the window drew itself without rest. So whether the tabs fit is judged by the room the strip has with no list (`measured` and `taken`
/// back), and where they do not fit the cells are made for what is left once the list has taken its room: the same room as before, when the
/// last frame had it, so nothing that was steady has moved. The list's room has to be what it is, not a number kept for it: with ten tabs
/// its words are a digit wider, and a room that is wrong by a point or two brings the loop back in a band of that width.
pub fn strip_cell(measured: f32, taken: f32, chip: f32, count: usize) -> Option<f32> {
    let whole = measured + taken;
    cell_width(whole, count)?;
    cell_width(whole - chip, count)
}

/// Which tabs in the strip are shown when `width` (in real points, at `scale`) cannot hold them all: the unpinned
/// tabs fold away first, the last of them first, then the pinned (or kept) ones last of all, and the current tab
/// (`front`) never. Returned in the order of the row.
pub fn shown_in_strip(pinned: &[bool], front: usize, width: f32, scale: f32) -> Vec<usize> {
    let count = pinned.len();
    let all: Vec<usize> = (0..count).collect();
    let room = width / scale.max(0.01);
    if count < 2 || room < CROWDED_WIDTH {
        return all;
    }
    let needed = count as f32 * CROWDED_WIDTH + (count - 1) as f32 * GAP;
    if needed <= room {
        return all;
    }
    let fit = (((room + GAP) / (CROWDED_WIDTH + GAP)).floor().max(1.0) as usize).min(count);
    let mut fold_away = count - fit;
    let mut kept = vec![true; count];
    for pass_pinned in [false, true] {
        for ix in (0..count).rev() {
            if fold_away == 0 {
                break;
            }
            if ix != front && pinned[ix] == pass_pinned && kept[ix] {
                kept[ix] = false;
                fold_away -= 1;
            }
        }
    }
    all.into_iter().filter(|ix| kept[*ix]).collect()
}

/// The name of a project as the label of its tabs is, and how wide that is.
pub fn label_of(name: &str) -> (String, f32) {
    const MOST: usize = 14;
    let shown: String = if name.chars().count() > MOST {
        format!("{}\u{2026}", crate::graphemes::head(name, MOST - 1))
    } else {
        name.to_string()
    };
    // The dot, the room round the word, the mark that it folds, and a letter being about so wide: a cell of the name, which a han takes two of
    // and a mark that goes on its letter none, and not a `char`.
    let width = 36.0 + unicode_width::UnicodeWidthStr::width(shown.as_str()) as f32 * 6.6;
    (shown, width)
}

/// What the strip of tabs shows: a tab, one chip for a run of the tabs of a project that is folded, or the chip after a Manager's tab that stands for its helpers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Tab(usize),
    /// The tabs (by their places) that the chip stands for, and the project they are of.
    Folded { root: PathBuf, tabs: Vec<usize> },
    /// The chip after the tab `head` of a Manager whose helpers have tabs in the strip (`strip_nest.rs`): it says how many there are and how many ask, and opens a list of them. `tabs` are the
    /// places of the helpers' tabs that stand behind it and are no chip of the row now (the quiet ones, while the line of helpers is folded). `stand` are the places of the helpers' tabs that
    /// stay in the strip: they are the next items after the chip, so that the Manager's tab, its chip and these tabs are ONE run (`family_runs`) and a helper's tab is never found among
    /// the peers of its Manager.
    Helpers { head: usize, tabs: Vec<usize>, stand: Vec<usize> },
}

/// One Manager's helpers as `with_helper_chips` takes them: the place of its tab, the places of the helpers' tabs that stand behind its chip, and the places of all the helpers' tabs in the
/// order of the strip (the ones that stay in the strip are those of them that are not behind the chip).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperChip {
    pub head: usize,
    pub behind: Vec<usize>,
    pub kids: Vec<usize>,
}

/// What the strip shows, given the project of each tab, the tab in front (which is never folded away:
/// where the keyboard is is to be seen) and which projects are folded. Tabs of a folded project that
/// stand together are one chip.
pub fn strip_items(projects: &[Option<&Path>], front: usize, is_folded: impl Fn(&Path) -> bool) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    for (ix, project) in projects.iter().enumerate() {
        match project {
            Some(root) if ix != front && is_folded(root) => {
                if let Some(Item::Folded { root: last, tabs }) = items.last_mut()
                    && last.as_path() == *root
                {
                    tabs.push(ix);
                } else {
                    items.push(Item::Folded { root: root.to_path_buf(), tabs: vec![ix] });
                }
            }
            _ => items.push(Item::Tab(ix)),
        }
    }
    items
}

/// Whether a tab is left out of a strip that shows the tabs of ONE project, the strip's scope (`workspace/strip_scope.rs`): it is of another project, or of none. A pinned
/// tab stays where it was pinned whatever its project is, and the tab in front is never left out (where the keyboard is is to be seen), which the window keeps true by
/// moving the scope to the project of the tab that comes to the front.
pub fn out_of_scope(scope: Option<&Path>, project: Option<&Path>, pinned: bool, is_front: bool) -> bool {
    scope.is_some_and(|scope| !pinned && !is_front && project != Some(scope))
}

/// `strip_items` for a strip that has a scope: with one, only the tabs of that project stand in it, each as its own tab (a scope is a look at one project, so a fold of that
/// project is not drawn in it, and the tabs of the others that are out of the scope are no chip either). `projects` is as `strip_items` takes it (a pinned tab's is none, so
/// that it is no part of any fold) and `pinned` says which tabs are pinned; without a scope this is `strip_items`.
pub fn strip_items_in(scope: Option<&Path>, projects: &[Option<&Path>], pinned: &[bool], front: usize, is_folded: impl Fn(&Path) -> bool) -> Vec<Item> {
    let Some(scope) = scope else {
        return strip_items(projects, front, is_folded);
    };
    (0..projects.len())
        .filter(|ix| !out_of_scope(Some(scope), projects[*ix], pinned.get(*ix).copied().unwrap_or(false), *ix == front))
        .map(Item::Tab)
        .collect()
}

/// Where in the strip the tab at `ix` is: the place of its own chip, or of the one that stands for it.
pub fn slot_of(items: &[Item], ix: usize) -> Option<usize> {
    items.iter().position(|item| match item {
        Item::Tab(at) => *at == ix,
        Item::Folded { tabs, .. } | Item::Helpers { tabs, .. } => tabs.contains(&ix),
    })
}

/// `items` with the chips of the helpers of Managers: for each of `nests` whose Manager has a tab of its own in the row, a chip after that tab, the tabs behind the chip taken out of the
/// row, and the helpers' tabs that stay in it brought to stand right after the chip, in the order of the strip, whatever stands between them and their Manager in the order of the tabs
/// (a helper that was started after another tab of the project would stand beside that tab, a peer of the Manager that began it). A Manager that is no tab of the row (its project is
/// folded into a chip, or the scope leaves it out) has no chip, and its helpers stand where they stood.
pub fn with_helper_chips(items: Vec<Item>, nests: &[HelperChip]) -> Vec<Item> {
    // The places that stand as a tab of their own, asked about for every helper of every nest and for every item: a strip has hundreds of tabs, so it is a set, not a scan of the items.
    let shown: HashSet<usize> = items.iter().filter_map(|item| if let Item::Tab(at) = item { Some(*at) } else { None }).collect();
    let live: Vec<&HelperChip> = nests.iter().filter(|nest| shown.contains(&nest.head)).collect();
    if live.is_empty() {
        return items;
    }
    // The helpers of each Manager that stay in the row, worked out once for each nest: not behind its chip, and tabs of this row (a pinned one or one in a folded project is no part of the line).
    let stands: Vec<Vec<usize>> =
        live.iter().map(|nest| nest.kids.iter().copied().filter(|at| *at != nest.head && !nest.behind.contains(at) && shown.contains(at)).collect()).collect();
    // The tabs that leave the row: those behind a chip, and those that stand after the chip of their Manager (below).
    let leaves: HashSet<usize> = live.iter().flat_map(|nest| nest.behind.iter().copied()).chain(stands.iter().flatten().copied()).collect();
    // The first of the nests that are live for each Manager's tab: the one that has the chip.
    let mut chip_of: HashMap<usize, usize> = HashMap::new();
    for (at, nest) in live.iter().enumerate() {
        chip_of.entry(nest.head).or_insert(at);
    }
    let mut out = Vec::with_capacity(items.len() + live.len());
    for item in &items {
        let Item::Tab(ix) = item else {
            out.push(item.clone());
            continue;
        };
        if leaves.contains(ix) {
            continue;
        }
        out.push(item.clone());
        if let Some(&at) = chip_of.get(ix) {
            let nest = live[at];
            let behind: Vec<usize> = nest.behind.iter().copied().filter(|at| *at != nest.head && shown.contains(at)).collect();
            let stand = stands[at].clone();
            out.push(Item::Helpers { head: nest.head, tabs: behind, stand: stand.clone() });
            out.extend(stand.into_iter().map(Item::Tab));
        }
    }
    out
}

/// The runs of the strip that are one family: for each chip of helpers, the place among `items` of its Manager's tab (just before it) and of the last of the helpers' tabs that stand after it,
/// as `(first, last)`. A Manager and its chip alone are a run of two.
pub fn family_runs(items: &[Item]) -> Vec<(usize, usize)> {
    items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            Item::Helpers { stand, .. } if at > 0 => Some((at - 1, at + stand.len())),
            _ => None,
        })
        .collect()
}

/// The tab that going `delta` tabs on from `from` comes to, round the row, the ones that are folded away
/// not counted: a chip of folded tabs is a place to click, not one to step through.
pub fn step(shown: &[bool], from: usize, delta: isize) -> usize {
    let count = shown.len() as isize;
    if count == 0 || delta == 0 {
        return from;
    }
    let (way, mut left, mut guard) = (delta.signum(), delta.abs(), count);
    let mut ix = from as isize;
    while left > 0 && guard > 0 {
        ix = (ix + way).rem_euclid(count);
        guard -= 1;
        if shown[ix as usize] {
            left -= 1;
        }
    }
    ix as usize
}

/// What was typed as the name of a tab, tidied: one line, no run of blanks,
/// not too long: a name over `MAX_NAME` is cut and ends with an ellipsis, so
/// that the cut says it is one and does not pass for the end of a word. A name
/// with nothing in it means "no name": the tab goes back to showing what is
/// running in it.
pub fn clean_name(typed: &str) -> Option<String> {
    tidy(typed, MAX_NAME)
}

/// What a field that renames a tab shows while it is empty, when there was a name in it (the person cleared it, or has not typed yet and the label
/// that stood there is still to be replaced): what an empty name does, which is what `clean_name` says, so the words are true wherever the field is
/// kept (the tab's own, the menu of the rail, the card of the sessions). Rex: "Leave the name empty to restore the default." It is as short as it
/// can be and still be a sentence, since a tab of the strip is not wide and a hint that is cut at its edge says less than none.
pub const TAB_NAME_CLEARED: &str = tr_const!("Empty: automatic name");
/// The same for a session in the card of the sessions: with no name given it is called by its own title (what the agent calls it).
pub const SESSION_NAME_CLEARED: &str = tr_const!("Empty: its own title");
/// What a field that renames a tab shows while it is empty and there was no name in it to take away: what the field is for.
pub const TAB_NAME_ASKED: &str = tr_const!("Name this tab");

/// The hint of a field that renames a tab: what an empty name does where a name was (or a label is) there to be cleared, and what the field is for
/// where nothing was.
pub fn tab_name_hint(something_was_there: bool) -> &'static str {
    if something_was_there { tr!(TAB_NAME_CLEARED) } else { tr!(TAB_NAME_ASKED) }
}

/// What a program set as the title of its pane, tidied as a name is, but let run to `MAX_TITLE`: a pane's head and the palette have
/// room for far more than a tab has, and the cut is there to keep a title of a megabyte out of every frame, not to shorten a real one.
pub fn clean_title(title: &str) -> Option<String> {
    tidy(title, MAX_TITLE)
}

/// Whether a title is only what an agent says of every session it runs, and so no name for this one: its mark or a spinner in front, its own name, the
/// folder it is in, and the dashes and bars that join them. Confirmed against the screens that `vendors/real_screens` recorded: omp's `π > zuevrs` (and
/// `π >` before it knows the folder, `π ⠋ zuevrs` at work), Claude Code's `✳ Claude Code` (`◐ Claude Code` at work), Codex's folder (`⠸ zuevrs` at work),
/// OpenCode's `OpenCode`; what is a name is `✳ PONG reply test`, `Reply with PONG | zuevrs` and `OC | PONG reply test`. A pane that wore a name through a
/// switch of its form keeps it until a title comes that is not of this shape (`Terminal::heading`, build225 item 3).
pub fn is_default_title(title: &str, folder: Option<&str>) -> bool {
    let Some(title) = clean_title(title) else {
        return true;
    };
    let words: Vec<&str> = title.split(' ').filter(|word| !is_ornament(word)).collect();
    if words.is_empty() {
        return true;
    }
    let said = words.join(" ").to_lowercase();
    let is = |name: &str| said == name.trim().to_lowercase();
    // A program that titles itself by its folder says the name that the folder has on the disk, and for a folder that was made for a Thread with no project that is a date and an id, which no person gave
    // (the tab says the folder in two words: `thread_scratch::display_name`).
    folder.is_some_and(is)
        || crate::thread_scratch::made_of(&said).is_some()
        || crate::vendors::all().iter().map(|vendor| vendor.spec()).any(|card| {
            [card.key, card.display_name, card.chip_label, card.tui_binary].into_iter().chain(card.binaries.iter().copied()).chain(card.aliases.iter().copied()).any(is)
        })
}

/// A word of a title that is no word of a name: a bar, a dash or an arrow, a spinner or a sign (nothing in it that a person reads), and a mark of one
/// character (omp's `π`, Claude Code's `✳`); a letter or a digit of its own is a word.
fn is_ornament(word: &str) -> bool {
    !word.chars().any(char::is_alphanumeric) || (word.chars().count() == 1 && !word.is_ascii())
}

/// Whether a title is nothing but the path of a program on Windows (`C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe`): the console of a pane says that
/// as its title from the moment its program starts until the program says one of its own, so it is what the shell is and no name for the pane (a tab called
/// by it was cut at `C:\windows\System32\Win`). A drive or a share first, then the folders, then a file that ends in `.exe` and nothing after it; a title that
/// has more than the path in it (`C:\windows\system32\cmd.exe - npm run dev`), a folder, or the bare name of a program is a title. Windows keeps such a title and
/// calls the pane by the name of its program (`os_shell::profile`), so only the other systems ask.
#[cfg(not(windows))]
pub fn is_program_path(title: &str) -> bool {
    let title = title.trim();
    let bytes = title.as_bytes();
    let drive = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    let share = title.starts_with("\\\\");
    if !(drive || share) || title.chars().any(char::is_control) {
        return false;
    }
    let file = title.rsplit(['\\', '/']).next().unwrap_or("");
    file.len() > ".exe".len() && file.get(file.len() - ".exe".len()..).is_some_and(|ending| ending.eq_ignore_ascii_case(".exe"))
}

fn tidy(text: &str, longest: usize) -> Option<String> {
    // What is not for the eye (a zero-width mark, one that turns the text round) is no part of a name that is read, and a word that was only
    // that is no word: it goes before the blanks are counted, or the blanks on both sides of it would stay as two. A joiner between two letters
    // or two emoji is not of it: it is what makes a family one picture and keeps the half-space of a Persian word (`graphemes::without_unseen_keeping_joiners`).
    let seen = crate::graphemes::without_unseen_keeping_joiners(text);
    let line: Vec<&str> = seen
        .split(|ch: char| ch.is_whitespace() || ch.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let name = line.join(" ");
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    if name.chars().count() <= longest {
        return Some(name.to_string());
    }
    let head = crate::graphemes::head(name, longest - 1);
    Some(format!("{}\u{2026}", head.trim_end()))
}

/// Which of these tab names are also another tab's. A tab says its folder after its name only then: with no twin the name
/// is the one title, and the folder is a line of words the strip does not need. A letter written as one character and the same
/// letter written as a letter and its mark are one letter (`fold::form`), so two tabs that look alike are twins.
pub fn shared_names(names: &[&str]) -> Vec<bool> {
    let forms: Vec<_> = names.iter().map(|name| crate::fold::form(name)).collect();
    forms.iter().map(|name| forms.iter().filter(|other| *other == name).count() > 1).collect()
}

/// `text` trimmed when it has at least one visible character in it.
pub fn non_empty(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

/// The first of `candidates` that has non-whitespace characters in it, trimmed, or `fallback` when none does.
pub fn first_non_empty<'a, I>(candidates: I, fallback: &str) -> String
where
    I: IntoIterator<Item = Option<&'a str>>,
{
    candidates
        .into_iter()
        .find_map(non_empty)
        .unwrap_or_else(|| fallback.trim())
        .to_string()
}

/// What a tab says of itself, as its name and, after it, where it is: the name a person gave it, which is all it says, or,
/// with none (or one that has nothing in it), what runs in it and the folder it is in, as they are.
pub fn title_of(given: Option<&str>, running: (String, Option<String>)) -> (String, Option<String>) {
    let folder = non_empty(running.1.as_deref()).map(str::to_string);
    match non_empty(given) {
        Some(name) => (name.to_string(), None),
        None => {
            let title = first_non_empty([Some(running.0.as_str()), folder.as_deref()], "shell");
            let folder = folder.filter(|folder| *folder != title);
            (title, folder)
        }
    }
}

/// What the strip knows of one tab when it chooses the words for it.
#[derive(Clone, Copy, Debug)]
pub struct Wording<'a> {
    /// The name `tab_label` gives the tab: the one it was given, or what runs in it.
    pub title: &'a str,
    /// A person named it (a Task's name, a rename): that name is the tab's own, and nothing is said in its place.
    pub named: bool,
    /// The folder it is in, when its name does not already say so.
    pub folder: Option<&'a str>,
    /// What its agent was asked to do, when it has an agent that has said.
    pub task: Option<&'a str>,
}

/// The words the strip says for each tab: a title and, after it in a quiet colour, where the tab is.
///
/// A tab whose name no other tab has says that name alone: the folder is a line the strip has no room for. Tabs that are called
/// alike have to be told apart with the little a tab is wide, so each says the one thing that does it:
/// - a tab nobody named, whose agent has a task, says the task (twelve agents in one project are twelve `claude` in one
///   folder, and what each is for is what sets them apart);
/// - another says its folder, but only when the tabs called like it are not all in that one: a folder that every one of them
///   has is width spent on nothing, and the name gets it;
/// - when two tabs still share their title and folder (or have no folder), the second and later ones add `· 2`, `· 3`… in the
///   same quiet text after the title (or after the folder when across folders).
pub fn strip_words(tabs: &[Wording]) -> Vec<(String, Option<String>)> {
    let titles: Vec<&str> = tabs.iter().map(|tab| tab.title).collect();
    let twins = shared_names(&titles);
    let primary: Vec<(String, Option<&str>)> = tabs
        .iter()
        .enumerate()
        .map(|(ix, tab)| {
            if !twins[ix] {
                return (tab.title.to_string(), None);
            }
            if let Some(task) = tab.task.filter(|_| !tab.named).and_then(clean_name) {
                return (task, None);
            }
            (tab.title.to_string(), tab.folder)
        })
        .collect();
    let primary_titles: Vec<&str> = primary.iter().map(|(title, _)| title.as_str()).collect();
    let still_twins = shared_names(&primary_titles);
    // The title and the folder of each as they look, a letter written either way being one letter (as `shared_names` has it).
    let looks: Vec<_> = primary.iter().map(|(title, folder)| (crate::fold::form(title), folder.map(crate::fold::form))).collect();
    let mut seen: Vec<(&(_, _), usize)> = Vec::new();
    primary
        .iter()
        .enumerate()
        .map(|(ix, (title, folder))| {
            if !still_twins[ix] {
                return (title.clone(), None);
            }
            let elsewhere = looks.iter().enumerate().any(|(at, other)| at != ix && other.0 == looks[ix].0 && other.1 != looks[ix].1);
            let nth = match seen.iter_mut().find(|(way, _)| **way == looks[ix]) {
                Some((_, count)) => {
                    *count += 1;
                    *count
                }
                None => {
                    seen.push((&looks[ix], 1));
                    1
                }
            };
            let place = match (folder.filter(|_| elsewhere), nth) {
                (Some(folder), 1) => Some(folder.to_string()),
                (Some(folder), n) => Some(format!("{folder} \u{b7} {n}")),
                (None, 1) => None,
                (None, n) => Some(format!("\u{b7} {n}")),
            };
            (title.clone(), place)
        })
        .collect()
}

/// What a card of the Board calls a tab from the `(title, place)` that `strip_words`
/// gave it: the title, and when two tabs in the same folder share that title, the `· 2` that tells the second one from the first
/// (a folder name is left to the card's foot, which already names the project when more than one is open).
pub fn title_for_card((title, place): (String, Option<String>)) -> String {
    let Some(place) = place else {
        return title;
    };
    if place.starts_with("\u{b7} ") {
        format!("{title} {place}")
    } else if let Some((_, nth)) = place.rsplit_once(" \u{b7} ") {
        format!("{title} \u{b7} {nth}")
    } else {
        title
    }
}

/// What a row of the sidebar says after its title when another row has that title: the folder its tab is in, else the name of
/// its project. Never the title over again: a shell is named after its folder, and `alpha alpha` is one word said twice (the
/// words are compared without the blanks round them, without their case and with a letter written either way as one letter).
pub fn place_after(title: &str, folder: Option<&str>, project: Option<&str>) -> Option<String> {
    let own = crate::fold::lower(title.trim());
    [folder, project].into_iter().filter_map(non_empty).find(|place| crate::fold::lower(place) != own).map(str::to_string)
}

/// The offset to give a scrolled list so that one of its rows is seen whole, or `None` when it is seen whole already and
/// nothing is to be moved.
///
/// `row_top` and `viewport_top` are where the row and the window of the list are now, from one origin and in one unit; `current`
/// is the list's offset now (0 at its top, below 0 the further it is scrolled, as the framework counts it). The least move is
/// made: a row above the window comes in at its top edge, one under it at its bottom edge, and a row taller than the window
/// stands at the top edge, where it is read from. The list's own end is not known here: the framework keeps the offset in it.
pub fn scroll_to_show(row_top: f32, row_height: f32, viewport_top: f32, viewport_height: f32, current: f32) -> Option<f32> {
    if viewport_height <= 0.0 {
        return None;
    }
    let (row_bottom, viewport_bottom) = (row_top + row_height, viewport_top + viewport_height);
    if row_top >= viewport_top && row_bottom <= viewport_bottom {
        return None;
    }
    let moved = if row_top < viewport_top || row_height >= viewport_height { viewport_top - row_top } else { viewport_bottom - row_bottom };
    Some((current + moved).min(0.0))
}

/// How far from either end of the strip a tab that is carried begins to scroll it, in points: the last 36 of it (`edge_zone` takes a third of a strip that is narrower than 108).
pub const EDGE_ZONE: f32 = 36.0;

/// How fast a carried tab scrolls the strip with the pointer at its very end, in points a second; the nearer the end the faster, and none outside the zone.
pub const EDGE_SPEED: f32 = 480.0;

/// How wide the zone at each end of a strip `width` points wide is: `EDGE_ZONE`, or a third of the strip where that is less, so that the two zones never meet.
pub fn edge_zone(width: f32) -> f32 {
    EDGE_ZONE.min(width / 3.0).max(0.0)
}

/// How fast a carried tab scrolls the strip, in points a second, with the pointer `distance` points from the end that it is near (a pointer past the end is at a distance below
/// nothing), where the zone of that end is `zone` wide: none outside the zone, `EDGE_SPEED` at the end and past it, and a straight line between, so the speed is the nearness.
pub fn edge_speed(distance: f32, zone: f32) -> f32 {
    if zone <= 0.0 || distance >= zone {
        return 0.0;
    }
    EDGE_SPEED * (1.0 - distance.max(0.0) / zone)
}

/// What a carried tab asks of a strip that spans `left..right` (points, from one origin) with the pointer at `x`: how fast to scroll it, in points a second, negative toward the start of
/// the strip and positive toward its end, none where the pointer is not in the zone of either end (`edge_zone`, `edge_speed`).
pub fn edge_pull(x: f32, left: f32, right: f32) -> f32 {
    let zone = edge_zone(right - left);
    edge_speed(right - x, zone) - edge_speed(x - left, zone)
}

/// Where a strip that is `offset` points from its start (0 at the start, up to `most` at the end) is after it was scrolled `speed` points a second (`edge_pull`) for `seconds`.
pub fn pulled_offset(offset: f32, speed: f32, seconds: f32, most: f32) -> f32 {
    (offset + speed * seconds).clamp(0.0, most.max(0.0))
}

// ---- a pane carried to a row of tabs -------------------------------------------------------------------------

/// What the pointer is over while a pane is carried along a row of tabs, the chips of the strip or the rows of the list: a tab (`On`, which a pane may join, as a drop on it always did) or a
/// place between tabs (`At`: the number of the tab that the new tab would stand before, so `0` before the first and the number of tabs after the last).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneDrop {
    On(usize),
    At(usize),
}

/// Where the pointer is along a row of tabs. `spans` is where each tab stands along the row, from its start to its end, in the order of the row; `pointer` is along it too, in the same
/// unit (x for the strip, y for the list). A pointer on a tab is `On` it; before the first tab, between two (the gap that the row leaves, or the room that it holds open) and after the
/// last it is `At` the place there. One answer for both rows, which the line of the strip and the gap of the list are drawn from and the drop is made from.
pub fn pane_drop(pointer: f32, spans: &[(f32, f32)]) -> PaneDrop {
    for (ix, &(start, end)) in spans.iter().enumerate() {
        if pointer < start {
            return PaneDrop::At(ix);
        }
        if pointer < end {
            return PaneDrop::On(ix);
        }
    }
    PaneDrop::At(spans.len())
}

// ---- pinned tabs ------------------------------------------------------------------------------------------

/// How wide a pinned tab is in the strip: the tile of its agent and the place of its pin, and no name (the name is in its tooltip). 8 before the tile
/// (20), 4 after it, the pin's face (16) and 4 after that (all of the ladder in `design.rs`): 52, so that the middle of the chip is on the tile and the
/// pin's box, which is found in 24 points, begins where the tile ends and ends at the chip's edge. The pin itself is drawn under the pointer only, and at rest on the tab in front
/// (`bar::pin_at_rest`), so at rest the chip is the tile (`build133`, t2; it was 44, with the pin always drawn and a fan that did not fit).
pub const PINNED_WIDTH: f32 = 52.0;

/// How wide the compact chip of a pinned tab is when its marks are `marks` wide (`build147`, t2): what `PINNED_WIDTH` is round a tile of `DISC`, 32 points (8
/// before the marks, 4 after them, the pin's face of 16 and 4 after that), and the marks. One tile is 20 and the chip 52 as it was; a card of the stack is 24 wide
/// and a stack of three cards 34, so the chip grows to 56, 61 or 66 and never cuts a card, and the middle of a chip of one card is still on the card.
pub fn pinned_width(marks: f32) -> f32 {
    PINNED_WIDTH - DISC + marks
}

/// How many tabs at the start of the row are pinned. The pinned tabs stand first, so they are counted up to the
/// first that is not.
pub fn pinned_count(pinned: &[bool]) -> usize {
    pinned.iter().take_while(|pinned| **pinned).count()
}

/// The tabs with the pinned ones in front, each kind in the order it was in: the old place of each, in the new order.
/// For a layout that was written by another version or by hand, in which they do not stand so.
pub fn pinned_first(pinned: &[bool]) -> Vec<usize> {
    let (front, rest): (Vec<usize>, Vec<usize>) = (0..pinned.len()).partition(|ix| pinned[*ix]);
    front.into_iter().chain(rest).collect()
}

/// Where the tab at `ix` goes when it is pinned: after the last of the pinned (the place it is moved to, as
/// `move_item` has it). One that is pinned stays.
pub fn place_pinned(pinned: &[bool], ix: usize) -> usize {
    let front = pinned_count(pinned);
    if ix < front { ix } else { front }
}

/// Where the tab at `ix` goes when it is unpinned: first of those that are not pinned. One that is not pinned stays.
pub fn place_unpinned(pinned: &[bool], ix: usize) -> usize {
    let front = pinned_count(pinned);
    if ix < front { front - 1 } else { ix }
}

/// Where a tab carried from `from` to `to` comes to: a pinned tab stays among the pinned, one that is not among the rest.
pub fn clamp_move(pinned: &[bool], from: usize, to: usize) -> usize {
    let front = pinned_count(pinned);
    let to = if from < front { to.min(front.saturating_sub(1)) } else { to.max(front) };
    to.min(pinned.len().saturating_sub(1))
}

/// Whether the tab at `ix` can be moved `step` places along the strip (-1 left, 1 right): there is a place there, and it is one that the tab may go to (a pinned tab stays among the pinned
/// and one that is not among the rest, `clamp_move`), so that the move changes something. The first tab has no left, the last has no right, and the first of the rest has none past the pinned.
pub fn can_step(pinned: &[bool], ix: usize, step: isize) -> bool {
    ix.checked_add_signed(step).filter(|to| *to < pinned.len()).is_some_and(|to| clamp_move(pinned, ix, to) != ix)
}

/// How many of the tabs that are not in `block` (the places of the tabs carried together) stand before the boundary `boundary`: the line between the tab at `boundary - 1`
/// and the one at `boundary`, which is 0 before the first tab and the number of tabs after the last.
pub fn others_before(block: &[usize], boundary: usize) -> usize {
    boundary - block.iter().filter(|ix| **ix < boundary).count()
}

/// Where a block of tabs lands when it is let go at the boundary `boundary` (`others_before`): how many of the tabs that stay stand before it. The block is all of one kind (a
/// pinned tab is carried with the pinned ones that are chosen, and any other with the rest), so it stays among its kind as one tab does (`clamp_move`): a block of pinned tabs
/// lands after the last pinned tab that stays at the latest, and one of the rest after it at the earliest.
pub fn block_at(pinned: &[bool], block: &[usize], boundary: usize) -> usize {
    let at = others_before(block, boundary);
    let fixed = pinned.iter().enumerate().filter(|(ix, pinned)| **pinned && !block.contains(ix)).count();
    if block.first().is_some_and(|first| pinned.get(*first).copied().unwrap_or(false)) { at.min(fixed) } else { at.max(fixed) }
}

/// The order of `len` tabs once the block (their places, in any order) stands after `at` of the others: the old place of each tab, in the new order. The block keeps the
/// order that its tabs had, and so do the others.
pub fn block_order(len: usize, block: &[usize], at: usize) -> Vec<usize> {
    let mut block: Vec<usize> = block.iter().copied().filter(|ix| *ix < len).collect();
    block.sort_unstable();
    block.dedup();
    let others: Vec<usize> = (0..len).filter(|ix| !block.contains(ix)).collect();
    let at = at.min(others.len());
    others[..at].iter().chain(block.iter()).chain(others[at..].iter()).copied().collect()
}

/// Where a new tab of `project` goes: after the last tab of that project among those that are not pinned. The pinned
/// are the first of the row and no new tab is put among them.
pub fn place_new(pinned: &[bool], projects: &[Option<&Path>], project: Option<&Path>) -> usize {
    let front = pinned_count(pinned).min(projects.len());
    front + place_for(&projects[front..], project)
}

/// The order "Group Tabs by Project" gives: the tabs of one project together within the pinned tabs and within the
/// rest, and the two never mixed. The old place of each, in the new order.
pub fn grouped_order_pinned(pinned: &[bool], projects: &[Option<&Path>]) -> Vec<usize> {
    let front = pinned_first(pinned);
    let (pinned_ones, rest) = front.split_at(pinned.iter().filter(|pinned| **pinned).count());
    let together = |part: &[usize]| -> Vec<usize> {
        let of_each: Vec<Option<&Path>> = part.iter().map(|ix| projects[*ix]).collect();
        grouped_order(&of_each).into_iter().map(|at| part[at]).collect()
    };
    together(pinned_ones).into_iter().chain(together(rest)).collect()
}

/// The tabs that "Close Other Tabs" (all) or "Close Tabs to the Right" (`after_only`) close: of the tabs as they
/// stand in `order` (their places), not the one that is kept, not the pinned ones, and for the second only those
/// that stand after it.
pub fn to_close(order: &[usize], pinned: &[bool], keep: usize, after_only: bool) -> Vec<usize> {
    let kept_at = order.iter().position(|ix| *ix == keep);
    order
        .iter()
        .enumerate()
        .filter(|(at, ix)| **ix != keep && !pinned[**ix] && (!after_only || kept_at.is_some_and(|kept| *at > kept)))
        .map(|(_, ix)| *ix)
        .collect()
}

// ---- closed tabs ------------------------------------------------------------------------------------------

/// How many closed tabs are kept to be brought back.
pub const CLOSED_KEPT: usize = 10;

/// Adds a tab that was closed to those kept: the latest first, no more than `CLOSED_KEPT` of them.
pub fn remember(stack: &mut Vec<ClosedTab>, closed: ClosedTab) {
    stack.insert(0, closed);
    stack.truncate(CLOSED_KEPT);
}

/// The tabs that "close the tabs of this project" closes: those grouped under `root`, but not the pinned ones (they are
/// left, as "Close Other Tabs" leaves them).
pub fn of_project(groups: &[Option<&Path>], pinned: &[bool], root: &Path) -> Vec<usize> {
    groups
        .iter()
        .zip(pinned)
        .enumerate()
        .filter(|(_, (group, pin))| **group == Some(root) && !**pin)
        .map(|(ix, _)| ix)
        .collect()
}

/// What the tooltip of a folded chip says: the names of its tabs, or, when an agent in them asks something of the user, is
/// working or stopped with an error, how many of each (`2 working`: an agent works, and the table says the word, `words_running`).
pub fn fold_tip(names: &[String], asking: usize, working: usize, failed: usize) -> String {
    if asking + working + failed == 0 {
        return names.join(", ");
    }
    let mut said = vec![tr_n!(names.len(), "{n} tabs", "{n} tabs")];
    if asking > 0 {
        said.push(tr_n!(asking, "{n} ask something of you", "{n} ask something of you"));
    }
    if working > 0 {
        said.push(crate::words_running::AGENTS_WORKING.count(working));
    }
    if failed > 0 {
        said.push(tr_n!(failed, "{n} stopped with an error", "{n} stopped with an error"));
    }
    said.join(", ")
}

/// What a closed tab is listed as: what it said of itself, and where and how bringing it back does it.
pub fn closed_line(closed: &ClosedTab, home: Option<&Path>) -> (String, String) {
    let back = if closed.silent && closed.chat && closed.session.is_some() {
        tr!("a new Thread")
    } else if closed.session.is_some() {
        tr!("goes back to its session")
    } else {
        tr!("a new shell")
    };
    let place = closed.cwd.as_deref().map(|cwd| crate::projects::shown(Path::new(cwd), home));
    let mut detail = place.map(|place| format!("{place}, ")).unwrap_or_default();
    detail.push_str(back);
    (closed.title.clone(), detail)
}

// ---- closing --------------------------------------------------------------------------------------------

/// How long a tab that was closed takes to be gone from the strip or the list: it is gone from the row at once, and this is
/// only how long its picture stays while it narrows.
pub const CLOSING: std::time::Duration = std::time::Duration::from_millis(160);

/// How much of its size a closing tab has left, and how clear it is, when `done` of `CLOSING` has gone by: it narrows
/// quickly and fades faster, so that the words are gone before the chip is.
pub fn closing_look(done: f32) -> (f32, f32) {
    let left = 1.0 - crate::widgets::settle(done);
    (left, left * left)
}

/// Whether a tab that was closed `ago` ago is still on its way out.
pub fn is_closing(ago: std::time::Duration) -> bool {
    ago < CLOSING
}

/// A tab being carried to another place in the row.
#[derive(Clone)]
pub struct DraggedTab {
    pub id: u64,
    /// Where it was picked up.
    pub from: usize,
    pub label: SharedString,
}

/// What follows the pointer while a tab is carried.
pub struct TabGhost {
    label: SharedString,
    theme: Theme,
    height: f32,
    /// What holds it with the row it was taken from, when it is held (`held_in`).
    hold: Option<Hold>,
    /// The picture of a chip of the strip (`of_chip`): it is never tilted, a card that is carried down a list is (`lean`).
    chip: bool,
    /// How the card leans while it is carried (b3345).
    tilt: lean::Tilt,
    /// Whether the tab would be torn out into a window of its own where the pointer is (`Workspace::tear_aim` tells it in every move): while it would be, what follows the pointer is the picture of
    /// that window and not the chip (`tear`).
    tears: Option<std::rc::Rc<std::cell::Cell<bool>>>,
    /// How far the picture of that window has grown from the chip.
    growth: tear::Torn,
}

/// How a ghost is held with its row (`band`): what says the row's box in this frame, where in the chip the pointer took it, and how big the ghost was drawn in the frame before, which its far
/// edge is held by.
struct Hold {
    reach: Box<dyn Fn() -> Option<band::Reach>>,
    grab: (f32, f32),
    size: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
}

impl Hold {
    /// How far the band moves the ghost from where the pointer has it, across and down, in design points: the ghost is put at the pointer less where the chip was taken.
    fn shift(&self, pointer: gpui_kit::Point<gpui_kit::Pixels>) -> (f32, f32) {
        // A row that has no box in this frame (it is not drawn) holds nothing: the ghost is free in it.
        let Some(reach) = (self.reach)() else { return (0.0, 0.0) };
        let want = (f32::from(pointer.x) - self.grab.0, f32::from(pointer.y) - self.grab.1);
        let at = reach.hold(want, self.size.get());
        (crate::scale::design(at.0 - want.0), crate::scale::design(at.1 - want.1))
    }
}

impl TabGhost {
    pub fn new(label: SharedString, theme: Theme) -> Self {
        TabGhost { label, theme, height: HEIGHT, hold: None, chip: false, tilt: lean::Tilt::default(), tears: None, growth: tear::Torn::default() }
    }

    /// The picture of a chip that is `height` high, as the strip's chips are where the strip stands (`Workspace::chip_height`): what is carried is as tall as what was picked up.
    pub fn of_chip(mut self, height: f32) -> Self {
        self.height = height;
        self.chip = true;
        self
    }

    /// The picture of a chip that stays with the strip it was taken from (`band`, b3337): `reach` says the strip's box in the window's own points and is asked in every frame, so that the strip that
    /// holds the chip is the strip as it is while the chip is carried (a window that is made narrower in between has the chip held with the narrower strip), and `grab` is where in the chip the
    /// pointer took it, in the same points. Where `reach` says none (a strip that is not drawn) the ghost is free, as it always was.
    pub fn held_in(mut self, reach: impl Fn() -> Option<band::Reach> + 'static, grab: gpui_kit::Point<gpui_kit::Pixels>) -> Self {
        self.hold = Some(Hold { reach: Box::new(reach), grab: (f32::from(grab.x), f32::from(grab.y)), size: Default::default() });
        self
    }

    /// The tab can be torn out into a window of its own: while `torn` says it would be, where the pointer is, the picture is that window's (`tear`).
    pub fn tearing(mut self, torn: std::rc::Rc<std::cell::Cell<bool>>) -> Self {
        self.tears = Some(torn);
        self
    }

    /// The picture of the window that the tab would become, while it would be torn out where the pointer is: where it would not any more the picture shrinks back into the chip (`tear::MORPH`) and
    /// there is none, and the next time it would be torn it grows from the chip again.
    fn torn_picture(&mut self, window: &mut Window) -> Option<gpui_kit::AnyElement> {
        let torn = self.tears.as_ref().is_some_and(|torn| torn.get());
        let grown = self.growth.grown(torn, window)?;
        let (grab, drawn) = self.hold.as_ref().map_or(((0.0, 0.0), (0.0, 0.0)), |hold| (hold.grab, hold.size.get()));
        let chip = tear::Chip { size: (if drawn.0 > 0.0 { crate::scale::design(drawn.0) } else { 80.0 }, self.height), corner: design::capsule_corner(self.height) };
        let view = window.viewport_size();
        let size = tear::picture_size((crate::scale::design(f32::from(view.width)), crate::scale::design(f32::from(view.height))));
        Some(tear::picture(self.label.clone(), &self.theme, chip, size, grown, (crate::scale::design(grab.0), crate::scale::design(grab.1))))
    }
}

impl Render for TabGhost {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(picture) = self.torn_picture(window) {
            return picture;
        }
        let theme = self.theme;
        // Where the band puts the chip is where it stands, and the pointer may be a long way from it.
        let (across, down) = self.hold.as_ref().map_or((0.0, 0.0), |hold| hold.shift(window.mouse_position()));
        // Lifted: a tone above the bar, 2 points of rise and a shadow under it, and no line round it. It is the chip, so it has the
        // chip's corner.
        let ghost = div()
            .relative()
            .top(px(-2.0 + down))
            .left(px(across))
            .h(px(self.height))
            .px(px(12.0))
            .max_w(px(200.0))
            .flex()
            .items_center()
            .text_size(px(13.0))
            .text_color(theme.text)
            .whitespace_nowrap();
        // A card that is carried down a list leans (b3345, `lean`): the box is the same, and the plate and the words are painted turned about the point it is held at. A chip of the strip does not.
        let leaning = if self.chip || self.hold.is_some() { None } else { self.tilt.lean(window) };
        let ghost = match leaning {
            Some((degrees, pivot)) => ghost
                .child(lean::plate(lean::Plate::capsule(&theme, Tone::Floating, self.height), degrees, pivot, self.tilt.seen()))
                .child(div().min_w_0().text_ellipsis().child(lean::Leaning::new(self.label.clone(), degrees, pivot))),
            None => ghost
                .shaped(Form::Press)
                .tone(&theme, Tone::Floating)
                .overflow_hidden()
                .child(self.label.clone()),
        };
        // A held ghost is told its own size by the frame before (the box that its canvas has), which is what its far edge is held by; a free one has no use for it.
        let ghost = match &self.hold {
            Some(hold) => {
                let size = hold.size.clone();
                ghost.child(
                    gpui_kit::canvas(move |bounds, _, _| size.set((f32::from(bounds.size.width), f32::from(bounds.size.height))), |_, _, _, _| {}).absolute().size_full(),
                )
            }
            None => ghost,
        };
        // What a script reads of the carried chip: where it is drawn, which is where the band holds it.
        crate::probe::named(ghost, || "tab-ghost".to_string()).into_any_element()
    }
}

/// The rubber band that holds a carried chip with its row (b3337).
pub mod band;
/// The lean of a row that is carried down the list at the side: the arithmetic of the angle and the state of one carry (b3345).
pub mod sway;
/// What leans in a carried card: its plate and its words painted turned by the angle that `sway` gives (b3345).
pub mod lean;
/// A tab torn out into a window of its own: how far the pointer must be, the picture of the window while the tab is carried, and where the window goes.
pub mod tear;

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod strip_loop_tests;
// What is a name and what every session of an agent says in its title (build225 item 3).
#[cfg(test)]
mod default_title_tests;
#[cfg(test)]
mod helper_chip_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_moves_and_the_others_make_room() {
        let mut tabs = vec!['a', 'b', 'c', 'd'];
        assert!(move_item(&mut tabs, 0, 2));
        assert_eq!(tabs, ['b', 'c', 'a', 'd']);
        assert!(move_item(&mut tabs, 3, 0));
        assert_eq!(tabs, ['d', 'b', 'c', 'a']);
        // Nothing to do, or nowhere to go.
        assert!(!move_item(&mut tabs, 1, 1));
        assert!(!move_item(&mut tabs, 1, 4));
        assert!(!move_item(&mut tabs, 9, 0));
        assert_eq!(tabs, ['d', 'b', 'c', 'a']);
    }

    #[test]
    fn the_tab_in_front_stays_in_front_wherever_things_go() {
        for count in 1..=7_usize {
            for from in 0..count {
                for to in 0..count {
                    for ix in 0..count {
                        let mut tabs: Vec<usize> = (0..count).collect();
                        move_item(&mut tabs, from, to);
                        let now = follow(ix, from, to);
                        assert_eq!(
                            tabs[now], ix,
                            "{count} tabs, {from} moved to {to}, was at {ix}"
                        );
                    }
                }
            }
        }
    }

    fn paths<'a>(names: &'a [&'a str]) -> Vec<Option<&'a Path>> {
        names.iter().map(|name| (!name.is_empty()).then(|| Path::new(*name))).collect()
    }

    #[test]
    fn a_project_keeps_its_colour_and_open_projects_do_not_share_one() {
        let roots = ["/w/cursio", "/w/side-dock", "/w/site", "/w/notes", "/w/api"];
        let all: Vec<&Path> = roots.iter().map(Path::new).collect();
        let tints = project_tints(&all);
        // The same colour again, whatever order they are named in.
        let mut backwards = all.clone();
        backwards.reverse();
        assert_eq!(tints, project_tints(&backwards));
        // And twice over, as the same project in two tabs.
        let mut twice = all.clone();
        twice.extend(all.iter().copied());
        assert_eq!(tints, project_tints(&twice));
        // Each of the five has its own.
        let mut used: Vec<usize> = tints.values().copied().collect();
        used.sort_unstable();
        used.dedup();
        assert_eq!(used.len(), roots.len());
        assert!(used.iter().all(|ix| *ix < crate::mark::TINTS.len()));
        // Past the colours there are, they are shared, and every project has one.
        let many: Vec<PathBuf> = (0..crate::mark::TINTS.len() + 3).map(|n| PathBuf::from(format!("/w/p{n}"))).collect();
        let refs: Vec<&Path> = many.iter().map(PathBuf::as_path).collect();
        assert_eq!(project_tints(&refs).len(), many.len());
        // A project alone has the colour its folder hashes to.
        let alone = project_tints(&[Path::new("/w/cursio")]);
        assert_eq!(alone[Path::new("/w/cursio")], fnv("/w/cursio") as usize % crate::mark::TINTS.len());
        assert!(project_tints(&[]).is_empty());
    }

    #[test]
    fn a_tab_that_is_carried_among_the_tabs_of_another_project_is_pinned_to_it() {
        let (a, b, c) = (Path::new("/w/a"), Path::new("/w/b"), Path::new("/w/c"));
        // Among its own: only moved, and a pin is kept as it was.
        assert_eq!(pin_after_drop(None, Some(a), Some(a)), None);
        assert_eq!(pin_after_drop(Some(b), Some(a), Some(b)), Some(b.to_path_buf()));
        // Among another's: it stays there, whatever its shell does from now.
        assert_eq!(pin_after_drop(None, Some(a), Some(b)), Some(b.to_path_buf()));
        // …and again to a third.
        assert_eq!(pin_after_drop(Some(b), Some(a), Some(c)), Some(c.to_path_buf()));
        // Back to the one it is in: it is let go of.
        assert_eq!(pin_after_drop(Some(b), Some(a), Some(a)), None);
        // Among tabs that are in no project: nothing to be pinned to.
        assert_eq!(pin_after_drop(Some(b), Some(a), None), None);
        assert_eq!(pin_after_drop(None, Some(a), None), None);
        // A tab that is in none is pinned to a project when it is carried to it.
        assert_eq!(pin_after_drop(None, None, Some(a)), Some(a.to_path_buf()));
        // What a tab is grouped under: the pin before the folder.
        assert_eq!(group_of(Some(b), Some(a)), Some(b));
        assert_eq!(group_of(None, Some(a)), Some(a));
        assert_eq!(group_of(None, None), None);
    }

    #[test]
    fn a_new_tab_stands_with_its_project() {
        let tabs = paths(&["/a", "/a", "/b", "", "/b"]);
        assert_eq!(place_for(&tabs, Some(Path::new("/a"))), 2);
        assert_eq!(place_for(&tabs, Some(Path::new("/b"))), 5);
        // A project with no tab yet, and no project: the end.
        assert_eq!(place_for(&tabs, Some(Path::new("/c"))), 5);
        assert_eq!(place_for(&tabs, None), 5);
        assert_eq!(place_for(&[], Some(Path::new("/a"))), 0);
    }

    #[test]
    fn grouping_brings_a_projects_tabs_together_and_changes_nothing_else() {
        let tabs = paths(&["/a", "/b", "/a", "", "/c", "/b", "/a"]);
        let order = grouped_order(&tabs);
        assert_eq!(order, [0, 2, 6, 1, 5, 3, 4]);
        // Every tab once.
        let mut seen = order.clone();
        seen.sort_unstable();
        assert_eq!(seen, (0..tabs.len()).collect::<Vec<_>>());
        // Done again, nothing moves.
        let now: Vec<Option<&Path>> = order.iter().map(|ix| tabs[*ix]).collect();
        assert_eq!(grouped_order(&now), (0..tabs.len()).collect::<Vec<_>>());
        assert!(grouped_order(&[]).is_empty());
        // Already together: as it was.
        let together = paths(&["/a", "/a", "", "/b"]);
        assert_eq!(grouped_order(&together), [0, 1, 2, 3]);
    }

    #[test]
    fn tabs_that_do_not_all_fit_are_whole_ones_of_one_width() {
        // They fit: nothing to do. Nor when the room is not known.
        assert_eq!(cell_width(900.0, 3), None);
        assert_eq!(cell_width(0.0, 30), None);
        assert_eq!(cell_width(50.0, 30), None);
        assert_eq!(cell_width(900.0, 1), None);
        for room in [300.0_f32, 517.0, 640.0, 901.0, 1180.0, 2000.0] {
            for count in 2..60 {
                let Some(width) = cell_width(room, count) else {
                    assert!(count as f32 * CROWDED_WIDTH + (count - 1) as f32 * GAP <= room, "{count} in {room}");
                    continue;
                };
                assert!(width >= CROWDED_WIDTH - 0.001, "{width} in {room}");
                // The layout rounds a cell to a whole point: the width is one already, so that nothing is rounded up.
                assert_eq!(width, width.floor(), "{width} in {room}");
                // A whole number of them fill the row, and never more than the row: not one point more, or the last is cut.
                let shown = ((room + GAP) / (width + GAP)).round();
                assert!(shown >= 1.0);
                let filled = shown * width + (shown - 1.0) * GAP;
                assert!(filled <= room + 0.001, "{shown} of {width} are {filled} wide in {room}");
                assert!(room - filled < shown, "{shown} of {width} leave {} of {room} empty", room - filled);
                // And there are more than that, or it would not have come to this.
                assert!(count as f32 > shown, "{count} tabs, {shown} shown in {room}");
            }
        }
    }

    /// At 560 points with a plugin chip the strip was 12 points wide, and showed the left cap of the picked tab's pill, cut off in a seam
    /// of tone. A strip that has not the room for one whole tab shows none (the list of all tabs is the way to them).
    #[test]
    fn a_strip_with_no_room_for_one_whole_tab_shows_no_piece_of_one() {
        assert!(!strip_fits_a_tab(12.0, CROWDED_WIDTH), "the strip of 560 points with a plugin chip");
        assert!(!strip_fits_a_tab(MIN_WIDTH - 1.0, CROWDED_WIDTH));
        assert!(900.0 > MIN_WIDTH && strip_fits_a_tab(900.0, CROWDED_WIDTH));
        // Before the first frame nothing is laid out: that is not a strip that is too small.
        assert!(strip_fits_a_tab(0.0, CROWDED_WIDTH));
    }

    /// The numbers, written out: a lone tab in the bar of 520 points has 92 points (`Clau...` was drawn in them), and the owner asked for
    /// `1 v` there; the tab is drawn from 120, which keeps about nine letters of its name, and the real least window (560 points) has 132.
    #[test]
    fn a_tab_is_drawn_from_120_points_and_not_below() {
        assert!(!strip_fits_a_tab(92.0, CROWDED_WIDTH), "the strip of 520 points: a cut pill");
        assert!(!strip_fits_a_tab(94.0, CROWDED_WIDTH));
        assert!(!strip_fits_a_tab(119.0, CROWDED_WIDTH));
        assert!(strip_fits_a_tab(120.0, CROWDED_WIDTH));
        assert!(strip_fits_a_tab(132.0, CROWDED_WIDTH), "the strip of the least window, 560 points");
        // The strip has one least for a tab: the crowded strip's.
        assert_eq!(CROWDED_WIDTH, 120.0);
        // The chip that says the tabs instead is 40 and its gap 8: given back, a lone tab returns at the width it went at.
        assert_eq!(ALL_TABS_ROOM, 40.0 + crate::controls::SM);
        // The chip takes 48 of the free space and the folded strip gives 8 back: 40 less is what a folded lone tab measures.
        let chip = ALL_TABS_ROOM - crate::controls::SM;
        let (gap, room) = (crate::controls::SM, ALL_TABS_ROOM);
        assert!(strip_is_folded(CROWDED_WIDTH, true, true, 119.0 - chip, 1.0, gap, room), "79 measured with the chip drawn is 119 without it");
        assert!(!strip_is_folded(CROWDED_WIDTH, true, true, 120.0 - chip, 1.0, gap, room), "80 measured with the chip drawn is 120 without it");
        assert!(strip_is_folded(CROWDED_WIDTH, true, false, 119.0 + gap, 1.0, gap, room) && !strip_is_folded(CROWDED_WIDTH, true, false, 120.0 + gap, 1.0, gap, room));
        // A strip that stands is judged by its room as it is, and a room that is not known yet (nothing laid out) is not too small.
        assert!(strip_is_folded(CROWDED_WIDTH, false, false, 119.0, 1.0, gap, room) && !strip_is_folded(CROWDED_WIDTH, false, false, 120.0, 1.0, gap, room) && !strip_is_folded(CROWDED_WIDTH, false, false, 0.0, 1.0, gap, room));
        // A folded strip that measured nothing has no room: it stays folded.
        assert!(strip_is_folded(CROWDED_WIDTH, true, false, 0.0, 1.0, gap, room) && strip_is_folded(CROWDED_WIDTH, true, true, 0.0, 1.0, gap, room));
    }

    #[test]
    fn a_lone_tab_asks_for_its_name_whole_but_never_for_more_than_the_longest_name_an_agent_has() {
        // What a chip is made of besides its name, and the longest name an agent has by default, in design points (the numbers are the
        // test's own: the rule is how the least moves with them).
        let (chrome, longest) = (96.0, 90.0);
        assert_eq!(lone_least(chrome, 12.0, longest), CROWDED_WIDTH, "a short name asks no more than a tab in a crowd");
        assert_eq!(lone_need(chrome, 12.0, longest), chrome + 12.0, "and its chip needs no more than its own parts and the name: the chip of a short name is not made wider than it was");
        let mut before = 0.0;
        for title in 0..=200 {
            let least = lone_least(chrome, title as f32, longest);
            assert!(least >= before && least >= CROWDED_WIDTH, "the least never shrinks as the name grows: {before} then {least} at {title}");
            if (title as f32) <= longest {
                assert!(least >= chrome + title as f32, "the name of {title} points does not fit in {least}");
            }
            before = least;
        }
        assert_eq!(lone_least(chrome, 400.0, longest), lone_least(chrome, longest, longest), "a name longer than the longest default one is cut by the fade, not given room");
        // At 520 points the bar gave a lone `Claude Code` 69 points of title and drew 128 for the tab: with the agent's name asked whole
        // the strip does not stand there, and says the tabs by the chip.
        assert!(!strip_fits_a_tab(128.0, lone_least(chrome, 78.0, 78.0)));
        assert!(strip_fits_a_tab(chrome + 78.0, lone_least(chrome, 78.0, 78.0)));
    }

    /// What the bar measures in the next frame for a strip that would have `standing` points of room if it stood: the strip and the
    /// free space together. A folded strip takes a gap back (`ml(-SM)`, `gap` at the scale) and, when it is a lone tab's, a chip takes
    /// `chip` (`ALL_TABS_ROOM` at the scale) of the free space, which is never less than nothing.
    fn measured_after(standing: f32, folded: bool, lone: bool, gap: f32, chip: f32) -> f32 {
        if folded { (standing + gap - if lone { chip } else { 0.0 }).max(0.0) } else { standing.max(0.0) }
    }

    /// The gap and the chip's room at an interface scale, in the window's own points, as the bar draws them (`scale::lens`: to the half point).
    fn real_gap_and_chip(percent: u32) -> (f32, f32) {
        crate::scale::set(crate::config::UiScale(percent), crate::config::Density::Comfortable);
        let real = (crate::scale::lens(crate::controls::SM), crate::scale::lens(ALL_TABS_ROOM));
        crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
        real
    }

    #[test]
    fn a_strip_never_stands_and_folds_on_every_other_frame_whatever_the_room_and_the_scale() {
        // Every scale there is (85 to 140 per cent in fives): the gap that is taken back is 7 at 85 and 11 at 140, not 8, and the chip
        // is as wide as the scale makes it (b382: the gap of 8 stood for every scale and the window never came to rest at 140 per cent).
        for percent in (crate::config::UiScale::LEAST..=crate::config::UiScale::MOST).step_by(crate::config::UiScale::STEP as usize) {
            let factor = percent as f32 / 100.0;
            let (gap, chip) = real_gap_and_chip(percent);
            for (lone, least) in [(false, CROWDED_WIDTH), (true, CROWDED_WIDTH), (true, 168.0), (true, 240.0)] {
                for start in [false, true] {
                    for step in -80..=700 {
                        let standing = step as f32 / 2.0 * factor;
                        let mut folded = start;
                        let mut seen = Vec::new();
                        for _ in 0..8 {
                            folded = strip_is_folded(least, folded, lone, measured_after(standing, folded, lone, gap, chip), factor, gap, chip);
                            seen.push(folded);
                        }
                        assert!(
                            seen[2..].iter().all(|state| *state == seen[2]),
                            "room {standing} at {percent}% (lone {lone}, folded at the start {start}): the strip went {seen:?}, it must settle"
                        );
                        // Where there is room to measure, what it settles on is the rule: a tab from 120 points, and the pill and the
                        // chip each at the width where the other went.
                        if standing > 0.0 {
                            assert_eq!(seen[7], standing / factor < least, "room {standing} at {percent}% (lone {lone}, least {least}, start {start}): {seen:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_gap_and_a_chip_of_design_points_made_the_strip_stand_and_fold_on_every_other_frame_above_100_per_cent() {
        // What the strip did until b382 (the first window to show it was seed 1 of the walk, 140 per cent, ten tabs): the gap it took back was
        // `controls::SM` and the chip `ALL_TABS_ROOM`, in design points, at every scale, and the room that was measured is in the window's own.
        let (gap, chip) = real_gap_and_chip(140);
        assert!(gap > crate::controls::SM, "the gap at 140 per cent is {gap}");
        let mut loops = Vec::new();
        for step in 0..=1400 {
            let standing = step as f32 / 2.0;
            let mut folded = false;
            let mut seen = Vec::new();
            for _ in 0..8 {
                folded = strip_is_folded(CROWDED_WIDTH, folded, false, measured_after(standing, folded, false, gap, chip), 1.4, crate::controls::SM, ALL_TABS_ROOM);
                seen.push(folded);
            }
            if seen[2..].iter().any(|state| *state != seen[2]) {
                loops.push(standing);
            }
        }
        // The room has 168 points (120 at 140 per cent) to stand, and the loop is where 3 points more would have given it.
        assert_eq!((loops.first().copied(), loops.last().copied()), (Some(165.0), Some(167.5)), "the rooms in which the strip went on changing: {loops:?}");
    }

    #[test]
    fn what_is_clicked_in_the_bar_is_at_least_24_px_and_fits_in_it() {
        // The floor of a thing to click; a tab is far wider than that, even at its least.
        const { assert!(HEIGHT >= 24.0 && crate::controls::ICON_BUTTON >= 24.0 && MIN_WIDTH >= 24.0) };
        // The bar has air above and below them, and a tab has some round its tile.
        assert!(crate::workspace::BAR_HEIGHT >= HEIGHT.max(crate::controls::ICON_BUTTON) + 12.0);
        const { assert!(HEIGHT - DISC >= 8.0, "a tile has no air in its tab") };
        // A tab's chip is the row's own (`design::top_row`: 30 and 28, in the bar's strip and at the foot alike), and not `HEIGHT`: the floor of a thing to click holds for each of them, a row leaves at
        // least 4 points above and below its chip, and the tile keeps 3 round it in the least chip (it kept 4 in the 28 of the chip that was the same everywhere).
        for (look, rows, _) in crate::design::DENSITY_METRICS {
            for (place, row) in [("strip in the bar", rows.strip), ("foot", rows.foot)] {
                assert!(row.chip >= 24.0, "{look:?}, {place}: a chip of {} is under the floor of a thing to click", row.chip);
                assert!((row.row - row.chip) / 2.0 >= 4.0, "{look:?}, {place}: the chip has {} above and below it in a row of {}", (row.row - row.chip) / 2.0, row.row);
                assert!((row.chip - DISC) / 2.0 >= 3.0, "{look:?}, {place}: the tile has {} round it in a chip of {}", (row.chip - DISC) / 2.0, row.chip);
            }
            assert!(rows.title >= HEIGHT.max(crate::controls::ICON_BUTTON) + 12.0, "{look:?}: a control of the bar keeps 6 above and below it in the title row of {}", rows.title);
        }
    }

    #[test]
    fn the_name_of_a_project_is_cut_to_what_a_chip_holds() {
        let (short, wide) = label_of("cursio");
        assert_eq!(short, "cursio");
        assert!(wide > 40.0 && wide < 80.0, "{wide}");
        let (cut, wider) = label_of("a-project-with-a-very-long-name");
        assert_eq!(cut.chars().count(), 14);
        assert!(cut.ends_with('\u{2026}'));
        assert!(wider > wide);
    }

    #[test]
    fn a_folded_project_is_one_chip_and_the_tab_in_front_is_never_folded_away() {
        let tabs = paths(&["/a", "/a", "/b", "/b", "", "/a"]);
        let folded = |root: &Path| root == Path::new("/a");
        // Nothing is folded: every tab is there.
        assert_eq!(strip_items(&tabs, 0, |_| false), (0..6).map(Item::Tab).collect::<Vec<_>>());
        // /a is folded, and the front is a tab of /b: the tabs of /a that stand together are one chip,
        // and the one at the end of the row, apart from them, another.
        let items = strip_items(&tabs, 2, folded);
        assert_eq!(
            items,
            [
                Item::Folded { root: "/a".into(), tabs: vec![0, 1] },
                Item::Tab(2),
                Item::Tab(3),
                Item::Tab(4),
                Item::Folded { root: "/a".into(), tabs: vec![5] },
            ]
        );
        // Where each tab is on the strip.
        assert_eq!(slot_of(&items, 1), Some(0));
        assert_eq!(slot_of(&items, 3), Some(2));
        assert_eq!(slot_of(&items, 5), Some(4));
        assert_eq!(slot_of(&items, 9), None);
        // The one in front stays, with its project folded: it is the one the keyboard is in.
        let items = strip_items(&tabs, 1, folded);
        assert_eq!(items[0], Item::Folded { root: "/a".into(), tabs: vec![0] });
        assert_eq!(items[1], Item::Tab(1));
        // A tab with no project is never folded.
        assert_eq!(strip_items(&paths(&["", ""]), 0, |_| true), [Item::Tab(0), Item::Tab(1)]);
        assert!(strip_items(&[], 0, |_| true).is_empty());
    }

    #[test]
    fn stepping_through_tabs_leaves_out_the_folded_ones() {
        let shown = [true, false, false, true, true, false];
        assert_eq!(step(&shown, 0, 1), 3);
        assert_eq!(step(&shown, 3, 1), 4);
        assert_eq!(step(&shown, 4, 1), 0, "round the row, past the folded");
        assert_eq!(step(&shown, 0, -1), 4);
        assert_eq!(step(&shown, 3, -1), 0);
        assert_eq!(step(&shown, 0, 2), 4);
        // All shown: as simple stepping.
        assert_eq!(step(&[true, true, true], 2, 1), 0);
        assert_eq!(step(&[true, true, true], 0, -1), 2);
        // Nothing to step to: where it was.
        assert_eq!(step(&[true], 0, 1), 0);
        assert_eq!(step(&[], 0, 1), 0);
        assert_eq!(step(&[false, false], 1, 1), 1);
    }

    #[test]
    fn names_are_tidied() {
        assert_eq!(clean_name("  build  "), Some("build".to_string()));
        assert_eq!(clean_name("a   b\tc"), Some("a b c".to_string()));
        assert_eq!(clean_name("one\ntwo"), Some("one two".to_string()));
        assert_eq!(clean_name("bell\u{7}ring"), Some("bell ring".to_string()));
        // Nothing typed means no name, and nor does what cannot be seen.
        assert_eq!(clean_name(""), None);
        assert_eq!(clean_name("   \t "), None);
        assert_eq!(clean_name("\u{200b}\u{202e}\u{feff}"), None);
        assert_eq!(clean_name("ab\u{202e}cd\u{200b}"), Some("abcd".to_string()));
        // Cut by characters, not bytes: this must not split a letter.
        let long = "ж".repeat(MAX_NAME + 10);
        let cut = clean_name(&long).unwrap();
        assert_eq!(cut.chars().count(), MAX_NAME);
        assert!(cut.chars().take(MAX_NAME - 1).all(|ch| ch == 'ж') && cut.ends_with('\u{2026}'));
    }

    #[test]
    fn a_name_is_one_trimmed_line_of_sixty_characters_at_most_with_nothing_in_it_that_is_not_text() {
        assert_eq!(MAX_NAME, 60);
        // A name of exactly the most stays whole; one more is cut, and a blank that ends the cut does not stay.
        let most = "n".repeat(MAX_NAME);
        assert_eq!(clean_name(&most).as_deref(), Some(most.as_str()));
        let cut = clean_name(&format!("{most}n")).unwrap();
        assert_eq!(cut, format!("{}\u{2026}", "n".repeat(MAX_NAME - 1)), "a cut name ends with an ellipsis, inside the most");
        assert_eq!(clean_name(&cut).as_deref(), Some(cut.as_str()), "a name that was cut is whole as it is: tidying it again changes nothing");
        let cut = clean_name(&format!("{} tail", "w".repeat(MAX_NAME - 2))).unwrap();
        assert_eq!(cut, format!("{}\u{2026}", "w".repeat(MAX_NAME - 2)), "the space at the cut is not part of the name");
        // Lines, tabs, bells and escapes are blanks; what stays has no control character, and is one line.
        let name = clean_name("  first\r\nsecond\t\u{1b}[31mthird\u{7} ").unwrap();
        assert_eq!(name, "first second [31mthird");
        assert!(!name.chars().any(|ch| ch.is_control()) && !name.contains("  "));
        // Letters of any script are text, and a name is kept as it was typed (its case, its punctuation).
        assert_eq!(clean_name("Сборка: v2.1 (тест) \u{65e5}\u{672c}").as_deref(), Some("Сборка: v2.1 (тест) \u{65e5}\u{672c}"));
    }

    #[test]
    fn a_tab_says_the_name_it_was_given_over_what_runs_in_it_and_gives_it_back_when_the_name_is_empty() {
        let running = || ("claude".to_string(), Some("cursio".to_string()));
        // No name: what runs in it, and where.
        assert_eq!(title_of(None, running()), running());
        // A name: only the name, over both.
        assert_eq!(title_of(Some("release"), running()), ("release".to_string(), None));
        // A name with nothing in it is no name (what `clean_name` leaves of an empty field is `None`, and a file may say "").
        assert_eq!(title_of(Some(""), running()), running());
        assert_eq!(title_of(Some("  \t "), running()), running());
        assert_eq!(title_of(clean_name("   ").as_deref(), running()), running());
        // And typing, then clearing, comes back to where it began.
        let named = clean_name(" my tab ");
        assert_eq!(title_of(named.as_deref(), running()).0, "my tab");
        assert_eq!(title_of(clean_name("").as_deref(), running()), running());
        // Blank running names fall back to the folder, and then to "shell".
        assert_eq!(title_of(Some(""), ("  ".to_string(), Some("cursio".to_string()))), ("cursio".to_string(), None));
        assert_eq!(title_of(Some("  "), (String::new(), Some("  ".to_string()))), ("shell".to_string(), None));
        assert_eq!(first_non_empty([None, Some(""), Some("  \t "), Some("  pi ")], "Agent"), "pi");
        assert_eq!(first_non_empty([None, Some(""), Some("   ")], "pi"), "pi");
    }

    #[test]
    fn a_tab_says_where_it_is_only_when_another_tab_has_its_name() {
        // Four tabs, two of them named alike: those two (and no other) say their folder, so that they can be told apart.
        assert_eq!(shared_names(&["claude", "alpha", "claude", "codex"]), [true, false, true, false]);
        // Names are told apart as they are written: a case is a difference.
        assert_eq!(shared_names(&["Claude", "claude"]), [false, false]);
        // Three alike all say it, and a lone tab never does.
        assert_eq!(shared_names(&["a", "a", "a"]), [true, true, true]);
        assert_eq!(shared_names(&["alpha"]), [false]);
        assert!(shared_names(&[]).is_empty());
    }

    #[test]
    fn a_name_written_with_a_letter_and_its_mark_is_the_name_written_with_the_letter_alone() {
        // `é` as one character and as `e` and a mark look alike, so two tabs called so are twins; a name with no twin is not one.
        assert_eq!(shared_names(&["caf\u{e9}", "cafe\u{301}", "cafe"]), [true, true, false]);
        // In one folder, however the letters of the folder are written, the second is numbered like any twin.
        let together = [tab("caf\u{e9}", Some("d\u{e9}p\u{f4}t"), None), tab("cafe\u{301}", Some("de\u{301}po\u{302}t"), None)];
        assert_eq!(strip_words(&together), [("caf\u{e9}".to_string(), None), ("cafe\u{301}".to_string(), Some("\u{b7} 2".to_string()))]);
        // In two folders each says its own.
        let apart = [tab("caf\u{e9}", Some("alpha"), None), tab("cafe\u{301}", Some("beta"), None)];
        assert_eq!(
            strip_words(&apart),
            [("caf\u{e9}".to_string(), Some("alpha".to_string())), ("cafe\u{301}".to_string(), Some("beta".to_string()))]
        );
        // A row of the sidebar does not say its title again after it, written the one way or the other.
        assert_eq!(place_after("caf\u{e9}", None, Some("cafe\u{301}")), None);
        assert_eq!(place_after("cafe\u{301}", Some("caf\u{e9}"), Some("alpha")).as_deref(), Some("alpha"));
    }

    /// A tab nobody named, as the strip is told of it.
    fn tab<'a>(title: &'a str, folder: Option<&'a str>, task: Option<&'a str>) -> Wording<'a> {
        Wording { title, named: false, folder, task }
    }

    #[test]
    fn twelve_agents_of_one_folder_with_twelve_tasks_each_say_their_own_task_and_not_the_folder() {
        let tasks = [
            "Refactor the parser", "Add retry backoff to the HTTP client", "Migrate the config loader", "Fix the flaky login test",
            "Drop the legacy table", "Write the release notes", "Speed up the indexer", "Port the docs to the new theme",
            "Find the leak in the cache", "Rename the session type", "Cover the scheduler with tests", "Update the lockfile",
        ];
        let tabs: Vec<Wording> = tasks.iter().map(|task| tab("claude", Some("alpha"), Some(*task))).collect();
        let words = strip_words(&tabs);
        let titles: Vec<&str> = words.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(titles, tasks, "the width goes to what each tab is for");
        assert!(words.iter().all(|(_, place)| place.is_none()), "the folder is the same on every one: it is not said");
        // Without a task the twelve are one word twelve times: the folder is not said, and the second and later ones are numbered (`· 2`..`· 12`).
        let bare: Vec<Wording> = (0..12).map(|_| tab("claude", Some("alpha"), None)).collect();
        let bare_words = strip_words(&bare);
        assert!(bare_words.iter().all(|(title, _)| title == "claude"));
        assert_eq!(bare_words[0].1, None);
        for (ix, (_, place)) in bare_words.iter().enumerate().skip(1) {
            assert_eq!(place.as_deref(), Some(format!("\u{b7} {}", ix + 1).as_str()));
        }
    }

    #[test]
    fn twelve_tabs_of_one_folder_with_twelve_names_say_the_names_alone() {
        let names: Vec<String> = (1..=12).map(|n| format!("task {n}")).collect();
        let tabs: Vec<Wording> = names.iter().map(|name| Wording { title: name, named: true, folder: None, task: Some("whatever") }).collect();
        let words = strip_words(&tabs);
        assert_eq!(words.iter().map(|(title, _)| title.clone()).collect::<Vec<_>>(), names);
        assert!(words.iter().all(|(_, place)| place.is_none()));
    }

    #[test]
    fn tabs_called_alike_say_their_folder_only_when_they_are_not_all_in_one() {
        // Two plain shells in two folders: the folder is what tells them apart, and each says its own.
        let apart = [tab("shell", Some("alpha"), None), tab("shell", Some("beta"), None)];
        assert_eq!(strip_words(&apart), [("shell".to_string(), Some("alpha".to_string())), ("shell".to_string(), Some("beta".to_string()))]);
        // Two in one folder and a third in another: all three say theirs, and the second in alpha is numbered.
        let mixed = [tab("shell", Some("alpha"), None), tab("shell", Some("alpha"), None), tab("shell", Some("beta"), None)];
        assert_eq!(
            strip_words(&mixed).into_iter().map(|(_, place)| place).collect::<Vec<_>>(),
            [Some("alpha".to_string()), Some("alpha \u{b7} 2".to_string()), Some("beta".to_string())]
        );
        // All in one folder: the folder is not said, and the second and third are numbered (`· 2`, `· 3`).
        let together = [tab("shell", Some("alpha"), None), tab("shell", Some("alpha"), None), tab("shell", Some("alpha"), None)];
        assert_eq!(
            strip_words(&together),
            [
                ("shell".to_string(), None),
                ("shell".to_string(), Some("\u{b7} 2".to_string())),
                ("shell".to_string(), Some("\u{b7} 3".to_string())),
            ]
        );
        assert_eq!(
            strip_words(&together).into_iter().map(title_for_card).collect::<Vec<_>>(),
            ["shell".to_string(), "shell \u{b7} 2".to_string(), "shell \u{b7} 3".to_string()]
        );
        assert_eq!(
            strip_words(&mixed).into_iter().map(title_for_card).collect::<Vec<_>>(),
            ["shell".to_string(), "shell \u{b7} 2".to_string(), "shell".to_string()]
        );
        // A twin that is somewhere nobody knows is somewhere else, too.
        let unknown = [tab("shell", Some("alpha"), None), tab("shell", None, None)];
        assert_eq!(strip_words(&unknown), [("shell".to_string(), Some("alpha".to_string())), ("shell".to_string(), None)]);
        // Plain shells are named after their folder: two folders, two names, and no twins at all.
        let shells = [tab("alpha", None, None), tab("beta", None, None), tab("gamma", None, None)];
        assert_eq!(strip_words(&shells), [("alpha".to_string(), None), ("beta".to_string(), None), ("gamma".to_string(), None)]);
    }

    #[test]
    fn a_tab_alone_says_its_name_and_keeps_its_folder_for_its_card() {
        let alone = [tab("claude", Some("alpha"), Some("Refactor the parser")), tab("zsh", Some("beta"), None)];
        // Its name is its one title, task or not: the task is only for telling twins apart.
        assert_eq!(strip_words(&alone), [("claude".to_string(), None), ("zsh".to_string(), None)]);
        // The folder is not lost: the label of the tab still has it, for the card that is shown when the tab is rested on.
        assert_eq!(title_of(None, ("claude".to_string(), Some("alpha".to_string()))), ("claude".to_string(), Some("alpha".to_string())));
    }

    #[test]
    fn a_name_a_person_gave_is_not_put_aside_for_a_task() {
        let named = Wording { title: "release", named: true, folder: Some("alpha"), task: Some("Write the notes") };
        let other = tab("release", Some("alpha"), Some("Tag it"));
        // The named one keeps its name; the other, which nobody named, says its task.
        assert_eq!(strip_words(&[named, other]), [("release".to_string(), None), ("Tag it".to_string(), None)]);
        // A task is tidied as a name is: one line, blanks made single, not longer than a name may be.
        let long = format!("  Fix\n\tthe   build {}", "x".repeat(100));
        let words = strip_words(&[tab("claude", Some("alpha"), Some(&long)), tab("claude", Some("alpha"), None)]);
        assert!(words[0].0.starts_with("Fix the build xxx") && words[0].0.chars().count() == MAX_NAME);
        // A task with nothing in it is none: the name is said.
        assert_eq!(strip_words(&[tab("claude", None, Some("  \n ")), tab("claude", None, None)])[0].0, "claude");
    }

    #[test]
    fn twelve_tabs_in_a_window_are_at_least_120_wide_before_the_strip_moves() {
        // Room for eleven of them is not room for twelve: each keeps 120 and the strip scrolls.
        assert_eq!(cell_width(1100.0, 12), Some(134.0));
        assert_eq!(cell_width(1480.0, 12), Some(130.0));
        // One point short of room for twelve at 120: eleven whole cells of 131 are shown and the strip moves for the twelfth.
        assert_eq!(cell_width(1483.0, 12), Some(131.0));
        // Twelve at the least width, with their gaps, fit in 1484: no width is imposed, they stand as they are.
        assert_eq!(cell_width(1484.0, 12), None);
        // At the old least width the same room made the cells 96 wide: three letters of a name and an ellipsis.
        for room in [700.0_f32, 900.0, 1100.0, 1300.0] {
            assert!(cell_width(room, 12).is_some_and(|width| width >= 120.0), "{room}");
        }
    }

    #[test]
    fn a_row_leaves_out_its_project_when_that_is_its_name_and_keeps_it_when_it_is_not() {
        // A shell in a project's folder is named after it: the project would be the same word twice.
        assert_eq!(place_after("alpha", None, Some("alpha")), None);
        assert_eq!(place_after("alpha", Some("alpha"), Some("alpha")), None);
        // Compared without the blanks round the words and without their case.
        assert_eq!(place_after("  Alpha ", None, Some("alpha")), None);
        assert_eq!(place_after("ALPHA", None, Some(" alpha\t")), None);
        // A different name keeps the project after it.
        assert_eq!(place_after("gamma", None, Some("alpha")).as_deref(), Some("alpha"));
        assert_eq!(place_after("claude", None, Some("alpha")).as_deref(), Some("alpha"));
        // The folder of the tab, when it has one that is not the name, is said before the project.
        assert_eq!(place_after("claude", Some("src"), Some("alpha")).as_deref(), Some("src"));
        // A folder that is the name is no place; the project may still be one.
        assert_eq!(place_after("src", Some("src"), Some("alpha")).as_deref(), Some("alpha"));
        // Nothing to say, nothing said.
        assert_eq!(place_after("claude", None, None), None);
        assert_eq!(place_after("claude", Some("  "), Some("")), None);
    }

    #[test]
    fn the_open_row_is_brought_into_view_by_the_least_move_and_never_when_it_is_there() {
        // A window of 400 from 0; rows of 50. `current` is the offset of the list: 0, or below it.
        let at = |top: f32, current: f32| scroll_to_show(top, 50.0, 0.0, 400.0, current);
        // Whole inside the window, flush against either edge included: nothing is moved.
        assert_eq!(at(0.0, 0.0), None);
        assert_eq!(at(120.0, 0.0), None);
        assert_eq!(at(350.0, 0.0), None);
        assert_eq!(at(0.0, -300.0), None);
        // Under the window: brought up to its bottom edge, by what it is under (row 8 stands at 400 to 450: 50 under).
        assert_eq!(at(400.0, 0.0), Some(-50.0));
        // The twentieth of twenty rows of 50, from the top of the list: 950 to 1000 on it, 600 under the window.
        assert_eq!(at(950.0, 0.0), Some(-600.0));
        // The list is scrolled by 100 already: the row is 500 under the window, and it comes to the same offset.
        assert_eq!(at(950.0 - 100.0, -100.0), Some(-600.0));
        // A row that is partly under the window comes up by the part that is (4 under).
        assert_eq!(at(354.0, 0.0), Some(-4.0));
        // Above the window: brought down to its top edge. The list was scrolled to 500, the row is at -200 on the screen.
        assert_eq!(at(-200.0, -500.0), Some(-300.0));
        // Partly above it: down by the part that is (10 above).
        assert_eq!(at(-10.0, -60.0), Some(-50.0));
        // The offset of a list never goes above its top.
        assert_eq!(at(-30.0, -20.0), Some(0.0));
        // A row taller than the window shows from its top, above it or under it.
        assert_eq!(scroll_to_show(500.0, 600.0, 0.0, 400.0, 0.0), Some(-500.0));
        assert_eq!(scroll_to_show(-100.0, 600.0, 0.0, 400.0, -300.0), Some(-200.0));
        // The window starts somewhere else than 0 (a list under a bar): the same, from there.
        assert_eq!(scroll_to_show(500.0, 50.0, 40.0, 400.0, 0.0), Some(-110.0));
        assert_eq!(scroll_to_show(100.0, 50.0, 40.0, 400.0, 0.0), None);
        // A window with no height yet shows nothing, and nothing is moved for it.
        assert_eq!(scroll_to_show(500.0, 50.0, 0.0, 0.0, 0.0), None);
    }

    /// Applies the new order that a function of this file gives to a row of letters.
    fn in_order(letters: &[char], order: &[usize]) -> String {
        order.iter().map(|ix| letters[*ix]).collect()
    }

    #[test]
    fn pinned_tabs_stand_first_and_a_new_pin_goes_to_the_end_of_them() {
        let none = [false; 4];
        assert_eq!(pinned_count(&none), 0);
        assert_eq!(pinned_count(&[true, true, false, false]), 2);
        // The first tab that is not pinned ends the run: a pinned tab after it is not counted.
        assert_eq!(pinned_count(&[true, false, true]), 1);
        // Pinning the tab at 3 puts it after the pinned two, the others making room; one pinned stays where it is.
        let flags = [true, true, false, false];
        let mut letters = vec!['a', 'b', 'c', 'd'];
        assert_eq!(place_pinned(&flags, 3), 2);
        assert!(move_item(&mut letters, 3, place_pinned(&flags, 3)));
        assert_eq!(letters, ['a', 'b', 'd', 'c']);
        assert_eq!(place_pinned(&flags, 0), 0);
        assert_eq!(place_pinned(&none, 2), 0, "the first pin of a row goes to its start");
    }

    #[test]
    fn an_unpinned_tab_goes_right_after_the_pinned_ones() {
        let flags = [true, true, true, false, false];
        let mut letters = vec!['a', 'b', 'c', 'd', 'e'];
        // Unpinning the first of three: it is the first of those that are not pinned.
        assert_eq!(place_unpinned(&flags, 0), 2);
        assert!(move_item(&mut letters, 0, place_unpinned(&flags, 0)));
        assert_eq!(letters, ['b', 'c', 'a', 'd', 'e']);
        // The last of the pinned does not move at all; a tab that is not pinned stays.
        assert_eq!(place_unpinned(&flags, 2), 2);
        assert_eq!(place_unpinned(&flags, 4), 4);
    }

    #[test]
    fn a_tab_carried_stays_among_its_own_kind() {
        let flags = [true, true, false, false, false];
        // A pinned tab dropped at the end of the row stays the last of the pinned; one that is not goes no further than them.
        assert_eq!(clamp_move(&flags, 0, 4), 1);
        assert_eq!(clamp_move(&flags, 1, 0), 0);
        assert_eq!(clamp_move(&flags, 3, 0), 2);
        assert_eq!(clamp_move(&flags, 3, 4), 4);
        assert_eq!(clamp_move(&flags, 2, 1), 2);
        // Without a pinned tab, and with nothing but pinned ones, a move is as it was asked.
        assert_eq!(clamp_move(&[false; 3], 2, 0), 0);
        assert_eq!(clamp_move(&[true; 3], 0, 2), 2);
    }

    #[test]
    fn a_new_tab_is_never_put_among_the_pinned() {
        let app = Path::new("/p/app");
        let other = Path::new("/p/other");
        // Its project has a tab among the pinned only: the place after that one is between two pinned tabs, so the
        // new tab goes with the rest, at the end.
        let flags = [true, true, false, false];
        let projects = [Some(app), Some(other), Some(other), Some(other)];
        assert_eq!(place_for(&projects, Some(app)), 1);
        assert_eq!(place_new(&flags, &projects, Some(app)), 4);
        // Where its project has tabs that are not pinned, after the last of them.
        assert_eq!(place_new(&flags, &projects, Some(other)), 4);
        let flags = [true, false, false, false];
        let projects = [Some(other), Some(app), Some(other), Some(other)];
        assert_eq!(place_new(&flags, &projects, Some(app)), 2);
        assert_eq!(place_new(&flags, &projects, None), 4);
        assert_eq!(place_new(&[false; 4], &projects, Some(app)), 2, "with no pinned tab it is as it was");
    }

    #[test]
    fn grouping_by_project_is_done_within_the_pinned_and_within_the_rest() {
        let (a, b) = (Path::new("/p/a"), Path::new("/p/b"));
        let letters = ['p', 'q', 'r', 's', 't', 'u'];
        // Pinned: a, b, a. Rest: b, a, b.
        let flags = [true, true, true, false, false, false];
        let projects = [Some(a), Some(b), Some(a), Some(b), Some(a), Some(b)];
        let order = grouped_order_pinned(&flags, &projects);
        // The two a of the pinned come together, then the b; the rest likewise, b first; the two kinds not mixed.
        assert_eq!(in_order(&letters, &order), "prqsut");
        // With no pinned tab it is the grouping of the whole row.
        assert_eq!(grouped_order_pinned(&[false; 6], &projects), grouped_order(&projects));
        // Pinned tabs that stand after others (a layout from another version) are put in front first.
        let mixed = [false, true, false, true];
        let none = [None, None, None, None];
        assert_eq!(grouped_order_pinned(&mixed, &none), vec![1, 3, 0, 2]);
    }

    #[test]
    fn the_other_tabs_and_the_ones_to_the_right_are_closed_but_never_the_pinned() {
        // The row, by place: 0 and 1 are pinned. Tab 3 is kept.
        let flags = [true, true, false, false, false, false];
        let order: Vec<usize> = (0..6).collect();
        assert_eq!(to_close(&order, &flags, 3, false), vec![2, 4, 5]);
        assert_eq!(to_close(&order, &flags, 3, true), vec![4, 5]);
        // Keeping a pinned tab closes the others, still not the pinned.
        assert_eq!(to_close(&order, &flags, 0, false), vec![2, 3, 4, 5]);
        // In a list that is in another order than the tabs (the sidebar's), "after" is after in the list.
        let listed = [5, 0, 1, 3, 2, 4];
        assert_eq!(to_close(&listed, &flags, 3, true), vec![2, 4]);
        // Nothing to close: the last tab, with nothing after it.
        assert!(to_close(&order, &flags, 5, true).is_empty());
        assert!(to_close(&order, &[true; 6], 0, false).is_empty());
    }

    fn closed(title: &str) -> ClosedTab {
        ClosedTab { title: title.into(), ..ClosedTab::default() }
    }

    #[test]
    fn the_closed_tabs_are_kept_ten_deep_the_latest_first() {
        let mut stack = Vec::new();
        for ix in 0..13 {
            remember(&mut stack, closed(&format!("tab {ix}")));
        }
        assert_eq!(stack.len(), CLOSED_KEPT);
        assert_eq!(stack[0].title, "tab 12");
        assert_eq!(stack[CLOSED_KEPT - 1].title, "tab 3");
    }

    #[test]
    fn a_closed_tab_is_listed_with_where_it_was_and_what_bringing_it_back_does() {
        let home = Path::new("/Users/me");
        let plain = ClosedTab { cwd: Some("/Users/me/code/app".into()), ..closed("zsh") };
        assert_eq!(closed_line(&plain, Some(home)), ("zsh".to_string(), "~/code/app, a new shell".to_string()));
        let agent = ClosedTab { agent: Some("claude".into()), session: Some("5f2c".into()), ..plain.clone() };
        assert_eq!(closed_line(&agent, Some(home)).1, "~/code/app, goes back to its session");
        assert_eq!(closed_line(&closed("x"), None).1, "a new shell", "no folder, nothing said of one");
    }

    #[test]
    fn a_closing_tab_narrows_and_fades_to_nothing_with_the_words_going_first() {
        assert_eq!(closing_look(0.0), (1.0, 1.0));
        let (width, clear) = closing_look(1.0);
        assert!(width.abs() < 1e-6 && clear.abs() < 1e-6);
        let mut before = (1.0, 1.0);
        for step in 1..=10 {
            let (width, clear) = closing_look(step as f32 / 10.0);
            assert!(width <= before.0 && clear <= before.1, "it only goes down");
            assert!(clear <= width, "the fade is ahead of the narrowing");
            before = (width, clear);
        }
        // Past the end it is still nothing, and before the start still whole.
        assert_eq!(closing_look(3.0).0, 0.0);
        assert_eq!(closing_look(-1.0), (1.0, 1.0));
        assert!(is_closing(std::time::Duration::from_millis(100)));
        assert!(!is_closing(CLOSING));
    }

    #[test]
    fn closing_the_tabs_of_a_project_leaves_the_pinned_and_the_other_projects() {
        let (a, b) = (Path::new("/a"), Path::new("/b"));
        let groups = [Some(a), Some(b), Some(a), None, Some(a)];
        let pinned = [true, false, false, false, false];
        assert_eq!(of_project(&groups, &pinned, a), vec![2, 4], "the pinned tab of the project is left");
        assert_eq!(of_project(&groups, &pinned, b), vec![1]);
        assert!(of_project(&groups, &pinned, Path::new("/c")).is_empty());
        assert!(of_project(&[], &[], a).is_empty());
    }

    #[test]
    fn the_tip_of_a_folded_chip_names_the_tabs_or_says_what_the_agents_in_them_do() {
        let names = vec!["alpha".to_string(), "alpha 2".to_string()];
        assert_eq!(fold_tip(&names, 0, 0, 0), "alpha, alpha 2");
        assert_eq!(fold_tip(&names, 1, 0, 0), "2 tabs, 1 ask something of you");
        // MENDED to the new fact (build157, item 6): an agent that does its turn is `working`, as everywhere else, and no longer `at work`.
        assert_eq!(fold_tip(&names, 0, 2, 0), "2 tabs, 2 working");
        assert_eq!(fold_tip(&names, 1, 1, 1), "2 tabs, 1 ask something of you, 1 working, 1 stopped with an error");
    }

    #[test]
    fn the_strip_folds_unpinned_tabs_last_first_and_pinned_tabs_last_of_all() {
        // Four tabs, the last kept with a project (`pinned`), the third in front: at 100% all four fit in 520 pt (a tab is at
        // least 120 wide), and at 140% only three fit, so the unpinned tab before the front folds away and the kept tab stays.
        let pins = [false, false, false, true];
        assert_eq!(shown_in_strip(&pins, 2, 520.0, 1.0), vec![0, 1, 2, 3]);
        assert_eq!(shown_in_strip(&pins, 2, 520.0, 1.4), vec![0, 2, 3]);
        // In an even narrower strip that fits two at 140%, the remaining unpinned tab (0) goes before the kept tab (3).
        assert_eq!(shown_in_strip(&pins, 2, 400.0, 1.4), vec![2, 3]);
        // With only room for one, the pinned tab finally gives way to the current tab, which never folds away.
        assert_eq!(shown_in_strip(&pins, 2, 200.0, 1.4), vec![2]);
        // Among several unpinned tabs, the last ones fold away first; among several pinned tabs, the last ones too.
        let many = [true, false, true, false, false];
        assert_eq!(shown_in_strip(&many, 1, 400.0, 1.0), vec![0, 1, 2]);
        assert_eq!(shown_in_strip(&many, 1, 250.0, 1.0), vec![0, 1]);
    }
}

#[cfg(test)]
mod text_folding_tests;
#[cfg(test)]
mod fill_tests;
#[cfg(test)]
mod numbers_tests;
// The hints of the fields that rename a tab or a session (`build134_rex_small_words`, t3).
#[cfg(test)]
mod name_words_tests;
// The tabs a strip shows with one project picked (`build311_horizontal_project_chip`).
#[cfg(test)]
mod scope_tests;
// How fast a carried tab scrolls the strip at either end of it.
#[cfg(test)]
mod edge_tests;
// Where a pane that is carried to the strip or the list puts its tab: on a tab, or at a place between tabs.
#[cfg(test)]
mod pane_drop_tests;
// Tabs that are carried together as one block (the marked ones when one of them is dragged): where the block lands, and the order it makes (`b3347`).
#[cfg(test)]
mod block_tests;
// What a drop on a project's heading, or the line of a menu that moves a tab to a project, does with the tabs it brings in (`join_project`, b4266).
#[cfg(test)]
mod join_tests;
#[cfg(test)]
mod name_joiners_tests;
