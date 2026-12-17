//! The bar over the selected words of the field, apart from the window: which buttons it has and in what order, what each says, which keys the tooltips name, how many groups
//! a pane holds, and where the bar stands over the words. What it does in a window is `window_tests/format_bar_window.rs`.

use crate::chat_ui::format_bar::{self, Action, Button, GROUPS, Place, Words};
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

fn commands(buttons: &[Button]) -> Vec<Action> {
    buttons.iter().filter_map(|button| if let Button::Do(action) = button { Some(*action) } else { None }).collect()
}

// Mended to the new fact (the bar is short: its four commands and a button for the rest): the bar used to list all ten commands in three groups and give up the last groups
// where the pane was narrow. What is pinned is which commands have a button, not how the bar looks.
#[test]
fn the_bar_has_the_commands_used_most_and_a_button_for_the_rest() {
    let one = format_bar::buttons(false, None);
    assert_eq!(commands(&one), [Action::Bold, Action::Italic, Action::Code, Action::Link], "the marks and the link, for the words of one line");
    assert_eq!(one.last(), Some(&Button::More), "the button of the rest is the last");
    let several = format_bar::buttons(true, None);
    assert_eq!(commands(&several), [Action::Bold, Action::Italic, Action::Quote, Action::CodeBlock], "for words of several lines the two blocks that are about lines are there too");
    assert_eq!(several.last(), Some(&Button::More));
    for buttons in [&one, &several] {
        let ids: HashSet<_> = buttons.iter().map(|button| button.id()).collect();
        assert_eq!(ids.len(), buttons.len(), "no two buttons have the same name");
        assert!(buttons.iter().all(|button| button.id().starts_with("chat-format-")));
    }
}

#[test]
fn every_command_is_on_the_bar_or_in_the_menu_of_the_rest_at_every_width() {
    for lines in [false, true] {
        for room in [None, Some(1000.0), Some(format_bar::width(&format_bar::buttons(lines, None))), Some(200.0), Some(120.0), Some(0.0)] {
            let shown = format_bar::buttons(lines, room);
            let rest = format_bar::rest(lines, &shown);
            for action in Action::ALL {
                let there = shown.contains(&Button::Do(action)) as usize + rest.contains(&action) as usize;
                if lines && action == Action::Link {
                    assert_eq!(there, 0, "a link takes the words of one line: it is offered for none else ({room:?})");
                } else {
                    assert_eq!(there, 1, "{action:?} is reached in exactly one way (lines {lines}, room {room:?})");
                }
            }
            assert_eq!(shown.last(), Some(&Button::More), "the button of the rest stays at every width (lines {lines}, room {room:?})");
        }
    }
}

#[test]
fn a_narrow_pane_gives_up_the_buttons_from_the_last_one_and_their_commands_move_into_the_menu() {
    let full = format_bar::buttons(false, None);
    assert_eq!(format_bar::buttons(false, Some(format_bar::width(&full))), full, "a pane that holds the bar leaves it as it is");
    let narrower = format_bar::buttons(false, Some(format_bar::width(&full) - 0.5));
    assert_eq!(commands(&narrower), [Action::Bold, Action::Italic, Action::Code], "a hair too narrow: the last command goes");
    assert!(format_bar::rest(false, &narrower).contains(&Action::Link), "and it is in the menu now");
    let least = format_bar::buttons(false, Some(0.0));
    assert_eq!(least, [Button::Do(Action::Bold), Button::More], "where there is no room even for two: the first command and the rest, never fewer");
    assert!(format_bar::width(&least) < format_bar::width(&narrower) && format_bar::width(&narrower) < format_bar::width(&full), "each button adds to the bar");
}

fn words(centre: f32, top: f32) -> Words {
    Words { centre, top, bottom: top + 20.0 }
}

#[test]
fn the_bar_stands_over_the_words_and_under_them_where_there_is_no_room_above() {
    let (bar, margin, gap) = ((200.0, 30.0), 8.0, 6.0);
    let over = format_bar::place(words(400.0, 300.0), bar, Some((0.0, 1000.0)), margin, gap, &[]);
    assert_eq!(over, Place { left: 300.0, line: 294.0, below: false }, "its foot a gap over the lines, its middle over the words");
    let under = format_bar::place(words(400.0, 20.0), bar, Some((0.0, 1000.0)), margin, gap, &[]);
    assert_eq!(under, Place { left: 300.0, line: 46.0, below: true }, "its head a gap under the lines");
    // Exactly enough room above is room, and a hair less is not.
    let enough = margin + gap + bar.1;
    assert!(!format_bar::place(words(400.0, enough), bar, None, margin, gap, &[]).below);
    assert!(format_bar::place(words(400.0, enough - 0.5), bar, None, margin, gap, &[]).below);
}

