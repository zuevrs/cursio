//! Named layouts of a project: the tabs it has, which panes stand in each, how big they are, where the keyboard was, and where the window stood, kept under a name that a person gave, for
//! one Computer (the layout file of a window is one Computer's, so the list is too). A pane is never saved here, only who it was: a Thread by the session of its agent, a Terminal by
//! its number in one run of the session server. Putting a layout back (`plan`) is a move of the panes that are open now into the shape that was saved: nothing is started, nothing
//! is closed, and a pane that is not open any more is left out and listed, never made again. What is not open stays in the saved layout, so it is still there when the Thread is
//! opened again.
//!
//! Pure arithmetic over `layout::Node`, so it is tested without a window. The window's side (taking the layout, putting the tabs in, the palette page) is `workspace/layouts.rs`.

use crate::config::{FloatHome, FloatState, NodeState, WindowState};
use crate::layout::{Direction, Node, PaneId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The most layouts one project keeps by name; the automatic one that a switch leaves behind is on top of these.
pub const MOST_PER_PROJECT: usize = 12;
/// The most layouts a Computer keeps, all projects together: the layout file holds them, and it has a size it is read back under.
pub const MOST_IN_ALL: usize = 48;
/// The most tabs one layout holds.
pub const MOST_TABS: usize = 24;
/// The longest name a layout is given, in the clusters a person sees.
pub const MOST_NAME: usize = 40;
/// The most panes that float over one tab (the window keeps no more: `workspace::float::MAX_FLOATS`, and a test holds the two to each other). A layout that says more, written by hand, docks the rest.
pub const MOST_FLOATS: usize = 3;

/// Who a pane was when the layout was saved: what finds it again.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Who {
    /// The session of the agent in the pane, as the program told it: a Thread is found by it in any run of the server. None for a Terminal, and for a Thread that had not told one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// What the pane was called, for the line that says it is not open.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
}

/// One tab of a layout.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Slot {
    /// The panes as they were arranged, by their numbers in the run `run` of the session server.
    pub root: NodeState,
    /// The run of the session server that the numbers of this tab are from (`State::server_id`): a number says nothing in another run.
    #[serde(default)]
    pub run: u64,
    /// The pane that had the keyboard in the tab.
    #[serde(default)]
    pub focused: u32,
    /// The name a person gave the tab; none for the one that follows what runs in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    /// The tab was kept with the project (it stays among its tabs whatever its shell does): a tab made for it is kept with the project too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kept: bool,
    /// The pane that filled the tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoomed: Option<u32>,
    /// The panes that floated over the tab: they are members of it. A pane comes back floating where `frames` says how it stood, and docked where it has no frame (a layout from before kept none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floats: Vec<u32>,
    /// How each of the floats stood over the tab, by the number of its pane: the corner, the share of the tab it was given, the pane it floated over, and whether it was put away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<FloatState>,
    /// Who each pane of the tab was, by its number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub who: BTreeMap<u32, Who>,
}

/// A layout: the tabs of one project, under a name.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Layout {
    pub name: String,
    /// The folder of the project the tabs are grouped under; empty for the tabs that have none.
    pub project: String,
    pub tabs: Vec<Slot>,
    /// The tab that was in front, by its place in `tabs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub front: Option<usize>,
    /// Where the window stood, for the screens it was on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowState>,
    /// The one that a switch or a change leaves behind, so that it can be undone: one for each project, named by what it holds the place of (`name`). It is not one of the named layouts.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub automatic: bool,
}

impl Default for Slot {
    fn default() -> Self {
        Slot { root: NodeState::Leaf { pane: 0, cwd: None }, run: 0, focused: 0, name: None, pinned: false, kept: false, zoomed: None, floats: Vec::new(), frames: Vec::new(), who: BTreeMap::new() }
    }
}

