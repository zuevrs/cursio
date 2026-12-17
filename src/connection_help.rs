//! Help for a connection that does not work: what went wrong in plain words, what to do about it on this computer, and, where another agent already works, a private Thread to ask it in.
//!
//! The area is built in four layers, each of which reads only the one below it:
//! - `trouble`: what the window saw (`Seen`) and what it makes of it (`Trouble`, `Decision`). A failure that names a cause is offered help; a wait is offered it only on a person's own request and
//!   only once the Thread itself would offer ways out of it, so an agent that is merely slow is never called disconnected.
//! - `steps`: the steps for a trouble on this computer and what a look at the agent again finds. Nothing is installed, signed in, changed, paid for or retried from here.
//! - `draft`: the report, built from a fixed list of fields that hold no text of anybody's, shown to the person and cut down by them.
//! - `offer` and `private`: whether an agent that works could be asked, in which Thread (empty folder, no tools, nothing that is done without asking), and whether what was shown still holds when
//!   the button is pressed (`revalidate`).
//!
//! What the window does with it (the sheet, the Thread that is made, the keyboard that goes back to where it was) is `sheet` and `workspace/connection_help.rs`. A report is never sent from
//! here: the new Thread gets it in its field, and a model is asked only when the person presses send there.

pub mod case;
pub mod draft;
pub mod offer;
pub mod private;
pub mod sheet;
pub mod steps;
pub mod trouble;
pub mod view;

pub use case::Machine;
pub use private::private_line;
pub use trouble::{Decision, Seen, on_screen};
