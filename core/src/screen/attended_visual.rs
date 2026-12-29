//! Separate from boundary v1. Only a host with a fresh observation and a person's approval may deliver.
mod guards;
pub mod frame_gate;

#[derive(Clone, Debug)]
pub struct ReviewSnapshot {
    pub summary: String,
    pub action: plan::VisualAction,
    pub deadline_ms: u64,
    pub token: review::Token,
}

/// The desktop host supplies PNG decoding and Lanczos resizing. The session server
/// has no image library and cannot answer a crop request.
type CropPng = fn(u32, u32, Vec<u8>, u32, u32, u32, u32, u32, u32) -> Option<Vec<u8>>;
static CODEC: std::sync::OnceLock<(crate::host::Decoder, CropPng)> = std::sync::OnceLock::new();

pub fn install_codec(decode: crate::host::Decoder, crop: CropPng) {
    let _ = CODEC.set((decode, crop));
}

pub fn pixels(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let (width, height) = crate::term_images::image_dimensions(png)?;
    if width.max(height) > 1568 || width.min(height) == 0 { return None; }
    let (w, h, rgba) = (CODEC.get()?.0)(png)?;
    (w == width && h == height && rgba.len() == (w * h * 4) as usize).then_some((w, h, rgba))
}

pub mod session;
pub mod mcp_route;
#[cfg(target_os = "macos")]
pub mod mac_driver;
pub mod win_driver;

pub mod canvas;
pub mod delivery;
pub mod plan;
pub mod review;

#[cfg(test)]
mod tests;
