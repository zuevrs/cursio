//! The note that is kept of the pictures drawn from bytes (`source_of_bytes`): one entry for a picture, and the picture that was drawn last at the end of the list that the ones drawn longest ago
//! are given back from.

use super::*;
use gpui_kit::{Image, ImageFormat};

/// A picture of its own for each `n`: what makes the number that GPUI knows it by is its bytes.
fn picture(n: u8) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, vec![n; 8]))
}

#[test]
fn a_picture_that_is_drawn_again_is_one_entry_and_stands_at_the_end_of_the_ones_drawn() {
    start_over();
    let (first, second) = (picture(1), picture(2));
    source_of_bytes(&first);
    source_of_bytes(&second);
    assert_eq!(noted(), [first.id, second.id]);
    source_of_bytes(&first);
    assert_eq!(noted(), [second.id, first.id], "the picture that is drawn again is the one drawn last");
    // The same bytes made into a picture again are the picture that GPUI knows by that number: not a second entry.
    source_of_bytes(&picture(2));
    assert_eq!(noted(), [first.id, second.id]);
}

#[test]
fn what_is_drawn_is_the_picture_that_was_asked_for() {
    start_over();
    let one = picture(3);
    assert!(matches!(source_of_bytes(&one), ImageSource::Image(drawn) if Arc::ptr_eq(&drawn, &one)), "GPUI is given the picture itself, to decode and draw as it does");
}
