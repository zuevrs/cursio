//! The pictures of the line under the field are ONE size (the owner's A997b, his shot of the row `Supervised v | alpha > main | This Mac v`: the words were level, the pictures were not).
//! Measured on that shot at two pixels to the point: the lock stood 12 points high, the folder and a laptop 10, the caret down 4 by 8 and the caret of the chain 3 by 6, and the words stood
//! 5.5 points from the lock and 4.5 from the folder and a laptop. The art is one family on one grid in one stroke, so the cause was the boxes and the art's own bounds: every picture is
//! drawn in a square of 12, a portrait lock filled its square in height where a landscape folder or laptop fills it in width, and the caret of the chain was a size of its own.
//!
//! Read as the desk read the shot, but from the window: the box of each picture is what the window names (`chat-opt-mode-mark`, `chat-where-mark`, `chat-where-sign`, `chat-place-mark`,
//! `chat-place-caret`), where its ink lies in that box is read from the file itself as the window's own renderer draws it (`ink_of`), and the words are the boxes of the words, whose
//! box has the x-height lift in it (`field::lifted`), so that the middle of the box is the middle of the letters. No agent runs: the Thread is told by hand.

use super::composer_and_bar::drawn_with;
use super::composer_axis::{drawn_in, his_thread, with_chain};
use super::*;

type Box4 = (f32, f32, f32, f32);
/// The ink of a picture, as (left, top, right, bottom).
type Ink = (f32, f32, f32, f32);

/// Where the ink of a file of the set lies on its grid of 24: the left, top, right and bottom of what the renderer covers by half or more, from the file drawn at ten pixels to the unit
/// by the same renderer as the window's (the stroke of the family is put on by the set's own loader, as it is for the window).
fn ink_of(cx: &mut TestAppContext, path: &str) -> Ink {
    use gpui_kit::AssetSource as _;
    let bytes = crate::assets::Assets.load(path).expect("the set can be read").unwrap_or_else(|| panic!("{path} is a file of the set"));
    let image = cx.update(|cx| cx.svg_renderer()).render_single_frame(&bytes, 5.0).expect("the file is a drawing");
    let pixels = image.as_bytes(0).expect("one frame");
    let side = (pixels.len() as f32 / 4.0).sqrt().round() as usize;
    assert_eq!(side * side * 4, pixels.len(), "{path} is drawn square");
    let (mut left, mut top, mut right, mut bottom) = (side, side, 0, 0);
    for (at, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if pixel[3] >= 128 {
            let (x, y) = (at % side, at / side);
            (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x + 1), bottom.max(y + 1));
        }
    }
    let unit = side as f32 / 24.0;
    (left as f32 / unit, top as f32 / unit, right as f32 / unit, bottom as f32 / unit)
}

