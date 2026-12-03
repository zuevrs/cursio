//! The row of tabs where more agents are ready than it has room for (the owner's A1163f: the star, ten agents' marks and the `+` ran past the card): how many tabs a row holds, how wide each is
//! drawn, which agents have no tab and are the first rows of the `+` instead, and in which order. The plan is data and needs no window; the window's own test is
//! `window_tests::agent_strip_fits_card`.

use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};

/// An agent of the window's list, ready, and the Thread's own where `own` says so.
fn agent(n: usize, own: bool) -> AgentRow {
    let name = format!("Stand-in {n:02}");
    AgentRow { id: crate::catalogue::slug(&name), name, word: String::new(), command: String::new(), note: String::new(), lacks: String::new(), in_use: own, open: 0 }
}

/// The plan with a tab for every one of `count` ready agents, the Thread's own the one at `own_at` in the window's list.
fn crowd(count: usize, own_at: usize) -> Tabs {
    let rows: Vec<AgentRow> = (0..count).map(|n| agent(n, n == own_at)).collect();
    let current = rows[own_at].name.clone();
    tabs(&AgentList { rows, current, ..AgentList::default() }).expect("two agents at least are ready")
}

/// How wide a row is that holds `count` tabs at their narrowest and not one more.
fn row_of(count: usize) -> f32 {
    count as f32 * LEAST_TAB + count.saturating_sub(1) as f32 * TAB_GAP
}

// Mended to the new fact (b4861: the nine of Cursor's picker are the AGENTS' tabs, and the star and the `+` stand beside them, so a row holds `MOST_TABS + FRAME_TABS` tabs at the most): a row that
// has the room for more still holds that many, so "one more would not stand" holds only below that number.
#[test]
fn a_row_holds_as_many_tabs_as_fit_at_their_narrowest_up_to_nine_agents_and_the_star_and_the_plus_and_draws_each_as_wide_as_the_room_allows() {
    let most = MOST_TABS + FRAME_TABS;
    for tenth in 0..4000 {
        let room = tenth as f32 / 10.0;
        let held = tabs_that_fit(room);
        assert!(held <= most, "{held} tabs in {room} are more than a row holds");
        assert!(held == 0 || row_of(held) <= room + 0.001, "{held} tabs at their narrowest stand in {room}");
        assert!(held == most || row_of(held + 1) > room - 0.001, "and one more would not: {held} tabs in {room}");
        for count in 1..=held {
            let each = tab_width(room, count);
            assert!((LEAST_TAB..=TAB_BOX).contains(&each), "{count} tabs in {room} are {each} wide each");
            assert!(count as f32 * each + (count - 1) as f32 * TAB_GAP <= room + 0.001, "{count} tabs of {each} stand in {room}");
        }
    }
}

#[test]
fn a_tab_keeps_its_whole_mark_at_every_width_and_is_never_wider_than_it_is_tall() {
    for tenth in 0..4000 {
        let room = tenth as f32 / 10.0;
        for count in 0..60 {
            let each = tab_width(room, count);
            assert!((TAB_MARK..=TAB_BOX).contains(&each), "{count} tabs in {room} are {each} wide each");
        }
    }
}

#[test]
fn the_tail_of_the_list_goes_under_the_plus_and_the_star_the_plus_the_own_agent_and_the_lit_tab_never_go() {
    for count in [2usize, 3, 5, 9, 10, 11, 12, 13, 14, 15, 20, 30, 40] {
        for own_at in [0, count / 2, count - 1] {
            let full = crowd(count, own_at);
            let order: Vec<String> = full.agents().map(|who| who.id.clone()).collect();
            let place = |who: &Who| order.iter().position(|id| *id == who.id).expect("an agent of the list");
            for held in 4..=16 {
                let row = row_of(held);
                for lit_at in 0..full.items.len() {
                    let lit = full.items[lit_at].clone();
                    let (shown, at) = full.fitted(row, &lit);
                    let what = format!("{count} agents, the own one at {own_at}, a row of {held} tabs, the tab {lit_at} lit");
                    // The row holds nine agents' tabs at the most, with the star and the `+`, whatever the room (`MOST_TABS`, `FRAME_TABS`).
                    let held = held.min(MOST_TABS + FRAME_TABS);
                    assert_eq!(shown.items.len(), (count + 2).min(held), "{what}: the row is as full as it can be and no fuller");
                    assert_eq!(shown.items.first(), Some(&Tab::Star), "{what}: the star is the first");
                    assert_eq!(shown.items.last(), Some(&Tab::More), "{what}: the plus is the last");
                    assert!(matches!(shown.items.get(shown.own), Some(Tab::Agent(who)) if who.own), "{what}: the Thread's own agent keeps its tab, and `own` says where it is");
                    assert_eq!(shown.items.get(at), Some(&lit), "{what}: the lit tab keeps its tab, and `at` says where it is");
                    // Every agent is a tab or a row of the plus, once; the agents of the tabs and the agents of the rows each keep the order of the list.
                    let mut every: Vec<String> = shown.agents().map(|who| who.id.clone()).collect();
                    every.sort();
                    let mut once = order.clone();
                    once.sort();
                    assert_eq!(every, once, "{what}: every agent is a tab or a row, and none is both");
                    let tabbed: Vec<usize> = shown.items.iter().filter_map(|tab| if let Tab::Agent(who) = tab { Some(place(who)) } else { None }).collect();
                    let behind: Vec<usize> = shown.more.ready.iter().map(place).collect();
                    assert!(tabbed.windows(2).all(|pair| pair[0] < pair[1]), "{what}: the tabs are in the order of the list: {tabbed:?}");
                    assert!(behind.windows(2).all(|pair| pair[0] < pair[1]), "{what}: the rows are in the order of the list: {behind:?}");
                    // What goes is the tail: every agent that has a tab, but the lit one, comes before every agent that has none.
                    let lit_place = if let Tab::Agent(who) = &lit { Some(place(who)) } else { None };
                    let last_tab = tabbed.iter().copied().filter(|&n| Some(n) != lit_place).max();
                    if let (Some(last_tab), Some(&first_row)) = (last_tab, behind.first()) {
                        assert!(last_tab < first_row, "{what}: the tail is what goes: {tabbed:?} against {behind:?}");
                    }
                    // What else the plan says is not touched.
                    assert_eq!(More { ready: Vec::new(), ..shown.more.clone() }, full.more, "{what}: the waiting agents, the Terminal and the foot are the plan's own");
                    if count + 2 <= held {
                        assert_eq!(shown, full, "{what}: where every agent has room the row is the plan as it was");
                        assert_eq!(at, lit_at, "{what}: and the lit tab is where it was");
                    }
                }
            }
        }
    }
}

