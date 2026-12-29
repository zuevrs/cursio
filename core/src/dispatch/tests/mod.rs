//! Placing new work against Computers that are simulated one by one: each has its own reach, room, folders, agent and way of answering a start, so that what one does never decides what
//! another says. Nothing here starts an agent, reads an account of the person's or asks the network; `testkit::dispatch_sim` is the only Computer there is. `real` is the one exception that runs anything: it runs stand-in
//! programs of its own and reads folders that it made, to hold the world as it is against what the simulated ones were told.

mod allowance_rename;
mod claim_identity;
mod closed;
mod competing;
mod folder_account;
mod freed;
mod handover;
mod helpers;
mod hosts;
mod judging;
mod launching;
mod manager_pane;
mod models;
mod one_assignment;
mod real;
mod relay;
mod reserving;
mod restart;
mod saying;
mod session_reuse;
mod shown;
mod waiting;
