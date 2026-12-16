//! The row of tabs where one agent's tab says its name (`Tabs::strip`): the name is measured, never cut, and given its room before any other tab is; the tail of the others goes under the
//! `+` for it, and a name that has no room beside the others has a line of its own. The plan is data and the measure of a name is a closure here (the window measures it in the
//! app), so that every width of a row, every length of a name and every scale are tried without a window; `window_tests::model_tab_names` draws it.

use super::*;
use crate::chat_ui::agent_list::{AgentList, AgentRow};

/// The plan with a tab for each of `names`, all ready, the Thread's own the one at `own_at`; with the Terminal as a choice and an agent that waits for a sign-in, as a person who has set up some
/// agents and not all has them.
fn plan_of(names: &[&str], own_at: usize) -> Tabs {
    let mut rows: Vec<AgentRow> = names
        .iter()
        .enumerate()
        .map(|(n, name)| AgentRow {
            id: crate::catalogue::slug(name),
            name: name.to_string(),
            word: String::new(),
            command: String::new(),
            note: String::new(),
            lacks: String::new(),
            in_use: n == own_at,
            open: 0,
        })
        .collect();
    rows.push(AgentRow { id: "waits".into(), name: "Waits For Sign-in".into(), word: "Sign in".into(), command: String::new(), note: String::new(), lacks: String::new(), in_use: false, open: 0 });
    let current = names[own_at].to_string();
    tabs(&AgentList { rows, current, terminal: true, ..AgentList::default() }).expect("two agents at least are ready")
}

/// A measure that sets every letter `per` points wide: it stands for the window's, which asks the font.
fn letters(per: f32) -> impl Fn(&str) -> f32 {
    move |name| name.chars().count() as f32 * per
}

const NAMES: [&str; 12] = [
    "Claude Code",
    "Codex",
    "Gemini CLI",
    "OpenCode",
    "Cursor",
    "Goose",
    "Kimi Code",
    "Qwen Code",
    "Droid",
    "Amp",
    "An agent whose name is long enough to need a line of its own",
    "Hermes",
];

/// The tab of the agent called `name` in `full`.
fn tab_named(full: &Tabs, name: &str) -> Tab {
    full.items.iter().find(|tab| matches!(tab, Tab::Agent(who) if who.name == name)).cloned().unwrap_or_else(|| panic!("{name} is in the plan"))
}

/// The tabs that can be the anchor while `lit` is lit: the agent itself where an agent is lit, and where the star or the `+` is, the agent that was lit before it: the Thread's own, or another.
fn anchors_for(full: &Tabs, lit: &Tab) -> Vec<Tab> {
    if matches!(lit, Tab::Agent(_)) {
        return vec![lit.clone()];
    }
    let agents: Vec<Tab> = full.items.iter().filter(|tab| matches!(tab, Tab::Agent(_))).cloned().collect();
    let mut anchors = vec![full.items[full.own].clone()];
    anchors.extend(agents.last().cloned().filter(|last| *last != anchors[0]));
    anchors
}

/// What every strip must be, at every width: each agent once, drawn or a row of the `+`; the star first and the `+` last; the lit tab and the anchor drawn; every other tab between its least and its
/// most; and the tabs of a line inside the row.
fn assert_sound(full: &Tabs, strip: &Strip, lit: &Tab, anchor: &Tab, row: f32, at: &str) {
    let tabs = &strip.tabs;
    assert_eq!(strip.widths.len(), tabs.items.len(), "{at}: a width for each tab");
    assert!(matches!(tabs.items.first(), Some(Tab::Star)) && matches!(tabs.items.last(), Some(Tab::More)), "{at}: the star and the plus frame the row: {tabs:?}");
    let mut drawn: Vec<String> = tabs.agents().map(|who| who.id.clone()).collect();
    let mut all: Vec<String> = full.agents().map(|who| who.id.clone()).collect();
    drawn.sort();
    all.sort();
    assert_eq!(drawn, all, "{at}: every ready agent is a tab or a row of the plus, once");
    assert_eq!(tabs.more.waiting, full.more.waiting, "{at}: the agents that wait for a sign-in stay under the plus");
    assert_eq!(tabs.more.terminal, full.more.terminal, "{at}: the Terminal stays under the plus");
    assert_eq!(&tabs.items[strip.at], lit, "{at}: the lit tab is drawn, and is the one that was lit");
    assert_eq!(&tabs.items[strip.named], anchor, "{at}: the tab that says its name is drawn, and is the anchor");
    assert!(matches!(&tabs.items[tabs.own], Tab::Agent(who) if who.own), "{at}: the Thread's own agent keeps its tab");
    let line: Vec<usize> = (0..tabs.items.len()).filter(|&ix| !(strip.own_line && ix == strip.named)).collect();
    let used: f32 = line.iter().map(|&ix| strip.widths[ix]).sum::<f32>() + TAB_GAP * (line.len() - 1) as f32;
    assert!(used <= row + 0.001, "{at}: {used} points of tabs in a row of {row}: {:?}", strip.widths);
    if strip.own_line {
        assert_eq!(strip.widths[strip.named], row, "{at}: the tab on its own line is as wide as the row");
    }
    for (ix, width) in strip.widths.iter().enumerate() {
        if ix != strip.named {
            assert!((LEAST_TAB - 0.001..=TAB_BOX + 0.001).contains(width), "{at}: tab {ix} is {width} wide: {:?}", strip.widths);
        }
    }
}