#[test]
fn the_agents_that_have_no_tab_are_the_first_rows_of_the_plus_and_a_word_narrows_them_by_name() {
    let mut full = crowd(15, 0);
    full.more.terminal = true;
    let gemini = Who { id: "gemini-cli".into(), name: "Gemini CLI".into(), key: None, own: false, command: String::new() };
    full.more.waiting = vec![(gemini, "Sign in".into())];
    let own = full.items[full.own].clone();
    let (shown, _) = full.fitted(row_of(8), &own);
    let behind = shown.more.ready.len();
    assert!(behind > 0 && behind < 14, "some of the agents have a tab and some have none: {behind} rows");
    let tail: Vec<String> = full.agents().skip(15 - behind).map(|who| who.id.clone()).collect();
    assert_eq!(shown.more.ready.iter().map(|who| who.id.clone()).collect::<Vec<_>>(), tail, "the rows are the tail of the window's list, in its order");

    let rows = doors(&shown.more, "");
    let kinds: Vec<&str> = rows
        .iter()
        .map(|entry| match entry {
            Entry::Door(Door::Ready(_)) => "ready",
            Entry::Door(Door::Terminal) => "terminal",
            Entry::Door(Door::Agent { .. }) => "waiting",
            Entry::Door(Door::Add) => "add",
            _ => "other",
        })
        .collect();
    let mut want = vec!["ready"; behind];
    want.extend(["terminal", "waiting", "add"]);
    assert_eq!(kinds, want, "the agents that are ready come first, then what the plus always had");
    assert!(rows.iter().all(Entry::is_row), "every one of them is a row that a press takes");
    let ids: Vec<String> = rows.iter().take(behind).map(|entry| if let Entry::Door(door) = entry { door.id() } else { String::new() }).collect();
    assert_eq!(ids, tail, "a row of an agent has the agent's own id");

    let last = shown.more.ready.last().expect("a row at least").name.to_lowercase();
    let narrowed = doors(&shown.more, &last);
    assert!(matches!(narrowed.as_slice(), [Entry::Door(Door::Ready(who))] if who.name.to_lowercase() == last), "the name of an agent finds that agent: {narrowed:?}");
    assert!(matches!(doors(&shown.more, "gemini").as_slice(), [Entry::Door(Door::Agent { .. })]), "and the agents that wait are found as they were");
    assert_eq!(doors(&shown.more, "no such agent"), [Entry::Nothing]);
}

// b4861: eight agents ready in a card that holds ten places were seven tabs and one row under the `+`; the star and the `+` are no agent, so the nine are the agents' own.
#[test]
fn the_star_and_the_plus_take_no_place_of_the_nine_agents_a_wide_row_holds() {
    let wide = row_of(40);
    for (count, behind) in [(2usize, 0usize), (7, 0), (8, 0), (9, 0), (10, 1), (13, 4)] {
        let full = crowd(count, 0);
        let own = full.items[full.own].clone();
        let (shown, _) = full.fitted(wide, &own);
        let tabbed = shown.items.iter().filter(|tab| matches!(tab, Tab::Agent(_))).count();
        assert_eq!(shown.more.ready.len(), behind, "{count} agents in a row that holds more than the star, nine tabs and the plus");
        assert_eq!(tabbed, count - behind, "{count} agents: the others have a tab");
        assert_eq!(shown.items.len(), tabbed + FRAME_TABS, "and the star and the plus stand beside them");
    }
    // A row that holds ten tabs holds the star, the plus and eight agents: the nine are the most, and not what is held.
    let full = crowd(12, 0);
    let own = full.items[full.own].clone();
    let (shown, _) = full.fitted(row_of(10), &own);
    assert_eq!(shown.items.len(), 10);
    assert_eq!(shown.more.ready.len(), 12 - 8);
}

#[test]
fn where_every_agent_has_a_tab_the_plus_lists_what_it_always_listed() {
    let full = crowd(6, 0);
    let own = full.items[full.own].clone();
    let (shown, _) = full.fitted(row_of(12), &own);
    assert!(shown.more.ready.is_empty(), "six agents and the star and the plus stand in a row of twelve");
    assert_eq!(doors(&shown.more, ""), [Entry::Door(Door::Add)]);
}
