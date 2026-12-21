//! Tests of the door, by topic: the tools it serves and what is done to a call that waits (`serve`), the HTTP it reads (`wire`), the
//! refusals that keep it shut (`shut`), the matrix of hostile requests (`hostile`), the words of a door that will not open (`words`) and what a client that
//! does not keep to the protocol's order is answered (`handshake`).
//! What is shared is in `kit`.

mod handshake;
mod handshake_fallback;
mod hostile;
mod kit;
mod serve;
mod shut;
mod wire;
mod hold;
mod cancel;
mod real_client;
mod words;
mod spec_shapes;
mod kit_tests;
/// What the door asks of the window that was lent to its Thread: while it is open, and not after.
mod lent;
pub(crate) use lent::listing_probe;
/// The streams of events that the door keeps open: how many, and what becomes of the place of one that hangs up.
mod stream;
/// What the door of a Thread that has the scope of one window lists, refuses and answers.
mod attended;
