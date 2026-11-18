//! The keys of the tiles: Ctrl-Opt-1 to Ctrl-Opt-9 open the card of the first nine tiles in the order they are drawn. A key is held only for a tile that
//! is drawn and is given back when the tile goes; one that the system would not give shows no chip on the tile's bubble and says nothing.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// A registration that says when it is given back, in the place of the system's.
struct Held(usize, Rc<RefCell<Vec<usize>>>);

impl Drop for Held {
    fn drop(&mut self) {
        self.1.borrow_mut().push(self.0);
    }
}

/// What the system is asked for and what it gives back, for the numbers it refuses.
struct Keys {
    asked: Rc<RefCell<Vec<usize>>>,
    given_back: Rc<RefCell<Vec<usize>>>,
    refused: Vec<usize>,
}

impl Keys {
    fn new(refused: &[usize]) -> Keys {
        Keys { asked: Rc::default(), given_back: Rc::default(), refused: refused.to_vec() }
    }

    fn keep(&self, held: &mut Vec<Option<Held>>, on: bool, tiles: usize) {
        keep_tile_keys(held, on, tiles, |number| {
            self.asked.borrow_mut().push(number);
            (!self.refused.contains(&number)).then(|| Held(number, self.given_back.clone()))
        });
    }
}

fn numbers_held(held: &[Option<Held>]) -> Vec<usize> {
    held.iter().flatten().map(|key| key.0).collect()
}

#[test]
fn no_tile_has_no_key_and_three_tiles_have_the_first_three() {
    let keys = Keys::new(&[]);
    let mut held = Vec::new();
    keys.keep(&mut held, true, 0);
    assert!(held.is_empty() && keys.asked.borrow().is_empty(), "the system is asked for nothing while no tile is drawn");
    keys.keep(&mut held, true, 3);
    assert_eq!(numbers_held(&held), [1, 2, 3]);
    assert_eq!(*keys.asked.borrow(), [1, 2, 3]);
    // The same tiles again ask for nothing more: a key that is held is not asked for twice.
    keys.keep(&mut held, true, 3);
    assert_eq!(*keys.asked.borrow(), [1, 2, 3]);
}

