//! Which colour of a look a part of the window is drawn with, for the sheet that edits a look: a press on a part of the window finds the one colour of the look that
//! the part is drawn with, and the other parts that are drawn with the same colour are the ones that change with it. There is no window here, only where parts stood and
//! what each said it is drawn with.
//!
//! A part says what it is drawn with when it is painted (`Spot`), either one of the twenty-one colours of a look (`Owner::Colour`) or a colour that no look owns
//! (`Owner::Kept`): the red of a failure, the amber of a warning and of a question that asks for permission, the green of what went well are the same in every look of a
//! family, so that no colour that a person gives can make a warning look like something else. What is under a point is never worked out from the colour of a pixel: a pixel
//! does not say whether it is the accent or a grey that is near it.
//!
//! A cell of the terminal is a part of its own kind: its colour was given by the program as one of the sixteen, as the text, the ground or the cursor, or as a number or a
//! true colour that is the program's own and that no colour of the look is (`owner_of_cell`).

use super::edit::{Slot, Well};
use alacritty_terminal::vte::ansi::{Color, NamedColor};

/// What a part of the window is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// One of the twenty-one colours of a look, which the sheet can change.
    Colour(Slot),
    /// A colour that says how things stand and that no look owns: it stays what it is, whatever the twenty-one are.
    Kept,
}

impl Owner {
    /// The ground of the window and of its panes.
    pub const BACKGROUND: Owner = Owner::Colour(Slot::Well(Well::Background));
    /// What is written in the window.
    pub const TEXT: Owner = Owner::Colour(Slot::Well(Well::Text));
    /// What can be pressed.
    pub const ACCENT: Owner = Owner::Colour(Slot::Well(Well::Accent));
}

/// A part of the window as it was painted last: where, in points from the top left of the window, and what it is drawn with. `window` is the number of the window that
/// painted it, for the parts of every window are told to one place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub window: u64,
    pub owner: Owner,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Spot {
    /// Whether the point is inside the part (the edge at the top and the left is, the one at the bottom and the right is not, as the cells of a grid are).
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    fn area(&self) -> f32 {
        self.w * self.h
    }

    fn is_kept(&self) -> bool {
        matches!(self.owner, Owner::Kept)
    }
}

/// What answers at a point of a window: of the parts that lie over it, the one that is kept if there is one (a warning is not taken for what it lies on, nor for what lies
/// on it: a press anywhere in it says that it keeps its colours), else the smallest (a part in front lies inside the part behind it), and of two of one size the one that
/// was painted later.
pub fn at(spots: &[Spot], window: u64, x: f32, y: f32) -> Option<Spot> {
    spots.iter().filter(|spot| spot.window == window && spot.contains(x, y)).copied().reduce(|held, other| match (held.is_kept(), other.is_kept()) {
        (true, false) => held,
        (false, true) => other,
        _ if other.area() <= held.area() => other,
        _ => held,
    })
}

/// Every part of the window that is drawn with this colour, and so changes with it. A part that stands inside one that is kept is not among them: it is under the
/// protection of what it is in (the buttons of a question that asks for permission are not shown as a place where the accent is changed). A part is inside a kept one only
/// where it is no larger than it: the ground of the window has a kept row at its middle, and lies under it, so it is still drawn with the background.
pub fn sharing(spots: &[Spot], window: u64, slot: Slot) -> Vec<Spot> {
    let kept: Vec<&Spot> = spots.iter().filter(|spot| spot.window == window && spot.is_kept()).collect();
    spots
        .iter()
        .filter(|spot| spot.window == window && spot.owner == Owner::Colour(slot))
        .filter(|spot| {
            let (x, y) = (spot.x + spot.w / 2.0, spot.y + spot.h / 2.0);
            !kept.iter().any(|keeper| keeper.contains(x, y) && spot.area() <= keeper.area())
        })
        .copied()
        .collect()
}

