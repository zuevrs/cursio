//! The window's half of `host`: what only a program with a window has (the log, the languages of the system, the regular expressions of a page's
//! `input`, the decoder of the scripted app's pictures, the listening to a plugin's folder, the list of what happened to the window, the file of the window's own log, the squeezing of a program on its way to another computer and the checks of strict mode that the scripted app runs), which `main` hands to the engine when it starts.
//! A test of a build with a window finds the same.

use crate::host::Hooks;
#[path = "host_services.rs"]
mod services;
use services::{say, matches, decoder, plugin_watch, squeeze};
use crate::settings_ui::agents_page;

#[path = "memory_gui.rs"]
mod memory_gui;

impl crate::host::SetupPreview for agents_page::Places {
    type Output = agents_page::PutIn;

    fn would_put_in(&self, agent: crate::welcome::Agent) -> Self::Output {
        agents_page::would_put_in(self, agent)
    }
}

/// What this program has of each.
pub fn hooks() -> Hooks {
    crate::screen::attended_visual::install_codec(
        |bytes| {
            let rgba = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.into_rgba8();
            Some((rgba.width(), rgba.height(), rgba.into_raw()))
        },
        |w, h, rgba, x, y, cw, ch, out, rows| {
            let img = image::RgbaImage::from_raw(w, h, rgba)?;
            let crop = image::imageops::crop_imm(&img, x, y, cw, ch).to_image();
            let resized = image::imageops::resize(&crop, out, rows, image::imageops::FilterType::Lanczos3);
            let mut buf = std::io::Cursor::new(Vec::new());
            resized.write_to(&mut buf, image::ImageFormat::Png).ok()?;
            Some(buf.into_inner())
        },
    );
    Hooks { memory_watch: Some(memory_gui::listen), deterministic_clock: Some(crate::motion_flags::deterministic_clock), say: Some(say), languages: Some(languages), matches: Some(matches), decoder: decoder(), plugin_watch: Some(plugin_watch), window_note: Some(window_note), window_log: Some(crate::window_log::note), squeeze: Some(squeeze), strict: strict() }
}

/// The scripted app holds every line that it builds for an agent against the protocol's schema (`acp::strict`); the app that people run carries none of it.
#[cfg(all(feature = "offscreen", not(test)))]
fn strict() -> Option<&'static dyn crate::host::Strict> {
    Some(&crate::scripted_strict::CHECKS)
}

#[cfg(any(not(feature = "offscreen"), test))]
fn strict() -> Option<&'static dyn crate::host::Strict> {
    None
}

fn window_note(words: &str) {
    crate::diag_live::events::record(crate::diag_live::events::Kind::Window, words);
}

fn languages() -> Vec<String> {
    sys_locale::get_locales().collect()
}
