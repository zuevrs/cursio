//! Application entry point for the browser command and the desktop WebView.
pub(crate) use crate::browser_protocol::*;

#[cfg(feature = "gui")]
#[path = "native/mod.rs"]
pub mod native;
