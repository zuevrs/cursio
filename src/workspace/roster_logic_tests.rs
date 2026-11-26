//! The roster of a Terminal Manager's helpers, without a window (`roster_card.rs`): the chip is the first piece of the head to give way, so a head that lost it is the head that never had it
//! and nothing the head showed without it is given up to keep it; it takes the room of its letters; and the line of a tab's menu that closes the helpers that are done is there only
//! while one is done, after the lines that close.

use super::nest_rows::helpers_words;
use super::pane_view::{ChipFit, HeaderChips, HeaderFit, header_fit};
use super::roster_card::{HelperCount, ROSTER_LETTERS};
use super::sidebar::{TabDo, tab_menu_items, tab_menu_lines, with_done_line};

/// The fit of a head without the part that the chip's own state decides: its place, the room of its name and whether the name is drawn (they follow the room that is left).
fn without_the_chip(fit: HeaderFit) -> HeaderFit {
    HeaderFit { roster: ChipFit::Hidden, heading_max: 0.0, name: ChipFit::Full, ..fit }
}

/// Heads of a Terminal Manager of every shape that it has, for the arithmetic: a plain one, one with a state, one that is asleep, one that also has a plugin's chip (which gives way after the roster).
fn heads() -> [HeaderChips; 4] {
    [
        HeaderChips { heading_chars: 12, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, find: true, zoomable: true, manager: true, ..Default::default() },
        HeaderChips { heading_chars: 3, form: true, state_chars: Some(9), zoomable: true, find: true, running: true, manager: true, ..Default::default() },
        HeaderChips { heading_chars: 30, form: true, folder_chars: 30, branch_chars: 12, sentence_chars: 80, zoomable: true, manager: true, asleep: true, ..Default::default() },
        HeaderChips { heading_chars: 8, form: true, zoomable: true, folder_chars: 8, manager: true, place_chars: Some(12), ..Default::default() },
    ]
}

#[test]
fn a_head_that_lost_the_roster_chip_is_the_head_that_never_had_it_and_nothing_is_given_up_to_keep_it() {
    for head in heads() {
        for count in [HelperCount { helpers: 2, asking: 0 }, HelperCount { helpers: 12, asking: 3 }, HelperCount { helpers: 120, asking: 15 }] {
            let with = HeaderChips { roster_chars: Some(count.letters()), ..head };
            let mut gone_at = None;
            for width in (120..1600).rev().step_by(4) {
                let width = width as f32;
                let (chipped, bare) = (header_fit(width, with), header_fit(width, head));
                assert_eq!(bare.roster, ChipFit::Hidden, "a head with no roster has no chip");
                if chipped.roster == ChipFit::Hidden {
                    gone_at.get_or_insert(width);
                    assert_eq!(chipped, bare, "at {width}: the head that lost the chip is the head that never had it ({count:?})");
                } else {
                    assert!(gone_at.is_none(), "at {width}: the chip came back at a narrower head, it went at {gone_at:?}");
                    assert_eq!(chipped.roster, ChipFit::Full, "a chip is whole or it is not there");
                    assert_eq!(without_the_chip(chipped), without_the_chip(bare), "at {width}: the chip is kept and nothing else of the head went for it ({count:?})");
                    assert!(chipped.heading_max <= bare.heading_max, "at {width}: the chip takes room from the name only");
                }
            }
            assert!(gone_at.is_some(), "a head of 120 points has no room for the chip of {count:?}, whatever else it has");
        }
        assert_eq!(header_fit(1600.0, HeaderChips { roster_chars: Some(12), ..head }).roster, ChipFit::Full, "a wide head has room for the chip");
    }
}

#[test]
fn the_chip_takes_the_room_of_its_letters_up_to_the_most_the_head_counts_for_it() {
    let head = heads()[0];
    // The narrowest head at which the chip is drawn.
    let room_from = |letters: usize| (120..1600).find(|width| header_fit(*width as f32, HeaderChips { roster_chars: Some(letters), ..head }).roster == ChipFit::Full);
    let (few, some, many) = (room_from(4).expect("a few letters fit somewhere"), room_from(10).expect("some fit somewhere"), room_from(ROSTER_LETTERS).expect("the most letters fit somewhere"));
    assert!(few < some && some < many, "the more letters the more room: {few} < {some} < {many}");
    assert_eq!(room_from(ROSTER_LETTERS * 4), Some(many), "words that the head cuts take what is drawn of them and no more");
}

#[test]
fn the_plugins_chip_still_gives_way_before_everything_but_the_roster() {
    // A head that has both chips gives up the roster first and then the plugin's chip: at no width is the plugin's chip gone while the roster stands.
    let head = heads()[3];
    let both = HeaderChips { roster_chars: Some(HelperCount { helpers: 5, asking: 1 }.letters()), ..head };
    let mut roster_gone = false;
    for width in (120..1600).rev().step_by(4) {
        let fit = header_fit(width as f32, both);
        roster_gone |= fit.roster == ChipFit::Hidden;
        if fit.place == ChipFit::Hidden {
            assert!(roster_gone, "at {width}: the plugin's chip went while the roster was still there");
        }
    }
    assert!(roster_gone, "a narrow head has no room for the roster");
}

#[test]
fn what_the_chip_says_grows_with_how_many_helpers_it_has_and_when_some_ask() {
    let quiet = HelperCount { helpers: 3, asking: 0 };
    assert_eq!(quiet.letters(), helpers_words(3).chars().count(), "the count in words is all it says while none asks");
    let asking = HelperCount { asking: 2, ..quiet };
    assert!(asking.letters() > quiet.letters(), "the dot and the number of those that ask are more of it");
    assert!(HelperCount { asking: 12, ..quiet }.letters() > asking.letters(), "and two figures are more than one");
    assert!(HelperCount { helpers: 12, asking: 0 }.letters() > quiet.letters(), "the number of helpers is in its words");
}

#[test]
fn the_tab_menu_has_close_done_helpers_after_the_lines_that_close_and_only_while_one_is_done() {
    for vertical in [false, true] {
        let lines = tab_menu_lines(tab_menu_items(false, false, false, vertical), vertical, true, true);
        assert!(!with_done_line(lines.clone(), 0).iter().any(|line| line.2 == TabDo::CloseDone), "no helper is done: no line");
        let with = with_done_line(lines.clone(), 2);
        let at = with.iter().position(|line| line.2 == TabDo::CloseDone).expect("a helper is done: the line is there");
        assert_eq!(with[at - 1].2, TabDo::CloseAfter, "it is the last of the lines that close");
        assert_eq!(with[at].1, "close-done", "scripts know it by this name");
        assert!(with[at].3, "it can be pressed");
        let rest: Vec<_> = with.iter().filter(|line| line.2 != TabDo::CloseDone).cloned().collect();
        assert_eq!(rest, lines, "the other lines are as they were");
    }
}