#[test]
fn at_every_width_scale_and_name_the_named_tab_has_its_whole_name_and_every_tab_stands_inside_the_row() {
    for count in [2usize, 3, 6, 9, 12] {
        for own_at in [0, count / 2, count - 1] {
            let full = plan_of(&NAMES[..count], own_at);
            for per in [6.0f32, 7.0, 8.75, 10.5, 14.0] {
                let measure = letters(per);
                for row in (110..=700).step_by(13) {
                    let row = row as f32;
                    for lit in full.items.clone() {
                        for anchor in anchors_for(&full, &lit) {
                            let at = format!("{count} agents, own {own_at}, {per} a letter, row {row}, lit {lit:?}, anchor {anchor:?}");
                            let strip = full.strip(row, &lit, &anchor, &measure);
                            assert_sound(&full, &strip, &lit, &anchor, row, &at);
                            let Tab::Agent(who) = &anchor else { unreachable!("an anchor is an agent's tab") };
                            let natural = lit_width(measure(&who.name));
                            let own_apart = usize::from(!who.own);
                            let cannot_stand_beside = natural + (2 + own_apart) as f32 * (LEAST_TAB + TAB_GAP) > row;
                            assert_eq!(strip.own_line, cannot_stand_beside, "{at}: a line of its own only where the name has no room beside the star, the plus and the Thread's agent at their narrowest");
                            if !strip.own_line {
                                assert!(strip.widths[strip.named] >= natural - 0.001, "{at}: the name is whole: {natural} wanted, {} given", strip.widths[strip.named]);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_star_and_the_plus_being_lit_leave_the_row_as_it_was_for_the_agent_that_was_lit() {
    let full = plan_of(&NAMES[..9], 0);
    let measure = letters(7.0);
    let codex = tab_named(&full, "Codex");
    for row in (110..=700).step_by(11) {
        let row = row as f32;
        let lit = full.strip(row, &codex, &codex, &measure);
        for other in [full.items[0].clone(), full.items.last().cloned().expect("the plus")] {
            let apart = full.strip(row, &other, &codex, &measure);
            // What stands in the row, and how wide, is the same: only which of the tabs is lit has changed, so a press on the star or on the plus moves nothing under the pointer.
            assert_eq!(apart.tabs, lit.tabs, "row {row}: the same tabs, the same rows under the plus");
            assert_eq!(apart.widths, lit.widths, "row {row}: the same widths");
            assert_eq!(apart.own_line, lit.own_line, "row {row}");
            assert_eq!(apart.tabs.items[apart.at], other);
        }
    }
}

#[test]
fn the_tail_of_the_others_goes_under_the_plus_before_the_name_is_cut() {
    let full = plan_of(&NAMES[..9], 0);
    let measure = letters(7.0);
    let lit = tab_named(&full, "Codex");
    let wide = full.strip(700.0, &lit, &lit, &measure);
    assert!(wide.tabs.more.ready.is_empty(), "nine agents stand in a wide row");
    let mut was = wide.tabs.more.ready.len();
    for row in (110..=700).rev().step_by(5) {
        let strip = full.strip(row as f32, &lit, &lit, &measure);
        // A name that has a line of its own leaves the line over it the whole row: more tabs stand there than stood beside the name, so the count of the others is taken where it stood beside them.
        if strip.own_line {
            continue;
        }
        let behind = strip.tabs.more.ready.len();
        assert!(behind >= was, "a narrower row ({row}) never has fewer agents under the plus: {behind} after {was}");
        was = behind;
        // The ones that went are the tail of the window's list, in its order, and neither the lit tab nor the Thread's own agent is among them.
        let order: Vec<String> = full.agents().map(|who| who.id.clone()).collect();
        let gone: Vec<usize> = strip.tabs.more.ready.iter().map(|who| order.iter().position(|id| *id == who.id).expect("an agent of the list")).collect();
        assert!(gone.windows(2).all(|pair| pair[0] < pair[1]), "in the order of the list: {gone:?}");
        assert!(strip.tabs.more.ready.iter().all(|who| !who.own && who.id != "codex"), "row {row}: {:?}", strip.tabs.more.ready);
    }
}

#[test]
fn opencode_and_other_names_are_measured_and_not_given_a_width_of_their_own() {
    let full = plan_of(&["OpenCode", "Claude Code", "Codex", "Gemini CLI", "Cursor", "Goose"], 0);
    let lit = full.items[1].clone();
    // The panel is 296 with the card of the effort and 358 in a roomier window; what stands in them is what the measure says.
    for panel in [296.0f32, 358.0] {
        let row = panel - 8.0;
        let narrow = full.strip(row, &lit, &lit, &letters(7.0));
        let wide = full.strip(row, &lit, &lit, &letters(7.0 * 1.4));
        assert_eq!(narrow.widths[narrow.named], lit_width(8.0 * 7.0), "{panel}: OpenCode is as wide as its letters, its mark and its room");
        assert!(wide.widths[wide.named] > narrow.widths[narrow.named], "{panel}: larger text measures wider: the tab follows it");
        assert!(!narrow.own_line && !wide.own_line, "{panel}: OpenCode has room beside the others at both sizes");
        assert_sound(&full, &narrow, &lit, &lit, row, "opencode, normal text");
        assert_sound(&full, &wide, &lit, &lit, row, "opencode, larger text");
    }
    // Two names measured differently: the width is the measure's, not the name's.
    let long = plan_of(&["Claude Code", "OpenCode"], 0);
    let by_name = |name: &str| if name == "OpenCode" { 100.0 } else { 20.0 };
    let opencode = long.items[2].clone();
    let claude = long.items[1].clone();
    let strip = long.strip(300.0, &opencode, &opencode, &by_name);
    assert_eq!(strip.widths[strip.named], lit_width(100.0));
    let strip = long.strip(300.0, &claude, &claude, &by_name);
    assert_eq!(strip.widths[strip.named], lit_width(20.0));
}

#[test]
fn a_name_that_has_no_room_beside_the_others_has_a_line_of_its_own_and_the_others_keep_theirs() {
    let full = plan_of(&NAMES[8..], 0);
    let long = full.items.iter().find(|tab| matches!(tab, Tab::Agent(who) if who.name.starts_with("An agent whose"))).cloned().expect("the long name is in the plan");
    let strip = full.strip(288.0, &long, &long, &letters(7.0));
    assert!(strip.own_line, "sixty letters do not stand beside anything in 288 points");
    assert_eq!(strip.widths[strip.named], 288.0);
    assert_sound(&full, &strip, &long, &long, 288.0, "the long name at 296");
    // The star, the Thread's own agent and the plus are on the line over it.
    let over: Vec<&Tab> = strip.tabs.items.iter().enumerate().filter(|(ix, _)| *ix != strip.named).map(|(_, tab)| tab).collect();
    assert!(over.iter().any(|tab| matches!(tab, Tab::Star)) && over.iter().any(|tab| matches!(tab, Tab::More)));
    assert!(over.iter().any(|tab| matches!(tab, Tab::Agent(who) if who.own)));
}

#[test]
fn an_agent_of_the_plus_that_is_lit_takes_a_tab_with_its_name_and_the_rest_of_the_plus_is_what_is_not_drawn() {
    let names: Vec<&str> = NAMES.iter().copied().filter(|name| name.len() < 20).collect();
    let full = plan_of(&names, 0);
    let measure = letters(7.0);
    let own = full.items[1].clone();
    let row = 200.0;
    let first = full.strip(row, &own, &own, &measure);
    let hidden = first.tabs.more.ready.last().cloned().expect("a row of 200 has no room for eleven agents");
    // The agent that was a row of the `+` is lit, and drawn, with its name; one that was drawn goes where it was.
    let lit = Tab::Agent(hidden.clone());
    let then = full.strip(row, &lit, &lit, &measure);
    assert_eq!(then.tabs.items[then.at], lit, "the tab is drawn once it is lit");
    assert!(then.widths[then.named] >= lit_width(measure(&hidden.name)), "and has its whole name");
    assert!(then.tabs.more.ready.iter().all(|who| who.id != hidden.id), "and it is no row of the plus any more");
    assert!(then.tabs.items.iter().any(|tab| matches!(tab, Tab::Agent(who) if who.own)), "the Thread's own agent keeps its tab");
    assert_sound(&full, &then, &lit, &lit, row, "a hidden agent lit");
    // What the plus lists after the press: the rows that are not drawn, and the doors under them, the Terminal, the agents that wait for a sign-in and adding one, are still there.
    let rows = doors(&then.tabs.more, "");
    let ready = rows.iter().filter(|entry| matches!(entry, Entry::Door(Door::Ready(_)))).count();
    assert_eq!(ready, then.tabs.more.ready.len());
    assert!(rows.iter().any(|entry| matches!(entry, Entry::Door(Door::Terminal))), "the Terminal is a row of the plus");
    assert!(rows.iter().any(|entry| matches!(entry, Entry::Door(Door::Agent { .. }))), "an agent that waits for a sign-in is a row of the plus");
    assert!(rows.iter().any(|entry| matches!(entry, Entry::Door(Door::Add))), "adding an agent is a row of the plus");
}
