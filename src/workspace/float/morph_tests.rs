//! The card of a pane that goes between its tile, its float and its chip (`float/morph.rs`): what begins a movement and what does not, the box it sets out from and the box it comes to, the
//! body that fades while the marks go along, where a Thread is laid out, and the corner and the cast at each end. The numbers are pinned here; what the card looks like on its way is read
//! from the pictures of the zone.

use super::*;
use crate::theme::Appearance;

fn tile() -> Rect {
    Rect::new(20.0, 40.0, 300.0, 400.0)
}

fn float() -> Rect {
    Rect::new(600.0, 300.0, 300.0, 400.0)
}

fn chip() -> Rect {
    Rect::new(12.0, 700.0, 176.0, 30.0)
}

fn after(start: Instant, millis: u64) -> Instant {
    start + Duration::from_millis(millis)
}

fn running(watch: &Watch, at: Instant) -> Vec<(PaneId, Way)> {
    watch.running(at).iter().map(|run| (run.pane, run.way)).collect()
}

#[test]
fn a_pane_that_changes_from_one_kind_of_place_to_the_other_begins_the_movement_that_goes_that_way() {
    let start = Instant::now();
    let mut watch = Watch::default();
    watch.look(7, &[(2, Spot::Tile(tile())), (3, Spot::Chip(chip())), (4, Spot::Float(float()))], start);
    assert!(watch.running(start).is_empty(), "the first frame has nothing to come from");
    watch.look(7, &[(2, Spot::Float(float())), (3, Spot::Float(float())), (4, Spot::Chip(chip()))], after(start, 16));
    let mut got = watch.running(after(start, 20));
    got.sort_by_key(|run| run.pane);
    assert_eq!(got.iter().map(|run| (run.pane, run.way)).collect::<Vec<_>>(), vec![(2, Way::Lift), (3, Way::Unfold), (4, Way::Fold)]);
    assert_eq!((got[0].from, got[0].to, got[0].rest), (tile(), float(), float()), "a lift leaves the tile and rests in the float");
    assert_eq!((got[1].from, got[1].to, got[1].rest), (chip(), float(), float()), "an unfold leaves the chip and rests in the float");
    assert_eq!((got[2].from, got[2].to, got[2].rest), (float(), chip(), float()), "a fold leaves the float, whose box is the one its face stays laid out in");
}

#[test]
fn a_pane_that_only_moved_or_went_back_to_its_tile_is_no_movement_of_the_card() {
    let start = Instant::now();
    let mut watch = Watch::default();
    let moved = Rect::new(80.0, 40.0, 300.0, 400.0);
    watch.look(7, &[(2, Spot::Tile(tile())), (3, Spot::Float(float())), (4, Spot::Chip(chip())), (5, Spot::Tile(tile()))], start);
    watch.look(7, &[(2, Spot::Tile(moved)), (3, Spot::Float(moved)), (4, Spot::Chip(moved)), (5, Spot::Chip(chip()))], after(start, 16));
    assert!(watch.running(after(start, 20)).is_empty(), "a tile that moved, a float that was dragged and a chip that was moved have no card; a tile does not go to a chip");
    watch.look(7, &[(2, Spot::Tile(tile())), (3, Spot::Tile(tile())), (4, Spot::Float(float())), (5, Spot::Tile(tile()))], after(start, 32));
    assert_eq!(running(&watch, after(start, 36)), vec![(4, Way::Unfold)], "only the chip that is a float again is a movement: a float that went back to its tile is not");
}

#[test]
fn a_pane_that_was_never_seen_and_another_tab_in_front_have_nothing_to_come_from() {
    let start = Instant::now();
    let mut watch = Watch::default();
    watch.look(7, &[(2, Spot::Tile(tile()))], start);
    watch.look(7, &[(2, Spot::Float(float())), (9, Spot::Float(float()))], after(start, 16));
    assert_eq!(running(&watch, after(start, 20)), vec![(2, Way::Lift)], "pane 9 was not there on the frame before");
    watch.look(8, &[(2, Spot::Float(float()))], after(start, 30));
    assert!(watch.running(after(start, 31)).is_empty(), "a tab that comes to the front stands as it is, and what was on its way in the tab that was left is dropped");
    watch.look(7, &[(2, Spot::Tile(tile()))], after(start, 40));
    watch.look(7, &[(2, Spot::Float(float()))], after(start, 50));
    assert_eq!(running(&watch, after(start, 51)), vec![(2, Way::Lift)], "and the first tab, back in front, begins again from its own frames");
}