/// Whether two names are the same name: the case and the blanks at the ends do not tell two layouts apart.
pub fn same_name(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

/// How many tabs a layout has and how many panes they hold (the floats too).
pub fn counts(layout: &Layout) -> (usize, usize) {
    let panes = layout.tabs.iter().map(|slot| slot_panes(slot).len()).sum();
    (layout.tabs.len(), panes)
}

/// The numbers of the panes of a tab, the panes of the arrangement first and then the floats.
fn slot_panes(slot: &Slot) -> Vec<u32> {
    let mut panes = Vec::new();
    fn walk(node: &NodeState, into: &mut Vec<u32>) {
        match node {
            NodeState::Leaf { pane, .. } => into.push(*pane),
            NodeState::Split { first, second, .. } => {
                walk(first, into);
                walk(second, into);
            }
        }
    }
    walk(&slot.root, &mut panes);
    for float in &slot.floats {
        if !panes.contains(float) {
            panes.push(*float);
        }
    }
    panes
}

/// What the window has open, as a switch needs to know it: the tabs of the project in the order of the row, the arrangement of each, and the session of each pane whose agent told one.
#[derive(Clone, Debug, Default)]
pub struct Live {
    /// The run of the session server that the numbers of the panes are from.
    pub run: u64,
    pub tabs: Vec<LiveTab>,
    pub sessions: BTreeMap<PaneId, String>,
}

impl Live {
    /// The tabs as they stand once the window has docked every float of them, with each tab remembering how its floats stood and what it had zoomed (`before` is the same tabs as they stood
    /// first): docking lets a zoom go, and a plan that moves no pane out of a tab puts both back.
    pub fn after_docking(mut self, before: &Live) -> Live {
        for tab in &mut self.tabs {
            if let Some(was) = before.tabs.iter().find(|was| was.id == tab.id) {
                tab.floated = was.frames.clone();
                if !was.frames.is_empty() {
                    tab.zoomed = was.zoomed;
                }
            }
        }
        self
    }
}

/// A tab that is open now.
#[derive(Clone, Debug)]
pub struct LiveTab {
    pub id: u64,
    pub root: Node,
    /// The panes that float over the tab: in no tree, and open. A plan that is put in has none (the window docks them first); a layout that is taken or tested for what is not open counts them.
    pub floats: Vec<PaneId>,
    /// How each of `floats` stands, with the number of its pane in `pane`: what a layout that is taken keeps of where a float stood, and what a plan compares the floats it makes with.
    pub frames: Vec<FloatState>,
    /// How the floats of the tab stood before the window docked them to put a plan in (`Live::after_docking`): they are leaves of `root` now, and a pane that no tab of the layout names floats
    /// again as it stood, so that a switch moves only what the layout has a say in.
    pub floated: Vec<FloatState>,
    pub focused: PaneId,
    pub name: Option<String>,
    pub kept_with: Option<PathBuf>,
    pub pinned: bool,
    pub zoomed: Option<PaneId>,
}

/// A pane that floats over a tab as it will stand.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeFloat {
    /// The pane, which is open now.
    pub pane: PaneId,
    /// How it stood when the layout was kept. Its pane, and the panes it names (the one it floated over, the one it popped out beside), are the panes that are open now, and a pane that is not open any more is named by none.
    pub frame: FloatState,
}

/// A tab as it will stand.
#[derive(Clone, Debug)]
pub struct Made {
    /// The tab of the window that goes on being this one (it keeps its number and what hangs on it), or none for a tab that is made.
    pub id: Option<u64>,
    pub root: Node,
    /// The panes that float over the tab: in no tree, as the first of them in the order they were kept. A tab keeps at least one pane in `root`.
    pub floats: Vec<MadeFloat>,
    pub focused: PaneId,
    pub name: Option<String>,
    pub kept_with: Option<PathBuf>,
    pub pinned: bool,
    pub zoomed: Option<PaneId>,
    /// The tab of the layout it was made from (its place in `Layout::tabs`); none for a tab that only stays, or is what a tab was left with.
    pub from: Option<usize>,
}

/// A pane of the layout that is not open now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// The tab of the layout it was in.
    pub tab: usize,
    pub pane: u32,
    /// What it was called.
    pub label: String,
    /// Whether it can come back by itself: it is a Thread, found again by its session when it is opened.
    pub can_return: bool,
}

/// What putting a layout back does.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The tabs of the project as they will stand, in the order of the row.
    pub tabs: Vec<Made>,
    /// The tab that comes to the front, by its place in `tabs`.
    pub front: Option<usize>,
    pub missing: Vec<Missing>,
    /// Whether anything changes: a layout that is already how the tabs stand leaves them alone.
    pub changed: bool,
}

