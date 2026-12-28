//! Tests of the adapter that attended actions go through: the form of a request, the tree that is given, who may ask, what is told back, pictures, recipes, counts, and
//! a round trip with a stand-in agent and a stand-in desk (a synthetic window whose button counts its presses; nothing here is a real window, a real agent or the display).

mod action_tests;
mod count_tests;
mod given_back_tests;
mod global_tests;
mod image_tests;
mod kit;
mod lent_tests;
mod mcp_tests;
mod receipt_tests;
mod recipe_tests;
mod request_tests;
mod result_tests;
mod round_trip;
mod scope_tests;
mod who_tests;
mod wires; // real crate only