#[test]
fn a_movement_is_on_for_its_time_and_the_same_frame_again_does_not_begin_another() {
    let start = Instant::now();
    let mut watch = Watch::default();
    watch.look(7, &[(2, Spot::Tile(tile()))], start);
    watch.look(7, &[(2, Spot::Float(float()))], after(start, 10));
    let began = watch.running(after(start, 11))[0].began;
    watch.look(7, &[(2, Spot::Float(float()))], after(start, 200));
    assert_eq!(watch.running(after(start, 200))[0].began, began, "looking again at the float that stands where it stood does not begin its movement again");
    let end = MORPH.time.as_millis() as u64;
    assert_eq!(watch.running(after(start, 10 + end - 1)).len(), 1);
    assert!(watch.running(after(start, 10 + end)).is_empty(), "after its time the float is where it is");
}

#[test]
fn a_pane_that_turns_again_in_the_middle_of_its_way_sets_out_from_where_its_card_is() {
    let start = Instant::now();
    let mut watch = Watch::default();
    watch.look(7, &[(2, Spot::Tile(tile()))], start);
    watch.look(7, &[(2, Spot::Float(float()))], after(start, 10));
    let midway = after(start, 10 + 100);
    let card = watch.running(midway)[0].rect_at(midway);
    assert_ne!(card, tile());
    assert_ne!(card, float());
    watch.look(7, &[(2, Spot::Chip(chip()))], midway);
    let fold = watch.running(midway);
    assert_eq!(fold.len(), 1, "the new movement replaces the old one");
    assert_eq!((fold[0].way, fold[0].from, fold[0].to), (Way::Fold, card, chip()));
}

#[test]
fn a_card_goes_to_the_box_its_pane_stands_in_now_when_the_room_of_the_panes_changed_on_its_way() {
    let start = Instant::now();
    let moved = Rect::new(560.0, 280.0, 300.0, 400.0);
    let mut lift = Watch::default();
    lift.look(7, &[(2, Spot::Tile(tile()))], start);
    lift.look(7, &[(2, Spot::Float(float()))], after(start, 10));
    lift.look(7, &[(2, Spot::Float(moved))], after(start, 60));
    let run = lift.running(after(start, 61))[0];
    assert_eq!((run.from, run.to, run.rest), (tile(), moved, moved), "a float that stands elsewhere now is met where it stands, from the same start");
    let slid = Rect::new(40.0, 700.0, 176.0, 30.0);
    let mut fold = Watch::default();
    fold.look(7, &[(3, Spot::Float(float()))], start);
    fold.look(7, &[(3, Spot::Chip(chip()))], after(start, 10));
    fold.look(7, &[(3, Spot::Chip(slid))], after(start, 60));
    let run = fold.running(after(start, 61))[0];
    assert_eq!((run.from, run.to, run.rest), (float(), slid, float()), "a chip that stands elsewhere now is met where it stands, and the face keeps the float's room");
}

#[test]
fn a_pane_that_was_closed_or_went_back_to_its_tile_has_no_card_any_more() {
    let start = Instant::now();
    let mut watch = Watch::default();
    watch.look(7, &[(2, Spot::Tile(tile())), (3, Spot::Tile(tile())), (4, Spot::Float(float()))], start);
    watch.look(7, &[(2, Spot::Float(float())), (3, Spot::Float(float())), (4, Spot::Chip(chip()))], after(start, 10));
    assert_eq!(watch.running(after(start, 11)).len(), 3);
    // Pane 2 is closed, pane 3 is docked again, and pane 4 is still the chip that its card goes to.
    watch.look(7, &[(3, Spot::Tile(tile())), (4, Spot::Chip(chip()))], after(start, 50));
    assert_eq!(running(&watch, after(start, 51)), vec![(4, Way::Fold)]);
}

#[test]
fn the_card_is_the_box_it_set_out_from_at_the_start_and_the_box_it_goes_to_at_the_end_and_between_them_in_between() {
    let start = Instant::now();
    let run = Morph { pane: 2, way: Way::Fold, from: float(), to: chip(), rest: float(), began: start };
    assert_eq!(run.rect_at(start), float());
    assert_eq!(run.rect_at(start + MORPH.time), chip());
    assert_eq!(run.rect_at(start + MORPH.time * 2), chip(), "late frames stay at the end");
    let mut last = run.rect_at(start);
    for step in 1..=40 {
        let rect = run.rect_at(start + MORPH.time * step / 40);
        assert!(rect.w <= last.w + 1e-3 && rect.h <= last.h + 1e-3, "{rect:?} after {last:?}: a fold only gets smaller as it goes");
        assert!(rect.x <= last.x + 1e-3 && rect.y >= last.y - 1e-3, "{rect:?} after {last:?}: and goes from the float's corner to the chip's, the one way");
        assert!(rect.w >= chip().w - 1e-3 && rect.h >= chip().h - 1e-3, "{rect:?} is never smaller than the chip it folds into");
        last = rect;
    }
}