/// The colour of the look that a colour of a cell of the terminal is, where it is one: the sixteen, the text, the ground and the cursor. A colour that the program chose
/// by a number past the sixteen or by its three channels is the program's own and is no colour of the look (None): its number says what it is not, and a pixel would not
/// say it either.
pub fn owner_of_colour(colour: Color) -> Option<Owner> {
    let ansi = |at: usize| Some(Owner::Colour(Slot::Ansi(at)));
    match colour {
        Color::Named(name) => match name {
            NamedColor::Black | NamedColor::DimBlack => ansi(0),
            NamedColor::Red | NamedColor::DimRed => ansi(1),
            NamedColor::Green | NamedColor::DimGreen => ansi(2),
            NamedColor::Yellow | NamedColor::DimYellow => ansi(3),
            NamedColor::Blue | NamedColor::DimBlue => ansi(4),
            NamedColor::Magenta | NamedColor::DimMagenta => ansi(5),
            NamedColor::Cyan | NamedColor::DimCyan => ansi(6),
            NamedColor::White | NamedColor::DimWhite => ansi(7),
            NamedColor::BrightBlack => ansi(8),
            NamedColor::BrightRed => ansi(9),
            NamedColor::BrightGreen => ansi(10),
            NamedColor::BrightYellow => ansi(11),
            NamedColor::BrightBlue => ansi(12),
            NamedColor::BrightMagenta => ansi(13),
            NamedColor::BrightCyan => ansi(14),
            NamedColor::BrightWhite => ansi(15),
            NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::DimForeground => Some(Owner::TEXT),
            NamedColor::Background => Some(Owner::BACKGROUND),
            NamedColor::Cursor => Some(Owner::Colour(Slot::Well(Well::Cursor))),
        },
        Color::Indexed(at) if at < 16 => ansi(usize::from(at)),
        Color::Indexed(_) | Color::Spec(_) => None,
    }
}

