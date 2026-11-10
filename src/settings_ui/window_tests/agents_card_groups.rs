//! The open card of an agent in four groups: the groups stand in one order with a small label each, every control of the card is in the group that
//! holds it, a help text is one line from 760 to 300 points and nothing leaves the card, the card has one filled button at most, the developer's
//! words (the command, the adapter, the names of the variables of a key) are behind `Details` and `Show the command` and both are shut each time a
//! card is opened, and the heard word of a row stands at its right where the page has the room. Each window has the files of the agents in a home of
//! the test's own and a list that the test says: nothing of this computer's agents is read, written or run.

use super::agent_list::{entries_named, home_of, the_list};
use super::agents_calm::{click_on, open_panel};
use super::rows_keyboard::{keyboard_is, tab_to};
use super::welcome_settings::narrow;
use super::*;
use crate::catalogue::State;
use crate::widgets::{Kind, buttons_drawn, forget_buttons};
use catalogue_page::card::{SAID, sign_in_of};

/// Whether `inner` is whole inside `outer`.
fn inside(inner: Spot, outer: Spot) -> bool {
    inner.x >= outer.x - 0.5 && inner.right() <= outer.right() + 0.5 && inner.y >= outer.y - 0.5 && inner.bottom() <= outer.bottom() + 0.5
}

/// The stems of the probe names of what an open card holds (the page's own controls, the rows and the groups are not among them).
const CARD_CONTROLS: [&str; 14] = [
    "catalogue-start-",
    "catalogue-check-",
    "catalogue-default-",
    "catalogue-install-",
    "catalogue-homepage-",
    "catalogue-remove-",
    "agent-account-",
    "agent-details-",
    "agent-command-",
    "agent-help-",
    "account-switch-",
    "opens-",
    "settings-small-job",
    "setup-out-",
];

/// What the lines of the card said in one frame, made afresh: `(probe name, words)`.
fn said_in_a_frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(String, String)> {
    SAID.with(|said| said.borrow_mut().clear());
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    drawn(cx, handle);
    SAID.with(|said| said.borrow().clone())
}

