//! A layout that names a pane that is not there or the same pane twice, and a layout file that was cut short (b490, item t5 of
//! `build107_rex_p1a_panes_focus_and_fade`): no window and no server. `mend::tab` is given the tab as it was saved and the question of what exists, and the
//! file is a file of a temporary folder. Each case must load without a panic, leave no hole and no pane twice, keep every pane that is real, and be counted,
//! so that the window says it once.

use super::mend::{self, Mended};
use super::*;
use std::collections::{BTreeMap, HashSet};

fn leaf(pane: u32) -> NodeState {
    NodeState::Leaf { pane, cwd: Some(format!("/work/{pane}")) }
}

fn columns(first: NodeState, second: NodeState) -> NodeState {
    NodeState::Split { axis: AxisState::Columns, ratio: 0.5, first: Box::new(first), second: Box::new(second) }
}

fn rows(first: NodeState, second: NodeState) -> NodeState {
    NodeState::Split { axis: AxisState::Rows, ratio: 0.5, first: Box::new(first), second: Box::new(second) }
}

fn saved(root: NodeState, focused: u32) -> TabState {
    TabState { root, focused, name: None, kept_with: None, pinned: false, marks: BTreeMap::new(), zoomed: None, managers: Vec::new(), agents: BTreeMap::new(), floats: Vec::new(), panel: None }
}

fn float_of(pane: u32) -> FloatState {
    serde_json::from_str(&format!("{{\"pane\": {pane}}}")).expect("a float of one pane")
}

fn panes(tab: &TabState) -> Vec<u32> {
    let mut found = Vec::new();
    tab.root.panes_in_order(&mut found);
    found.into_iter().map(|(pane, _)| pane).collect()
}

fn there(real: &[u32]) -> impl Fn(u32) -> bool + '_ {
    move |pane| real.contains(&pane)
}

#[test]
fn a_split_that_names_a_pane_that_is_not_there_loses_that_place_and_its_neighbour_takes_the_room() {
    let tab = saved(columns(leaf(1), columns(leaf(9), leaf(2))), 1);
    let (mended, said) = mend::tab(&tab, &there(&[1, 2]), &mut HashSet::new()).expect("two real panes are left");
    assert_eq!(panes(&mended), [1, 2]);
    assert_eq!(said, Mended { gone: 1, ..Mended::default() });
    assert_eq!(said.count(), 1);
    assert!(matches!(mended.root, NodeState::Split { ref first, ref second, .. } if matches!(**first, NodeState::Leaf { pane: 1, .. }) && matches!(**second, NodeState::Leaf { pane: 2, .. })), "no split with one child is left: {:?}", mended.root);
}

#[test]
fn two_leaves_that_name_the_same_pane_keep_the_first_one_and_its_folder() {
    let tab = saved(columns(leaf(3), columns(leaf(3), leaf(4))), 3);
    let (mended, said) = mend::tab(&tab, &there(&[3, 4]), &mut HashSet::new()).expect("two real panes are left");
    assert_eq!(panes(&mended), [3, 4], "the pane is in the layout once, in the first place that named it");
    assert_eq!(said, Mended { twice: 1, ..Mended::default() });
    let mut folders = Vec::new();
    mended.root.panes_in_order(&mut folders);
    assert_eq!(folders[0], (3, Some("/work/3".to_string())));
}

#[test]
fn a_tab_that_is_two_leaves_of_one_pane_is_that_pane_alone() {
    let tab = saved(rows(leaf(3), leaf(3)), 3);
    let (mended, said) = mend::tab(&tab, &there(&[3]), &mut HashSet::new()).expect("the pane is real");
    assert!(matches!(mended.root, NodeState::Leaf { pane: 3, .. }), "{:?}", mended.root);
    assert_eq!(said.twice, 1);
}

#[test]
fn a_tab_whose_panes_are_all_missing_is_no_tab() {
    let tab = saved(columns(leaf(8), leaf(9)), 8);
    assert!(mend::tab(&tab, &there(&[1, 2]), &mut HashSet::new()).is_none());
}

