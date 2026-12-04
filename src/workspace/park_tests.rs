//! Parking a pane (`park/`, `t3`): the numbers of the pile and the hand against Tern 0.9.5's (the table of the study `research18_tern_tabs_panes`, rows
//! `park`), what a card says by how its pane stands, and what the wire and the saved layout say of a parked pane. The window's own part,
//! with real keys and clicks, is `park_window_tests.rs`; the traps that Tern fell into on the way to 0.9.5 each have a test in one of the two,
//! and the names say which.

use super::glide;
use super::park::plan::{self, CardState};
use crate::config::{State, TabState};
use crate::layout::{Node, Rect};
use crate::mark::Status;
use crate::theme::{Appearance, Theme};
use crate::wire::{PaneInfo, Reply, Request};

const AREA: Rect = Rect { x: 12.0, y: 44.0, w: 1000.0, h: 600.0 };

#[test]
fn the_pile_is_260_by_140_with_cards_of_70_by_138_and_a_card_is_dealt_in_420_ms_from_70_points_down() {
    assert_eq!((plan::PILE_W, plan::PILE_H), (260.0, 140.0));
    assert_eq!((plan::CARD_W, plan::CARD_H), (70.0, 138.0));
    assert_eq!((plan::POCKET_SIZE, glide::POCKET_GROWS_TO), (200.0, 1.45));
    assert_eq!((glide::CARD_ARRIVE.time.as_millis(), glide::CARD_ARRIVE_FROM), (420, 70.0));
    assert_eq!((glide::POCKET.time.as_millis(), glide::HAND_GLIDE.time.as_millis()), (220, 300));
    assert_eq!((glide::HAND_RISE_POINTED, glide::HAND_RISE_CHOSEN), (8.0, 16.0));
}

/// Trap (g), "many cards bury the screen and keep the graphics busy": only six cards are drawn however many are parked, and the rest is a count.
#[test]
fn the_pile_draws_the_six_newest_cards_and_counts_the_rest() {
    assert_eq!(plan::pile_cards(0), (0..0, 0));
    assert_eq!(plan::pile_cards(1), (0..1, 0));
    assert_eq!(plan::pile_cards(3), (0..3, 0));
    assert_eq!(plan::pile_cards(6), (0..6, 0));
    assert_eq!(plan::pile_cards(7), (1..7, 1), "the seventh makes a count of one, and the oldest card is the one that is not drawn");
    assert_eq!(plan::pile_cards(100), (94..100, 94));
}

#[test]
fn a_pile_of_one_three_or_seven_cards_stands_inside_its_box_in_order_and_in_the_middle() {
    for parked in [1, 3, 6, 7, 30] {
        let (range, _) = plan::pile_cards(parked);
        let slots = plan::pile_slots(range.len());
        assert_eq!(slots.len(), range.len());
        for slot in &slots {
            assert!(slot.x >= 0.0 && slot.right() <= plan::PILE_W + 0.01, "{parked}: {slot:?} is outside the pile's width");
            assert!(slot.y >= 0.0 && slot.bottom() <= plan::PILE_H + 5.0, "{parked}: {slot:?} is outside the pile's height");
        }
        assert!(slots.windows(2).all(|pair| pair[1].x > pair[0].x), "{parked}: the newest card is the last and lies over the rest");
        let (first, last) = (slots[0], slots[slots.len() - 1]);
        assert!((first.x - (plan::PILE_W - last.right())).abs() < 0.01, "{parked}: the cards are centred in the pile");
    }
}

#[test]
fn the_pile_stands_in_the_middle_of_the_foot_of_the_panes() {
    let pile = plan::pile_in(AREA);
    assert_eq!((pile.w, pile.h), (260.0, 140.0));
    assert!((pile.x + pile.w / 2.0 - (AREA.x + AREA.w / 2.0)).abs() < 0.01);
    assert!(pile.bottom() < AREA.bottom() && AREA.bottom() - pile.bottom() <= 12.0, "the pile stands just above the foot of the panes");
}