#[gpui_kit::test]
fn the_open_card_has_four_groups_in_one_order_and_each_control_is_in_the_group_that_holds_it(cx: &mut TestAppContext) {
    let home = home_of("card-groups");
    let agents = entries_named(&["Codex"]);
    // `Install…` is drawn where the catalogue has a line to install Codex by on this system, and Windows has none (`vendors::windows`): a door that is not drawn is not in a group.
    let installs = !agents[0].how_to_install.is_empty();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let boxes = open_panel(cx, handle, &view, "codex");
    let groups = ["use", "account", "setup", "about"].map(|slug| boxes.at(&format!("agent-group-codex-{slug}")));
    assert!(groups.windows(2).all(|pair| pair[0].bottom() <= pair[1].y + 0.5), "the groups follow one another and do not overlap: {groups:?}");
    // Each control is in its own group.
    let setup: &[&str] = if installs { &["catalogue-start-codex", "catalogue-check-codex", "catalogue-install-codex"] } else { &["catalogue-start-codex", "catalogue-check-codex"] };
    let holds: [(&str, &[&str]); 4] = [
        ("use", &["opens-codex-thread", "opens-codex-terminal", "settings-small-job-codex", "catalogue-default-codex"]),
        ("account", &["account-switch-codex", "agent-account-add-codex", "agent-help-codex-sign-in"]),
        ("setup", setup),
        ("about", &["catalogue-homepage-codex", "agent-command-codex"]),
    ];
    for (slug, names) in holds {
        let group = boxes.at(&format!("agent-group-codex-{slug}"));
        for name in names {
            assert!(inside(boxes.at(name), group), "{name} is in the group {slug}: {:?} {group:?}", boxes.at(name));
        }
    }
    // The page is wide here: each label stands beside the rows of its group, at the group's left edge and as high as its first row's middle.
    for slug in ["use", "account", "setup", "about"] {
        let (label, group) = (boxes.at(&format!("agent-group-label-codex-{slug}")), boxes.at(&format!("agent-group-codex-{slug}")));
        assert!(same(label.x, group.x) && same(label.y, group.y), "the label is at the group's top left: {label:?} {group:?}");
        assert!(label.w <= 66.0, "the label is a column of its own: {label:?}");
    }
    let (label, first) = (boxes.at("agent-group-label-codex-use"), boxes.at("opens-codex-thread"));
    assert!(first.x >= label.right() - 0.5 && same(first.middle(), label.middle()), "the first row of Use stands beside its label: {label:?} {first:?}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn from_760_to_300_points_a_help_text_is_one_line_and_no_control_leaves_its_group(cx: &mut TestAppContext) {
    let home = home_of("card-widths");
    let agents = entries_named(&["Codex", "Claude Code", "Gemini CLI", "Grok", "dsh"]);
    let states = [State::Ready, State::Ready, State::NotFound, State::Ready, State::Ready];
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().zip(states).collect(), &home);
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue.all = true;
            cx.notify();
        })
    });
    let mut faults: Vec<String> = Vec::new();
    for width in [760.0, 520.0, 420.0, 340.0, 300.0] {
        narrow(cx, handle, width, 900.0);
        for (id, key) in [("codex", "codex"), ("claude-code", "claude"), ("gemini-cli", "gemini"), ("grok", "grok"), ("dsh", "dsh")] {
            let boxes = open_panel(cx, handle, &view, id);
            let list = boxes.at("agent-list");
            // The help texts that are one line (a reason or a fault wraps and is not in this list).
            for line in [format!("agent-help-{id}-sign-in"), format!("agent-help-{id}-no-thread"), format!("settings-small-job-note-{key}")] {
                if boxes.has(&line) && boxes.at(&line).h > 18.0 {
                    faults.push(format!("{width}: {line} is {:?}, more than one line", boxes.at(&line)));
                }
            }
            for slug in ["use", "account", "setup", "about"] {
                let name = format!("agent-group-{id}-{slug}");
                if !boxes.has(&name) {
                    continue;
                }
                let group = boxes.at(&name);
                if group.x < list.x - 0.5 || group.right() > list.right() + 0.5 {
                    faults.push(format!("{width}: {name} is out of the card: {group:?} {list:?}"));
                }
                // What starts inside the group does not end beyond it, to the right.
                for (inner, spot) in &boxes.0 {
                    if !CARD_CONTROLS.iter().any(|stem| inner.starts_with(stem)) {
                        continue;
                    }
                    if spot.y >= group.y - 0.5 && spot.bottom() <= group.bottom() + 0.5 && spot.x >= group.x - 0.5 && spot.right() > group.right() + 0.5 {
                        faults.push(format!("{width}: {inner} {spot:?} runs out of {name} {group:?}"));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_card_has_one_filled_button_at_most_and_it_is_the_rows_step_or_start(cx: &mut TestAppContext) {
    let home = home_of("card-one-filled");
    // Claude Code has a step left (Set up: nothing of Cursio's is in it), Codex has none once it is set up whole.
    let places = agents_page::Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    assert!(agents_page::change(&places, welcome::Agent::Codex, false).is_empty(), "Codex is set up whole");
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    for (id, filled) in [("claude-code", "setup-claude-code"), ("codex", "catalogue-start-codex")] {
        open_panel(cx, handle, &view, id);
        forget_buttons();
        drawn(cx, handle);
        let kinds = buttons_drawn();
        let of_it: Vec<(&String, &Kind)> = kinds.iter().filter(|(name, _)| name.ends_with(&format!("-{id}"))).collect();
        let secondary: Vec<&str> = of_it.iter().filter(|(_, kind)| **kind == Kind::Secondary).map(|(name, _)| name.as_str()).collect();
        assert_eq!(secondary, [filled], "{id}: ONE filled button, in the row or in the card: {of_it:?}");
        assert!(of_it.iter().all(|(_, kind)| **kind != Kind::Primary), "{id}: no accent button at rest: {of_it:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_developers_words_are_behind_details_and_show_the_command_and_both_are_shut_when_a_card_is_opened(cx: &mut TestAppContext) {
    let home = home_of("card-behind");
    let agents = entries_named(&["Codex", "Claude Code"]);
    let entries = agents.clone();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let keys = sign_in_of(&entries[0].auth).keys;
    assert!(!keys.is_empty(), "Codex says the variables that hold a key");
    let boxes = open_panel(cx, handle, &view, "codex");
    assert!(boxes.has("agent-details-codex") && boxes.has("agent-command-codex"), "the two buttons are there, shut");
    assert!(!boxes.has("agent-details-body-codex") && !boxes.has("agent-command-body-codex"), "and nothing is under them");
    // What the card says at rest has none of the words of the machinery and none of the names of a variable.
    let said = said_in_a_frame(cx, handle, &view);
    assert!(!said.is_empty());
    for (probe, words) in &said {
        for word in ["npx", "adapter", "acp", "ACP", "_KEY", "--"] {
            assert!(!words.contains(word), "{probe} says {word:?} with the card at rest: {words:?}");
        }
    }
    // `Details` shows the names of the variables, in a block under the line of the sign-in, and a second press puts it away.
    click_on(cx, handle, "agent-details-codex");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-details-body-codex"), "Details opens its block");
    let (sign, body) = (boxes.at("agent-help-codex-sign-in"), boxes.at("agent-details-body-codex"));
    assert!(body.y >= sign.bottom() - 0.5, "the block is under the line: {sign:?} {body:?}");
    let said = said_in_a_frame(cx, handle, &view);
    let keys_line = said.iter().find(|(probe, _)| probe == "agent-help-codex-keys").map(|(_, words)| words.clone()).expect("the line of the keys is in the block");
    assert!(keys.iter().all(|key| keys_line.contains(key.as_str())), "every variable is named once the block is open: {keys_line:?}");
    click_on(cx, handle, "agent-details-codex");
    assert!(!drawn(cx, handle).has("agent-details-body-codex"), "a second press puts it away");
    // `Show the command` shows what runs the agent, and what the catalogue says of how its Thread is run.
    click_on(cx, handle, "agent-command-codex");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-command-body-codex"), "Show the command opens its block");
    let said = said_in_a_frame(cx, handle, &view);
    assert!(said.iter().any(|(probe, words)| probe == "agent-help-codex-notes" && words.contains("adapter")), "the way its Thread is run is in the block: {said:?}");
    // The other card is opened: Codex's card is shut and the blocks are put away, and when Codex is opened again they are still shut.
    let boxes = open_panel(cx, handle, &view, "claude-code");
    assert!(!boxes.has("agent-command-body-codex") && !boxes.has("agent-command-body-claude-code"), "a card is opened with its blocks shut");
    let boxes = open_panel(cx, handle, &view, "codex");
    assert!(boxes.has("agent-command-codex") && !boxes.has("agent-command-body-codex") && !boxes.has("agent-details-body-codex"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_heard_word_stands_at_the_right_of_the_row_where_the_page_has_room_and_in_the_name_line_where_it_has_not(cx: &mut TestAppContext) {
    let home = home_of("card-heard");
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, _view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    for id in ["claude-code", "codex"] {
        let boxes = narrow(cx, handle, 1000.0, 900.0);
        let (row, state, heard, more) = (
            boxes.at(&format!("catalogue-row-{id}")),
            boxes.at(&format!("catalogue-state-{id}")),
            boxes.at(&format!("catalogue-heard-{id}")),
            boxes.at(&format!("agent-more-{id}")),
        );
        assert!(heard.x >= state.right() + 40.0, "{id}: the heard word is far to the right of how the agent stands, not beside it: {state:?} {heard:?}");
        assert!(heard.right() <= more.x + 0.5 && row.right() >= heard.right(), "{id}: and ends before the chevron: {heard:?} {more:?}");
        assert!(same(heard.middle(), row.middle()), "{id}: at the middle of the row: {heard:?} {row:?}");
        // Where the page has not the room it is the last of the name's line, as it was.
        let boxes = narrow(cx, handle, 340.0, 900.0);
        let (name, heard, more) = (boxes.at(&format!("catalogue-name-{id}")), boxes.at(&format!("catalogue-heard-{id}")), boxes.at(&format!("agent-more-{id}")));
        assert!(heard.y >= name.y - 0.5 && heard.x >= name.x - 0.5 && heard.right() <= more.x + 0.5, "{id}: in the row, on the name's line or under it, and short of the chevron: {name:?} {heard:?} {more:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_tab_key_goes_from_the_chevron_of_a_row_into_its_open_card_at_its_first_group(cx: &mut TestAppContext) {
    let home = home_of("card-tab");
    let agents = entries_named(&["Codex", "Claude Code"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    open_panel(cx, handle, &view, "codex");
    assert!(tab_to(cx, handle, &view, "agent-more-codex", 80), "Tab comes to the chevron of the open row");
    // The first stop that has a name after it is the first control of the first group (`Opens as`), before anything of the groups that follow.
    assert!(tab_to(cx, handle, &view, "opens-codex", 3), "the card's first stop is Opens as, in the first group: {:?}", keyboard_is(cx, &view));
    let _ = std::fs::remove_dir_all(&home);
}
