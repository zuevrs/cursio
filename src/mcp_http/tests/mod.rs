//! Tests of the door, by topic: the tools it serves and what is done to a call that waits (`serve`), the HTTP it reads (`wire`), the
//! refusals that keep it shut (`shut`) and the matrix of hostile requests (`hostile`).
//! What is shared is in `kit`.

mod hostile;
mod kit;
mod serve;
mod shut;
mod wire;
mod hold;
mod cancel;
mod real_client;
