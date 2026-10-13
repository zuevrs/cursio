//! What the row of tabs needs that has nothing to do with a window: putting
//! the tabs in a new order, naming them, and the picture of one being carried.

use crate::theme::Theme;
use crate::scale::px;
use gpui_kit::{
    Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, };
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The longest name a tab is given; a tab shows far less, but the name is
/// the user's.
pub const MAX_NAME: usize = 60;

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

/// Where the tab `carried` goes when it is carried to the chip of the folded tabs of `project`, and not to a tab of
/// it: after the last tab of that project among the others (the place it is moved to, as `move_item` has it).
pub fn place_in(projects: &[Option<&Path>], carried: usize, project: &Path) -> usize {
    let others: Vec<Option<&Path>> =
        projects.iter().enumerate().filter(|(ix, _)| *ix != carried).map(|(_, project)| *project).collect();
    place_for(&others, Some(project))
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

/// The least a tab is wide, while there are more of them than fit; and the
/// gap between two.
pub const MIN_WIDTH: f32 = 92.0;
pub const GAP: f32 = 4.0;

/// How high a tab is, and so is what else stands in the strip's row (the chip of folded tabs, the list of all
/// tabs, the project's chip): a thing to click is never lower than this.
pub const HEIGHT: f32 = 24.0;
/// The disc of a pane in a tab, and how much of it shows from behind the disc in front of it.
pub const DISC: f32 = 16.0;
pub const PEEK: f32 = 6.0;

/// How wide each tab is when there are more of them than the row shows, so
/// that the row shows whole tabs and not a piece of one at its edge: as many
/// as fit, each of the same width, which is at least `MIN_WIDTH`. A row that
/// is moved a tab at a time (by going to a tab) then stands at a place
/// between two. `None` while they all fit, or when the room is not known yet.
pub fn cell_width(room: f32, count: usize) -> Option<f32> {
    if count < 2 || room < MIN_WIDTH {
        return None;
    }
    let needed = count as f32 * MIN_WIDTH + (count - 1) as f32 * GAP;
    if needed <= room {
        return None;
    }
    let shown = ((room + GAP) / (MIN_WIDTH + GAP)).floor().max(1.0);
    Some((room + GAP) / shown - GAP)
}

/// The name of a project as the label of its tabs is, and how wide that is.
pub fn label_of(name: &str) -> (String, f32) {
    const MOST: usize = 14;
    let shown: String = if name.chars().count() > MOST {
        name.chars().take(MOST - 1).chain(std::iter::once('\u{2026}')).collect()
    } else {
        name.to_string()
    };
    // The dot, the room round the word, the mark that it folds, and a letter being about so wide.
    let width = 36.0 + shown.chars().count() as f32 * 6.6;
    (shown, width)
}

/// Which tabs begin a run of two or more of one project (a tab with a label),
/// given the project of each, and what the labels need in all.
pub fn label_starts(projects: &[Option<&Path>]) -> Vec<bool> {
    (0..projects.len())
        .map(|ix| {
            projects[ix].is_some()
                && (ix == 0 || projects[ix - 1] != projects[ix])
                && projects.get(ix + 1).is_some_and(|next| *next == projects[ix])
        })
        .collect()
}

/// What the strip of tabs shows: a tab, or one chip for a run of the tabs of a project that is folded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Tab(usize),
    /// The tabs (by their places) that the chip stands for, and the project they are of.
    Folded { root: PathBuf, tabs: Vec<usize> },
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

/// Where in the strip the tab at `ix` is: the place of its own chip, or of the one that stands for it.
pub fn slot_of(items: &[Item], ix: usize) -> Option<usize> {
    items.iter().position(|item| match item {
        Item::Tab(at) => *at == ix,
        Item::Folded { tabs, .. } => tabs.contains(&ix),
    })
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
/// not too long. A name with nothing in it means "no name": the tab goes
/// back to showing what is running in it.
pub fn clean_name(typed: &str) -> Option<String> {
    let line: Vec<&str> = typed
        .split(|ch: char| ch.is_whitespace() || ch.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    // What is not for the eye (a zero-width mark, one that turns the text round) is no part of a name that is read.
    let name: String = line.join(" ").chars().filter(|ch| !is_unseen(*ch)).collect();
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    Some(name.chars().take(MAX_NAME).collect::<String>().trim_end().to_string())
}

/// A character that takes no room and says nothing, or that makes text run the other way round: pasted into a name
/// it would pass for nothing and change what the rest looks like.
fn is_unseen(ch: char) -> bool {
    matches!(ch, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
}

/// What a tab says of itself, as its name and, after it, where it is: the name a person gave it, which is all it says, or,
/// with none (or one that has nothing in it), what runs in it and the folder it is in, as they are.
pub fn title_of(given: Option<&str>, running: (String, Option<String>)) -> (String, Option<String>) {
    match given.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => (name.to_string(), None),
        None => running,
    }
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
}

impl TabGhost {
    pub fn new(label: SharedString, theme: Theme) -> Self {
        TabGhost { label, theme }
    }
}

impl Render for TabGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .h(px(HEIGHT))
            .px(px(12.0))
            .max_w(px(200.0))
            .flex()
            .items_center()
            .rounded_full()
            .border_1()
            .border_color(theme.pill_active_border)
            .bg(theme.pill_active)
            .text_size(px(12.5))
            .text_color(theme.text)
            .overflow_hidden()
            .whitespace_nowrap()
            .opacity(0.92)
            .child(self.label.clone())
    }
}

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
    fn a_tab_carried_to_a_project_goes_after_its_last_tab() {
        let tabs = paths(&["/a", "/b", "/a", "", "/b"]);
        // The first tab, of /a, to /b: after the last of /b (the end), the others having closed the gap.
        assert_eq!(place_in(&tabs, 0, Path::new("/b")), 4);
        let mut moved: Vec<usize> = (0..tabs.len()).collect();
        assert!(move_item(&mut moved, 0, 4));
        assert_eq!(moved, [1, 2, 3, 4, 0]);
        // The last one, of /b, to /a: after the last tab of /a.
        assert_eq!(place_in(&tabs, 4, Path::new("/a")), 3);
        // The other /b tab to /a, which stands before it: it is moved back to just after /a.
        assert_eq!(place_in(&tabs, 1, Path::new("/a")), 2);
        // A project that has no tab: the end.
        assert_eq!(place_in(&tabs, 2, Path::new("/c")), 4);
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
                    assert!(count as f32 * MIN_WIDTH + (count - 1) as f32 * GAP <= room, "{count} in {room}");
                    continue;
                };
                assert!(width >= MIN_WIDTH - 0.001, "{width} in {room}");
                // A whole number of them fill the row, to the pixel.
                let shown = ((room + GAP) / (width + GAP)).round();
                assert!(shown >= 1.0);
                assert!((shown * width + (shown - 1.0) * GAP - room).abs() < 0.01, "{shown} of {width} in {room}");
                // And there are more than that, or it would not have come to this.
                assert!(count as f32 > shown, "{count} tabs, {shown} shown in {room}");
            }
        }
    }

    #[test]
    fn what_is_clicked_in_the_bar_is_at_least_24_px_and_fits_in_it() {
        // The floor of a thing to click; a tab is far wider than that, even at its least.
        const { assert!(HEIGHT >= 24.0 && crate::controls::ICON_BUTTON >= 24.0 && MIN_WIDTH >= 24.0) };
        // The bar has air above and below them, and a tab (with its 1 px border) has some round its disc.
        assert!(crate::workspace::BAR_HEIGHT >= HEIGHT.max(crate::controls::ICON_BUTTON) + 12.0);
        const { assert!(HEIGHT - 2.0 - DISC >= 4.0, "a disc has no air in its tab") };
        // The disc behind shows a part of itself, as the scripts click it: not nothing, and not the half of it.
        const { assert!(PEEK >= 5.0 && PEEK < DISC / 2.0, "the part of a disc that shows is too little or too much") };
    }

    #[test]
    fn a_run_of_tabs_of_one_project_has_a_label_at_its_start() {
        let tabs = paths(&["/a", "/a", "/b", "", "/c", "/c", "/c", "/a"]);
        assert_eq!(label_starts(&tabs), [true, false, false, false, true, false, false, false]);
        assert!(label_starts(&[]).is_empty());
        assert_eq!(label_starts(&paths(&["/a"])), [false]);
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
        assert!(cut.chars().all(|ch| ch == 'ж'));
    }

    #[test]
    fn a_name_is_one_trimmed_line_of_sixty_characters_at_most_with_nothing_in_it_that_is_not_text() {
        assert_eq!(MAX_NAME, 60);
        // A name of exactly the most stays whole; one more is cut, and a blank that ends the cut does not stay.
        let most = "n".repeat(MAX_NAME);
        assert_eq!(clean_name(&most).as_deref(), Some(most.as_str()));
        assert_eq!(clean_name(&format!("{most}n")).unwrap().chars().count(), MAX_NAME);
        let cut = clean_name(&format!("{} tail", "w".repeat(MAX_NAME - 1))).unwrap();
        assert_eq!(cut, "w".repeat(MAX_NAME - 1), "the space at the cut is not part of the name");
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
    }
}