#[test]
fn the_body_fades_and_the_marks_go_along_and_each_is_whole_or_in_its_place_at_the_ends() {
    let goes = |way: Way, body_up: bool, marks_up: bool| {
        let mut last = way.faces(0.0);
        for step in 1..=100 {
            let now = way.faces(step as f32 / 100.0);
            assert!((0.0..=1.0).contains(&now.0) && (0.0..=1.0).contains(&now.1), "{way:?}: {now:?}");
            assert!(if body_up { now.0 >= last.0 - 1e-6 } else { now.0 <= last.0 + 1e-6 }, "{way:?}: the body goes one way only");
            assert!(if marks_up { now.1 >= last.1 - 1e-6 } else { now.1 <= last.1 + 1e-6 }, "{way:?}: the marks go one way only");
            last = now;
        }
    };
    assert_eq!((Way::Fold.faces(0.0), Way::Fold.faces(1.0)), ((1.0, 0.0), (0.0, 1.0)), "a card that folds is a float at the start and a chip at the end");
    assert_eq!((Way::Unfold.faces(0.0), Way::Unfold.faces(1.0)), ((0.0, 1.0), (1.0, 0.0)), "a card that unfolds is a chip at the start and a float at the end");
    assert!((0..=100).all(|step| Way::Lift.faces(step as f32 / 100.0) == (1.0, 0.0)), "a lift keeps the body and the head's marks from its first frame to its last");
    goes(Way::Fold, false, true);
    goes(Way::Unfold, true, false);
}

#[test]
fn the_marks_are_the_heads_at_one_end_and_the_chips_at_the_other_and_go_the_one_way_between() {
    let (head, chip) = (Marks::of_head(), Marks::of_chip());
    assert_eq!((Marks::at(0.0), Marks::at(1.0)), (head, chip), "a card that is a float has the head's marks and one that is a chip has the chip's, number for number");
    assert!(head.end >= 3.0 * controls::ICON_BUTTON, "the name of a head stops before the three buttons that the head holds at its end");
    let mut last = head;
    for step in 1..=20 {
        let now = Marks::at(step as f32 / 20.0);
        for (before, after, from, to) in [(last.start, now.start, head.start, chip.start), (last.gap, now.gap, head.gap, chip.gap), (last.end, now.end, head.end, chip.end), (last.height, now.height, head.height, chip.height)] {
            assert!((after - before) * (to - from) >= -1e-4, "{last:?} then {now:?}: the marks go from the room of the head to the room of the chip the one way");
        }
        last = now;
    }
}

#[test]
fn a_thread_that_lifts_is_laid_out_in_the_card_and_all_else_in_the_float_whatever_the_card_is_now() {
    let (big, small) = (Rect::new(0.0, 0.0, 700.0, 600.0), Rect::new(400.0, 300.0, 300.0, 280.0));
    let start = Instant::now();
    let lift = Morph { pane: 2, way: Way::Lift, from: big, to: small, rest: small, began: start };
    let size = |rect: Rect| (rect.w, rect.h);
    assert_eq!(size(face_box(&lift, lift.rect_at(start), true)), size(big), "at its first frame the Thread is as wide and as tall as the tile it came from");
    assert_eq!(face_box(&lift, lift.rect_at(start + MORPH.time), true), small, "and at its last it is the float's, in the float's place");
    let mut last = size(big);
    for step in 1..=20 {
        let card = lift.rect_at(start + MORPH.time * step / 20);
        let now = size(face_box(&lift, card, true));
        assert_eq!(now, size(card), "a Thread is laid out in the box of the card, so that its composer stays at the foot of the card");
        assert!(now.0 <= last.0 + 1e-3 && now.1 <= last.1 + 1e-3, "{now:?} after {last:?}: the Thread only gets smaller as the card does");
        last = now;
        assert_eq!(face_box(&lift, card, false), small, "a terminal keeps the box of the float, so that its program is never asked to be another size on the way");
    }
    for way in [Way::Fold, Way::Unfold] {
        let run = Morph { pane: 2, way, from: big, to: small, rest: small, began: start };
        assert_eq!(face_box(&run, run.rect_at(start + MORPH.time / 2), true), small, "{way:?}: a card that folds or opens keeps even a Thread in the float's box, which its chip's size never asks for");
    }
}

#[test]
fn the_corner_and_the_cast_are_those_of_each_end_at_the_ends_and_never_more_than_half_the_box() {
    let theme = Theme::new(Appearance::Dark);
    let start = Instant::now();
    let run = Morph { pane: 2, way: Way::Fold, from: float(), to: chip(), rest: float(), began: start };
    let (first, last) = (run.stage(start, &theme), run.stage(start + MORPH.time, &theme));
    assert!((first.radius - Form::Card.corner().points()).abs() < 1e-4 && (last.radius - Form::Chip.corner().points()).abs() < 1e-4, "{first:?} {last:?}");
    assert_eq!((first.cast, last.cast), (cast::float_cast(&theme), cast::chip_cast(&theme)));
    for step in 0..=40 {
        let stage = run.stage(start + MORPH.time * step / 40, &theme);
        assert!(stage.radius <= stage.rect.w.min(stage.rect.h) / 2.0 + 1e-4, "{stage:?}");
    }
}