impl Plan {
    /// Whether nothing of the layout is open, so that there is nothing to put back.
    pub fn nothing_open(&self) -> bool {
        self.tabs.iter().all(|tab| tab.from.is_none())
    }
}

/// A tab as it was found again: the tree over panes that are open, with where each saved pane went.
struct Found {
    root: Node,
    /// The floats that come back floating, with how each stood.
    floats: Vec<MadeFloat>,
    panes: Vec<PaneId>,
    resolved: BTreeMap<u32, PaneId>,
}

/// How a float stood, said for the pane `pane` that is open now, with the panes that it names turned by `resolved` (the pane it floated over, the pane it popped out beside): a pane that is not open
/// any more is named by none, and the float then floats over the first pane of its tab.
fn turned(frame: &FloatState, pane: PaneId, resolved: &BTreeMap<u32, PaneId>) -> FloatState {
    FloatState {
        pane,
        owner: frame.owner.and_then(|owner| resolved.get(&owner).copied()),
        home: frame.home.as_ref().and_then(|home| Some(FloatHome { beside: *resolved.get(&home.beside)?, side: home.side.clone(), corner: home.corner.clone() })),
        ..frame.clone()
    }
}

/// Whether the floats that a tab will have are the floats that it has: the same panes, in the same corners, of the same size, put away or not. Only the panes that the layout has a say in (`claimed`) are
/// looked at: a float that no pane of the layout names is no business of it, so a float opened since, or one over a tab that the layout says nothing of, is no change. Which pane a float floats over, and
/// where it would go back to, are not part of how it stands.
fn same_floats(now: &[MadeFloat], was: &LiveTab, claimed: &BTreeSet<PaneId>) -> bool {
    let standing: Vec<&FloatState> = was.frames.iter().filter(|frame| claimed.contains(&frame.pane)).collect();
    let made: Vec<&MadeFloat> = now.iter().filter(|made| claimed.contains(&made.pane)).collect();
    made.len() == standing.len()
        && made.iter().all(|made| {
            standing.iter().any(|frame| frame.pane == made.pane && frame.corner == made.frame.corner && frame.size == made.frame.size && frame.minimized == made.frame.minimized)
        })
}

/// The panes of a tab that floated over it before the window docked them (`floated`) and that no tab of the layout names (`claimed`) float again as they stood: each leaves `tree` for the float it was,
/// while the tab keeps a pane in its arrangement and no more floats than the window allows. What a float names (the pane it floated over, the pane it popped out beside) is kept where that pane is
/// still in the tab, and is named by none where it went to a tab of the layout.
pub fn floats_that_stay(tree: &mut Node, floated: &[FloatState], claimed: &BTreeSet<PaneId>) -> Vec<MadeFloat> {
    let mut floating: Vec<&FloatState> = Vec::new();
    for frame in floated {
        if floating.len() >= MOST_FLOATS || claimed.contains(&frame.pane) || !tree.contains(frame.pane) {
            continue;
        }
        if let Some(left) = tree.clone().remove(frame.pane) {
            *tree = left;
            floating.push(frame);
        }
    }
    let here: BTreeMap<u32, PaneId> = tree.leaves().into_iter().map(|pane| (pane, pane)).collect();
    floating.into_iter().map(|frame| MadeFloat { pane: frame.pane, frame: turned(frame, frame.pane, &here) }).collect()
}

/// The pane of the window that a saved pane is, if it is open and no other pane of the layout took it already. A Thread is its session; a pane without a session is the pane of that
/// number in the same run of the session server, and in no other (a number is only ever one pane's in one run).
fn find(live: &Live, run: u64, number: u32, who: Option<&Who>, taken: &BTreeSet<PaneId>, among: &BTreeSet<PaneId>) -> Option<PaneId> {
    match who.and_then(|who| who.session.as_deref()) {
        Some(session) => live.sessions.iter().find(|(id, mine)| among.contains(*id) && !taken.contains(*id) && mine.as_str() == session).map(|(id, _)| *id),
        None => (live.run == run && among.contains(&number) && !taken.contains(&number)).then_some(number),
    }
}

/// Marks every divider of the tree as one that a hand placed, so that the room that was saved is kept when a pane opens or closes later: a saved layout is the person's own sizes.
fn keep_shares(node: &mut Node) {
    if let Node::Split { placed, first, second, .. } = node {
        *placed = true;
        keep_shares(first);
        keep_shares(second);
    }
}

