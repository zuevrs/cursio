//! The rubber band of a carried tab (b3337, Rex Beta's way): the chip that follows the pointer is held with the row it was taken from. Inside the row it goes where the pointer goes;
//! past either end it goes on slower and slower (`pulled`) and is never more than `MOST` points out of it, along the row and across it alike. This is the arithmetic of that, with no
//! window in it, so that every case is a test: `TabGhost` asks it where the strip's chip stands, and the pill that follows a carried row of the list asks it too.

/// How far past an end the pointer must be for the chip to have gone about two thirds of the way to `MOST`, in points: the one scale of the pull.
pub const SCALE: f32 = 180.0;

/// The most a carried chip is let go past an end of its row, in points.
pub const MOST: f32 = 60.0;

/// How far out of the row the chip stands when the pointer asks for it `beyond` points out: at the end it goes a third as fast as the pointer and slows from there, and `MOST` is as far
/// as it ever goes. A distance that is none, or is not out of the row, is no pull.
pub fn pulled(beyond: f32) -> f32 {
    if beyond.is_nan() || beyond <= 0.0 { 0.0 } else { MOST * (1.0 - (-beyond / SCALE).exp()) }
}

/// Where the near edge of a chip stands along one line when the pointer asks for it at `want`, the line being `least..=most`: at `want` inside the line, and pulled back past either end.
/// A line that is shorter than the chip (`most` before `least`) is the one point `least`: the chip is at the start of it, and a pointer anywhere else pulls it as it pulls at an end.
pub fn held(want: f32, least: f32, most: f32) -> f32 {
    if want.is_nan() {
        return least;
    }
    let most = most.max(least);
    if want > most {
        most + pulled(want - most)
    } else if want < least {
        least - pulled(least - want)
    } else {
        want
    }
}

/// The box that a carried chip is held in: the row it was taken from, in the window's own points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Reach {
    /// The box of a row whose corner is at `left`, `top` and that is `width` wide and `height` tall. A row with no size holds nothing: it is none.
    pub fn of_row(left: f32, top: f32, width: f32, height: f32) -> Option<Reach> {
        (width > 0.0 && height > 0.0).then_some(Reach { left, top, right: left + width, bottom: top + height })
    }

    /// Where the top left corner of a chip of `size` stands when the pointer asks for it at `want`.
    pub fn hold(self, want: (f32, f32), size: (f32, f32)) -> (f32, f32) {
        (held(want.0, self.left, self.right - size.0), held(want.1, self.top, self.bottom - size.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn a_chip_inside_the_row_goes_where_the_pointer_goes() {
        for want in [0.0, 1.0, 40.0, 99.9, 100.0] {
            assert_eq!(held(want, 0.0, 100.0), want, "{want} is inside 0 to 100");
        }
    }

    #[test]
    fn past_an_end_it_goes_on_by_the_exponential_and_never_more_than_sixty_out() {
        // Right at the end: no pull. 180 points out the pointer has the chip 60 (1 - 1/e) = 37.9 out. A very long way out it is as far as it goes and no further.
        assert!(near(held(100.0, 0.0, 100.0), 100.0));
        assert!(near(held(280.0, 0.0, 100.0), 100.0 + 60.0 * (1.0 - (-1.0f32).exp())), "{}", held(280.0, 0.0, 100.0));
        let far = held(100_000.0, 0.0, 100.0);
        assert!((159.9..=160.0).contains(&far), "{far}");
        assert_eq!(held(f32::INFINITY, 0.0, 100.0), 160.0, "an infinite pull is the most");
        // It begins at a third of the pointer's speed: 3 points out is about 1 point out.
        let step = held(103.0, 0.0, 100.0) - 100.0;
        assert!((step - 1.0).abs() < 0.02, "{step}");
    }

    #[test]
    fn the_start_of_the_row_is_held_as_the_end_is_and_each_step_further_goes_less_far() {
        assert!(near(held(-180.0, 0.0, 100.0), -(60.0 * (1.0 - (-1.0f32).exp()))));
        let mut last = held(0.0, 0.0, 100.0);
        for out in [10.0, 30.0, 90.0, 200.0, 500.0] {
            let at = held(-out, 0.0, 100.0);
            assert!(at < last, "{out} out is further than the one before");
            assert!(at > -MOST, "{out} out is not past the most");
            last = at;
        }
        // The same either side: what the end gives is what the start gives.
        for out in [5.0, 70.0, 400.0] {
            assert!(near(held(100.0 + out, 0.0, 100.0) - 100.0, -held(-out, 0.0, 100.0)), "{out}");
        }
    }

    #[test]
    fn a_row_shorter_than_the_chip_holds_it_at_the_start_and_a_pointer_that_is_nowhere_does_not_move_it() {
        assert_eq!(held(20.0, 20.0, 10.0), 20.0);
        assert!(near(held(60.0, 20.0, 10.0), 20.0 + pulled(40.0)), "a row that is too short is a point, and a pointer past it pulls as it does at an end");
        assert_eq!(held(f32::NAN, 20.0, 100.0), 20.0);
        assert_eq!(pulled(f32::NAN), 0.0);
        assert_eq!(pulled(-5.0), 0.0);
    }

    #[test]
    fn the_corner_of_a_chip_is_held_on_both_lines_by_its_own_size() {
        let reach = Reach::of_row(10.0, 4.0, 300.0, 30.0).expect("a row with a size");
        let chip = (80.0, 26.0);
        // Inside, the chip is where the pointer put it; the far corner of a chip may touch the far end and goes no further.
        assert_eq!(reach.hold((50.0, 6.0), chip), (50.0, 6.0));
        assert_eq!(reach.hold((230.0, 8.0), chip), (230.0, 8.0));
        // 20 points out at the right the chip goes out by the pull of 20, not of the 20 that its own width would count.
        let (x, y) = reach.hold((250.0, 6.0), chip);
        assert!(near(x, 230.0 + pulled(20.0)) && y == 6.0, "{x} {y}");
        // Across the row it is held as along it: the pointer far below pulls the chip a little way down, and far above a little way up.
        let (_, down) = reach.hold((50.0, 4000.0), chip);
        let (_, up) = reach.hold((50.0, -4000.0), chip);
        assert!(down > 8.0 && down <= 8.0 + MOST, "{down}");
        assert!((4.0 - MOST..4.0).contains(&up), "{up}");
    }

    #[test]
    fn a_row_with_no_size_holds_nothing() {
        assert_eq!(Reach::of_row(0.0, 0.0, 0.0, 30.0), None);
        assert_eq!(Reach::of_row(0.0, 0.0, 300.0, 0.0), None);
        assert_eq!(Reach::of_row(0.0, 0.0, -1.0, 5.0), None);
    }
}
