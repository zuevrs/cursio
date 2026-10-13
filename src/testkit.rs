//! Tests only: what the fuzz tests share (`mutate`: the inputs) and the tests of the readers that have a public face (`fuzz`). A
//! reader that is private to its module has a `fuzz` module beside it, which uses `mutate` in the same way.

pub mod mutate;

mod fuzz;
