//! The tests of the conversation, with stand-ins for every device: the order of a talk (`machine`), what each agent says back that is read aloud
//! (`reply`), and the two together (`driver`). The stand-ins (`fixtures`) are for whatever tests the conversation where it is taken up.

mod adapters;
mod cut_over;
mod driver;
pub(crate) mod fixtures;
mod machine;
mod reply;
