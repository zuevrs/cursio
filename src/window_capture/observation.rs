//! An attachment owns its temporary file and observation. No late AX reply
//! can write a file or be delivered to a subsequent selection.
use super::*;
use std::io::Read;
#[cfg(any(target_os = "macos", test))]
use std::time::{Duration, Instant};

const MAX_BYTES: usize = 16 * 1024 * 1024;
#[cfg(any(target_os = "macos", test))]
const AX_BUDGET: Duration = Duration::from_millis(900);

pub(super) struct Temporary(pub PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub(super) fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    bounded(bytes)
}

fn bounded(bytes: Vec<u8>) -> std::io::Result<Vec<u8>> {
    if bytes.len() > MAX_BYTES {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "window picture exceeds the attachment limit"));
    }
    Ok(bytes)
}

pub(super) fn current(eyes: &dyn Eyes, window: &Window, began: Option<u64>) -> Result<(), Refusal> {
    if window.is_cursios() {
        return Err(Refusal::OwnWindow);
    }
    if !takeable(window) || window.id == 0 || window.pid <= 0 || eyes.began(window.pid) != began
        || !eyes.windows().map_err(Refusal::Failed)?.iter().any(|live| live == window)
    {
        return Err(Refusal::NoWindow);
    }
    Ok(())
}

#[cfg(any(target_os = "macos", test))]
fn within<T: Send + 'static>(budget: Duration, read: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let deadline = Instant::now() + budget;
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    std::thread::Builder::new().name("attachment-ax".into()).spawn(move || {
        let _ = send.send(read());
    }).ok()?;
    let result = receive.recv_timeout(deadline.checked_duration_since(Instant::now())?).ok()?;
    (Instant::now() <= deadline).then_some(result)
}

#[cfg(target_os = "macos")]
pub(super) fn enrich(window: &Window, bytes: &mut Vec<u8>) -> Result<Option<String>, Refusal> {
    // At most one walk can outlive its deadline even if an AX server stalls.
    static READING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let selected = window.clone();
    let result = within(AX_BUDGET, move || {
        let _reading = READING.try_lock().ok()?;
        let mut nodes = screen::leave::attachment_tree(&selected)?;
        let mut masks = Vec::new();
        for node in &mut nodes {
            redact(node, &mut masks);
        }
        let words = screen::words_of(&nodes, crate::glimpse::MOST_TEXT);
        Some((words, masks))
    }).flatten();
    let Some((words, masks)) = result else { return Ok(None) };
    if !masks.is_empty() {
        *bytes = masked(window, bytes, &masks).ok_or(Refusal::Unchecked)?;
    }
    Ok((!words.is_empty()).then_some(words))
}

#[cfg(any(target_os = "macos", test))]
type Bounds = (f64, f64, f64, f64);

#[cfg(any(target_os = "macos", test))]
fn redact(node: &mut screen::leave::AttachmentNode, masks: &mut Vec<Option<Bounds>>) {
    let secret = |name: &str| {
        let name = name.to_lowercase();
        ["password", "passcode", "securetext", "парол", "код доступа", "one-time code"].iter().any(|part| name.contains(part))
    };
    if node.is_secure() || secret(&node.role) || node.subrole.as_deref().is_some_and(secret)
        || (matches!(node.role.as_str(), "AXTextField" | "AXTextArea" | "AXComboBox") && (secret(&node.title) || secret(&node.description)))
    {
        masks.push(node.frame);
        *node = Default::default();
    } else {
        for child in &mut node.children {
            redact(child, masks);
        }
    }
}

#[cfg(any(target_os = "macos", test))]
fn masked(window: &Window, bytes: &[u8], masks: &[Option<Bounds>]) -> Option<Vec<u8>> {
    use image::{ImageFormat, ImageReader, Rgba};
    use std::io::Cursor;
    let reader = || ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let (width, height) = reader().into_dimensions().ok()?;
    if u64::from(width) * u64::from(height) > 24_000_000 {
        return None;
    }
    let mut pixels = reader().decode().ok()?.into_rgba8();
    let (sx, sy) = (width as f64 / window.width, height as f64 / window.height);
    for mask in masks {
        let (x, y, w, h) = (*mask)?;
        if ![x, y, w, h, sx, sy].iter().all(|n| n.is_finite()) || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let left = ((x - window.x) * sx).floor() as u32;
        let top = ((y - window.y) * sy).floor() as u32;
        let right = (((x + w - window.x) * sx).ceil() as u32).min(width);
        let bottom = (((y + h - window.y) * sy).ceil() as u32).min(height);
        if left >= right || top >= bottom { return None }
        for row in top..bottom {
            for column in left..right {
                pixels.put_pixel(column, row, Rgba([0, 0, 0, 255]));
            }
        }
    }
    let mut out = Cursor::new(Vec::new());
    pixels.write_to(&mut out, ImageFormat::Png).ok()?;
    bounded(out.into_inner()).ok()
}

#[cfg(target_os = "macos")]
pub(super) fn layout() -> Option<String> {
    use core_graphics::display::CGDisplay;
    let mut ids = CGDisplay::active_displays().ok()?;
    ids.sort_unstable();
    let mut displays = Vec::new();
    for id in ids {
        let display = CGDisplay::new(id);
        let b = display.bounds();
        let mode = display.display_mode()?;
        displays.push(format!("{id} [{},{} {}x{} @{}x]", b.origin.x, b.origin.y, b.size.width, b.size.height, mode.pixel_width() as f64 / mode.width().max(1) as f64));
    }
    (!displays.is_empty()).then(|| displays.join(", "))
}

#[cfg(test)]
mod tests;
