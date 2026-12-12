//! Which attachments are thumbnails, how a row of them wraps, and what is said under the larger picture (design14_media_row): the rules that
//! the drawing of the field, of a sent message and of the box that edits it all ask. The drawing itself is `window_tests/media_row.rs`.
use super::*;
use crate::chat_ui::media_row::{GAP, HANG, Places, Shape, THUMB, caption, look_of, name_on_chip, per_row, places, rows_for};

#[test]
fn a_picture_is_a_thumbnail_and_every_other_file_is_a_card() {
    for name in ["shot.png", "photo.jpg", "photo.jpeg", "move.gif", "scan.webp", "UPPER.PNG", "Mixed.JpG", "two.dots.png"] {
        assert_eq!(look_of(&format!("/work/{name}"), false), Shape::Thumb, "{name}");
    }
    // What the agents are given as pictures is `is_picture`'s list, and nothing else is drawn as one.
    for name in ["notes.md", "main.rs", "archive.tar.gz", "README", "icon.svg", "clip.mp4", "png", ".png", "shot.png.txt"] {
        assert_eq!(look_of(&format!("/work/{name}"), false), Shape::Card, "{name}");
    }
}

#[test]
fn what_a_mention_read_is_a_card_whatever_its_ending_is() {
    // The field knows a mention by its pill.
    assert_eq!(look_of("/work/shot.png", true), Shape::Card);
    // A message that was sent knows it by the name its file has in the folder of those (`kind_of_file`).
    let kept = context_dir().join("diff-3fa2.png");
    assert_eq!(look_of(kept.to_str().unwrap(), false), Shape::Card);
    // The picture that the window keeps beside the words of an element is no kind of mention: it is a picture.
    let shot = context_dir().join("shot-1700000000000.png");
    assert_eq!(look_of(shot.to_str().unwrap(), false), Shape::Thumb);
    // A picture that was pasted lives in its own folder and is a picture.
    let pasted = pasted_dir().join("pasted-49bc0fdce6a1.png");
    assert_eq!(look_of(pasted.to_str().unwrap(), false), Shape::Thumb);
}

#[test]
fn a_picture_whose_file_is_gone_is_still_a_thumbnail() {
    // The rule reads the name and not the disk: the thumbnail says for itself that its picture is not there, and can still be taken off.
    assert!(!Path::new("/nowhere/at/all/lost.png").exists());
    assert_eq!(look_of("/nowhere/at/all/lost.png", false), Shape::Thumb);
}

#[test]
fn the_places_keep_the_order_of_the_attachments_in_each_row() {
    let looks = [Shape::Card, Shape::Thumb, Shape::Thumb, Shape::Card, Shape::Thumb];
    let stand = places(looks);
    assert_eq!(stand.thumbs, [1, 2, 4]);
    assert_eq!(stand.cards, [0, 3]);
    // Every place is in one row and only one.
    let mut all: Vec<usize> = stand.thumbs.iter().chain(&stand.cards).copied().collect();
    all.sort_unstable();
    assert_eq!(all, [0, 1, 2, 3, 4]);
    assert_eq!(places([]), Places::default());
    assert_eq!(places([Shape::Thumb; 3]).cards, Vec::<usize>::new());
    assert_eq!(places([Shape::Card; 2]).thumbs, Vec::<usize>::new());
}

#[test]
fn a_row_holds_as_many_thumbnails_as_take_their_side_and_the_gaps() {
    let across = |n: usize| n as f32 * THUMB + (n - 1) as f32 * GAP;
    for n in 1..=12 {
        assert_eq!(per_row(across(n)), n, "{n} fit in exactly their width");
        assert_eq!(per_row(across(n) + GAP - 0.5), n, "and the gap that would come after the last is not wanted");
        assert_eq!(per_row(across(n) - 0.5), n.saturating_sub(1).max(1), "half a point less loses one, but never the only one");
    }
}

#[test]
fn a_row_is_never_empty_however_narrow_it_is() {
    for width in [0.0, 1.0, 39.0, -10.0, f32::NAN] {
        assert_eq!(per_row(width), 1, "{width}");
    }
}

#[test]
fn nine_pictures_wrap_into_the_rows_the_width_allows() {
    // The nine in one row, the width of a window that is wide, and a pane that is narrow, a column as narrow as the pane goes.
    assert_eq!(rows_for(9, 9.0 * (THUMB + GAP) - GAP), 1);
    assert_eq!(rows_for(9, 420.0), 2, "8 and 1");
    assert_eq!(rows_for(9, 280.0), 2, "6 and 3");
    assert_eq!(rows_for(9, 200.0), 3, "4, 4 and 1");
    assert_eq!(rows_for(9, THUMB), 9, "one in a row");
    assert_eq!(rows_for(0, 300.0), 0, "no pictures, no row");
    assert_eq!(rows_for(1, 10.0), 1);
}

#[test]
#[allow(clippy::assertions_on_constants)] // facts about the numbers of the row: a test, so that a change of a number says which fact it broke
fn the_box_of_the_x_is_on_the_corner_and_not_over_the_middle_of_the_picture_or_the_thumbnail_beside_it() {
    let hit = crate::controls::HIT;
    // Across, the box spans THUMB + HANG - HIT to THUMB + HANG; down, it spans -HANG to HIT - HANG; the middle of a picture is (THUMB / 2, THUMB / 2).
    assert!(THUMB + HANG - hit > THUMB / 2.0 || hit - HANG < THUMB / 2.0, "the middle of a thumbnail is in the box of its x");
    assert!(HANG < GAP, "the box stops short of the thumbnail beside it");
    assert!(HANG < S2, "and short of the edge of the box that the row is in, which has S2 of padding at the least");
}

#[test]
fn the_larger_picture_is_named_with_its_weight_where_it_is_known() {
    assert_eq!(caption("shot.png", Some(12 * 1024)), "shot.png \u{b7} 12 KB");
    assert_eq!(caption("Pasted image 2", Some(900)), "Pasted image 2 \u{b7} 900 B");
    assert_eq!(caption("big.png", Some(3 << 20)), "big.png \u{b7} 3.0 MB");
    // A message that was sent a while ago does not look at its files again: it says the name and nothing it does not know.
    assert_eq!(caption("shot.png", None), "shot.png");
}

#[test]
fn a_pasted_picture_is_called_what_the_window_called_it_and_any_other_by_its_file() {
    assert_eq!(name_on_chip("/tmp/cursio-pasted/pasted-49bc0fdce6a1.png", Some("Pasted image 2")), "Pasted image 2");
    assert_eq!(name_on_chip("/work/shot.png", None), "shot.png");
    assert_eq!(name_on_chip("/work/dir/", None), "dir", "a folder's own name, as a file name is read");
}

#[test]
fn a_file_name_on_a_chip_is_drawn_without_the_characters_that_turn_a_line_round() {
    // The override runs the end of the name the other way: `invoice` and the override and `fdp.exe` is drawn as `invoiceexe.pdf`.
    for turning in ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'] {
        let path = format!("/work/in{turning}voice{turning}fdp.exe");
        assert_eq!(name_on_chip(&path, None), "invoicefdp.exe", "{turning:?}");
        assert_eq!(name_on_chip("/work/x.png", Some(&format!("Pasted{turning} image 2"))), "Pasted image 2", "{turning:?}");
    }
    // What is not one of the nine stays: a name in a script that runs from the right is written with letters of its own.
    assert_eq!(name_on_chip("/work/\u{5e9}\u{5dc}\u{5d5}\u{5dd}.txt", None), "\u{5e9}\u{5dc}\u{5d5}\u{5dd}.txt");
}