#[test]
fn twelve_tiles_have_nine_keys_and_there_is_no_tenth() {
    let keys = Keys::new(&[]);
    let mut held = Vec::new();
    keys.keep(&mut held, true, 12);
    assert_eq!(numbers_held(&held), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(held.len(), TILE_KEYS);
    assert_eq!(tile_hotkey(10), None);
    assert_eq!(tile_hotkey(0), None, "tiles are counted from 1");
}

#[test]
fn a_key_is_given_back_when_its_tile_goes_and_asked_for_again_when_a_tile_comes() {
    let keys = Keys::new(&[]);
    let mut held = Vec::new();
    keys.keep(&mut held, true, 9);
    keys.keep(&mut held, true, 4);
    assert_eq!(numbers_held(&held), [1, 2, 3, 4]);
    let mut back = keys.given_back.borrow().clone();
    back.sort_unstable();
    assert_eq!(back, [5, 6, 7, 8, 9], "the keys of the five tiles that went are the system's again");
    keys.keep(&mut held, true, 6);
    assert_eq!(numbers_held(&held), [1, 2, 3, 4, 5, 6]);
    assert_eq!(keys.asked.borrow().iter().filter(|number| **number == 5).count(), 2, "the fifth was asked for again when a fifth tile came");
}

#[test]
fn with_the_keys_off_none_is_held_and_the_ones_that_were_are_given_back() {
    let keys = Keys::new(&[]);
    let mut held = Vec::new();
    keys.keep(&mut held, true, 3);
    keys.keep(&mut held, false, 3);
    assert!(held.is_empty());
    let mut back = keys.given_back.borrow().clone();
    back.sort_unstable();
    assert_eq!(back, [1, 2, 3]);
}

#[test]
fn a_key_that_the_system_refuses_is_not_asked_for_again_and_its_tile_has_no_chip() {
    let keys = Keys::new(&[2]);
    let mut held = Vec::new();
    keys.keep(&mut held, true, 3);
    assert_eq!(numbers_held(&held), [1, 3], "the second was refused and the others were not held up by it");
    assert_eq!(held.len(), 3, "the refused one has its place, so that its tile is counted");
    keys.keep(&mut held, true, 3);
    assert_eq!(keys.asked.borrow().iter().filter(|number| **number == 2).count(), 1, "a refused key is not asked for again while its tile stands");
    tile_keys_work(&held);
    assert_eq!(tile_key_chip(0).as_deref(), Some("\u{2303}\u{2325}1"));
    assert_eq!(tile_key_chip(1), None, "no chip for the tile whose key is another program's");
    assert_eq!(tile_key_chip(2).as_deref(), Some("\u{2303}\u{2325}3"));
    assert_eq!(tile_key_chip(3), None, "and none for a tile that is not there");
    tile_keys_work::<Held>(&[]);
    assert_eq!(tile_key_chip(0), None, "with no key that works no tile shows one");
}

#[test]
fn the_key_of_a_tile_is_control_and_option_with_its_number() {
    for number in 1..=TILE_KEYS {
        let key = tile_hotkey(number).expect("the first nine tiles have a key");
        assert_eq!(key.modifiers, crate::hotkey::CTRL | crate::hotkey::ALT, "Ctrl and Option for tile {number}");
        assert_eq!(key.describe(), format!("\u{2303}\u{2325}{number}"));
    }
    let codes: std::collections::HashSet<u32> = (1..=TILE_KEYS).filter_map(tile_hotkey).map(|key| key.code).collect();
    assert_eq!(codes.len(), TILE_KEYS, "nine different keys");
    // None of them is the key that brings the card of the agent that wants the person most.
    // Mended to the NEW fact (b1929): a PC has no key for the inbox at the start, so this reads the key that the switch of the Shortcuts page sets (`config::ANSWER_KEY`).
    let inbox = crate::hotkey::parse(crate::config::ANSWER_KEY).unwrap();
    assert!((1..=TILE_KEYS).filter_map(tile_hotkey).all(|key| key != inbox));
}

fn agents(count: u32) -> Vec<Agent> {
    (1..=count)
        .map(|pane| {
            reset_slot(&(None, pane));
            Agent {
                key: (None, pane),
                name: "Codex".to_string(),
                seat: None,
                place: None,
                look: Look::Idle,
                message: None,
                task: None,
                activity: None,
                for_secs: 0,
                guessed: false,
                silence: None,
                subagents: Vec::new(),
                mark: crate::mark::Mark::default(),
                outside: None,
                how: None,
                plan: None,
                gone: None,
            }
        })
        .collect()
}

#[test]
fn the_tiles_that_are_drawn_are_the_ones_that_have_keys_and_the_chip_that_says_how_many_more_is_none() {
    assert_eq!(drawn_tiles(&agents(0)), 0);
    assert_eq!(drawn_tiles(&agents(3)), 3);
    assert_eq!(drawn_tiles(&agents(SEATS as u32)), SEATS);
    // Past the seats the last one is the chip that says how many more there are: it is no tile, and has no key.
    assert_eq!(drawn_tiles(&agents(12)), SEATS - 1);
}

#[test]
fn a_key_opens_the_card_of_the_tile_that_is_in_that_place_and_the_same_key_again_puts_it_away() {
    let all = agents(3);
    assert_eq!(tile_key(&all, 2, None), TileKey::Open((None, 2)));
    assert_eq!(tile_key(&all, 1, Some(&(None, 2))), TileKey::Open((None, 1)), "another tile's key goes to that tile while a card is open");
    assert_eq!(tile_key(&all, 2, Some(&(None, 2))), TileKey::Close, "the key of the tile whose card is open puts it away");
    assert_eq!(tile_key(&all, 4, None), TileKey::Nothing, "no fourth tile is drawn");
    assert_eq!(tile_key(&all, 0, None), TileKey::Nothing, "tiles are counted from 1");
    assert_eq!(tile_key(&[], 1, None), TileKey::Nothing, "no tile");
}

#[test]
fn a_pane_that_another_one_began_has_no_tile_so_the_numbers_count_the_tiles_that_are_drawn() {
    let all = agents(3);
    // The second pane began the third: its tile is a dot on the second's, so the pill draws two tiles and the key of a third has none to open.
    set_parent(&(None, 3), Some((None, 2)));
    assert_eq!(drawn_tiles(&all), 2);
    assert_eq!(tile_key(&all, 2, None), TileKey::Open((None, 2)), "the second tile is the second pane's");
    assert_eq!(tile_key(&all, 3, None), TileKey::Nothing, "the pane that was begun has no tile of its own");
    reset_slot(&(None, 3));
}

#[test]
fn a_bubble_that_shows_a_key_is_the_cap_and_its_gap_longer_than_one_that_does_not() {
    let lines = [TipLine { words: "Codex needs you".to_string(), tone: TipTone::State(Look::Waiting) }];
    let plain = tip_size_with_chip(&lines, None);
    let keyed = tip_size_with_chip(&lines, Some("\u{2303}\u{2325}1"));
    assert_eq!(tip_size(&lines), plain, "without a key the bubble is what it was");
    assert!(keyed.0 > plain.0 + TIP_CHIP_GAP, "{keyed:?} {plain:?}");
    assert_eq!(keyed.1, plain.1, "the key stands in the first line and adds no line");
}
