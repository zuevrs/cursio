//! Tests of the door, by topic: the tools it serves and what is done to a call that waits (`serve`), the HTTP it reads (`wire`), the
//! refusals that keep it shut (`shut`), the matrix of hostile requests (`hostile`) and the words of a door that will not open (`words`).
//! What is shared is in `kit`.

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
