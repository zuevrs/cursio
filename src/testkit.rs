//! Tests only: what the fuzz tests share (`mutate`: the inputs), the tests of the readers that have a public face (`fuzz`), a git
//! that reads none of the settings of whoever runs them (`git`) and a home that is the test's own (`home`). A reader that is private to
//! its module has a `fuzz` module beside it, which uses `mutate` in the same way.

pub mod alloc;
pub mod git;
pub mod home;
pub mod hostile;
pub mod matrix;
pub mod mutate;
pub mod text_folding_pairs;

mod fuzz;
mod fuzz_git;
pub mod stage;
pub mod scratch;
pub mod scale;
pub mod wall;
pub mod slack;

pub use slack::{slack, slack_below, slack_for};