#[test]
fn the_pocket_is_a_disc_of_200_with_half_of_it_below_the_foot_and_swells_by_1_45_about_its_middle() {
    let rest = plan::pocket_in(AREA, 1.0);
    assert_eq!((rest.w, rest.h), (200.0, 200.0));
    assert!((rest.y + rest.h / 2.0 - AREA.bottom()).abs() < 0.01, "its middle is at the foot, so half of it shows");
    let swollen = plan::pocket_in(AREA, glide::POCKET_GROWS_TO);
    assert!((swollen.w - 290.0).abs() < 0.01);
    assert!((swollen.x + swollen.w / 2.0 - (rest.x + rest.w / 2.0)).abs() < 0.01, "it grows about its middle");
    // The drop is taken by the box of the disc above the foot.
    let middle = AREA.x + AREA.w / 2.0;
    assert!(plan::over_pocket(AREA, 1.0, middle, AREA.bottom() - 10.0));
    assert!(!plan::over_pocket(AREA, 1.0, middle, AREA.bottom() + 10.0), "below the foot is not the pocket's");
    assert!(!plan::over_pocket(AREA, 1.0, middle + 120.0, AREA.bottom() - 10.0), "beside the disc is not either");
    assert!(plan::over_pocket(AREA, glide::POCKET_GROWS_TO, middle + 120.0, AREA.bottom() - 10.0), "but it is once it has swollen");
}

#[test]
fn the_word_over_the_pocket_is_24_high_116_above_the_foot_and_never_under_56_wide() {
    let narrow = plan::pocket_label_in(AREA, 10.0);
    assert_eq!((narrow.h, narrow.w), (24.0, 56.0));
    assert!((AREA.bottom() - narrow.bottom() - 116.0).abs() < 0.01);
    let wide = plan::pocket_label_in(AREA, 80.0);
    assert!(wide.w > 56.0 && (wide.x + wide.w / 2.0 - (AREA.x + AREA.w / 2.0)).abs() < 0.01);
}

/// What a card says is what the rail says: the same reading of the pane (`mark::Status`), so a card and a row never disagree.
#[test]
fn a_card_is_red_when_its_pane_needs_you_slate_when_it_works_and_dimmed_otherwise() {
    assert_eq!(CardState::of(Some(Status::Needs)), CardState::NeedsYou);
    assert_eq!(CardState::of(Some(Status::Failed)), CardState::NeedsYou);
    assert_eq!(CardState::of(Some(Status::Working)), CardState::Working);
    assert_eq!(CardState::of(Some(Status::Unseen)), CardState::Idle, "a pane that finished and was not seen asks for nothing");
    assert_eq!(CardState::of(None), CardState::Idle);
    for appearance in [Appearance::Dark, Appearance::Light] {
        let theme = Theme::new(appearance);
        assert_eq!(CardState::NeedsYou.paint(&theme).0, theme.danger);
        assert_eq!(CardState::Working.paint(&theme).0, theme.pick);
        assert_eq!(CardState::Idle.paint(&theme).0, theme.raised);
        assert_ne!(CardState::NeedsYou.paint(&theme).0, CardState::Working.paint(&theme).0);
    }
    assert_eq!((CardState::NeedsYou.word(), CardState::Working.word(), CardState::Idle.word()), (Some("Needs you"), Some("Working"), None));
}

#[test]
fn the_hand_picks_the_newest_card_and_the_arrows_stop_at_the_ends() {
    assert_eq!(plan::first_pick(1), 0);
    assert_eq!(plan::first_pick(7), 6);
    assert_eq!(plan::step_pick(6, 7, 1), 6);
    assert_eq!(plan::step_pick(0, 7, -1), 0);
    assert_eq!(plan::step_pick(3, 7, -1), 2);
    assert_eq!(plan::step_pick(0, 0, 1), 0);
}

#[test]
fn the_hand_fits_between_its_margins_for_any_number_of_cards_in_a_wide_window_or_a_narrow_one() {
    for (width, height) in [(1000.0, 600.0), (700.0, 500.0), (320.0, 400.0)] {
        for count in [1, 3, 12, 40] {
            let slots = plan::hand_slots(count, width, height);
            assert_eq!(slots.len(), count);
            let room = (width - 2.0 * plan::HAND_MARGIN).max(plan::HAND_W);
            let (first, last) = (slots[0], slots[count - 1]);
            assert!(last.right() - first.x <= room + 0.01, "{count} cards in {width}: {} is more than the room {room}", last.right() - first.x);
            assert!(slots.windows(2).all(|pair| pair[1].x >= pair[0].x), "the newest card is the last");
            assert!(slots.iter().all(|slot| slot.bottom() <= height + 0.01), "{count} cards in {width} by {height} do not fit down");
        }
    }
    let two = plan::hand_slots(2, 1000.0, 600.0);
    assert!((two[1].x - two[0].right() - plan::HAND_GAP).abs() < 0.01, "with room the cards stand apart by the gap");
}

