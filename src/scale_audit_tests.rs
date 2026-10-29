//! What a real person's sizes do to the code (`night_scaling_not_quadratic`). Each row here is one place where the window, the server or a command
//! works over a collection that a person makes grow (a Thread of 20,000 updates, a session file of 273 MB, 20,000 changed files, 100,000 rows of
//! scrollback ...), made at three sizes by `testkit::scale::grow` from inputs shaped like the real ones, with its exponent of time and of memory.
//! `budgets.rs` is the table that the cheap rows are held to; `.par/runs/night_scaling_not_quadratic/real_sizes.md` says how to make the real size.
//! The rows of the window's own Thread list (`thread_view.rs`) live in `chat_ui::window_tests`, which sees what a window test needs; a `#[path]`
//! line there reaches the file, and `budgets`, `input` and `events` are `pub(crate)` for it.

pub(crate) mod budgets;
mod changes;
pub(crate) mod events;
mod files;
pub(crate) mod input;
mod rail;
mod sessions;
mod terminal;
mod text;
mod thread;
