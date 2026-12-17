//! The windows that omp opens on its own screen and that this window draws over the Thread (`build66_omp_overlays`): ONE sheet for every
//! list that has rows to choose from, a search, a scope and buttons. What a sheet lists is plain data (`picker::Props`, shaped on the SDK's
//! `PickerProps`), made by a function of its own for each window (`resume`) and handed to the sheet by the Thread (`host`), which is where
//! the files are read, off the window's thread. The sheet (`view`) draws and takes keys and clicks, and knows no file and no agent.

mod history;
mod host;
mod info;
mod login;
mod login_host;
mod logout;
mod logout_host;
mod models;
mod picker;
mod resume;
mod tree;
mod view;
mod windows;
mod foot;
/// How long the sheet of omp's sessions takes to have a title to pick, measured on made-up histories (asked for by a variable: no ordinary run makes it; a Unix only, as the measuring kit is).
#[cfg(all(test, unix))]
mod resume_open_measure_tests;

pub(super) use view::Open;
pub(super) use windows::escape_twice;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use host::{forget_previews, hold_the_previews, hold_the_rest, previews_arrived, settings_door_calls};
#[cfg(all(test, feature = "offscreen"))]
pub(super) use resume::FIRST_SESSIONS;
#[cfg(all(test, feature = "offscreen"))]
pub(super) use foot::{button_width, keys_were_drawn, the_foot_as_it_was};