#[test]
fn a_pane_that_two_tabs_name_stays_in_the_first_and_a_tab_that_had_only_it_goes() {
    let (first, second, third) = (saved(columns(leaf(5), leaf(6)), 5), saved(columns(leaf(5), leaf(7)), 7), saved(leaf(5), 5));
    let mut used = HashSet::new();
    let real = [5, 6, 7];
    let (first, said) = mend::tab(&first, &there(&real), &mut used).unwrap();
    assert_eq!((panes(&first), said.count()), (vec![5, 6], 0));
    let (second, said) = mend::tab(&second, &there(&real), &mut used).unwrap();
    assert_eq!((panes(&second), said.twice), (vec![7], 1), "the second tab keeps what is its own");
    assert!(mend::tab(&third, &there(&real), &mut used).is_none(), "a tab that was only a pane of another is not a tab");
}

#[test]
fn a_float_that_names_a_pane_of_the_tree_or_a_pane_twice_or_a_pane_that_is_not_there_is_left_out() {
    let mut tab = saved(columns(leaf(1), leaf(2)), 1);
    tab.floats = vec![float_of(1), float_of(7), float_of(7), float_of(99)];
    let (mended, said) = mend::tab(&tab, &there(&[1, 2, 7]), &mut HashSet::new()).unwrap();
    assert_eq!(mended.floats.iter().map(|float| float.pane).collect::<Vec<_>>(), [7]);
    assert_eq!(said, Mended { gone: 1, twice: 2, ..Mended::default() });
}

#[test]
fn a_layout_that_agrees_with_itself_is_not_changed_and_not_told() {
    let mut tab = saved(columns(rows(leaf(1), leaf(2)), columns(leaf(3), leaf(4))), 2);
    tab.floats = vec![float_of(5)];
    tab.zoomed = Some(2);
    tab.name = Some("Auf Wiedersehen \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466} \u{1f1e9}\u{1f1ea} \u{5e9}\u{5dc}\u{5d5}\u{5dd}".to_string());
    let (mended, said) = mend::tab(&tab, &|_| true, &mut HashSet::new()).unwrap();
    assert_eq!(mended, tab, "a tab that has nothing wrong is the tab that was read");
    assert_eq!(said, Mended::default());
    assert_eq!(said.count(), 0);
}

#[test]
fn a_share_that_is_not_a_number_is_made_a_half_and_told() {
    let tab = saved(NodeState::Split { axis: AxisState::Columns, ratio: f32::NAN, first: Box::new(leaf(1)), second: Box::new(leaf(2)) }, 1);
    let (mended, said) = mend::tab(&tab, &|_| true, &mut HashSet::new()).unwrap();
    assert!(matches!(mended.root, NodeState::Split { ratio, .. } if ratio == 0.5), "{:?}", mended.root);
    assert_eq!(said.other, 1);
}

#[test]
fn a_big_tree_with_missing_panes_and_panes_twice_comes_out_with_every_real_pane_once() {
    // Twelve real panes, each named once or more, with some named in places that come before them and some not real at all.
    let mut root = leaf(1);
    for n in 2..=30u32 {
        let pane = if n % 3 == 0 { 1 + (n % 12) } else { n };
        root = if n % 2 == 0 { columns(root, leaf(pane)) } else { rows(leaf(pane), root) };
    }
    let real: Vec<u32> = (1..=12).collect();
    let tab = saved(root, 1);
    let (mended, said) = mend::tab(&tab, &|pane| real.contains(&pane), &mut HashSet::new()).expect("real panes are left");
    let found = panes(&mended);
    let unique: HashSet<u32> = found.iter().copied().collect();
    assert_eq!(found.len(), unique.len(), "no pane twice: {found:?}");
    assert!(found.iter().all(|pane| real.contains(pane)), "no pane that is not there: {found:?}");
    let named: HashSet<u32> = (1..=30u32).map(|n| if n % 3 == 0 && n > 1 { 1 + (n % 12) } else { n }).filter(|pane| real.contains(pane)).collect();
    assert_eq!(unique, named, "every real pane that the layout named is kept");
    assert!(said.gone > 0 && said.twice > 0);
}