/// Whether two arrangements are the same: the same splits the same way, the same panes, and shares that differ by no more than a hair.
pub fn same_shape(one: &Node, other: &Node) -> bool {
    match (one, other) {
        (Node::Leaf(a), Node::Leaf(b)) => a == b,
        (Node::Split { axis: a_axis, ratio: a_ratio, first: a_first, second: a_second, .. }, Node::Split { axis: b_axis, ratio: b_ratio, first: b_first, second: b_second, .. }) => {
            a_axis == b_axis && (a_ratio - b_ratio).abs() < 0.002 && same_shape(a_first, b_first) && same_shape(a_second, b_second)
        }
        _ => false,
    }
}

/// The tree with `pane` docked beside the last pane it has: where a pane goes that a layout lists as floating, or that has no place in the shape.
fn docked(root: Node, pane: PaneId) -> Node {
    let last = root.leaves().last().copied();
    match last {
        Some(last) => root.insert_leaf(last, pane, Direction::Right, 0.5),
        None => Node::Leaf(pane),
    }
}

/// The tabs of `live` as a layout of `project` named `name` holds them: each arrangement with the folder of each pane (`cwd_of`), the pane that had the keyboard, who each pane is (the session
/// the agent told, and what the pane is called, `label_of`), and the panes that float. `front` is the place in `live.tabs` of the tab that is in front, and `window` where the window stands.
pub fn capture(name: &str, project: &str, live: &Live, front: Option<usize>, window: Option<WindowState>, cwd_of: &dyn Fn(PaneId) -> Option<String>, label_of: &dyn Fn(PaneId) -> String) -> Layout {
    let tabs = live
        .tabs
        .iter()
        .map(|tab| Slot {
            root: tab.root.to_state(cwd_of),
            run: live.run,
            focused: tab.focused,
            name: tab.name.clone(),
            pinned: tab.pinned,
            kept: tab.kept_with.is_some(),
            zoomed: tab.zoomed,
            floats: tab.floats.clone(),
            frames: tab.frames.clone(),
            who: tab
                .root
                .leaves()
                .into_iter()
                .chain(tab.floats.iter().copied())
                .map(|id| (id, Who { session: live.sessions.get(&id).cloned(), label: label_of(id) }))
                .collect(),
        })
        .collect();
    Layout { name: name.to_string(), project: project.to_string(), tabs, front, window, automatic: false }
}