/// What a cell of the terminal is drawn with at the place the pointer is on: the cursor's block is the cursor, a cell that is selected is the selection, and for any other
/// cell its own ground where the program gave it one, else its text where it has a letter, else the ground of the pane. `fg` and `bg` are the cell's two colours as the
/// program set them, `inverse` that it is drawn the other way round, `blank` that it has no letter. None where the colour that answers is the program's own.
pub fn owner_of_cell(fg: Color, bg: Color, inverse: bool, blank: bool, on_cursor: bool, selected: bool) -> Option<Owner> {
    if on_cursor {
        return Some(Owner::Colour(Slot::Well(Well::Cursor)));
    }
    if selected {
        return Some(Owner::Colour(Slot::Well(Well::Selection)));
    }
    let (fg, bg) = if inverse { (bg, fg) } else { (fg, bg) };
    if !matches!(bg, Color::Named(NamedColor::Background)) {
        return owner_of_colour(bg);
    }
    if blank { Some(Owner::BACKGROUND) } else { owner_of_colour(fg) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::vte::ansi::Rgb;

    fn spot(window: u64, owner: Owner, x: f32, y: f32, w: f32, h: f32) -> Spot {
        Spot { window, owner, x, y, w, h }
    }

    #[test]
    fn the_smallest_part_over_a_point_answers() {
        let all = [spot(1, Owner::BACKGROUND, 0.0, 0.0, 800.0, 600.0), spot(1, Owner::TEXT, 100.0, 100.0, 300.0, 50.0), spot(1, Owner::ACCENT, 120.0, 110.0, 40.0, 20.0)];
        assert_eq!(at(&all, 1, 130.0, 115.0).unwrap().owner, Owner::ACCENT);
        assert_eq!(at(&all, 1, 300.0, 120.0).unwrap().owner, Owner::TEXT);
        assert_eq!(at(&all, 1, 10.0, 10.0).unwrap().owner, Owner::BACKGROUND);
        assert!(at(&all, 1, 900.0, 10.0).is_none(), "outside of every part nothing answers");
    }

    #[test]
    fn of_two_parts_of_one_size_the_later_one_answers() {
        let all = [spot(1, Owner::TEXT, 0.0, 0.0, 50.0, 50.0), spot(1, Owner::ACCENT, 0.0, 0.0, 50.0, 50.0)];
        assert_eq!(at(&all, 1, 10.0, 10.0).unwrap().owner, Owner::ACCENT);
    }

    #[test]
    fn a_part_that_is_kept_answers_over_a_smaller_part_of_a_colour_of_the_look() {
        // A question that asks for permission, with a button in it that is the accent: a press on the button is a press on the question.
        let all = [
            spot(1, Owner::BACKGROUND, 0.0, 0.0, 800.0, 600.0),
            spot(1, Owner::Kept, 100.0, 400.0, 400.0, 120.0),
            spot(1, Owner::ACCENT, 420.0, 470.0, 60.0, 24.0),
        ];
        assert_eq!(at(&all, 1, 440.0, 480.0).unwrap().owner, Owner::Kept);
        assert_eq!(at(&all, 1, 200.0, 420.0).unwrap().owner, Owner::Kept);
        assert_eq!(at(&all, 1, 600.0, 420.0).unwrap().owner, Owner::BACKGROUND, "beside the question the ground answers");
    }

    #[test]
    fn a_kept_part_inside_a_part_of_a_colour_of_the_look_is_the_one_that_answers() {
        let all = [spot(1, Owner::BACKGROUND, 0.0, 0.0, 800.0, 600.0), spot(1, Owner::Kept, 10.0, 10.0, 20.0, 20.0)];
        assert_eq!(at(&all, 1, 15.0, 15.0).unwrap().owner, Owner::Kept);
    }

    #[test]
    fn parts_of_another_window_are_not_answers() {
        let all = [spot(1, Owner::BACKGROUND, 0.0, 0.0, 800.0, 600.0), spot(2, Owner::ACCENT, 0.0, 0.0, 800.0, 600.0)];
        assert_eq!(at(&all, 1, 10.0, 10.0).unwrap().owner, Owner::BACKGROUND);
        assert_eq!(at(&all, 2, 10.0, 10.0).unwrap().owner, Owner::ACCENT);
        assert!(at(&all, 3, 10.0, 10.0).is_none());
    }

    #[test]
    fn sharing_lists_the_parts_of_the_colour_and_no_other() {
        let all = [
            spot(1, Owner::ACCENT, 0.0, 0.0, 10.0, 10.0),
            spot(1, Owner::TEXT, 20.0, 0.0, 10.0, 10.0),
            spot(1, Owner::ACCENT, 40.0, 0.0, 10.0, 10.0),
            spot(2, Owner::ACCENT, 60.0, 0.0, 10.0, 10.0),
            spot(1, Owner::Kept, 80.0, 0.0, 10.0, 10.0),
        ];
        let accent = sharing(&all, 1, Slot::Well(Well::Accent));
        assert_eq!(accent.iter().map(|spot| spot.x).collect::<Vec<_>>(), vec![0.0, 40.0], "two parts of this window, not the text, not the other window's");
        assert!(sharing(&all, 1, Slot::Ansi(1)).is_empty());
    }

    #[test]
    fn sharing_leaves_out_the_parts_that_stand_inside_a_part_that_is_kept() {
        let all = [
            spot(1, Owner::ACCENT, 0.0, 0.0, 10.0, 10.0),
            spot(1, Owner::Kept, 100.0, 100.0, 200.0, 100.0),
            spot(1, Owner::ACCENT, 150.0, 140.0, 40.0, 20.0),
        ];
        let accent = sharing(&all, 1, Slot::Well(Well::Accent));
        assert_eq!(accent.len(), 1, "the button inside the question is not shown as a place that the accent changes");
        assert_eq!(accent[0].x, 0.0);
    }

    #[test]
    fn sharing_counts_a_part_that_lies_under_a_kept_part_though_its_middle_is_in_it() {
        // The ground of the window and a changes row that is kept, at the middle of it: the row stands on the ground, and the ground is still what the background is drawn on.
        let all = [spot(1, Owner::BACKGROUND, 0.0, 0.0, 800.0, 600.0), spot(1, Owner::Kept, 300.0, 250.0, 200.0, 100.0)];
        let ground = sharing(&all, 1, Slot::Well(Well::Background));
        assert_eq!(ground.len(), 1, "the ground that has a kept part at its middle is still a place where the background is drawn");
        // And a part of the colour that is the size of the kept part, or smaller, stays inside it, as before.
        let inside = [spot(1, Owner::Kept, 300.0, 250.0, 200.0, 100.0), spot(1, Owner::BACKGROUND, 300.0, 250.0, 200.0, 100.0)];
        assert!(sharing(&inside, 1, Slot::Well(Well::Background)).is_empty(), "a part as large as the kept one is in it");
    }

    #[test]
    fn a_colour_of_a_cell_is_one_of_the_look_only_where_the_look_has_it() {
        let ansi = |at: usize| Some(Owner::Colour(Slot::Ansi(at)));
        assert_eq!(owner_of_colour(Color::Named(NamedColor::Red)), ansi(1));
        assert_eq!(owner_of_colour(Color::Named(NamedColor::BrightCyan)), ansi(14));
        assert_eq!(owner_of_colour(Color::Named(NamedColor::DimGreen)), ansi(2));
        assert_eq!(owner_of_colour(Color::Indexed(9)), ansi(9));
        assert_eq!(owner_of_colour(Color::Named(NamedColor::Foreground)), Some(Owner::TEXT));
        assert_eq!(owner_of_colour(Color::Named(NamedColor::Background)), Some(Owner::BACKGROUND));
        assert_eq!(owner_of_colour(Color::Named(NamedColor::Cursor)), Some(Owner::Colour(Slot::Well(Well::Cursor))));
        assert_eq!(owner_of_colour(Color::Indexed(16)), None, "a number past the sixteen is the program's own");
        assert_eq!(owner_of_colour(Color::Indexed(231)), None);
        assert_eq!(owner_of_colour(Color::Spec(Rgb { r: 255, g: 0, b: 0 })), None, "a true colour is the program's own, however much it looks like the look's red");
    }

    #[test]
    fn a_cell_answers_with_its_cursor_then_its_selection_then_its_ground_then_its_text() {
        let plain = Color::Named(NamedColor::Foreground);
        let ground = Color::Named(NamedColor::Background);
        let red = Color::Named(NamedColor::Red);
        let blue = Color::Named(NamedColor::Blue);
        let cursor = Some(Owner::Colour(Slot::Well(Well::Cursor)));
        let selection = Some(Owner::Colour(Slot::Well(Well::Selection)));
        assert_eq!(owner_of_cell(red, ground, false, false, true, true), cursor, "the cursor is on top of everything");
        assert_eq!(owner_of_cell(red, ground, false, false, false, true), selection);
        assert_eq!(owner_of_cell(red, ground, false, false, false, false), Some(Owner::Colour(Slot::Ansi(1))), "a letter in red is the red");
        assert_eq!(owner_of_cell(red, ground, false, true, false, false), Some(Owner::BACKGROUND), "a cell with no letter is the ground");
        assert_eq!(owner_of_cell(plain, blue, false, false, false, false), Some(Owner::Colour(Slot::Ansi(4))), "a ground that the program gave is the colour that answers");
        assert_eq!(owner_of_cell(plain, ground, false, false, false, false), Some(Owner::TEXT));
        // Reversed, the letter is drawn in the ground's colour and the ground in the text's: the ground that the cell has is the other one.
        assert_eq!(owner_of_cell(red, ground, true, false, false, false), Some(Owner::Colour(Slot::Ansi(1))), "reversed, the red is the ground of the cell");
        assert_eq!(owner_of_cell(Color::Spec(Rgb { r: 1, g: 2, b: 3 }), ground, false, false, false, false), None);
    }
}