#[test]
fn the_bar_stays_inside_its_pane() {
    let (bar, margin, gap) = ((200.0, 30.0), 8.0, 6.0);
    let right = format_bar::place(words(990.0, 300.0), bar, Some((0.0, 1000.0)), margin, gap, &[]);
    assert_eq!(right.left + bar.0, 1000.0 - margin, "its right edge is a margin inside the pane's");
    let left = format_bar::place(words(2.0, 300.0), bar, Some((100.0, 1000.0)), margin, gap, &[]);
    assert_eq!(left.left, 100.0 + margin, "and its left edge too");
    // Where the pane is not known yet the bar is simply centred on the words.
    assert_eq!(format_bar::place(words(2.0, 300.0), bar, None, margin, gap, &[]).left, 2.0 - 100.0);
}

#[test]
fn the_bar_stands_over_the_card_of_the_field_and_not_over_the_lines_of_the_draft_above_the_words() {
    let (bar, margin, gap) = ((200.0, 30.0), 8.0, 6.0);
    // Words on the fourth line of a draft: the card's top is 70 points over them, and three lines of the draft stand between.
    let over_card = format_bar::place(words(400.0, 400.0), bar, Some((0.0, 1000.0)), margin, gap, &[330.0]);
    assert_eq!(over_card, Place { left: 300.0, line: 324.0, below: false }, "its foot a gap over the card, so that no line of the draft is under it");
    // Words on the first line: the bar is over the card's edge too, not on it (the card's top is a padding over the words).
    let first = format_bar::place(words(400.0, 400.0), bar, Some((0.0, 1000.0)), margin, gap, &[392.0]);
    assert_eq!(first.line, 386.0);
    assert!(!first.below);
    // A card that has no room over it for the bar (a window that is low): over the words, and under them where there is no room above them either.
    let low = format_bar::place(words(400.0, 60.0), bar, Some((0.0, 1000.0)), margin, gap, &[20.0]);
    assert_eq!(low, Place { left: 300.0, line: 60.0 - gap, below: false }, "over the words where they have room above");
    let none = format_bar::place(words(400.0, 20.0), bar, Some((0.0, 1000.0)), margin, gap, &[12.0]);
    assert!(none.below, "and under them where they have none");
    // Exactly enough room over the card is room.
    let enough = margin + gap + bar.1;
    assert!(!format_bar::place(words(400.0, 300.0), bar, None, margin, gap, &[enough]).below);
    assert_eq!(format_bar::place(words(400.0, 300.0), bar, None, margin, gap, &[enough]).line, enough - gap);
}

#[test]
fn the_bar_stands_over_the_row_over_the_field_where_it_has_the_room_and_over_the_card_where_it_has_not() {
    let (bar, margin, gap) = ((200.0, 30.0), 8.0, 6.0);
    // The row of an empty Thread stands at 300 and the card at 340: the bar stands over the row, so that it covers none of its parts.
    let over_row = format_bar::place(words(400.0, 360.0), bar, Some((0.0, 1000.0)), margin, gap, &[300.0, 340.0]);
    assert_eq!(over_row, Place { left: 300.0, line: 294.0, below: false });
    // A window that is too low for the bar over the row has it over the card, where it covers the row, and not over the words.
    let low = format_bar::place(words(400.0, 360.0), bar, Some((0.0, 1000.0)), margin, gap, &[40.0, 340.0]);
    assert_eq!(low, Place { left: 300.0, line: 334.0, below: false });
    // And a window that is too low for both has it over the words, as before.
    let none = format_bar::place(words(400.0, 60.0), bar, Some((0.0, 1000.0)), margin, gap, &[20.0, 30.0]);
    assert_eq!(none, Place { left: 300.0, line: 60.0 - gap, below: false });
}

#[test]
fn the_bar_over_the_card_stays_over_the_middle_of_the_words_and_inside_its_pane() {
    let (bar, margin, gap) = ((200.0, 30.0), 8.0, 6.0);
    let at = format_bar::place(words(990.0, 400.0), bar, Some((0.0, 1000.0)), margin, gap, &[300.0]);
    assert_eq!(at.left + bar.0, 1000.0 - margin, "its right edge is a margin inside the pane's");
    assert_eq!(format_bar::place(words(400.0, 400.0), bar, Some((0.0, 1000.0)), margin, gap, &[300.0]).left, 300.0, "its middle is over the middle of the words");
}