/// The tabs of the window as they will stand when `layout` is put back over them: the panes that are open and that the layout names, found by who they were, are gathered into the tabs of the layout in the
/// shape they had; the tabs that were open are used again where one of them holds the panes of a tab of the layout (it keeps its number, so what hangs on it stays), and what is left in such a tab, and every tab the layout
/// says nothing of, stays too, after the tabs of the layout. No pane is closed or made. A pane of the layout that is not open is listed in `missing` and is left out of the shape. A pane that floated
/// floats again as it stood (`Made::floats`) where the layout kept that, and is docked beside the last pane of the tab where it did not (a layout from before kept none) or where the tab has no other pane.
/// A pane that the layout does not name goes on floating as it did (`LiveTab::floated`), in the tab it is left in.
pub fn plan(layout: &Layout, live: &Live) -> Plan {
    let among: BTreeSet<PaneId> = live.tabs.iter().flat_map(|tab| tab.root.leaves().into_iter().chain(tab.floats.iter().copied())).collect();
    let mut taken: BTreeSet<PaneId> = BTreeSet::new();
    let mut missing: Vec<Missing> = Vec::new();
    let mut found: Vec<Option<Found>> = Vec::new();
    for (at, slot) in layout.tabs.iter().enumerate().take(MOST_TABS) {
        let mut resolved: BTreeMap<u32, PaneId> = BTreeMap::new();
        let mut claimed: Vec<PaneId> = Vec::new();
        let mut gone: Vec<u32> = Vec::new();
        let root = {
            let mut resolve = |number: PaneId, _cwd: Option<&str>| -> Option<PaneId> {
                match find(live, slot.run, number, slot.who.get(&number), &taken, &among) {
                    Some(id) => {
                        taken.insert(id);
                        claimed.push(id);
                        resolved.insert(number, id);
                        Some(id)
                    }
                    None => {
                        // A pane that is open and that a tab before this one took is not missing: it is there, in the other tab.
                        if find(live, slot.run, number, slot.who.get(&number), &BTreeSet::new(), &among).is_none() {
                            gone.push(number);
                        }
                        None
                    }
                }
            };
            Node::from_state(&slot.root, &mut resolve)
        };
        let mut root = root;
        // The floats that come back floating, with how each stood: the panes that a frame names are turned to the panes that are open once every pane of the tab is found.
        let mut floating: Vec<(PaneId, &FloatState)> = Vec::new();
        for &number in &slot.floats {
            if slot_leaf(slot, number) {
                continue;
            }
            match find(live, slot.run, number, slot.who.get(&number), &taken, &among) {
                Some(id) => {
                    taken.insert(id);
                    claimed.push(id);
                    resolved.insert(number, id);
                    // A float floats again where the layout kept how it stood, the tab has a pane left in its arrangement and a float is still allowed; otherwise it docks.
                    match slot.frames.iter().find(|frame| frame.pane == number) {
                        Some(frame) if root.is_some() && floating.len() < MOST_FLOATS => floating.push((id, frame)),
                        _ => {
                            root = Some(match root.take() {
                                Some(tree) => docked(tree, id),
                                None => Node::Leaf(id),
                            });
                        }
                    }
                }
                None => {
                    if find(live, slot.run, number, slot.who.get(&number), &BTreeSet::new(), &among).is_none() {
                        gone.push(number);
                    }
                }
            }
        }
        for number in gone {
            let who = slot.who.get(&number);
            missing.push(Missing {
                tab: at,
                pane: number,
                label: who.map(|who| who.label.clone()).unwrap_or_default(),
                can_return: who.is_some_and(|who| who.session.is_some()),
            });
        }
        let floats: Vec<MadeFloat> = floating.into_iter().map(|(id, frame)| MadeFloat { pane: id, frame: turned(frame, id, &resolved) }).collect();
        found.push(root.map(|root| Found { root, floats, panes: claimed, resolved }));
    }
    // The tab of the window that each tab of the layout is made in: the one that holds most of its panes, the earlier one where two hold as many, and no tab twice.
    let mut host_of: Vec<Option<usize>> = vec![None; found.len()];
    let mut hosting: BTreeSet<usize> = BTreeSet::new();
    for (at, slot) in found.iter().enumerate() {
        let Some(slot) = slot else { continue };
        let best = live
            .tabs
            .iter()
            .enumerate()
            .filter(|(place, _)| !hosting.contains(place))
            .map(|(place, tab)| (slot.panes.iter().filter(|pane| tab.root.contains(**pane)).count(), place))
            .filter(|(overlap, _)| *overlap > 0)
            .max_by(|(a_overlap, a_place), (b_overlap, b_place)| a_overlap.cmp(b_overlap).then(b_place.cmp(a_place)));
        if let Some((_, place)) = best {
            host_of[at] = Some(place);
            hosting.insert(place);
        }
    }
    let every_claimed: BTreeSet<PaneId> = found.iter().flatten().flat_map(|slot| slot.panes.iter().copied()).collect();
    let mut made: Vec<Made> = Vec::new();
    let mut made_from: Vec<Option<usize>> = Vec::new();
    for (at, slot) in found.iter().enumerate() {
        let Some(slot) = slot else { continue };
        let saved = &layout.tabs[at];
        let mut root = slot.root.clone();
        keep_shares(&mut root);
        let host = host_of[at].map(|place| &live.tabs[place]);
        let focused = slot
            .resolved
            .get(&saved.focused)
            .copied()
            .filter(|pane| root.contains(*pane) || slot.floats.iter().any(|float| float.pane == *pane))
            // Where the pane that had the keyboard when the layout was kept is not open, the keyboard stays with the pane that has it, tiled or floating, unless it is put away there.
            .or_else(|| host.map(|tab| tab.focused).filter(|pane| root.contains(*pane) || slot.floats.iter().any(|float| float.pane == *pane && !float.frame.minimized)))
            .unwrap_or_else(|| root.leaves()[0]);
        let zoomed = saved.zoomed.and_then(|zoomed| slot.resolved.get(&zoomed).copied()).and_then(|zoomed| crate::layout::keep_zoom(Some(zoomed), &root));
        // The keyboard is never in a pane that is not drawn: the float that has it comes back drawn.
        let mut floats = slot.floats.clone();
        for float in floats.iter_mut().filter(|float| float.pane == focused) {
            float.frame.minimized = false;
        }
        made_from.push(Some(at));
        made.push(Made {
            id: host.map(|tab| tab.id),
            root,
            floats,
            focused,
            name: saved.name.clone().or_else(|| host.and_then(|tab| tab.name.clone())),
            kept_with: host
                .and_then(|tab| tab.kept_with.clone())
                .or_else(|| (saved.kept && !layout.project.is_empty()).then(|| PathBuf::from(&layout.project))),
            pinned: saved.pinned,
            zoomed,
            from: Some(at),
        });
    }
    // What the tabs of the window were left with, in the order they stood: a tab that hosts one of the layout's tabs keeps what the layout does not name as a tab of its own; a tab that
    // hosts none keeps its number and what is left of it; a tab that the layout says nothing of stays as it was.
    let hosts: BTreeSet<usize> = host_of.iter().flatten().copied().collect();
    let mut rest: Vec<Made> = Vec::new();
    for (place, tab) in live.tabs.iter().enumerate() {
        let leaving: Vec<PaneId> = tab.root.leaves().into_iter().filter(|pane| every_claimed.contains(pane)).collect();
        let mut tree = Some(tab.root.clone());
        for pane in &leaving {
            tree = tree.and_then(|tree| tree.remove(*pane));
        }
        let Some(mut tree) = tree else { continue };
        let hosted = hosts.contains(&place);
        // What floated over the tab and is left in it floats again: the layout moves the panes it names and leaves the others as they stood.
        let floats = floats_that_stay(&mut tree, &tab.floated, &every_claimed);
        let kept = Made {
            id: (!hosted).then_some(tab.id),
            focused: if tree.contains(tab.focused) || floats.iter().any(|float| float.pane == tab.focused) { tab.focused } else { tree.leaves()[0] },
            zoomed: crate::layout::keep_zoom(tab.zoomed, &tree),
            root: tree,
            floats,
            name: if hosted { None } else { tab.name.clone() },
            kept_with: tab.kept_with.clone(),
            pinned: if hosted { false } else { tab.pinned },
            from: None,
        };
        rest.push(kept);
    }
    let front = layout.front.and_then(|front| made_from.iter().position(|from| *from == Some(front))).or(if made.is_empty() { None } else { Some(0) });
    let mut tabs = made;
    tabs.extend(rest);
    let changed = tabs.len() != live.tabs.len()
        || tabs.iter().zip(&live.tabs).any(|(now, was)| {
            now.id != Some(was.id)
                || !same_shape(&now.root, &was.root)
                || now.name != was.name
                || now.pinned != was.pinned
                || (now.zoomed != was.zoomed)
                || !same_floats(&now.floats, was, &every_claimed)
        });
    Plan { tabs, front, missing, changed }
}

