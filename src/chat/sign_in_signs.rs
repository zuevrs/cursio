//! What a Thread's rows say of its agent's sign-in, as a question of the rows alone. The window asks it at every event of every pane (`workspace::sign_in_memory::sight_of`), so it goes
//! through `Rows::memo`: rows that have not changed answer from what they said before, and rows that lie in their file are not read back for it (the first Asleep step that was measured read six
//! Threads back, 29 MB, for this question and put them to their files again a minute and a half later).

use super::Item;

/// How many things the agent said or did in the rows (`Said`, `Tool` and `Plan` rows), and whether the newest sign of the agent is the card that says it is not signed in.
pub fn of_rows(rows: &[Item]) -> (usize, bool) {
    let (mut signs, mut card_is_last) = (0, false);
    for item in rows {
        match item {
            Item::Ask(ask) if ask.shape.sign_in => card_is_last = true,
            Item::Said(_) | Item::Tool(_) | Item::Plan(_) => {
                signs += 1;
                card_is_last = false;
            }
            _ => {}
        }
    }
    (signs, card_is_last)
}
