//! What the person's pointer tells a scene program: up to four contacts, each with where it is and where it was a frame ago, whether it presses, how much it stands over the reading column rather
//! than the margins, how long it has been there and how long ago it left. A pointer that left stays in the table for a second, so that what it stirred can fade instead of vanishing.
//!
//! The window gives the contacts it sees for a frame (`Contact`); this keeps the memory a program asks of them (`was`, `age`, `gone`) and packs them as the numbers the program's table holds.

/// How many contacts a program is told of, and how many numbers each takes in its table (the prelude's `Pointer`).
pub const SLOTS: usize = 4;
pub const FLOATS: usize = 12;

/// How long a pointer that left is kept, in seconds: the scenes fade what it did over as much as a whole second (`gone` runs from 0 up to 1).
pub const LEAVE_FADE: f32 = 1.0;

/// A contact as the window sees it in the frame: where it is in points from the picture's top-left corner, whether a button is down, and how much of it stands over the reading column (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub id: u32,
    pub at: [f32; 2],
    pub down: bool,
    pub over: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    id: u32,
    at: [f32; 2],
    was: [f32; 2],
    down: bool,
    over: f32,
    born: f32,
    left: Option<f32>,
}

/// One contact's numbers as a program's table holds them: where it is (2), where it was (2), pressed, over the column, age, gone, here (1) and three of padding.
pub type Slot = [f32; FLOATS];

/// How far, in points, the pointer is eased in over the edge of the reading column: it is half over the column at the edge itself and wholly over it this far inside, wholly in the margin this far outside.
const FEATHER: f32 = 24.0;

/// How much of the pointer stands over the reading column, 0 (in a margin) to 1 (over the words): `x` is its place across a room `room_width` points wide that has the column of `column` points in the
/// middle. A room too narrow to have margins is wholly column.
pub fn over_column(x: f32, room_width: f32, column: f32) -> f32 {
    if !x.is_finite() || room_width <= column {
        return 1.0;
    }
    let left = (room_width - column) / 2.0;
    let inside = (x - left).min(left + column - x);
    let share = ((inside + FEATHER) / (2.0 * FEATHER)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

#[derive(Clone, Debug, Default)]
pub struct Hand {
    held: Vec<Held>,
}

impl Hand {
    /// Takes the contacts of the frame at the scene's second `now`: a contact the table had is moved (and what it did before is kept as `was`), one it had not is new, and one that is no longer there
    /// has left. The oldest goes where a fifth comes.
    pub fn step(&mut self, now: f32, contacts: &[Contact]) {
        for held in self.held.iter_mut().filter(|held| held.left.is_none()) {
            if !contacts.iter().any(|contact| contact.id == held.id) {
                held.left = Some(now);
            }
        }
        for contact in contacts {
            match self.held.iter_mut().find(|held| held.id == contact.id && held.left.is_none()) {
                Some(held) => {
                    held.at = contact.at;
                    held.down = contact.down;
                    held.over = contact.over;
                }
                None => {
                    if self.held.len() >= SLOTS {
                        self.held.remove(0);
                    }
                    self.held.push(Held { id: contact.id, at: contact.at, was: contact.at, down: contact.down, over: contact.over, born: now, left: None });
                }
            }
        }
        self.held.retain(|held| held.left.is_none_or(|left| now - left <= LEAVE_FADE));
    }

    /// How many contacts the table has and what each says at the scene's second `now`.
    pub fn slots(&self, now: f32) -> (u32, [Slot; SLOTS]) {
        let mut slots = [[0.0; FLOATS]; SLOTS];
        for (slot, held) in slots.iter_mut().zip(&self.held) {
            *slot = [
                held.at[0],
                held.at[1],
                held.was[0],
                held.was[1],
                if held.down { 1.0 } else { 0.0 },
                held.over.clamp(0.0, 1.0),
                (now - held.born).max(0.0),
                held.left.map_or(0.0, |left| (now - left).max(0.0)),
                1.0,
                0.0,
                0.0,
                0.0,
            ];
        }
        (self.held.len() as u32, slots)
    }

    /// Ends a frame: where each contact is now is where it was.
    pub fn after_frame(&mut self) {
        for held in &mut self.held {
            held.was = held.at;
        }
    }
}

#[cfg(test)]
mod tests;