#[test]
fn a_layout_file_that_was_cut_short_loads_the_tabs_that_were_whole_at_every_place_it_can_be_cut() {
    let tab = |name: &str, pane: u32| TabState { name: Some(name.to_string()), ..saved(columns(leaf(pane), leaf(pane + 1)), pane) };
    let state = State { server_id: 7, active: 1, tabs: vec![tab("one", 1), tab("two", 3), tab("three", 5)], ..State::default() };
    let text = serde_json::to_string_pretty(&state).unwrap();
    let mut most = 0;
    for cut in 0..=text.len() {
        if !text.is_char_boundary(cut) {
            continue;
        }
        let part = &text[..cut];
        let Some(closed) = mend::close_cut(part) else {
            continue;
        };
        let read = read_what_can_be_read(&closed).unwrap_or_else(|| panic!("what was closed at {cut} is a layout: {closed}"));
        assert!(read.tabs.len() <= 3 && read.tabs.len() >= most.min(read.tabs.len()), "a longer text never reads fewer tabs ({cut})");
        assert!(read.tabs.is_empty() || read.active < read.tabs.len(), "the tab in front is one of the tabs, where there are tabs ({cut})");
        most = most.max(read.tabs.len());
    }
    assert_eq!(most, 3, "the whole text reads all three");
    let after_two = text.find("\"three\"").expect("the third tab is in the text");
    let closed = mend::close_cut(&text[..after_two]).expect("a text cut inside the third tab is closed");
    let read = read_what_can_be_read(&closed).expect("a layout");
    assert_eq!(
        read.tabs.iter().map(|tab| tab.name.as_deref().unwrap_or("")).collect::<Vec<_>>(),
        ["one", "two", ""],
        "the third tab was cut after its panes were written and before its name: it comes back with its panes and without the name"
    );
    assert_eq!(panes(&read.tabs[2]), [5, 6], "what was whole of the third tab is kept: its two panes");
}

#[test]
fn a_text_that_is_not_a_layout_at_all_is_closed_to_nothing() {
    for text in ["", "   ", "not json", "\u{ff}\u{fe}", "[1, 2", "\"abc"] {
        assert!(mend::close_cut(text).and_then(|closed| read_what_can_be_read(&closed)).is_none_or(|state| state.tabs.is_empty()), "{text:?}");
    }
}

#[test]
fn a_big_cut_file_is_not_searched_for_longer_than_a_file_of_a_few_tabs() {
    let tab = saved(leaf(1), 1);
    let one = serde_json::to_string(&tab).unwrap().len() + 1;
    let state = State { tabs: vec![tab; 700_000 / one], ..State::default() };
    let text = serde_json::to_string(&state).unwrap();
    assert!((1 << 19..=1 << 20).contains(&text.len()), "a text that is big and still within what `close_cut` tries: {} bytes", text.len());
    let started = std::time::Instant::now();
    let _ = mend::close_cut(&text[..text.len() - 7]);
    assert!(
        started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(10)),
        "the search for where to cut is bounded: {:?}",
        started.elapsed()
    );
}

fn state_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-mend-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_state_file_that_is_half_written_loads_what_was_whole_and_says_it_was_mended_and_keeps_a_copy() {
    let dir = state_folder("cut");
    let path = dir.join("state.json");
    let tab = |name: &str, pane: u32| TabState { name: Some(name.to_string()), ..saved(columns(leaf(pane), leaf(pane + 1)), pane) };
    let state = State { server_id: 7, tabs: vec![tab("one", 1), tab("two", 3), tab("three", 5)], ..State::default() };
    let text = serde_json::to_string_pretty(&state).unwrap();
    let cut = text.find("\"three\"").unwrap() + 4;
    std::fs::write(&path, &text[..cut]).unwrap();
    let loaded = State::load_from(&path);
    assert_eq!(
        loaded.tabs.iter().map(|tab| tab.name.clone().unwrap_or_default()).collect::<Vec<_>>(),
        ["one", "two", ""],
        "the third tab was cut after its panes: it comes back with its panes and without its name"
    );
    assert!(loaded.mended.0 > 0, "the window is told that the layout was mended");
    assert!(loaded.unread.0.is_none(), "and not that it could not be read: it was read as far as it was whole");
    assert!(dir.join("state.json.bad").exists(), "what was cut is kept, as every layout that cannot be read whole is");
    // A whole file is told of nothing.
    state.save_to(&path).unwrap();
    assert_eq!(State::load_from(&path).mended.0, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_state_file_that_is_cut_before_its_first_tab_loads_as_a_layout_with_no_tab_and_no_panic() {
    let dir = state_folder("cut-early");
    let path = dir.join("state.json");
    for text in ["{\"server_id\": 7, \"tabs\": [{\"root\": {\"split\": {\"axis\": \"col", "{", "{\"tabs\": [", "{\"tabs\": [{"] {
        std::fs::write(&path, text).unwrap();
        let loaded = State::load_from(&path);
        assert!(loaded.tabs.is_empty(), "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