/// Whether the pane with this number is a leaf of the arrangement of the tab (a float that is also a leaf is not docked twice).
fn slot_leaf(slot: &Slot, number: u32) -> bool {
    fn has(node: &NodeState, number: u32) -> bool {
        match node {
            NodeState::Leaf { pane, .. } => *pane == number,
            NodeState::Split { first, second, .. } => has(first, number) || has(second, number),
        }
    }
    has(&slot.root, number)
}

/// Why a layout was not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The name has nothing in it once it is tidied.
    NoName,
    /// The project has the most layouts it keeps, or the Computer has.
    TooMany,
    /// There is no tab to keep.
    NoTabs,
    /// The name is one of the built-in arrangements (`top`, `row`, `col`, `grid`), which `tab new --layout` takes by those words: a layout of a person's never answers to one.
    Reserved,
}

/// What a row of the page of layouts does (`Choice::Layout`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Put the layout of that name back.
    Switch(String),
    /// Put back what the last switch took away.
    Undo,
    /// Keep the tabs as they stand now under that name: a new name, or the name of a layout that is replaced.
    Save(String),
    /// Take the layout of that name away.
    Delete(String),
}

/// What `save` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    /// A layout of a new name.
    Added,
    /// A layout of that name was there, and is replaced; what it held of tabs that are not open now is kept in it.
    Replaced { kept_unopen: usize },
}

