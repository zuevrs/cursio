//! What a look through the tasks that assistants gave to other agents finds, and the one door that the palette looks through it by (its prefix `=`): plain data and a trait, with no store,
//! no disk and no window in them, so that the window and what makes the rows (`assistant_find`) know each other by this and nothing else.

pub mod hit;
pub mod port;
#[cfg(any(test, test_support))]
pub mod stand_in;
pub mod words;
