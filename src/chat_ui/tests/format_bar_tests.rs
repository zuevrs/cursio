//! The bar over the selected words of the field, apart from the window: which buttons it has and in what order, what each says, which keys the tooltips name, how many groups
//! a pane holds, and where the bar stands over the words. What it does in a window is `window_tests/format_bar_window.rs`.

use super::*;
use crate::chat_ui::format_bar::{self, Action, GROUPS, Place, Words};
use std::collections::HashSet;

#[test]
fn the_buttons_stand_in_three_groups_in_order_and_each_has_its_own_name_words_and_picture() {
    let groups: Vec<usize> = Action::ALL.iter().map(|action| action.group()).collect();
    assert!(groups.windows(2).all(|pair| pair[0] <= pair[1]), "the groups follow one another: {groups:?}");
    assert_eq!(groups.iter().copied().collect::<HashSet<_>>().len(), GROUPS, "every group has a button");
    let ids: HashSet<_> = Action::ALL.iter().map(|action| action.id()).collect();
    let words: HashSet<_> = Action::ALL.iter().map(|action| action.label(false)).collect();
    let pictures: HashSet<_> = Action::ALL.iter().map(|action| action.icon()).collect();
    for (what, count) in [("names", ids.len()), ("words", words.len()), ("pictures", pictures.len())] {
        assert_eq!(count, Action::ALL.len(), "no two buttons have the same {what}");
    }
    assert!(Action::ALL.iter().all(|action| action.id().starts_with("chat-format-") && !action.label(false).is_empty()));
}

#[test]
fn each_button_is_a_mark_or_a_block_or_the_link_and_the_link_says_unlink_while_the_words_are_in_one() {
    let marks = Action::ALL.iter().filter(|action| action.mark().is_some()).count();
    let blocks = Action::ALL.iter().filter(|action| action.block().is_some()).count();
    assert_eq!((marks, blocks), (5, 4));
    assert!(Action::ALL.iter().filter(|action| action.mark().is_none() && action.block().is_none()).eq([&Action::Link]));
    assert_ne!(Action::Link.label(true), Action::Link.label(false));
    for action in Action::ALL.into_iter().filter(|action| *action != Action::Link) {
        assert_eq!(action.label(true), action.label(false), "{action:?} says the same whether it is on or not");
    }
}

#[test]
fn a_tooltip_names_only_keys_that_are_bound_in_the_words_of_the_system() {
    // The key that a tooltip says is the chord that `for_press` reads, said as the system says chords: a Mac in its glyphs, a PC in its words. A command with no chord names none.
    for action in Action::ALL {
        assert_eq!(action.keys(), action.chord(false).map(|chord| chord.mac_glyphs()), "{action:?} on a Mac");
    }
    for action in [Action::Bold, Action::Code, Action::Link, Action::Quote, Action::CodeBlock] {
        assert_eq!(action.keys(), None, "{action:?} has no key");
    }
    crate::keymap::windows::as_a_pc(|| {
        for action in Action::ALL {
            assert_eq!(action.keys(), action.chord(true).map(|chord| chord.pc_words()), "{action:?} on a PC");
        }
        // A PC has no underline and no strike, and the tooltips do not say that they have.
        assert_eq!(Action::Underline.keys(), None);
        assert_eq!(Action::Strike.keys(), None);
        assert!(Action::Italic.keys().is_some() && Action::Ordered.keys().is_some() && Action::Bullet.keys().is_some());
    });
}

#[test]
fn a_pane_holds_the_groups_that_it_has_room_for_and_gives_up_the_last_ones_first() {
    assert_eq!(format_bar::groups_in(None), GROUPS);
    assert_eq!(format_bar::groups_in(Some(format_bar::width(GROUPS))), GROUPS);
    assert_eq!(format_bar::groups_in(Some(format_bar::width(GROUPS) - 0.5)), GROUPS - 1);
    assert_eq!(format_bar::groups_in(Some(format_bar::width(2) - 0.5)), 1);
    // The marks stay where there is no room even for them: a bar is never left without them.
    assert_eq!(format_bar::groups_in(Some(0.0)), 1);
    for groups in 1..GROUPS {
        assert!(format_bar::width(groups) < format_bar::width(groups + 1), "each group adds to the bar");
    }
}

fn words(centre: f32, top: f32) -> Words {
    Words { centre, top, bottom: top + 20.0 }
}

#[test]
fn the_bar_stands_over_the_words_and_under_them_where_there_is_no_room_above() {
    let (bar, margin, gap) = ((200.0, 30.0), 8.0, 6.0);
    let over = format_bar::place(words(400.0, 300.0), bar, Some((0.0, 1000.0)), margin, gap);
    assert_eq!(over, Place { left: 300.0, line: 294.0, below: false }, "its foot a gap over the lines, its middle over the words");
    let under = format_bar::place(words(400.0, 20.0), bar, Some((0.0, 1000.0)), margin, gap);
    assert_eq!(under, Place { left: 300.0, line: 46.0, below: true }, "its head a gap under the lines");
    // Exactly enough room above is room, and a hair less is not.
    let enough = margin + gap + bar.1;
    assert!(!format_bar::place(words(400.0, enough), bar, None, margin, gap).below);
    assert!(format_bar::place(words(400.0, enough - 0.5), bar, None, margin, gap).below);
}

#[test]
fn the_bar_stays_inside_its_pane() {
    let (bar, margin, gap) = ((200.0, 30.0), 8.0, 6.0);
    let right = format_bar::place(words(990.0, 300.0), bar, Some((0.0, 1000.0)), margin, gap);
    assert_eq!(right.left + bar.0, 1000.0 - margin, "its right edge is a margin inside the pane's");
    let left = format_bar::place(words(2.0, 300.0), bar, Some((100.0, 1000.0)), margin, gap);
    assert_eq!(left.left, 100.0 + margin, "and its left edge too");
    // Where the pane is not known yet the bar is simply centred on the words.
    assert_eq!(format_bar::place(words(2.0, 300.0), bar, None, margin, gap).left, 2.0 - 100.0);
}