/// The layouts of one project, the named ones, in the order they were made.
pub fn of_project<'a>(all: &'a [Layout], project: &str) -> Vec<&'a Layout> {
    all.iter().filter(|layout| layout.project == project && !layout.automatic).collect()
}

/// The layout a switch or a change left behind for the project, if there is one.
pub fn previous<'a>(all: &'a [Layout], project: &str) -> Option<&'a Layout> {
    all.iter().find(|layout| layout.project == project && layout.automatic)
}

/// The named layout of the project with this name.
pub fn find_named<'a>(all: &'a [Layout], project: &str, name: &str) -> Option<&'a Layout> {
    all.iter().find(|layout| layout.project == project && !layout.automatic && same_name(&layout.name, name))
}

/// The tabs of a layout that is replaced and that hold a Thread which is not open now, so that putting the new layout back after the Thread is opened again finds it: they are kept behind the
/// tabs of the new one. A tab that has nothing that can return is not kept, as nothing of it can ever be found again.
fn unopen_slots(old: &Layout, live: &Live) -> Vec<Slot> {
    let plan = plan(old, live);
    let mut keep: Vec<Slot> = Vec::new();
    for (at, slot) in old.tabs.iter().enumerate() {
        if plan.missing.iter().any(|missing| missing.tab == at && missing.can_return) {
            keep.push(slot.clone());
        }
    }
    keep
}

/// Keeps `layout` in `all` under its name: a new name is added, and the layout of that name is replaced, keeping what it held of tabs that cannot be seen now. The one that was replaced is returned,
/// for the project's automatic layout to hold the place of.
pub fn save(all: &mut Vec<Layout>, mut layout: Layout, live: &Live) -> Result<(Saved, Option<Layout>), Refused> {
    layout.name = layout.name.trim().to_string();
    if layout.name.is_empty() {
        return Err(Refused::NoName);
    }
    if crate::layout::valid_preset(&layout.name.to_lowercase()) {
        return Err(Refused::Reserved);
    }
    if layout.tabs.is_empty() {
        return Err(Refused::NoTabs);
    }
    layout.automatic = false;
    layout.tabs.truncate(MOST_TABS);
    let there = all.iter().position(|other| other.project == layout.project && !other.automatic && same_name(&other.name, &layout.name));
    match there {
        Some(at) => {
            let old = all[at].clone();
            let mut kept = 0;
            for slot in unopen_slots(&old, live) {
                if layout.tabs.len() < MOST_TABS {
                    layout.tabs.push(slot);
                    kept += 1;
                }
            }
            all[at] = layout;
            Ok((Saved::Replaced { kept_unopen: kept }, Some(old)))
        }
        None => {
            let mine = all.iter().filter(|other| other.project == layout.project && !other.automatic).count();
            let named = all.iter().filter(|other| !other.automatic).count();
            if mine >= MOST_PER_PROJECT || named >= MOST_IN_ALL {
                return Err(Refused::TooMany);
            }
            all.push(layout);
            Ok((Saved::Added, None))
        }
    }
}

/// Takes the named layout of the project out of `all` and returns it.
pub fn remove(all: &mut Vec<Layout>, project: &str, name: &str) -> Option<Layout> {
    let at = all.iter().position(|layout| layout.project == project && !layout.automatic && same_name(&layout.name, name))?;
    Some(all.remove(at))
}

/// Makes `held` the project's automatic layout, named `name`: the place of what a switch or a change took away, so that it can be undone. There is one for each project.
pub fn keep_behind(all: &mut Vec<Layout>, project: &str, name: &str, mut held: Layout) {
    held.automatic = true;
    held.project = project.to_string();
    held.name = name.to_string();
    all.retain(|layout| !(layout.project == project && layout.automatic));
    all.push(held);
}

/// What a name typed is as a layout's name: one line, no run of blanks, not too long. Nothing for words with nothing in them.
pub fn tidy_name(typed: &str) -> Option<String> {
    let one_line: String = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.is_empty() {
        return None;
    }
    let clean: String = one_line.chars().filter(|ch| !ch.is_control()).collect();
    let clean = clean.trim();
    if clean.is_empty() {
        return None;
    }
    Some(crate::graphemes::head(clean, MOST_NAME).trim_end().to_string())
}

#[cfg(test)]
mod tests;