/// The box of a named control as it was laid out, to the hundredth of a point (`probe::all` prints whole points).
fn at(name: &str) -> Box4 {
    let (x, y, width, height, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn in the line under the field"));
    (x, y, width, height)
}

/// Where the ink of a picture lies in the window: its box with the art's own bounds in it.
fn drawn(picture: Box4, art: Ink) -> Ink {
    let (x, y, width, height) = picture;
    (x + art.0 * width / 24.0, y + art.1 * height / 24.0, x + art.2 * width / 24.0, y + art.3 * height / 24.0)
}

fn middle(ink: Ink) -> f32 {
    (ink.1 + ink.3) / 2.0
}

fn size(ink: Ink) -> (f32, f32) {
    (ink.2 - ink.0, ink.3 - ink.1)
}

/// The lock of the default access level, the folder and a laptop are drawn as high as one another (to a point), the caret of the chain is the caret down turned (one drawn size), the
/// middle of every picture is the middle of the letters of the words beside it (to half a point: the pictures were 0.5 low and stay), and the words stand one distance from the ink of each
/// of the three (to half a point), in the two widths where the line has the access, the chain and the place.
#[gpui_kit::test]
fn the_lock_the_folder_and_the_laptop_are_as_high_as_one_another_and_the_carets_are_one_size_and_the_words_stand_one_way_from_each(cx: &mut TestAppContext) {
    let (lock, folder, laptop) = (ink_of(cx, assets::LOCK), ink_of(cx, assets::FOLDER), ink_of(cx, assets::LAPTOP));
    let (down, right) = (ink_of(cx, assets::CHEVRON_DOWN), ink_of(cx, assets::CHEVRON_RIGHT));
    let (_guard, handle, _terminal, view) = chat_window(cx, true, his_thread());
    with_chain(cx, &view);
    cx.update_window(handle, |_, window, cx| {
        for width in [1100.0f32, 900.0] {
            drawn_in(window, cx, width);
            drawn_with(&view, "", window, cx);
            let when = format!("at {width} points");
            // Each picture with the words that stand after it on its chip: the lock and `Supervised`, the folder and its name in the chain, a laptop and `This Mac`.
            let pictures = [
                ("the lock", drawn(at("chat-opt-mode-mark"), lock), at("chat-access-words")),
                ("the folder", drawn(at("chat-where-mark"), folder), at("chat-where-folder")),
                ("a laptop", drawn(at("chat-place-mark"), laptop), at("chat-place-words")),
            ];
            let carets = [
                ("the caret of the chain", drawn(at("chat-where-sign"), right), at("chat-where-folder")),
                ("the caret of the place", drawn(at("chat-place-caret"), down), at("chat-place-words")),
            ];
            let drawn_sizes = pictures.map(|(name, ink, _)| format!("{name} {:.2} x {:.2}", size(ink).0, size(ink).1)).join(", ");
            for pair in [(0, 1), (2, 1), (0, 2)] {
                let (one, other) = (pictures[pair.0], pictures[pair.1]);
                assert!(
                    (size(one.1).1 - size(other.1).1).abs() <= 1.0,
                    "{} is {:.2} high and {} is {:.2} {when}, and they are to be within a point: {drawn_sizes}",
                    one.0,
                    size(one.1).1,
                    other.0,
                    size(other.1).1
                );
            }
            let (chain, place) = (size(carets[0].1), size(carets[1].1));
            assert!(
                (chain.0 - place.1).abs() <= 0.5 && (chain.1 - place.0).abs() <= 0.5,
                "the caret of the chain is {:.2} x {:.2} and the caret down {:.2} x {:.2} {when}: the one is the other turned, so one drawn size",
                chain.0,
                chain.1,
                place.0,
                place.1
            );
            let mut offs = Vec::new();
            for (name, ink, words) in pictures.iter().chain(carets.iter()) {
                let off = middle(*ink) - (words.1 + words.3 / 2.0);
                offs.push(off);
                assert!(off.abs() <= 0.5, "{name} stands {off:.2} from the middle of the letters beside it {when}: its ink {ink:?}, the words {words:?}");
            }
            let gaps: Vec<f32> = pictures.iter().map(|(_, ink, words)| words.0 - ink.2).collect();
            let (least, most) = gaps.iter().fold((f32::MAX, f32::MIN), |(least, most), gap| (least.min(*gap), most.max(*gap)));
            assert!(most - least <= 0.5, "the words stand {gaps:.2?} points from the ink of the lock, the folder and a laptop {when}: they are to be one distance, within half a point");
            println!("{when}: {drawn_sizes}; the carets {:.2} x {:.2} and {:.2} x {:.2}; off the middle of the letters {offs:.2?}; the words from the ink {gaps:.2?}", chain.0, chain.1, place.0, place.1);
        }
    })
    .unwrap();
}

/// The files themselves, which the window test reads through the boxes: every picture that stands before words (the three levels of the access, the folder, a laptop and the server of a
/// Computer) is as high at the size beside words as the folder is, within a point, and its ink is centred on the grid, so that the middle of a picture is the middle of its box and so of the
/// letters; `field::INK_INSET` is the empty edge that each file really has at its right; and the caret of the chain is the caret down turned.
#[gpui_kit::test]
fn the_files_of_the_pictures_before_words_are_one_height_on_one_axis_and_the_table_of_empty_edges_is_theirs(cx: &mut TestAppContext) {
    let high = |ink: Ink| (ink.3 - ink.1) * crate::controls::ICON_SMALL / 24.0;
    let folder = high(ink_of(cx, assets::FOLDER));
    for (path, inset) in field::INK_INSET {
        let ink = ink_of(cx, path);
        assert!((high(ink) - folder).abs() <= 1.0, "{path} is {:.2} high at {} points and the folder {folder:.2}: they are to be within a point", high(ink), crate::controls::ICON_SMALL);
        assert!((middle(ink) - 12.0).abs() <= 0.15, "{path}'s ink is centred at {:.2} on the grid of 24, not 12: its middle would not be the middle of the letters", middle(ink));
        let edge = (24.0 - ink.2) * crate::controls::ICON_SMALL / 24.0;
        assert!((edge - inset).abs() <= 0.1, "{path} has {edge:.2} points of empty edge at its right and `field::INK_INSET` says {inset}: the words would not stand where the table says");
    }
    for path in [assets::PENCIL, assets::LOCK_OPEN] {
        assert!(field::INK_INSET.iter().any(|(name, _)| *name == path), "{path} stands before the words of the access chip and is in the table of empty edges");
    }
    let (down, right) = (ink_of(cx, assets::CHEVRON_DOWN), ink_of(cx, assets::CHEVRON_RIGHT));
    assert!(
        (size(down).0 - size(right).1).abs() <= 0.1 && (size(down).1 - size(right).0).abs() <= 0.1,
        "the caret right is not the caret down turned: {:?} against {:?}",
        size(right),
        size(down)
    );
}
