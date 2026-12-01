//! The pictures that the parts of a scene keep once they turn (`Turns`): what is held, when it is made again, and what is given up to the window's atlas.

use super::*;

/// A picture of `width` by `height` that is not see-through, as the window's own pictures are (blue, green, red, alpha).
fn picture(width: u32, height: u32) -> Arc<RenderImage> {
    let bytes = vec![200u8; (width * height * 4) as usize];
    Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(width, height, bytes).expect("a buffer of the right size"))]))
}

/// The map of a turn by `degrees` clockwise on a screen that counts down, with a shift.
fn turn_by(degrees: f32, shift: [f32; 2]) -> Affine {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Affine { a: cos, b: sin, c: -sin, d: cos, e: shift[0], f: shift[1] }
}

#[test]
fn a_part_that_is_only_grown_and_shifted_is_the_picture_the_card_has_and_nothing_is_held() {
    let mut turns = Turns::default();
    let source = picture(8, 4);
    let (at, drawn) = turns.place(0, &source, Affine { a: 2.0, b: 0.0, c: 0.0, d: 2.0, e: 3.0, f: 4.0 }, 2.0).expect("a part");
    assert_eq!((at.x, at.y, at.w, at.h), (3.0, 4.0, 16.0, 8.0));
    assert!(Arc::ptr_eq(&drawn, &source), "the card's own picture, not a copy");
    assert_eq!(turns.count(), 0);
}

#[test]
fn a_part_that_turns_has_a_picture_of_its_own_that_stays_while_the_turn_stays_and_is_given_up_when_it_is_made_again() {
    let mut turns = Turns::default();
    let source = picture(40, 20);
    turns.begin();
    let (_, first) = turns.place(0, &source, turn_by(30.0, [5.0, 7.0]), 1.0).expect("a turned part");
    assert!(!Arc::ptr_eq(&first, &source), "a picture made for the turn");
    assert_eq!(turns.count(), 1);
    // A hair more of a turn is within what a device pixel allows at the far corner, and the shift only says where the same picture is laid.
    turns.begin();
    let (at, again) = turns.place(0, &source, turn_by(30.01, [105.0, 7.0]), 1.0).expect("the same part, a hair on");
    assert!(Arc::ptr_eq(&again, &first));
    assert!(at.x > 80.0, "{}", at.x);
    assert!(turns.take_retired().is_empty());
    // Twenty degrees more is not: a new picture, and the old one is handed back for the atlas.
    turns.begin();
    let (_, newer) = turns.place(0, &source, turn_by(50.0, [5.0, 7.0]), 1.0).expect("a part turned further");
    assert!(!Arc::ptr_eq(&newer, &first));
    assert_eq!(turns.take_retired().len(), 1);
    // A part that stops turning gives its picture up too.
    turns.begin();
    turns.place(0, &source, Affine::IDENTITY, 1.0).expect("a part at rest");
    assert_eq!(turns.count(), 0);
    assert_eq!(turns.take_retired().len(), 1);
}

#[test]
fn a_half_turn_is_drawn_through_a_picture_of_its_own_and_not_dropped_for_a_width_below_nothing() {
    let mut turns = Turns::default();
    let source = picture(10, 10);
    turns.begin();
    let (at, _) = turns.place(0, &source, turn_by(180.0, [10.0, 10.0]), 1.0).expect("a part turned half round");
    assert!(at.w > 0.0 && at.h > 0.0);
    assert_eq!(turns.count(), 1);
}

#[test]
fn a_scene_that_goes_gives_up_every_picture_it_held_and_what_was_waiting_to_be_given_up() {
    let mut turns = Turns::default();
    let source = picture(16, 16);
    turns.begin();
    turns.place(0, &source, turn_by(20.0, [0.0, 0.0]), 1.0).expect("a part");
    turns.place(2, &source, turn_by(40.0, [0.0, 0.0]), 1.0).expect("another, with a place between that stays empty");
    turns.begin();
    turns.place(0, &source, turn_by(90.0, [0.0, 0.0]), 1.0).expect("the first, made again");
    assert_eq!(turns.count(), 2);
    assert_eq!(turns.give_up().len(), 3, "the two held and the one given up before");
    assert_eq!(turns.count(), 0);
    assert!(turns.take_retired().is_empty());
    assert!(turns.place(0, &source, turn_by(10.0, [0.0, 0.0]), f32::NAN).is_none(), "a screen with no scale draws nothing and does not panic");
    assert!(turns.place(0, &picture(1, 1), Affine { a: f32::NAN, ..Affine::IDENTITY }, 1.0).is_none());
}
