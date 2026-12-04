//! A float as it is saved in `State` (`config::FloatState`) and as it is read back. The words are the corner's and the side's own, so that a
//! file that was written by hand, or by a newer Cursio, with a word that is none of them reads as the corner of Tern's picture and as no
//! place to go back to, and never fails to read.

use super::model::{self, Corner, Float, Home, Size};
use crate::config::{FloatHome, FloatState};
use crate::layout::{Direction, PaneId};

fn side_word(side: Direction) -> &'static str {
    match side {
        Direction::Left => "left",
        Direction::Right => "right",
        Direction::Up => "up",
        Direction::Down => "down",
    }
}

fn side_from_word(word: &str) -> Option<Direction> {
    [Direction::Left, Direction::Right, Direction::Up, Direction::Down].into_iter().find(|side| side_word(*side) == word)
}

/// The float as the layout file says it. `cwd` is where the pane's shell was, so that a fresh session server starts it there.
pub(in crate::workspace) fn to_state(float: &Float, cwd: Option<String>) -> FloatState {
    FloatState {
        pane: float.pane,
        cwd,
        corner: float.corner.word().to_string(),
        size: float.size.map(|size| (size.w, size.h)),
        owner: Some(float.owner),
        home: float.home.map(|home| FloatHome {
            beside: home.beside,
            side: side_word(home.side).to_string(),
            corner: home.corner.word().to_string(),
        }),
        minimized: float.minimized,
    }
}

/// The float for the pane `pane` (the pane the saved one has become: a fresh server has new numbers), with the numbers of the panes it names
/// turned by `now`. A size that is not a number, or is out of the range a float can have, is read as none; a home whose pane is gone, or
/// whose side is not a side, is none.
pub(in crate::workspace) fn from_state(saved: &FloatState, pane: PaneId, now: &dyn Fn(u32) -> Option<PaneId>) -> Float {
    let size = saved
        .size
        .filter(|(w, h)| w.is_finite() && h.is_finite() && (0.05..=model::MAX_W_SHARE).contains(w) && (0.05..=model::MAX_H_SHARE).contains(h))
        .map(|(w, h)| Size { w, h });
    let home = saved.home.as_ref().and_then(|home| {
        Some(Home { beside: now(home.beside)?, side: side_from_word(&home.side)?, corner: Corner::from_word(&home.corner) })
    });
    Float {
        pane,
        corner: Corner::from_word(&saved.corner),
        size,
        // A float whose owner is gone floats over the first tiled pane (`Floats::owner`), which it names by being itself.
        owner: saved.owner.and_then(now).unwrap_or(pane),
        home,
        minimized: saved.minimized,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn float() -> Float {
        Float {
            pane: 7,
            corner: Corner::TopLeft,
            size: Some(Size { w: 0.4, h: 0.3 }),
            owner: 2,
            home: Some(Home { beside: 2, side: Direction::Right, corner: Corner::BottomRight }),
            minimized: false,
        }
    }

    fn same(pane: u32) -> Option<PaneId> {
        Some(pane)
    }

    #[test]
    fn a_float_is_saved_and_read_back_as_it_was() {
        let saved = to_state(&float(), Some("/tmp".to_string()));
        assert_eq!(saved.cwd.as_deref(), Some("/tmp"));
        assert_eq!(saved.corner, "top-left");
        assert_eq!(saved.size, Some((0.4, 0.3)));
        assert_eq!(from_state(&saved, 7, &same), float());
    }

    #[test]
    fn a_float_that_is_put_away_is_saved_so_and_one_that_is_not_says_nothing_of_it() {
        let away = Float { minimized: true, ..float() };
        let saved = to_state(&away, None);
        assert!(saved.minimized);
        assert_eq!(from_state(&saved, 7, &same), away, "put away, it is read back put away");
        let text = serde_json::to_string(&saved).expect("a float");
        assert!(text.contains(r#""minimized":true"#), "{text}");
        // A float that is not put away leaves the key out, so a layout that never had one is written as it was; one that is read without it is shown.
        let shown = serde_json::to_string(&to_state(&float(), None)).expect("a float");
        assert!(!shown.contains("minimized"), "{shown}");
        let old: FloatState = serde_json::from_str(r#"{"pane":5,"corner":"top-left"}"#).expect("a float from before the strip");
        assert!(!old.minimized && !from_state(&old, 5, &same).minimized);
    }

    #[test]
    fn a_fresh_server_gives_every_pane_a_new_number_and_the_float_follows_them() {
        let saved = to_state(&float(), None);
        let now = |old: u32| match old {
            2 => Some(20),
            _ => None,
        };
        let back = from_state(&saved, 70, &now);
        assert_eq!((back.pane, back.owner, back.home.map(|home| home.beside)), (70, 20, Some(20)));
    }

    #[test]
    fn words_nobody_knows_read_as_the_corner_of_the_picture_and_as_no_place_to_go_back_to() {
        let saved = FloatState {
            pane: 3,
            cwd: None,
            corner: "somewhere".to_string(),
            size: Some((f32::NAN, 0.3)),
            owner: Some(99),
            home: Some(FloatHome { beside: 1, side: "sideways".to_string(), corner: "bottom-left".to_string() }),
            minimized: false,
        };
        let back = from_state(&saved, 3, &|old| if old == 1 { Some(1) } else { None });
        assert_eq!(back.corner, Corner::BottomRight);
        assert_eq!(back.size, None);
        assert_eq!(back.home, None);
        // The owner is gone: the float names itself, which `Floats::owner` takes for the first tiled pane.
        assert_eq!(back.owner, 3);
    }

    #[test]
    fn a_size_out_of_range_is_read_as_the_default() {
        for size in [(0.0, 0.3), (0.3, 0.9), (-1.0, 0.3), (f32::INFINITY, 0.3)] {
            let saved = FloatState { pane: 1, cwd: None, corner: "bottom-right".to_string(), size: Some(size), owner: None, home: None, minimized: false };
            assert_eq!(from_state(&saved, 1, &same).size, None, "{size:?}");
        }
    }

    #[test]
    fn an_old_layout_has_no_floats_and_a_float_with_only_a_pane_reads() {
        let tab: crate::config::TabState =
            serde_json::from_str(r#"{"root":{"leaf":{"pane":1,"cwd":null}},"focused":1}"#).expect("an old tab");
        assert!(tab.floats.is_empty());
        let saved: FloatState = serde_json::from_str(r#"{"pane":5}"#).expect("a float that says only its pane");
        assert_eq!(from_state(&saved, 5, &same).corner, Corner::BottomRight);
        // Written again, a tab without floats says nothing of them: the file is as it was.
        let text = serde_json::to_string(&tab).expect("a tab");
        assert!(!text.contains("floats"), "{text}");
    }
}
