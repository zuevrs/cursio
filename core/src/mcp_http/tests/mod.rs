//! Tests of the door, by topic: the tools it serves and what is done to a call that waits (`serve`), the HTTP it reads (`wire`), the
//! refusals that keep it shut (`shut`), the matrix of hostile requests (`hostile`), the words of a door that will not open (`words`) and what a client that
//! does not keep to the protocol's order is answered (`handshake`).
//! What is shared is in `kit`.

#[cfg(test)]
mod handshake;
#[cfg(test)]
mod handshake_fallback;
#[cfg(test)]
mod hostile;
mod kit;
#[cfg(test)]
mod serve;
#[cfg(test)]
mod shut;
#[cfg(test)]
mod wire;
#[cfg(test)]
mod hold;
#[cfg(test)]
mod cancel;
#[cfg(test)]
mod real_client;
#[cfg(test)]
mod words;
#[cfg(test)]
mod spec_shapes;
#[cfg(test)]
mod kit_tests;
/// What the door asks of the window that was lent to its Thread: while it is open, and not after.
mod lent;
pub use lent::listing_probe;
/// The streams of events that the door keeps open: how many, and what becomes of the place of one that hangs up.
#[cfg(test)]
mod stream;
/// What the door of a Thread that has the scope of one window lists, refuses and answers.
#[cfg(test)]
mod attended;