// ---- the wire and the saved layout --------------------------------------------------------------------------------------------------------

#[test]
fn a_welcome_that_says_park_is_read_and_one_from_before_parking_says_nothing_of_it() {
    let before = br#"{"Welcome":{"version":2,"server_id":7,"pid":1,"panes":[],"chat_tokens":true,"parent_panes":[],"manager":true}}"#;
    let Reply::Welcome { park, manager, .. } = serde_json::from_slice(before).unwrap() else { panic!("not a welcome") };
    assert!(manager && !park, "a server from before parking is not sent the request");
    let now = |park| Reply::Welcome {
        version: crate::wire::VERSION,
        server_id: 7,
        pid: 1,
        panes: Vec::new(),
        chat_tokens: true,
        parent_panes: Vec::new(),
        plugins: false,
        manager: false,
        wake: None,
        park,
        reads: Vec::new(),
        build: None,
    };
    let said = serde_json::to_string(&now(true)).unwrap();
    assert!(said.contains("\"park\":true"), "{said}");
    assert!(!serde_json::to_string(&now(false)).unwrap().contains("park"), "a server that cannot says nothing, as the old ones did");
    assert_eq!(serde_json::from_str::<Reply>(&said).unwrap(), now(true));
}

#[test]
fn the_request_to_park_round_trips_and_only_it_needs_a_server_that_reads_it() {
    let request = Request::Park { pane: 5, on: true };
    let back: Request = serde_json::from_str(&serde_json::to_string(&request).unwrap()).unwrap();
    assert_eq!(back, request);
    assert!(request.needs_park());
    for other in [Request::List, Request::Manager { pane: 1, on: true }, Request::Close { pane: 3 }] {
        assert!(!other.needs_park(), "{other:?} is read by every server");
    }
}

#[test]
fn a_pane_that_is_parked_says_so_and_one_that_is_not_says_nothing() {
    let plain = crate::testkit::wire::pane_info_for_test(4);
    assert!(!plain.parked);
    assert!(!serde_json::to_string(&plain).unwrap().contains("parked"), "a pane that is not parked adds nothing to what a server says of it");
    let parked = PaneInfo { parked: true, ..plain.clone() };
    let said = serde_json::to_string(&parked).unwrap();
    assert!(said.contains("\"parked\":true"));
    assert_eq!(serde_json::from_str::<PaneInfo>(&said).unwrap(), parked);
    let mut old: serde_json::Value = serde_json::to_value(&plain).unwrap();
    old.as_object_mut().unwrap().remove("parked");
    assert!(!serde_json::from_value::<PaneInfo>(old).unwrap().parked, "what a server from before parking says reads as not parked");
}

fn card(pane: u32) -> TabState {
    TabState {
        root: crate::config::NodeState::Leaf { pane, cwd: Some("/tmp".into()) },
        focused: pane,
        name: None,
        kept_with: None,
        pinned: false,
        marks: Default::default(),
        zoomed: None,
        managers: Vec::new(),
        agents: Default::default(),
        floats: Vec::new(),
        panel: None,
    }
}

#[test]
fn the_pile_is_saved_as_tabs_of_one_pane_and_a_layout_without_one_reads_as_empty() {
    let state = State { parked: vec![card(7), card(9)], ..Default::default() };
    let said = serde_json::to_string(&state).unwrap();
    assert!(said.contains("\"parked\""));
    let back: State = serde_json::from_str(&said).unwrap();
    assert_eq!(back.parked.len(), 2);
    assert_eq!(back.parked[0].focused, 7);
    assert!(!serde_json::to_string(&State::default()).unwrap().contains("parked"), "no pile, no key: the file of a person without cards is as it was");
    assert!(serde_json::from_str::<State>("{}").unwrap().parked.is_empty(), "a layout written before parking has no pile");
}

#[test]
fn a_leaf_stands_for_a_card_that_is_a_tab_of_one_pane() {
    let leaf = Node::Leaf(3);
    assert_eq!(leaf.leaves(), vec![3]);
}
