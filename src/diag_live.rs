//! What the live cards of the Diagnostics page work from (b1708): the events of the window kept in a short list (`events`), how much of the GPU each program used in the last second (`gpu`), the
//! sessions to the session servers as rows (`links`), and the one question that the console puts to the session server and what it may ask (`calls`). They are the logic and are tried alone;
//! the page that draws them is `settings_ui/diagnostics_live.rs`, and the table of the sessions they read is `session_standing.rs`.

pub(crate) mod calls;
pub(crate) mod events;
pub(crate) mod gpu;
pub(crate) mod links;
